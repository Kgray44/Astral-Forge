//! One local, same-image UAC child. The only request is a fixed profile.
//! The parent owns the machine lease and the T0 budget. A fresh, single-instance
//! pipe authenticated in both directions is required even for a direct invocation.
mod confirmation;
pub(crate) mod service;
use super::*;
use crate::diagnostic::{self, Report};
use astral_sentinel::admission::{machine::QUALIFICATION_NAME, Conditions};
use std::{
    ffi::OsStr,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
};
use windows_sys::Win32::{
    Storage::FileSystem::*,
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        Pipes::*,
    },
    UI::{Shell::*, WindowsAndMessaging::*},
};

const LIMIT: usize = 8192;
const STEP: Duration = Duration::from_millis(15);
const START: Duration = Duration::from_secs(5);
const LIFETIME: Duration = Duration::from_secs(7);
const VERB: &str = "--etw-once";

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

// SAFETY: callers transfer a freshly acquired kernel handle on success.
unsafe fn own(h: HANDLE) -> Result<OwnedHandle, Fault> {
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return Err(Fault::Denied);
    }
    Ok(OwnedHandle::from_raw_handle(h))
}
fn gate() -> Result<OwnedHandle, Fault> {
    // Pin the existing outer gate until this participant has finished cleanup.
    // This never creates, waits on, takes ownership of, or releases the mutex.
    unsafe {
        own(OpenMutexW(
            SYNCHRONIZATION_SYNCHRONIZE,
            0,
            wide(QUALIFICATION_NAME).as_ptr(),
        ))
    }
}

fn token(process: HANDLE, rights: u32) -> Result<OwnedHandle, Fault> {
    let mut out = null_mut();
    unsafe {
        if OpenProcessToken(process, rights, &mut out) == 0 {
            return Err(Fault::Denied);
        }
        own(out)
    }
}

fn info(t: &OwnedHandle, class: TOKEN_INFORMATION_CLASS, dst: &mut [u64]) -> Result<(), Fault> {
    let mut size = 0;
    if unsafe {
        GetTokenInformation(
            t.as_raw_handle(),
            class,
            dst.as_mut_ptr().cast(),
            size_of_val(dst) as u32,
            &mut size,
        )
    } == 0
    {
        return Err(Fault::Denied);
    }
    Ok(())
}

// Only categorical bootstrap failures may cross via the child exit code.
// No diagnostics file or trace is opened before the controller is verified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Startup {
    Identity = 20,
    PipeOpen,
    ServerPid,
    PipeMode,
    ControllerOpen,
    ImageQuery,
    ImageMismatch,
    ControllerToken,
    WorkerToken,
    SessionQuery,
    SessionMismatch,
    UserQuery,
    UserMismatch,
    ElevationQuery,
    NotElevated,
    MachineLease,
    Handshake,
}

impl Startup {
    fn from_exit(code: u32) -> Option<Self> {
        use Startup::*;
        [
            Identity,
            PipeOpen,
            ServerPid,
            PipeMode,
            ControllerOpen,
            ImageQuery,
            ImageMismatch,
            ControllerToken,
            WorkerToken,
            SessionQuery,
            SessionMismatch,
            UserQuery,
            UserMismatch,
            ElevationQuery,
            NotElevated,
            MachineLease,
            Handshake,
        ]
        .into_iter()
        .find(|s| *s as u32 == code)
    }
    fn stage(self) -> &'static str {
        match self {
            Self::Identity => "worker_process_identity",
            Self::PipeOpen => "worker_pipe_open",
            Self::ServerPid => "worker_server_pid",
            Self::PipeMode => "worker_pipe_mode",
            Self::ControllerOpen => "controller_open",
            Self::ImageQuery => "controller_image_query",
            Self::ImageMismatch => "controller_image_mismatch",
            Self::ControllerToken => "controller_token",
            Self::WorkerToken => "worker_token",
            Self::SessionQuery => "session_query",
            Self::SessionMismatch => "session_mismatch",
            Self::UserQuery => "account_query",
            Self::UserMismatch => "account_mismatch",
            Self::ElevationQuery => "elevation_query",
            Self::NotElevated => "worker_not_elevated",
            Self::MachineLease => "worker_machine_lease",
            Self::Handshake => "worker_ready",
        }
    }
}

fn token_dword(t: &OwnedHandle, class: TOKEN_INFORMATION_CLASS) -> Result<u32, Fault> {
    let (mut value, mut len) = (0u32, 0u32);
    let size = size_of::<u32>() as u32;
    if unsafe {
        GetTokenInformation(
            t.as_raw_handle(),
            class,
            std::ptr::addr_of_mut!(value).cast(),
            size,
            &mut len,
        )
    } == 0
        || len != size
    {
        return Err(Fault::Denied);
    }
    Ok(value)
}

