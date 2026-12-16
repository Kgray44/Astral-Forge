//! Optional, demand-start SCM endpoint. One authenticated connection, one
//! closed profile, one bounded capture. No service arguments are commands,
//! file names, masks or durations. Only the installed user agent can connect.
use super::*;
use std::{os::windows::process::CommandExt, sync::OnceLock};
use windows_sys::Win32::{
    Security::Authorization::ConvertStringSidToSidW,
    System::{RemoteDesktop::WTSGetActiveConsoleSessionId, Services::*},
};

const SERVICE: &str = "AstralForgeDiagnostics";
const IMAGE: &str = r"C:\Program Files\Astral Forge Diagnostics\astral-etw.exe";
static OWNER: OnceLock<String> = OnceLock::new();

pub(super) struct Scm(SC_HANDLE);
impl Drop for Scm {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
impl Scm {
    fn open(rights: u32) -> Result<Option<Self>, Fault> {
        let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
        if manager.is_null() {
            return Err(Fault::Denied);
        }
        let manager = Self(manager);
        let raw = unsafe { OpenServiceW(manager.0, wide(SERVICE).as_ptr(), rights) };
        if raw.is_null() {
            return if unsafe { GetLastError() } == ERROR_SERVICE_DOES_NOT_EXIST {
                Ok(None)
            } else {
                Err(Fault::Denied)
            };
        }
        Ok(Some(Self(raw)))
    }
    fn status(&self) -> Result<SERVICE_STATUS_PROCESS, Fault> {
        let mut state = SERVICE_STATUS_PROCESS::default();
        let mut needed = 0;
        if unsafe {
            QueryServiceStatusEx(
                self.0,
                SC_STATUS_PROCESS_INFO,
                std::ptr::addr_of_mut!(state).cast(),
                size_of_val(&state) as u32,
                &mut needed,
            )
        } == 0
            || state.dwServiceType != SERVICE_WIN32_OWN_PROCESS
        {
            return Err(Fault::Unavailable);
        }
        Ok(state)
    }
    fn start(id: &str) -> Result<Self, AttemptFailure> {
        address(id).map_err(at("nonce"))?;
        let h = Self::open(SERVICE_QUERY_STATUS | SERVICE_START)
            .map_err(at("service_access"))?
            .ok_or_else(|| at("service_missing")(Fault::Dependency))?;
        if h.status().map_err(at("service_query"))?.dwCurrentState != SERVICE_STOPPED {
            return Err(at("service_busy")(Fault::Conflict));
        }
        let arg = wide(id);
        if unsafe { StartServiceW(h.0, 1, &arg.as_ptr()) } == 0 {
            return Err(os_failure("StartServiceW", Fault::Failed, unsafe {
                GetLastError()
            }));
        }
        Ok(h)
    }
    fn wait(&self) -> Option<u32> {
        let until = Instant::now() + Duration::from_millis(2000);
        while Instant::now() < until {
            let state = self.status().ok()?;
            if state.dwCurrentState == SERVICE_STOPPED {
                return Some(if state.dwWin32ExitCode == ERROR_SERVICE_SPECIFIC_ERROR {
                    state.dwServiceSpecificExitCode.max(1)
                } else {
                    state.dwWin32ExitCode
                });
            }
            thread::sleep(STEP);
        }
        None
    }
}
pub fn installed() -> Result<bool, Fault> {
    Ok(Scm::open(SERVICE_QUERY_STATUS)?.is_some())
}

fn image(process: HANDLE) -> Result<Vec<u16>, Fault> {
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    if unsafe {
        QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut len)
    } == 0
    {
        return Err(Fault::Denied);
    }
    path.truncate(len as usize);
    Ok(path)
}

fn console_user(t: &OwnedHandle) -> Result<(), Fault> {
    let session = token_dword(t, TokenSessionId)?;
    if session == 0
        || session == u32::MAX
        || session != unsafe { WTSGetActiveConsoleSessionId() }
        || token_dword(t, TokenElevation)? != 0
    {
        return Err(Fault::Denied);
    }
    Ok(())
}

