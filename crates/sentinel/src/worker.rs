//! Private stdio protocol for a trusted, fixed leaf executable. No shell or listener.
use crate::{hub::size, v1::*};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::{Duration, Instant},
};

fn send<T: serde::Serialize>(w: &mut impl Write, body: T) -> Result<(), Fault> {
    let e = Envelope::new(body);
    size(&e)?;
    serde_json::to_writer(&mut *w, &e).map_err(|_| Fault::Disconnected)?;
    w.write_all(b"\n")
        .and_then(|_| w.flush())
        .map_err(|_| Fault::Disconnected)
}
fn receive<T: serde::de::DeserializeOwned>(r: &mut impl BufRead) -> Result<T, Fault> {
    let mut buf = Vec::new();
    let n = r
        .take((MAX_FRAME + 1) as u64)
        .read_until(b'\n', &mut buf)
        .map_err(|_| Fault::Disconnected)?;
    if n == 0 {
        return Err(Fault::Disconnected);
    }
    if buf.pop() != Some(b'\n') {
        return Err(Fault::Invalid);
    }
    serde_json::from_slice::<Envelope<T>>(&buf)
        .map_err(|_| Fault::Invalid)?
        .open()
}
/// Run only inside the leaf process. EOF is a stop signal.
pub fn serve(mut provider: impl Provider) -> Result<(), Fault> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let cancel = Cancellation::default();
    loop {
        let request = match receive::<Request>(&mut input) {
            Ok(r) => r,
            Err(f) => {
                let _ = provider.handle(Request::Shutdown, &cancel);
                return Err(f);
            }
        };
        let stop = request == Request::Shutdown;
        let result = provider.handle(request, &cancel);
        send(&mut output, result)?;
        if stop {
            return Ok(());
        }
    }
}
pub struct Worker {
    child: Child,
    requests: Option<SyncSender<Request>>,
    replies: Receiver<Result<Response, Fault>>,
    timeout: Duration,
    io: Option<thread::JoinHandle<()>>,
}
impl Worker {
    /// Path must come from the native host's trusted installation manifest.
    pub fn start(path: &Path, timeout: Duration) -> Result<Self, Fault> {
        Self::start_with_args(path, &[], timeout)
    }
    /// Only host-selected, fixed leaf modes and the opaque host boot epoch.
    /// Never forward a webview command, an imported argument or a shell string.
    pub fn start_with_args(path: &Path, args: &[&str], timeout: Duration) -> Result<Self, Fault> {
        Self::launch(path, args, None, timeout)
    }
    /// Set only this fixed worker's epoch. Do not mutate the multithreaded host environment.
    pub fn start_with_boot(path: &Path, boot: &str, timeout: Duration) -> Result<Self, Fault> {
        if boot.is_empty() || boot.len() > 96 || boot.chars().any(char::is_control) {
            return Err(Fault::Invalid);
        }
        Self::launch(path, &[], Some(boot), timeout)
    }
    fn launch(
        path: &Path,
        args: &[&str],
        boot: Option<&str>,
        timeout: Duration,
    ) -> Result<Self, Fault> {
        if args.len() > 4
            || args.iter().any(|v| {
                v.is_empty()
                    || v.len() > 128
                    || !v
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
        {
            return Err(Fault::Invalid);
        }
        if !path.is_absolute() || timeout.is_zero() || timeout > Duration::from_secs(30) {
            return Err(Fault::Invalid);
        }
        let mut cmd = Command::new(path);
        cmd.args(args).env_remove("REACTBITS_LICENSE_KEY");
        if !args.is_empty() || boot.is_some() {
            cmd.env_remove("ASTRAL_WINDOWS_PID")
                .env_remove("ASTRAL_WINDOWS_DIAGNOSTIC")
                .env_remove("ASTRAL_WINDOWS_GROUP")
                .env_remove("ASTRAL_WINDOWS_BOOT");
        }
        if let Some(boot) = boot {
            cmd.env("ASTRAL_WINDOWS_BOOT", boot);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    Fault::Denied
                } else {
                    Fault::Dependency
                }
            })?;
        let mut input = child.stdin.take().ok_or(Fault::Disconnected)?;
        let mut output = BufReader::new(child.stdout.take().ok_or(Fault::Disconnected)?);
        let (tx, rx) = mpsc::sync_channel(1);
        let (out, replies) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("sentinel-pipe".into())
            .spawn(move || {
                while let Ok(request) = rx.recv() {
                    let result =
                        send(&mut input, request).and_then(|_| receive::<Response>(&mut output));
                    let broken = result.is_err();
                    if out.try_send(result).is_err() || broken {
                        break;
                    }
                }
            })
            .map_err(|_| {
                let _ = child.kill();
                let _ = child.wait();
                Fault::Exhausted
            })?;
        Ok(Self {
            child,
            requests: Some(tx),
            replies,
            timeout,
            io: Some(worker),
        })
    }
    fn stop(&mut self) {
        if self.requests.take().is_none() {
            return;
        }
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        if let Some(io) = self.io.take() {
            let _ = io.join();
        }
    }
    pub fn running(&mut self) -> bool {
        self.requests.is_some() && matches!(self.child.try_wait(), Ok(None))
    }
    fn call(&mut self, r: Request, cancel: &Cancellation) -> Result<Response, Fault> {
        let start = Instant::now();
        cancel.check()?;
        self.requests
            .as_ref()
            .ok_or(Fault::Disconnected)?
            .try_send(r)
            .map_err(|_| Fault::Disconnected)?;
        loop {
            cancel.check()?;
            let left = self.timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Err(Fault::Timeout);
            }
            match self
                .replies
                .recv_timeout(left.min(Duration::from_millis(10)))
            {
                Ok(result) => return result,
                Err(RecvTimeoutError::Disconnected) => return Err(Fault::Disconnected),
                Err(RecvTimeoutError::Timeout) => continue,
            }
        }
    }
}
impl Provider for Worker {
    fn handle(&mut self, r: Request, cancel: &Cancellation) -> Response {
        let shutdown = r == Request::Shutdown;
        let answer = self.call(r, cancel);
        if shutdown || answer.is_err() {
            self.stop()
        }
        answer?
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop()
    }
}