fn verify_controller(pid: u32) -> Result<OwnedHandle, Startup> {
    // The pipe is local and must belong to this executable under the same
    // interactive user and session. Alternate administrator accounts fail closed.
    unsafe {
        let peer = own(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZATION_SYNCHRONIZE,
            0,
            pid,
        ))
        .map_err(|_| Startup::ControllerOpen)?;
        let image = |process| {
            let mut path = vec![0u16; 32768];
            let mut len = path.len() as u32;
            if QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut len)
                == 0
            {
                return Err(Startup::ImageQuery);
            }
            path.truncate(len as usize);
            Ok(path)
        };
        if image(peer.as_raw_handle())? != image(GetCurrentProcess())? {
            return Err(Startup::ImageMismatch);
        }
        let a = token(peer.as_raw_handle(), TOKEN_QUERY).map_err(|_| Startup::ControllerToken)?;
        let b = token(GetCurrentProcess(), TOKEN_QUERY).map_err(|_| Startup::WorkerToken)?;
        let sa = token_dword(&a, TokenSessionId).map_err(|_| Startup::SessionQuery)?;
        let sb = token_dword(&b, TokenSessionId).map_err(|_| Startup::SessionQuery)?;
        if sa != sb || sa == 0 {
            return Err(Startup::SessionMismatch);
        }
        let (mut ua, mut ub) = ([0u64; 64], [0u64; 64]);
        info(&a, TokenUser, &mut ua).map_err(|_| Startup::UserQuery)?;
        info(&b, TokenUser, &mut ub).map_err(|_| Startup::UserQuery)?;
        // Both TOKEN_USER buffers and their embedded SIDs are still live.
        if EqualSid(
            (*ua.as_ptr().cast::<TOKEN_USER>()).User.Sid,
            (*ub.as_ptr().cast::<TOKEN_USER>()).User.Sid,
        ) == 0
        {
            return Err(Startup::UserMismatch);
        }
        if token_dword(&b, TokenElevation).map_err(|_| Startup::ElevationQuery)? == 0 {
            return Err(Startup::NotElevated);
        }
        Ok(peer)
    }
}

fn address(id: &str) -> Result<Vec<u16>, Fault> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Fault::Invalid);
    }
    Ok(wide(format!(r"\\.\pipe\AstralForge.ETW.{id}")))
}
struct Pipe(OwnedHandle);
impl Pipe {
    fn server(id: &str) -> Result<Self, Fault> {
        let name = address(id)?;
        // One non-inheritable, local message pipe with the default security descriptor.
        unsafe {
            own(CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_MESSAGE
                    | PIPE_READMODE_MESSAGE
                    | PIPE_NOWAIT
                    | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                LIMIT as u32,
                LIMIT as u32,
                0,
                null(),
            ))
            .map(Self)
        }
    }
    fn client(name: &[u16]) -> Result<(Self, OwnedHandle), Startup> {
        Self::connect(name, verify_controller)
    }
    fn connect(
        name: &[u16],
        check: impl FnOnce(u32) -> Result<OwnedHandle, Startup>,
    ) -> Result<(Self, OwnedHandle), Startup> {
        unsafe {
            // Never lend a privileged impersonation context to a pipe server.
            let h = own(CreateFileW(
                name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            ))
            .map_err(|_| Startup::PipeOpen)?;
            let mut pid = 0;
            let mode = PIPE_READMODE_MESSAGE | PIPE_NOWAIT;
            if GetNamedPipeServerProcessId(h.as_raw_handle(), &mut pid) == 0 || pid == 0 {
                return Err(Startup::ServerPid);
            }
            if SetNamedPipeHandleState(h.as_raw_handle(), &mode, null(), null()) == 0 {
                return Err(Startup::PipeMode);
            }
            Ok((Self(h), check(pid)?))
        }
    }
    fn accept(&self, child: &service::Worker, cancel: &Cancellation) -> Result<(), Fault> {
        let start = Instant::now();
        let limit = if matches!(child, service::Worker::Review(_)) {
            Duration::from_secs(90)
        } else {
            START
        };
        loop {
            cancel.check()?;
            if start.elapsed() >= limit {
                return Err(Fault::Timeout);
            }
            let Some(wanted) = child.pid()? else {
                thread::sleep(STEP);
                continue;
            };
            let mut pid = 0;
            if unsafe { GetNamedPipeClientProcessId(self.0.as_raw_handle(), &mut pid) } != 0
                && pid != 0
            {
                if pid != wanted {
                    return Err(Fault::Denied);
                }
                // A pipe connection precedes the worker's own identity checks.
                // Do not admit or dispatch until it has pinned the machine gate.
                if let Some(message) = self.poll()? {
                    return if message == b"ready" {
                        Ok(())
                    } else {
                        Err(Fault::Invalid)
                    };
                }
            }
            thread::sleep(STEP);
        }
    }
    fn write(&self, data: &[u8]) -> Result<(), Fault> {
        if data.is_empty() || data.len() > LIMIT {
            return Err(Fault::Exhausted);
        }
        let mut n = 0;
        if unsafe {
            WriteFile(
                self.0.as_raw_handle(),
                data.as_ptr(),
                data.len() as u32,
                &mut n,
                null_mut(),
            )
        } == 0
            || n as usize != data.len()
        {
            return Err(Fault::Disconnected);
        }
        Ok(())
    }
    fn poll(&self) -> Result<Option<Vec<u8>>, Fault> {
        let mut n = 0;
        let h = self.0.as_raw_handle();
        if unsafe { PeekNamedPipe(h, null_mut(), 0, null_mut(), &mut n, null_mut()) } == 0 {
            return Err(Fault::Disconnected);
        }
        if n == 0 {
            return Ok(None);
        }
        if n as usize > LIMIT {
            return Err(Fault::Invalid);
        }
        let mut data = vec![0u8; n as usize];
        let mut read = 0;
        if unsafe { ReadFile(h, data.as_mut_ptr(), n, &mut read, null_mut()) } == 0
            || read == 0
            || read > n
        {
            return Err(Fault::Disconnected);
        }
        data.truncate(read as usize);
        Ok(Some(data))
    }
}

