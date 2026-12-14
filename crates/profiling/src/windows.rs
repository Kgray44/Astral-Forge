//! Read-only, query-limited Win32 adapter. Never accepts a vendor path or executable.
use crate::{session::*, Capture};
#[cfg(test)]
mod tests;
use astral_sentinel::v1::{Cancellation, Fault};
use std::{
    mem::{offset_of, size_of},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{
            Diagnostics::Etw::*,
            Registry::*,
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::*,
            WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime},
        },
    },
};

fn fault(code: u32) -> Fault {
    match code {
        ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD => Fault::Denied,
        ERROR_INVALID_HANDLE | ERROR_INVALID_PARAMETER | ERROR_NOT_FOUND => Fault::Disconnected,
        ERROR_NOT_SUPPORTED | ERROR_CALL_NOT_IMPLEMENTED => Fault::Unsupported,
        ERROR_INSUFFICIENT_BUFFER | ERROR_MORE_DATA | ERROR_NOT_ENOUGH_MEMORY => Fault::Exhausted,
        _ => Fault::Failed,
    }
}

fn last_error() -> Fault {
    // SAFETY: only reads this thread's Win32 error slot.
    fault(unsafe { GetLastError() })
}

struct Handle {
    handle: OwnedHandle,
    scope: Scope,
}

impl Handle {
    fn open(scope: Scope, id: u32) -> Result<Self, Fault> {
        if id == 0 {
            return Err(Fault::Invalid);
        }
        // SAFETY: no inheritance, no writes, no external pointers. Take sole ownership on success.
        unsafe {
            let raw = match scope {
                Scope::Process => OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    0,
                    id,
                ),
                Scope::Thread => {
                    OpenThread(THREAD_QUERY_LIMITED_INFORMATION | THREAD_SYNCHRONIZE, 0, id)
                }
            };
            if raw.is_null() {
                return Err(last_error());
            }
            Ok(Self {
                handle: OwnedHandle::from_raw_handle(raw),
                scope,
            })
        }
    }

    fn alive(&self) -> Result<(), Fault> {
        // SAFETY: the handle is live for the duration of a nonblocking wait.
        match unsafe { WaitForSingleObject(self.handle.as_raw_handle(), 0) } {
            WAIT_TIMEOUT => Ok(()),
            WAIT_OBJECT_0 => Err(Fault::Disconnected),
            _ => Err(last_error()),
        }
    }

    fn creation(&self) -> Result<u64, Fault> {
        let (mut created, mut exit, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: matching handle type and four distinct, initialized FILETIME buffers.
        let ok = unsafe {
            let query = match self.scope {
                Scope::Process => GetProcessTimes,
                Scope::Thread => GetThreadTimes,
            };
            query(
                self.handle.as_raw_handle(),
                &mut created,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        };
        if ok == 0 {
            return Err(last_error());
        }
        self.alive()?;
        Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
    }
}

impl Counter for Handle {
    fn read(&self) -> Result<u64, Fault> {
        let mut cycles = 0;
        // SAFETY: matching handle and a writable 64-bit result. A signaled task ends the session.
        let ok = unsafe {
            let query = match self.scope {
                Scope::Process => QueryProcessCycleTime,
                Scope::Thread => QueryThreadCycleTime,
            };
            query(self.handle.as_raw_handle(), &mut cycles)
        };
        if ok == 0 {
            return Err(last_error());
        }
        self.alive()?;
        Ok(cycles)
    }
}

pub fn identify(scope: Scope, id: u32) -> Result<Target, Fault> {
    let handle = Handle::open(scope, id)?;
    let creation_ticks = handle.creation()?;
    handle.read()?;
    Ok(Target {
        scope,
        id,
        creation_ticks,
    })
}

/// The embedded host supplies its own Sentinel boot epoch. For the standalone Windows
/// diagnostic use the locally reported BootId, failing closed when unavailable.
pub fn boot() -> Result<String, Fault> {
    let mut value = 0_u32;
    let mut len = 4;
    // SAFETY: static terminated registry names, DWORD-only read into a 4-byte buffer.
    let error = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE,
            w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management\\PrefetchParameters"),
            w!("BootId"), RRF_RT_REG_DWORD, null_mut(), (&mut value as *mut u32).cast(), &mut len)
    };
    match error {
        ERROR_SUCCESS if len == 4 => Ok(format!("win-{value}")),
        ERROR_ACCESS_DENIED => Err(Fault::Denied),
        _ => Err(Fault::Unavailable),
    }
}

