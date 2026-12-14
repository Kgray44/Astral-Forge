//! A second process holds a one-use recovery capability. It generates the
//! session GUID itself, accepts no target identifiers, and never starts a trace.
use super::*;
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
};

const MAGIC: &[u8; 8] = b"T5lease1";
const START_LIMIT: Duration = Duration::from_secs(1);

fn handshake(mut input: impl Read + Send + 'static, limit: Duration) -> Result<GUID, Fault> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let mut prefix = [0; 8];
            let mut nonce = [0; 16];
            if input.read_exact(&mut prefix).is_ok()
                && &prefix == MAGIC
                && input.read_exact(&mut nonce).is_ok()
            {
                let _ = tx.send(u128::from_le_bytes(nonce));
            }
        })
        .map_err(|_| Fault::Exhausted)?;
    match rx.recv_timeout(limit) {
        Ok(0) | Err(mpsc::RecvTimeoutError::Disconnected) => Err(Fault::Dependency),
        Err(mpsc::RecvTimeoutError::Timeout) => Err(Fault::Timeout),
        Ok(nonce) => Ok(GUID::from_u128(nonce)),
    }
}

pub(super) struct Lease {
    pub guid: GUID,
    child: Child,
    start_by: Instant,
}
impl Lease {
    pub fn start(duration_ms: u32) -> Result<Self, Fault> {
        let start_by = Instant::now() + START_LIMIT;
        let mut child = Command::new(std::env::current_exe().map_err(|_| Fault::Dependency)?)
            .args(["--etw-lease", &duration_ms.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| Fault::Dependency)?;
        let guid = handshake(
            child.stdout.take().ok_or(Fault::Failed)?,
            start_by.saturating_duration_since(Instant::now()),
        )?;
        Ok(Self {
            guid,
            child,
            start_by,
        })
    }
    pub fn check_start(&mut self) -> Result<(), Fault> {
        if Instant::now() >= self.start_by {
            return Err(Fault::Timeout);
        }
        self.alive()
    }
    pub fn alive(&mut self) -> Result<(), Fault> {
        if self.child.try_wait().map_err(|_| Fault::Failed)?.is_some() {
            return Err(Fault::Dependency);
        }
        Ok(())
    }
    pub fn finish(&mut self) -> Result<(), Fault> {
        // Normal return or unwinding closes the pipe. Process death also closes it.
        drop(self.child.stdin.take());
        let until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < until {
            match self.child.try_wait() {
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Ok(Some(s)) if s.success() => return Ok(()),
                _ => return Err(Fault::Failed),
            }
        }
        Err(Fault::Timeout)
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if self.child.stdin.is_some() {
            let _ = self.finish();
        }
    }
}

pub(crate) fn monitor(duration_ms: u32) -> Result<(), Fault> {
    if !(100..=15000).contains(&duration_ms) {
        return Err(Fault::Invalid);
    }
    let mut guid = GUID::default();
    if unsafe { CoCreateGuid(&mut guid) } < 0 {
        return Err(Fault::Failed);
    }
    let nonce = number(guid);
    let (send, recv) = mpsc::channel();
    thread::Builder::new()
        .spawn(move || {
            let _ = std::io::stdin().read(&mut [0u8; 1]);
            let _ = send.send(());
        })
        .map_err(|_| Fault::Exhausted)?;
    let mut out = std::io::stdout().lock();
    out.write_all(MAGIC)
        .and_then(|_| out.write_all(&nonce.to_le_bytes()))
        .and_then(|_| out.flush())
        .map_err(|_| Fault::Failed)?;
    drop(out);
    let _ = recv.recv_timeout(Duration::from_millis(u64::from(duration_ms) + 2000));

    recover(nonce)
}
pub(super) fn recover(nonce: u128) -> Result<(), Fault> {
    let mut props = Properties::new();
    // The fixed name is for discovery only. A collision, missing trace or
    // non-matching nonce confers no authority, including after restart.
    let result = unsafe {
        ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            name().as_ptr(),
            std::ptr::addr_of_mut!(props).cast(),
            EVENT_TRACE_CONTROL_QUERY,
        )
    };
    if result == ERROR_WMI_INSTANCE_NOT_FOUND || result == ERROR_NOT_FOUND {
        return Ok(());
    }
    check(result)?;
    if number(props.prop.Wnode.Guid) != nonce {
        return Ok(());
    }
    let handle = CONTROLTRACE_HANDLE {
        Value: unsafe { props.prop.Wnode.Anonymous1.HistoricalContext },
    };
    if handle.Value == 0 {
        return Err(Fault::Disconnected);
    }
    let mut orphan = Owned {
        codes: &mut Codes::new(),
        guid: nonce,
        handle,
        active: true,
    };
    orphan.stop()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn rejects_incomplete_wrong_and_zero_handshakes() {
        let bytes = |id: u128| [MAGIC.as_slice(), &id.to_le_bytes()].concat();
        for bad in [vec![], vec![2; 24], bytes(0), bytes(1)[..23].to_vec()] {
            assert!(matches!(
                handshake(Cursor::new(bad), START_LIMIT),
                Err(Fault::Dependency)
            ));
        }
        assert_eq!(
            number(handshake(Cursor::new(bytes(42)), START_LIMIT).unwrap()),
            42
        );
    }
}