fn nonce() -> Result<String, Fault> {
    let mut g = GUID::default();
    if unsafe { CoCreateGuid(&mut g) } < 0 {
        return Err(Fault::Failed);
    }
    Ok(format!("{:032x}", number(g)))
}

/// Redacted startup / transport diagnostics for an attempt without a trace report.
/// These fields never contain an executable path, user identity or pipe address.
#[derive(Debug, serde::Serialize)]
pub struct AttemptFailure {
    pub stage: &'static str,
    pub fault: Fault,
    pub windows_code: Option<u32>,
    pub worker_exit: Option<u32>,
}

fn at(stage: &'static str) -> impl FnOnce(Fault) -> AttemptFailure {
    move |fault| AttemptFailure {
        stage,
        fault,
        windows_code: None,
        worker_exit: None,
    }
}

fn os_failure(stage: &'static str, fault: Fault, code: u32) -> AttemptFailure {
    AttemptFailure {
        windows_code: Some(code),
        ..at(stage)(fault)
    }
}

fn launch(
    id: &str,
    profile: Profile,
    cancel: &Cancellation,
    full: bool,
) -> Result<OwnedHandle, AttemptFailure> {
    let image = wide(std::env::current_exe().map_err(|_| at("current_exe")(Fault::Dependency))?);
    let args = wide(format!("{VERB} {id}"));
    let verb = wide("runas");
    if full {
        confirmation::confirm_full(cancel)?;
    } else {
        confirmation::confirm(profile, cancel)?;
    }
    unsafe {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: verb.as_ptr(),
            lpFile: image.as_ptr(),
            lpParameters: args.as_ptr(),
            nShow: SW_HIDE,
            ..Default::default()
        };
        let hr = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        if hr < 0 {
            return Err(os_failure("CoInitializeEx", Fault::Dependency, hr as u32));
        }
        let ok = ShellExecuteExW(&mut info);
        let err = GetLastError();
        CoUninitialize();
        if ok == 0 {
            let fault = match err {
                ERROR_CANCELLED => Fault::Cancelled,
                ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD => Fault::Denied,
                _ => Fault::Failed,
            };
            return Err(os_failure("ShellExecuteExW", fault, err));
        }
        own(info.hProcess).map_err(at("process_handle"))
    }
}

/// Invoke on a background thread. The caller already owns T8 exclusion. Recheck
/// the active epoch and acquire the exact T0 lease *after* consent, just before
/// sending the only permitted start message. Hold the returned guard to exit.
pub fn request<A>(
    profile: Profile,
    cancel: &Cancellation,
    admit: impl FnOnce(Config) -> Result<A, Fault>,
) -> Result<Report, Fault> {
    request_with_signal(profile, cancel, admit, || Ok(())).map_err(|failure| failure.fault)
}

fn wait_for_worker(process: &OwnedHandle) -> Option<u32> {
    let mut code = 0;
    unsafe {
        (WaitForSingleObject(process.as_raw_handle(), 1500) == WAIT_OBJECT_0
            && GetExitCodeProcess(process.as_raw_handle(), &mut code) != 0)
            .then_some(code)
    }
}

/// The caller can choose how to request approval for one interactive diagnostic.
/// An already approved service batch is never a caller-selectable route.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum ApprovalRoute {
    #[default]
    Auto,
    WindowsOnce,
}

enum WorkerRoute {
    FullFaults,
    Interactive(ApprovalRoute),
    ServiceBatch,
}

pub fn request_with_signal<A>(
    profile: Profile,
    cancel: &Cancellation,
    admit: impl FnOnce(Config) -> Result<A, Fault>,
    ready: impl FnOnce() -> Result<(), Fault>,
) -> Result<Report, AttemptFailure> {
    request_with_route(profile, ApprovalRoute::Auto, cancel, admit, ready)
}

/// Both routes require native confirmation and the same post-consent admission.
pub fn request_with_route<A>(
    profile: Profile,
    route: ApprovalRoute,
    cancel: &Cancellation,
    admit: impl FnOnce(Config) -> Result<A, Fault>,
    ready: impl FnOnce() -> Result<(), Fault>,
) -> Result<Report, AttemptFailure> {
    request_inner(
        profile,
        cancel,
        admit,
        ready,
        WorkerRoute::Interactive(route),
    )
}