fn installed_client() -> Result<(), Fault> {
    let me = unsafe { GetCurrentProcess() };
    access::require_process_identity()?;
    if image(me)? != IMAGE.encode_utf16().collect::<Vec<_>>() {
        return Err(Fault::Denied);
    }
    console_user(&token(me, TOKEN_QUERY)?)
}

fn check_peer(pid: u32, service: bool) -> Result<OwnedHandle, Startup> {
    let peer = unsafe {
        own(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZATION_SYNCHRONIZE,
            0,
            pid,
        ))
    }
    .map_err(|_| Startup::ControllerOpen)?;
    let t = token(peer.as_raw_handle(), TOKEN_QUERY).map_err(|_| Startup::ControllerToken)?;
    console_user(&t).map_err(|_| Startup::SessionMismatch)?;
    let me = unsafe { GetCurrentProcess() };
    let mut user = [0u64; 64];
    info(&t, TokenUser, &mut user).map_err(|_| Startup::UserQuery)?;
    let sid = unsafe { (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let same = if service {
        let expected = OWNER.get().ok_or(Startup::UserMismatch)?;
        let path = image(peer.as_raw_handle()).map_err(|_| Startup::ImageQuery)?;
        if path != IMAGE.encode_utf16().collect::<Vec<_>>()
            || image(me).map_err(|_| Startup::ImageQuery)? != path
        {
            return Err(Startup::ImageMismatch);
        }
        let mut allowed = null_mut();
        unsafe {
            if ConvertStringSidToSidW(wide(expected).as_ptr(), &mut allowed) == 0 {
                return Err(Startup::UserQuery);
            }
            let same = EqualSid(sid, allowed) != 0;
            LocalFree(allowed);
            same
        }
    } else {
        installed_client().map_err(|_| Startup::ImageMismatch)?;
        let own = token(me, TOKEN_QUERY).map_err(|_| Startup::WorkerToken)?;
        let mut u = [0u64; 64];
        info(&own, TokenUser, &mut u).map_err(|_| Startup::UserQuery)?;
        unsafe { EqualSid(sid, (*u.as_ptr().cast::<TOKEN_USER>()).User.Sid) != 0 }
    };
    if !same {
        return Err(Startup::UserMismatch);
    }
    Ok(peer)
}

// Select exactly once. Discovery errors and refusals never try another route.
fn start_interactive<T>(
    route: ApprovalRoute,
    discover: impl FnOnce() -> Result<bool, Fault>,
    windows: impl FnOnce() -> Result<T, AttemptFailure>,
    review: impl FnOnce() -> Result<T, AttemptFailure>,
) -> Result<T, AttemptFailure> {
    match route {
        ApprovalRoute::WindowsOnce => windows(),
        ApprovalRoute::Auto => {
            if discover().map_err(at("service_discovery"))? {
                review()
            } else {
                windows()
            }
        }
    }
}

pub(super) enum Worker {
    Child(OwnedHandle),
    Service(Scm),
    Review(OwnedHandle),
}
impl Worker {
    pub(super) fn wait(&self) -> Option<u32> {
        match self {
            Self::Child(p) | Self::Review(p) => wait_for_worker(p),
            Self::Service(s) => s.wait(),
        }
    }
    pub(super) fn start(
        id: &str,
        p: Profile,
        token: &Cancellation,
        route: WorkerRoute,
    ) -> Result<Self, AttemptFailure> {
        match route {
            WorkerRoute::FullFaults if p == Profile::Faults => {
                launch(id, p, token, true).map(Self::Child)
            }
            WorkerRoute::FullFaults => Err(at("scope")(Fault::Denied)),
            WorkerRoute::ServiceBatch => {
                installed_client().map_err(at("protected_client"))?;
                Scm::start(id).map(Self::Service)
            }
            WorkerRoute::Interactive(approval) => start_interactive(
                approval,
                installed,
                || launch(id, p, token, false).map(Self::Child),
                || Self::review(id, p),
            ),
        }
    }
    fn review(id: &str, p: Profile) -> Result<Self, AttemptFailure> {
        let child = std::process::Command::new(IMAGE)
            .args(["--review-diagnostic", id, &format!("{p:?}")])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| at("review_launch")(Fault::Dependency))?;
        Ok(Self::Review(child.into()))
    }
    pub(super) fn pid(&self) -> Result<Option<u32>, Fault> {
        match self {
            Self::Child(p) | Self::Review(p) => unsafe {
                if WaitForSingleObject(p.as_raw_handle(), 0) != WAIT_TIMEOUT {
                    return Err(Fault::Disconnected);
                }
                let pid = GetProcessId(p.as_raw_handle());
                if pid == 0 {
                    Err(Fault::Denied)
                } else {
                    Ok(Some(pid))
                }
            },
            Self::Service(s) => {
                let info = s.status()?;
                match info.dwCurrentState {
                    SERVICE_RUNNING if info.dwProcessId != 0 => Ok(Some(info.dwProcessId)),
                    SERVICE_START_PENDING => Ok(None),
                    _ => Err(Fault::Disconnected),
                }
            }
        }
    }
}

