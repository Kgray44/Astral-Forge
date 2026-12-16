//! A direct desktop is its own outer host. An enrolled child must actually
//! belong to the controller's kill-on-close Windows job. No CLI or environment
//! switch delegates ownership. Neither gate authorizes a physical trial.
use astral_sentinel::{
    admission::machine::{QualificationLease, QUALIFICATION_NAME},
    v1::Fault,
};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_FILE_NOT_FOUND},
    System::{
        JobObjects::{IsProcessInJob, OpenJobObjectW},
        Threading::{GetCurrentProcess, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
    },
};

const JOB: &str = r"Global\AstralForge.NativeController.v1";
const JOB_OBJECT_QUERY: u32 = 4;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn enrolled(job: &str, slot: &str) -> Result<Option<OwnedHandle>, Fault> {
    // SAFETY: valid terminated names, query-only non-inheritable handles.
    unsafe {
        let name = wide(job);
        let raw = OpenJobObjectW(JOB_OBJECT_QUERY, 0, name.as_ptr());
        if raw.is_null() {
            return if GetLastError() == ERROR_FILE_NOT_FOUND {
                Ok(None)
            } else {
                Err(Fault::Denied)
            };
        }
        let _query = OwnedHandle::from_raw_handle(raw);
        let mut member = 0;
        if IsProcessInJob(GetCurrentProcess(), raw, &mut member) == 0 || member == 0 {
            return Err(Fault::Conflict);
        }
        // Keep the original object alive through cleanup, even on controller
        // failure. Never wait on it or release another thread's ownership.
        let gate = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(slot).as_ptr());
        if gate.is_null() {
            return Err(Fault::Denied);
        }
        Ok(Some(OwnedHandle::from_raw_handle(gate)))
    }
}

/// A measurement child must already be inside the active native job.
/// Keep the qualification object alive. This confers no admission on its own.
pub fn require_controller() -> Result<OwnedHandle, Fault> {
    enrolled(JOB, QUALIFICATION_NAME)?.ok_or(Fault::Denied)
}

pub struct Ownership {
    _observation: QualificationLease,
    _outer: Option<QualificationLease>,
    _controller: Option<OwnedHandle>,
}
impl Ownership {
    pub fn acquire() -> Result<Self, Fault> {
        let controller = enrolled(JOB, QUALIFICATION_NAME)?;
        let outer = if controller.is_none() {
            Some(QualificationLease::acquire()?)
        } else {
            None
        };
        Ok(Self {
            _observation: QualificationLease::acquire_observation()?,
            _outer: outer,
            _controller: controller,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::JobObjects::CreateJobObjectW;
    #[test]
    fn an_existing_job_does_not_delegate_to_an_unrelated_process() {
        let name = format!(r"Local\AF.Test.Unrelated.{}", std::process::id());
        assert!(enrolled(&name, &name).unwrap().is_none());
        // SAFETY: a private test job with no assignments.
        let raw = unsafe { CreateJobObjectW(std::ptr::null(), wide(&name).as_ptr()) };
        assert!(!raw.is_null());
        let _job = unsafe { OwnedHandle::from_raw_handle(raw) };
        assert!(matches!(enrolled(&name, &name), Err(Fault::Conflict)));
    }
}