/// Supervised CLI only. No service lookup or user-selectable provider flags.
/// As with request_with_route, the caller owns exclusion and post-review T0.
pub fn request_full_faults<A>(
    cancel: &Cancellation,
    admit: impl FnOnce(Config) -> Result<A, Fault>,
    ready: impl FnOnce() -> Result<(), Fault>,
) -> Result<Report, AttemptFailure> {
    request_inner(
        Profile::Faults,
        cancel,
        admit,
        ready,
        WorkerRoute::FullFaults,
    )
}

const FULL_REQUEST: &[u8] = b"AF-FULL-FAULTS-1";

fn request_inner<A>(
    profile: Profile,
    cancel: &Cancellation,
    admit: impl FnOnce(Config) -> Result<A, Fault>,
    ready: impl FnOnce() -> Result<(), Fault>,
    route: WorkerRoute,
) -> Result<Report, AttemptFailure> {
    let c = diagnostic::config(profile).map_err(at("profile"))?;
    cancel.check().map_err(at("preflight"))?;
    access::require_process_identity().map_err(at("identity"))?;
    let _outer = gate().map_err(at("machine_lease"))?;
    check_conflicts().map_err(at("sessions"))?;
    let id = nonce().map_err(at("nonce"))?;
    let pipe = Pipe::server(&id).map_err(at("pipe"))?;
    let start = Instant::now();
    let full = matches!(route, WorkerRoute::FullFaults);
    let process = service::Worker::start(&id, profile, cancel, route)?;
    let mut lease = None;
    let started = (|| {
        pipe.accept(&process, cancel)
            .map_err(at("worker_identity"))?;
        if start.elapsed() > Duration::from_secs(90) {
            return Err(at("approval_age")(Fault::Timeout));
        }
        check_conflicts().map_err(at("session_recheck"))?;
        cancel.check().map_err(at("before_admission"))?;
        lease = Some(admit(c).map_err(at("admission"))?);
        cancel.check().map_err(at("before_dispatch"))?;
        if full {
            if !matches!(process, service::Worker::Child(_)) {
                return Err(at("scope")(Fault::Denied));
            }
            if start.elapsed() > Duration::from_secs(90) {
                return Err(at("approval_age")(Fault::Timeout));
            }
            return pipe.write(FULL_REQUEST).map_err(at("dispatch"));
        }
        let message = serde_json::to_vec(&profile).map_err(|_| at("profile")(Fault::Invalid))?;
        pipe.write(&message).map_err(at("dispatch"))
    })();
    // Keep the T0 guard live through process exit even on a failed write.
    let _lease = lease;
    if let Err(mut failure) = started {
        drop(pipe);
        failure.worker_exit = process.wait();
        if failure.stage == "worker_identity" && failure.fault == Fault::Disconnected {
            if let Some(stage) = failure.worker_exit.and_then(Startup::from_exit) {
                failure.stage = stage.stage();
                failure.fault = Fault::Denied;
            }
        }
        return Err(failure);
    }
    let deadline = Instant::now() + LIFETIME;
    let mut stopping = false;
    let mut ready = Some(ready);
    let mut trigger_error = None;
    let result = (|| loop {
        if Instant::now() >= deadline {
            return Err(Fault::Timeout);
        }
        if cancel.check().is_err() && !stopping {
            let _ = pipe.write(b"stop");
            stopping = true;
        }
        if let Some(data) = pipe.poll()? {
            if data == b"active" {
                let signal = ready.take().ok_or(Fault::Invalid)?;
                if !stopping {
                    if let Err(e) = signal() {
                        trigger_error = Some(e);
                        cancel.cancel();
                    }
                }
                continue;
            }
            let r: Report = serde_json::from_slice(&data).map_err(|_| Fault::Invalid)?;
            if ready.is_some() && r.fault.is_none() {
                return Err(Fault::Invalid);
            }
            if r.profile != profile || r.counts.len() > 64 || r.diagnostics.len() > 64 {
                return Err(Fault::Invalid);
            }
            return Ok(r);
        }
        thread::sleep(STEP);
    })();
    drop(pipe);
    // Closing the pipe signals cancellation. Never target a process by name.
    let code = process
        .wait()
        .ok_or_else(|| at("worker_exit")(Fault::Timeout))?;
    let mut r = result.map_err(|fault| AttemptFailure {
        worker_exit: Some(code),
        ..at(if ready.is_some() {
            "activation"
        } else {
            "capture_report"
        })(fault)
    })?;
    if code != 0 {
        return Err(AttemptFailure {
            worker_exit: Some(code),
            ..at("worker_exit")(Fault::Failed)
        });
    }
    if let Some(e) = trigger_error {
        r.fault = Some(e);
    }
    if stopping && r.fault.is_none() {
        r.fault = Some(Fault::Cancelled);
    }
    if matches!(process, service::Worker::Child(_)) {
        r.require_current_filters(full);
    } else if r.full_faults_v1.is_some() || r.diagnostics.contains_key(diagnostic::FULL_WINDOW) {
        r.fault = Some(Fault::Invalid);
    }
    if check_conflicts().is_err() {
        r.session_clear = false;
    }
    Ok(r)
}