fn scm_status(handle: SERVICE_STATUS_HANDLE, state: u32, code: u32) -> Result<(), Fault> {
    let s = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwWin32ExitCode: if code == 0 {
            0
        } else {
            ERROR_SERVICE_SPECIFIC_ERROR
        },
        dwServiceSpecificExitCode: code,
        ..Default::default()
    };
    if unsafe { SetServiceStatus(handle, &s) } == 0 {
        Err(Fault::Failed)
    } else {
        Ok(())
    }
}

unsafe extern "system" fn control(_: u32) {}
unsafe fn argument(argc: u32, argv: *mut *mut u16) -> Result<String, Fault> {
    if argc != 2 || argv.is_null() {
        return Err(Fault::Invalid);
    }
    let arg = unsafe { *argv.add(1) };
    if arg.is_null() {
        return Err(Fault::Invalid);
    }
    let mut nonce = String::with_capacity(32);
    for i in 0..32 {
        let ch = unsafe { *arg.add(i) };
        if ch > 127 || !(ch as u8).is_ascii_hexdigit() {
            return Err(Fault::Invalid);
        }
        nonce.push(ch as u8 as char);
    }
    if unsafe { *arg.add(32) } != 0 {
        return Err(Fault::Invalid);
    }
    Ok(nonce)
}

unsafe extern "system" fn entry(argc: u32, argv: *mut *mut u16) {
    let handle = unsafe { RegisterServiceCtrlHandlerW(wide(SERVICE).as_ptr(), Some(control)) };
    if handle.is_null() {
        return;
    }
    let result = std::panic::catch_unwind(|| -> Result<(), WorkerError> {
        let arg = unsafe { argument(argc, argv) }?;
        access::require_process_identity()?;
        let me = token(unsafe { GetCurrentProcess() }, TOKEN_QUERY)?;
        if token_dword(&me, TokenSessionId)? != 0 {
            return Err(Fault::Denied.into());
        }
        let _outer = gate().map_err(|_| Startup::MachineLease)?;
        let (pipe, controller) = Pipe::connect(&address(&arg)?, |pid| check_peer(pid, true))?;
        scm_status(handle, SERVICE_RUNNING, 0)?;
        pipe.write(b"ready")?;
        serve(Arc::new(pipe), controller, false).map_err(Into::into)
    });
    let code = match result {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => u32::from(e.exit),
        Err(_) => 1,
    };
    let _ = scm_status(handle, SERVICE_STOPPED, code);
}
pub(super) fn run(owner: &str) -> Result<(), WorkerError> {
    if !owner.starts_with("S-1-5-21-")
        || owner.len() > 100
        || !owner[2..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
    {
        return Err(Fault::Invalid.into());
    }
    OWNER.set(owner.into()).map_err(|_| Fault::Conflict)?;
    let mut name = wide(SERVICE);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name.as_mut_ptr(),
            lpServiceProc: Some(entry),
        },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        return Err(Fault::Denied.into());
    }
    Ok(())
}