struct Pinned {
    handle: Handle,
    _lease: OwnedHandle,
}

impl Counter for Pinned {
    fn read(&self) -> Result<u64, Fault> {
        self.handle.read()
    }
}

pub fn provider(target: Target, epoch: String) -> Result<Cycles, Fault> {
    Cycles::new(target, epoch, |target| {
        let lease = reserve()?;
        let handle = Handle::open(target.scope, target.id)?;
        if handle.creation()? != target.creation_ticks {
            return Err(Fault::Disconnected);
        }
        Ok(Box::new(Pinned {
            handle,
            _lease: lease,
        }))
    })
}

fn reserve() -> Result<OwnedHandle, Fault> {
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: initialized size and local result, default ACL, no wait or ownership transfer.
    unsafe {
        if GlobalMemoryStatusEx(&mut memory) == 0 {
            return Err(last_error());
        }
        if memory.ullAvailPhys < 256 * 1024 * 1024 {
            return Err(Fault::Exhausted);
        }
        let raw = CreateMutexW(null(), 0, w!("Local\\AstralForge.T6.TaskObservation.v1"));
        let status = GetLastError();
        if raw.is_null() {
            return Err(fault(status));
        }
        let lease = OwnedHandle::from_raw_handle(raw);
        if status == ERROR_ALREADY_EXISTS {
            return Err(Fault::Conflict);
        }
        Ok(lease)
    }
}

pub fn observe_task(target: Target, plan: Plan, cancel: &Cancellation) -> Result<Capture, Fault> {
    cancel.check()?;
    plan.rows()?;
    observe(provider(target, boot()?)?, plan, cancel)
}

#[derive(Debug)]
pub struct Source {
    pub id: u32,
    pub name: String,
    pub min_interval: u32,
    pub max_interval: u32,
}

/// Enumerate HAL sources without starting ETW or reserving/programming any counters.
pub fn sources() -> Result<Vec<Source>, Fault> {
    let mut storage = vec![0u64; 8192];
    let capacity = (storage.len() * 8) as u32;
    let mut used = 0;
    // SAFETY: 8-byte aligned owned storage with the indicated writable capacity.
    let status = unsafe {
        TraceQueryInformation(
            CONTROLTRACE_HANDLE { Value: 0 },
            TraceProfileSourceListInfo,
            storage.as_mut_ptr().cast(),
            capacity,
            &mut used,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(fault(status));
    }
    if used > capacity || used == 0 {
        return Err(Fault::Invalid);
    }
    // SAFETY: view just the initialized prefix of the owned buffer as bytes.
    let bytes = unsafe { std::slice::from_raw_parts(storage.as_ptr().cast::<u8>(), used as usize) };
    decode_sources(bytes)
}

fn decode_sources(mut bytes: &[u8]) -> Result<Vec<Source>, Fault> {
    let mut sources = Vec::new();
    let header = offset_of!(PROFILE_SOURCE_INFO, Description);
    loop {
        if bytes.len() < header + 2 || sources.len() == 512 {
            return Err(Fault::Invalid);
        }
        let field = |n: usize| u32::from_le_bytes(bytes[n..n + 4].try_into().unwrap());
        let next = field(0) as usize;
        let size = if next == 0 { bytes.len() } else { next };
        let text = bytes.get(header..size).ok_or(Fault::Invalid)?;
        let utf16: Vec<_> = text
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take(257)
            .take_while(|u| *u != 0)
            .collect();
        if utf16.is_empty() || utf16.len() > 256 || text.len() < 2 * (utf16.len() + 1) {
            return Err(Fault::Invalid);
        }
        let name = String::from_utf16(&utf16).map_err(|_| Fault::Invalid)?;
        if name.chars().any(char::is_control) {
            return Err(Fault::Invalid);
        }
        sources.push(Source {
            id: field(4),
            name,
            min_interval: field(8),
            max_interval: field(12),
        });
        if next == 0 {
            return Ok(sources);
        }
        bytes = &bytes[next..];
    }
}