/// Explicit dispatch before Tauri, single-instance forwarding or CLI setup.
/// No request is taken from the command line. Only a random pipe suffix is valid.
pub fn worker_entry(args: &[String]) -> Option<Result<(), Fault>> {
    dispatch(args).map(|r| r.map_err(|e| e.fault))
}

/// Preserve a redacted bootstrap exit code in both native executables.
pub fn worker_exit(args: &[String]) -> Option<u8> {
    dispatch(args).map(|r| match r {
        Ok(()) => 0,
        Err(error) => error.exit,
    })
}

struct WorkerError {
    fault: Fault,
    exit: u8,
}
impl From<Fault> for WorkerError {
    fn from(fault: Fault) -> Self {
        Self { fault, exit: 1 }
    }
}
impl From<Startup> for WorkerError {
    fn from(stage: Startup) -> Self {
        Self {
            fault: Fault::Denied,
            exit: stage as u8,
        }
    }
}

fn dispatch(args: &[String]) -> Option<Result<(), WorkerError>> {
    match args.first()?.as_str() {
        "--diagnostics-service" => Some(match args {
            [_, owner] => service::run(owner),
            _ => Err(Fault::Invalid.into()),
        }),
        "--review-diagnostic" => Some(match args {
            [_, nonce, p] => service::review(nonce, p),
            _ => Err(Fault::Invalid.into()),
        }),
        VERB => Some(match args {
            [_, id] => bootstrap(id),
            _ => Err(Fault::Invalid.into()),
        }),
        "--etw-lease" => Some(match args {
            [_, ms] => ms
                .parse::<u32>()
                .map_err(|_| Fault::Invalid)
                .and_then(monitor)
                .map_err(Into::into),
            _ => Err(Fault::Invalid.into()),
        }),
        _ => None,
    }
}

fn bootstrap(id: &str) -> Result<(), WorkerError> {
    let name = address(id)?;
    access::require_process_identity().map_err(|_| Startup::Identity)?;
    let (pipe, parent) = Pipe::client(&name)?;
    let _outer = gate().map_err(|_| Startup::MachineLease)?;
    pipe.write(b"ready").map_err(|_| Startup::Handshake)?;
    serve(Arc::new(pipe), parent, true).map_err(Into::into)
}

fn decode_request(buf: &[u8], same_image: bool) -> Result<(Profile, bool), Fault> {
    if buf == FULL_REQUEST {
        return same_image
            .then_some((Profile::Faults, true))
            .ok_or(Fault::Denied);
    }
    let profile = serde_json::from_slice::<Profile>(buf).map_err(|_| Fault::Invalid)?;
    Ok((profile, false))
}

fn serve(pipe: Arc<Pipe>, parent: OwnedHandle, same_image: bool) -> Result<(), Fault> {
    let start = Instant::now();
    let (profile, full) = loop {
        if start.elapsed() >= START {
            return Err(Fault::Timeout);
        }
        if let Some(buf) = pipe.poll()? {
            break decode_request(&buf, same_image)?;
        }
        thread::sleep(STEP);
    };
    let config = diagnostic::config(profile)?;
    let cancel = Cancellation::default();
    let finished = AtomicBool::new(false);
    let until = Instant::now() + LIFETIME;
    // One extra message of any kind, a dead parent, or a broken pipe revokes
    // the request. Do not parse another capture, path or command.
    let report = thread::scope(|s| {
        let watcher = thread::Builder::new()
            .spawn_scoped(s, || {
                while !finished.load(Ordering::Acquire) {
                    if Instant::now() >= until
                        || unsafe { WaitForSingleObject(parent.as_raw_handle(), 0) } != WAIT_TIMEOUT
                        || !matches!(pipe.poll(), Ok(None))
                    {
                        cancel.cancel();
                        break;
                    }
                    thread::sleep(STEP);
                }
            })
            .map_err(|_| Fault::Exhausted)?;
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            capture(config, &cancel, pipe.clone(), full)
        }));
        finished.store(true, Ordering::Release);
        watcher.join().map_err(|_| Fault::Failed)?;
        r.map_err(|_| Fault::Failed)
    })?;
    pipe.write(&serde_json::to_vec(&report).map_err(|_| Fault::Failed)?)
}