// Consent for one immutable, ordered list. The service has no batch
// primitive. Each request creates a new, independently checked process.
pub struct ServiceBatch {
    remaining: Vec<Profile>,
    until: Instant,
}
fn scope(profiles: &[Profile]) -> Result<(), Fault> {
    let mut allowed = diagnostic::PROFILES.into_iter();
    if profiles.is_empty() || profiles.iter().any(|p| !allowed.any(|q| q == *p)) {
        return Err(Fault::Invalid);
    }
    Ok(())
}
impl ServiceBatch {
    pub fn review(profiles: &[Profile], cancel: &Cancellation) -> Result<Self, Fault> {
        scope(profiles)?;
        cancel.check()?;
        let _outer = gate()?;
        installed_client()?;
        if !installed()? {
            return Err(Fault::Dependency);
        }
        confirmation::review(profiles, cancel).map_err(|e| e.fault)?;
        Ok(Self {
            remaining: profiles.iter().copied().rev().collect(),
            until: Instant::now() + Duration::from_secs(90),
        })
    }
    fn take(&mut self, p: Profile) -> Result<(), Fault> {
        if self.until <= Instant::now() || self.remaining.pop() != Some(p) {
            self.remaining.clear();
            return Err(Fault::Denied);
        }
        Ok(())
    }
    pub fn request<A>(
        &mut self,
        p: Profile,
        cancel: &Cancellation,
        admit: impl FnOnce(Config) -> Result<A, Fault>,
        ready: impl FnOnce() -> Result<(), Fault>,
    ) -> Result<Report, AttemptFailure> {
        self.take(p).map_err(at("service_scope"))?;
        let result = request_inner(
            p,
            cancel,
            |c| {
                let permit = admit(c)?;
                if Instant::now() >= self.until {
                    return Err(Fault::Timeout);
                }
                Ok(permit)
            },
            ready,
            WorkerRoute::ServiceBatch,
        );
        if !matches!(&result,Ok(r) if matches!(r.outcome(),"Observed"|"Incomplete"|"MissingEvents"))
        {
            self.remaining.clear();
        }
        result
    }
}

