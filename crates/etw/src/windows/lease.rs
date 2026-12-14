//! A second process holds a one-use recovery capability. It generates the
//! session GUID itself, accepts no target identifiers, and never starts a trace.
use super::*;
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
};

pub(super) struct Lease {
    pub guid: GUID,
    child: Child,
}
impl Lease {
    pub fn start(duration_ms: u32) -> Result<Self, Fault> {
        let mut child = Command::new(std::env::current_exe().map_err(|_| Fault::Dependency)?)
            .args(["--etw-lease", &duration_ms.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| Fault::Dependency)?;
        let mut nonce = [0; 16];
        child
            .stdout
            .take()
            .ok_or(Fault::Failed)?
            .read_exact(&mut nonce)
            .map_err(|_| Fault::Dependency)?;
        let guid = GUID::from_u128(u128::from_le_bytes(nonce));
        if number(guid) == 0 || child.try_wait().map_err(|_| Fault::Failed)?.is_some() {
            return Err(Fault::Dependency);
        }
        Ok(Self { guid, child })
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        // Normal return or unwinding closes the pipe. Process death also closes it.
        drop(self.child.stdin.take());
        let until = Instant::now() + Duration::from_millis(500);
        while Instant::now() < until {
            match self.child.try_wait() {
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Ok(Some(s)) if s.success() => return,
                _ => break,
            }
        }
        eprintln!("ETW recovery helper exit unconfirmed");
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
    out.write_all(&nonce.to_le_bytes())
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
        guid: nonce,
        handle,
        active: true,
    };
    orphan.stop()?;
    Ok(())
}