// Only the short-lived controller token. Never adjust the UI, group membership,
// a security descriptor or the Windows user-right assignment.
struct ProfilePrivilege {
    token: OwnedHandle,
    previous: TOKEN_PRIVILEGES,
    changed: bool,
}
impl ProfilePrivilege {
    fn enter(report: &mut Report) -> Result<Self, Fault> {
        let process = unsafe { GetCurrentProcess() };
        let query = token(process, TOKEN_QUERY)?;
        let before = access::privilege(query.as_raw_handle());
        report.privilege_before = before;
        let mut guard = Self {
            token: query,
            previous: TOKEN_PRIVILEGES::default(),
            changed: false,
        };
        if !report.profile.system() || before == Some(Privilege::Enabled) {
            return Ok(guard);
        }
        if before != Some(Privilege::Disabled) {
            return Err(Fault::Denied);
        }
        guard.token = token(process, TOKEN_QUERY | TOKEN_ADJUST_PRIVILEGES)?;
        let mut requested = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            ..Default::default()
        };
        let mut size = 0;
        // SAFETY: request exactly one known LUID with room for its old state.
        unsafe {
            if LookupPrivilegeValueW(
                null(),
                SE_SYSTEM_PROFILE_NAME,
                &mut requested.Privileges[0].Luid,
            ) == 0
            {
                return Err(Fault::Unavailable);
            }
            requested.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            SetLastError(ERROR_SUCCESS);
            let ok = AdjustTokenPrivileges(
                guard.token.as_raw_handle(),
                0,
                &requested,
                size_of::<TOKEN_PRIVILEGES>() as u32,
                &mut guard.previous,
                &mut size,
            );
            let err = GetLastError();
            report
                .diagnostics
                .insert("AdjustTokenPrivileges".into(), err);
            if ok == 0 || err != ERROR_SUCCESS {
                return Err(Fault::Denied);
            }
        }
        guard.changed = guard.previous.PrivilegeCount == 1;
        report.temporary_enable = guard.changed;
        Ok(guard)
    }
    fn restore(&mut self) -> bool {
        if !self.changed {
            return true;
        }
        unsafe {
            SetLastError(ERROR_SUCCESS);
            if AdjustTokenPrivileges(
                self.token.as_raw_handle(),
                0,
                &self.previous,
                0,
                null_mut(),
                null_mut(),
            ) == 0
                || GetLastError() != ERROR_SUCCESS
            {
                return false;
            }
        }
        self.changed = false;
        access::privilege(self.token.as_raw_handle()) == Some(Privilege::Disabled)
    }
}
impl Drop for ProfilePrivilege {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

fn capture(c: Config, cancel: &Cancellation, pipe: Arc<Pipe>, full: bool) -> Report {
    let mut report = Report::empty(c.profile);
    if c.profile == Profile::Faults {
        let key = if full {
            report.full_faults_v1 = Some(diagnostic::FullFaults::default());
            diagnostic::FULL_WINDOW
        } else {
            diagnostic::PAGE_FAULTS_WINDOW
        };
        report
            .diagnostics
            .insert(key.into(), diagnostic::FAULTS_WINDOW_US);
    }
    report.restored = true;
    let run = (|| {
        check_conflicts()?;
        cancel.check()?;
        let mut guard = ProfilePrivilege::enter(&mut report)?;
        let result = (|| {
            if c.profile.system()
                && access::privilege(guard.token.as_raw_handle()) != Some(Privilege::Enabled)
            {
                return Err(Fault::Denied);
            }
            let mut approvals = Conditions::default();
            diagnostic::authorize(&mut approvals);
            let origin = Instant::now();
            let (mut p, _) = Diagnostics::for_session(
                c,
                move || Stamp {
                    boot: "diagnostic".into(),
                    run: "isolated".into(),
                    mono_us: origin.elapsed().as_micros() as u64,
                    utc_us: utc(),
                },
                &approvals,
            )?;
            p.handle(Request::Initialize, cancel)?;
            p.full_faults = report.full_faults_v1.take();
            p.signal = Some(Box::new(move || pipe.write(b"active")));
            let res = p.handle(
                Request::Subscribe {
                    mode: Mode::Event,
                    ids: vec![EVENT.into()],
                },
                cancel,
            );
            report.full_faults_v1 = p.full_faults.take();
            report.diagnostics.extend(p.health().diagnostics.clone());
            if let Some(summary) = p.summary() {
                report.counts = summary
                    .counts
                    .iter()
                    .map(|(k, v)| (k.to_string(), *v))
                    .collect();
                report.loss = Some(summary.loss);
                report.active_us = Some(summary.active_us);
                let excess = summary
                    .active_us
                    .saturating_sub(u64::from(c.duration_ms) * 1000);
                report.diagnostics.insert(
                    "duration.overrun_us".into(),
                    excess.min(u64::from(u32::MAX)) as u32,
                );
                report.limit_reached = summary.limit_reached;
            }
            p.handle(Request::Shutdown, cancel)?;
            res.map(|_| ())
        })();
        report.restored = guard.restore();
        result
    })();
    // Account for this short-lived worker only, including its own setup.
    // Keep unavailable fields absent. These are not whole-system costs.
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    let [mut born, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    let mut mem = PROCESS_MEMORY_COUNTERS::default();
    let mut handles = 0;
    unsafe {
        let this = GetCurrentProcess();
        if GetProcessTimes(this, &mut born, &mut end, &mut kernel, &mut user) != 0 {
            if let Ok(cpu) = u32::try_from((ticks(kernel) + ticks(user)) / 10) {
                report.diagnostics.insert("worker.cpu_us".into(), cpu);
            }
        }
        if K32GetProcessMemoryInfo(this, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0
        {
            if let Ok(kib) = u32::try_from(mem.PeakWorkingSetSize / 1024) {
                report
                    .diagnostics
                    .insert("worker.peak_working_set_kib".into(), kib);
            }
        }
        if GetProcessHandleCount(this, &mut handles) != 0 {
            report
                .diagnostics
                .insert("worker.handles_at_return".into(), handles);
        }
    }
    report.fault = run.err();
    report.require_current_filters(full);
    report.session_clear = check_conflicts().is_ok();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_faults_receipt_fits_the_existing_pipe() {
        // All fixed fields, including optional privilege and worker telemetry.
        let keys = [
            "AdjustTokenPrivileges",
            "CloseTrace",
            "ControlTraceW.query",
            "ControlTraceW.stop",
            "EnableTraceEx2.Process",
            "OpenTraceW",
            "ProcessTrace",
            "StartTraceW",
            "aggregate.callbacks",
            "aggregate.decoded",
            "aggregate.headers",
            "aggregate.target_met",
            "aggregate.target_stop",
            "buffers_lost",
            "clock_step",
            "dropped",
            "duration.overrun_us",
            "events_lost",
            "faults.after_end",
            "faults.before_begin",
            "faults.drain_us",
            "faults.elapsed_us",
            "faults.other_id",
            "faults.other_source",
            "faults.outer_expired",
            "faults.overrun_us",
            "faults.setup_us",
            "faults.stop_us",
            diagnostic::PAGE_FAULTS_WINDOW,
            "rejected",
            "retained",
            "rotated",
            "watchdog.confirmed",
            "worker.cpu_us",
            "worker.handles_at_return",
            "worker.peak_working_set_kib",
        ];
        let mut r = Report::empty(Profile::Faults);
        for key in keys.into_iter().chain(diagnostic::FILTERED) {
            r.diagnostics.insert(key.into(), u32::MAX);
        }
        // Widest selected header, distinct three-digit versions, every family.
        for index in 0..aggregate::MAX_HEADERS {
            let version = u8::MAX - u8::try_from(index).unwrap();
            let key = format!("header.Process.1.v{version}");
            r.diagnostics.insert(key, u32::MAX);
        }
        for &source in r.profile.sources() {
            for &id in aggregate::filter(source, true).1 {
                let name = aggregate::family(source, id, false).unwrap();
                r.counts.insert(name.into(), u32::MAX);
            }
        }
        r.fault = Some(Fault::Disconnected);
        r.privilege_before = Some(Privilege::Disabled);
        r.active_us = Some(u64::MAX);
        r.loss = Some(Loss {
            events: u32::MAX,
            realtime_buffers: u32::MAX,
            log_buffers: u32::MAX,
            rejected: u32::MAX,
            dropped: u32::MAX,
            rotated: u32::MAX,
            clock_step: false,
        });
        assert_eq!(r.counts.len(), 11);
        assert_eq!(r.diagnostics.len(), 64);
        let bytes = serde_json::to_vec(&r).unwrap();
        assert_eq!(bytes.len(), 2778);
        assert!(bytes.len() <= LIMIT);
        let parsed: Report = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.diagnostics, r.diagnostics);
        assert_eq!(parsed.counts, r.counts);

        r.diagnostics.remove(diagnostic::PAGE_FAULTS_WINDOW);
        r.diagnostics
            .insert(diagnostic::FULL_WINDOW.into(), u32::MAX);
        r.full_faults_v1 = Some(diagnostic::FullFaults {
            baseline: Some(u32::MAX),
            enable_status: Some(u32::MAX),
            before_begin: Some(u32::MAX),
            after_end: Some(u32::MAX),
            restore_status: Some(u32::MAX),
            restored: Some(u32::MAX),
            leave_fault: Some(Fault::Disconnected),
        });
        for id in [98, 99] {
            let name = aggregate::family(Source::Fault, id, true).unwrap();
            r.counts.insert(name.into(), u32::MAX);
        }
        assert_eq!(r.counts.len(), 13);
        assert_eq!(r.diagnostics.len(), 64);
        let bytes = serde_json::to_vec(&r).unwrap();
        assert!(bytes.len() <= LIMIT);
        let parsed: Report = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed.full_faults_v1, r.full_faults_v1);
    }

    #[test]
    fn only_same_image_can_dispatch_the_exact_full_request() {
        for child in [false, true] {
            assert_eq!(
                decode_request(br#""Faults""#, child),
                Ok((Profile::Faults, false))
            );
            for bad in [b"AF-FULL-FAULTS-1 ".as_slice(), br#""AF-FULL-FAULTS-1""#] {
                assert!(decode_request(bad, child).is_err());
            }
        }
        assert_eq!(decode_request(FULL_REQUEST, false), Err(Fault::Denied));
        assert_eq!(
            decode_request(FULL_REQUEST, true),
            Ok((Profile::Faults, true))
        );
        let c = Cancellation::default();
        c.cancel();
        let denied = request_full_faults::<()>(&c, |_| panic!(), || panic!()).unwrap_err();
        assert_eq!(denied.fault, Fault::Cancelled);
    }

    #[test]
    fn only_interactive_routes_deserialize() {
        assert_eq!(ApprovalRoute::default(), ApprovalRoute::Auto);
        for (name, route) in [
            ("Auto", ApprovalRoute::Auto),
            ("WindowsOnce", ApprovalRoute::WindowsOnce),
        ] {
            assert_eq!(
                serde_json::from_value::<ApprovalRoute>(serde_json::json!(name)).unwrap(),
                route
            );
        }
        for input in [
            r#""ServiceBatch""#,
            r#""direct""#,
            "true",
            r#"{"path":"x"}"#,
        ] {
            assert!(serde_json::from_str::<ApprovalRoute>(input).is_err());
        }
    }

    #[test]
    fn windows_once_rejects_cancellation_and_ineligible_profiles_before_launch() {
        let cancel = Cancellation::default();
        cancel.cancel();
        for (p, token, expected) in [
            (Profile::File, cancel, Fault::Cancelled),
            (Profile::Memory, Cancellation::default(), Fault::Denied),
        ] {
            let failure = request_with_route(
                p,
                ApprovalRoute::WindowsOnce,
                &token,
                |_| -> Result<(), Fault> { panic!("unexpected admission") },
                || panic!("unexpected activation"),
            )
            .unwrap_err();
            assert_eq!(failure.fault, expected);
            assert!(failure.worker_exit.is_none());
        }
    }

    #[test]
    fn rejection_identifies_the_stage_without_launch() {
        let cancel = Cancellation::default();
        cancel.cancel();
        let failure =
            request_with_signal(Profile::Disk, &cancel, |_| Ok(()), || Ok(())).unwrap_err();
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["stage"], "preflight");
        assert_eq!(value["fault"], "Cancelled");
        assert!(value["windows_code"].is_null());
        assert!(value["worker_exit"].is_null());
        assert_eq!(value.as_object().unwrap().len(), 4);
    }
    #[test]
    fn malformed_worker_arguments_never_launch() {
        assert!(worker_entry(&["other".into()]).is_none());
        for args in [
            vec![VERB.into()],
            vec![VERB.into(), "..".into()],
            vec![VERB.into(), "0".repeat(32), "Scheduling".into()],
            vec!["--etw-lease".into(), "2".into()],
        ] {
            assert_eq!(worker_entry(&args), Some(Err(Fault::Invalid)));
        }
        let cancel = Cancellation::default();
        cancel.cancel();
        assert!(matches!(
            request(Profile::Lifecycle, &cancel, |_| Ok(())),
            Err(Fault::Cancelled)
        ));
        assert!(matches!(
            request(Profile::Memory, &Cancellation::default(), |_| Ok(())),
            Err(Fault::Denied)
        ));
    }
    #[test]
    fn worker_startup_matches_the_live_local_token_without_any_elevation_request() {
        let t = token(unsafe { GetCurrentProcess() }, TOKEN_QUERY).unwrap();
        let session = token_dword(&t, TokenSessionId).unwrap();
        let elevated = token_dword(&t, TokenElevation).unwrap();
        let id = nonce().unwrap();
        let _server = Pipe::server(&id).unwrap();
        let peer = Pipe::client(&address(&id).unwrap());
        let failure = peer.err();
        assert_eq!(
            failure,
            if session == 0 {
                Some(Startup::SessionMismatch)
            } else if elevated == 0 {
                Some(Startup::NotElevated)
            } else {
                None
            }
        );
        assert_eq!(worker_exit(&[VERB.into(), "x".into()]), Some(1));
        assert_eq!(
            worker_exit(&[VERB.into(), nonce().unwrap()]),
            Some(Startup::PipeOpen as u8)
        );
        for code in Startup::Identity as u32..=Startup::Handshake as u32 {
            let stage = Startup::from_exit(code).unwrap();
            assert_eq!(stage as u32, code);
            assert!(!stage.stage().is_empty());
        }
        assert!(Startup::from_exit(1).is_none());
    }
    #[test]
    fn private_pipe_is_bounded_and_single_instance() {
        let id = nonce().unwrap();
        let server = Pipe::server(&id).unwrap();
        assert!(Pipe::server(&id).is_err());
        assert_eq!(server.write(&vec![0; LIMIT + 1]), Err(Fault::Exhausted));
        let client = Pipe(unsafe {
            own(CreateFileW(
                address(&id).unwrap().as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            ))
            .unwrap()
        });
        let mut pid = 0;
        assert_ne!(
            unsafe { GetNamedPipeClientProcessId(server.0.as_raw_handle(), &mut pid) },
            0
        );
        assert_eq!(pid, std::process::id());
        assert!(server.poll().unwrap().is_none());
        client.write(b"ready").unwrap();
        client.write(b"next").unwrap();
        assert_eq!(server.poll().unwrap().unwrap(), b"ready");
        assert_eq!(server.poll().unwrap().unwrap(), b"next");
        server.write(b"stop").unwrap();
        assert_eq!(client.poll().unwrap().unwrap(), b"stop");
        drop(client);
        assert_eq!(server.poll(), Err(Fault::Disconnected));
    }
}
