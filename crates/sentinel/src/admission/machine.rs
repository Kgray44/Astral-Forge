//! One cooperating physical qualification per Windows machine. This guard only
//! excludes competing controllers. It never approves a provider or a workload.
use crate::v1::Fault;
use std::{
    marker::PhantomData,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null,
    rc::Rc,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS},
    System::Threading::{CreateMutexW, ReleaseMutex},
};

pub const QUALIFICATION_NAME: &str = r"Global\AstralForge.Qualification.v1";

#[must_use = "keep the lease through worker cleanup and measurement close"]
pub struct QualificationLease {
    handle: OwnedHandle,
    // Mutex ownership belongs to the calling thread. Never move cleanup to another thread.
    _thread: PhantomData<Rc<()>>,
}

impl QualificationLease {
    pub fn acquire() -> Result<Self, Fault> {
        Self::create(QUALIFICATION_NAME)
    }

    /// A separate single native owner even within an admitted controller job.
    /// This exclusion alone is never a substitute for the qualification slot.
    pub fn acquire_observation() -> Result<Self, Fault> {
        Self::create(r"Global\AstralForge.Observation.v1")
    }

    fn create(name: &str) -> Result<Self, Fault> {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: terminated local name, default noninheritable security attributes.
        // Request initial ownership atomically. Existing handles are never waited on.
        let raw = unsafe { CreateMutexW(null(), 1, wide.as_ptr()) };
        // SAFETY: read this thread's status immediately after CreateMutexW.
        let error = unsafe { GetLastError() };
        if raw.is_null() {
            return Err(if error == ERROR_ACCESS_DENIED {
                Fault::Denied
            } else {
                Fault::Unavailable
            });
        }
        // SAFETY: unique ownership of the non-null handle from CreateMutexW.
        let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
        if error == ERROR_ALREADY_EXISTS {
            return Err(Fault::Conflict);
        }
        Ok(Self {
            handle,
            _thread: PhantomData,
        })
    }
}

impl Drop for QualificationLease {
    fn drop(&mut self) {
        // SAFETY: only the creating thread can drop this newly owned mutex.
        if unsafe { ReleaseMutex(self.handle.as_raw_handle()) } == 0 {
            eprintln!("Qualification mutex release unconfirmed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn test_name(pid: u32) -> String {
        format!(r"{QUALIFICATION_NAME}.Test.{pid}")
    }

    #[test]
    fn contender() {
        let Ok(mode) = std::env::var("T8_LEASE_FIXTURE") else {
            return;
        };
        let owner: u32 = std::env::var("T8_LEASE_TEST_PID").unwrap().parse().unwrap();
        let result = QualificationLease::create(&test_name(owner));
        if mode == "conflict" {
            assert!(matches!(result, Err(Fault::Conflict)));
        } else {
            let _lease = result.unwrap();
            if mode == "exit" {
                // Only this test child exits. Its parent verifies OS cleanup without Drop.
                std::process::exit(13);
            }
        }
    }

    #[test]
    fn excludes_nested_and_separate_processes_then_recovers() {
        let owner = std::process::id();
        let child = |mode: &str| {
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "admission::machine::tests::contender"])
                .env("T8_LEASE_FIXTURE", mode)
                .env("T8_LEASE_TEST_PID", owner.to_string())
                .output()
                .unwrap()
                .status
                .code()
        };
        let name = test_name(owner);
        let guard = QualificationLease::create(&name).unwrap();
        assert!(matches!(
            QualificationLease::create(&name),
            Err(Fault::Conflict)
        ));
        assert_eq!(child("conflict"), Some(0));
        drop(guard);
        assert_eq!(child("exit"), Some(13));
        let _next = QualificationLease::create(&name).unwrap();
    }
}