// Desktop/dev callers launch the protected agent unelevated. It confirms
// the named profile locally before the desktop rechecks the live T0 epoch.
pub(super) fn review(id: &str, profile: &str) -> Result<(), WorkerError> {
    let p = diagnostic::PROFILES
        .into_iter()
        .find(|p| format!("{p:?}") == profile)
        .ok_or(Fault::Invalid)?;
    let (pipe, parent) = Pipe::connect(&address(id)?, |pid| check_peer(pid, false))?;
    let _outer = gate()?;
    let cancel = Cancellation::default();
    let finished = AtomicBool::new(false);
    let until = Instant::now() + Duration::from_secs(100);
    thread::scope(|s| {
        let monitor = s.spawn(|| {
            while !finished.load(Ordering::Acquire) {
                let mut waiting = 0;
                if Instant::now() >= until
                    || unsafe { WaitForSingleObject(parent.as_raw_handle(), 0) } != WAIT_TIMEOUT
                    || unsafe {
                        PeekNamedPipe(
                            pipe.0.as_raw_handle(),
                            null_mut(),
                            0,
                            null_mut(),
                            &mut waiting,
                            null_mut(),
                        )
                    } == 0
                {
                    cancel.cancel();
                    break;
                }
                thread::sleep(STEP);
            }
        });
        let result = (|| -> Result<(), Fault> {
            let mut batch = ServiceBatch::review(&[p], &cancel)?;
            pipe.write(b"ready")?;
            let deadline = Instant::now() + START;
            loop {
                cancel.check()?;
                if Instant::now() >= deadline {
                    return Err(Fault::Timeout);
                }
                if let Some(raw) = pipe.poll()? {
                    if serde_json::from_slice::<Profile>(&raw).ok() != Some(p) {
                        return Err(Fault::Invalid);
                    }
                    break;
                }
                thread::sleep(STEP);
            }
            let done = AtomicBool::new(false);
            let answer = thread::scope(|scope| {
                scope.spawn(|| {
                    while !done.load(Ordering::Acquire) {
                        if !matches!(pipe.poll(), Ok(None)) {
                            cancel.cancel();
                            break;
                        }
                        thread::sleep(STEP);
                    }
                });
                let r = batch.request(p, &cancel, |_| Ok(()), || pipe.write(b"active"));
                done.store(true, Ordering::Release);
                r
            })
            .map_err(|e| e.fault)?;
            pipe.write(&serde_json::to_vec(&answer).map_err(|_| Fault::Failed)?)
        })();
        finished.store(true, Ordering::Release);
        monitor.join().map_err(|_| Fault::Failed)?;
        result
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_once_skips_discovery_and_auto_preserves_service_preference() {
        for enrolled in [false, true] {
            let review_selected = start_interactive(
                ApprovalRoute::Auto,
                || Ok(enrolled),
                || Ok(false),
                || Ok(true),
            )
            .unwrap();
            assert_eq!(review_selected, enrolled);
        }
        let result = start_interactive(
            ApprovalRoute::WindowsOnce,
            || panic!("unexpected service discovery"),
            || Ok("confirmed"),
            || panic!("unexpected service review"),
        );
        assert_eq!(result.unwrap(), "confirmed");
    }

    #[test]
    fn approval_failures_never_fall_back() {
        let denied = start_interactive::<()>(
            ApprovalRoute::Auto,
            || Err(Fault::Denied),
            || panic!("unexpected elevation"),
            || panic!("unexpected review"),
        );
        assert_eq!(denied.unwrap_err().stage, "service_discovery");
        let review = start_interactive::<()>(
            ApprovalRoute::Auto,
            || Ok(true),
            || panic!("unexpected elevation"),
            || Err(at("review")(Fault::Failed)),
        );
        assert_eq!(review.unwrap_err().stage, "review");
        let refused = start_interactive::<()>(
            ApprovalRoute::WindowsOnce,
            || Ok(true),
            || Err(at("confirmation")(Fault::Cancelled)),
            || panic!("unexpected review"),
        );
        assert_eq!(refused.unwrap_err().fault, Fault::Cancelled);
    }

    #[test]
    fn explicit_once_cannot_redirect_a_failed_windows_launch_to_enrollment() {
        for fault in [Fault::Denied, Fault::Cancelled, Fault::Failed] {
            let result = start_interactive::<()>(
                ApprovalRoute::WindowsOnce,
                || panic!("unexpected service discovery"),
                || Err(at("ShellExecuteExW")(fault)),
                || panic!("unexpected service launch"),
            );
            let failure = result.unwrap_err();
            assert_eq!(failure.stage, "ShellExecuteExW");
            assert_eq!(failure.fault, fault);
        }
    }

    #[test]
    fn only_one_fixed_nonce_is_accepted() {
        for (s, accepted) in [
            ("e".repeat(32), true),
            ("0".repeat(33), false),
            ("x".repeat(32), false),
            ("".to_string(), false),
            ("../run".to_string(), false),
        ] {
            let mut name = wide(SERVICE);
            let mut arg = wide(&s);
            let mut args = [name.as_mut_ptr(), arg.as_mut_ptr()];
            assert_eq!(unsafe { argument(2, args.as_mut_ptr()) }.is_ok(), accepted);
            assert!(unsafe { argument(3, args.as_mut_ptr()) }.is_err());
            assert!(unsafe { argument(1, args.as_mut_ptr()) }.is_err());
        }
    }
    #[test]
    fn consent_is_ordered_consumable_and_expires() {
        use Profile::*;
        for list in [
            vec![],
            vec![Disk, Disk],
            vec![Scheduling, File],
            vec![MemoryInfo],
            vec![Memory],
        ] {
            assert!(scope(&list).is_err());
        }
        scope(&[Scheduling, Faults, DiskRequests]).unwrap();
        let mut b = ServiceBatch {
            remaining: vec![Disk, Lifecycle],
            until: Instant::now() + START,
        };
        b.take(Lifecycle).unwrap();
        assert!(b.take(Lifecycle).is_err());
        assert!(b.take(Disk).is_err());
        b.remaining.push(Disk);
        b.until = Instant::now();
        assert!(b.take(Disk).is_err());
        let c = Cancellation::default();
        c.cancel();
        assert!(matches!(
            ServiceBatch::review(&[Disk], &c),
            Err(Fault::Cancelled)
        ));
    }
}
