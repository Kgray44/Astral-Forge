//! Policy inspection only. No token adjustment, impersonation, or security writes.
use super::*;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

/// The reader thread and watchdog use the process identity. Fail closed if
/// the calling thread carries a different token, even if it is more restricted.
pub(super) fn require_process_identity() -> Result<(), Fault> {
    let mut thread_token = null_mut();
    // SAFETY: a token handle is returned only on success and closed here.
    unsafe {
        if OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 0, &mut thread_token) != 0 {
            CloseHandle(thread_token);
            return Err(Fault::Denied);
        }
        if GetLastError() != ERROR_NO_TOKEN {
            return Err(Fault::Denied);
        }
    }
    Ok(())
}

fn effective(access: u32) -> Result<OwnedHandle, Permission> {
    let mut handle = null_mut();
    // SAFETY: both functions return a new owned handle on success. Never
    // substitute the process identity for an inaccessible thread token.
    unsafe {
        if OpenThreadToken(GetCurrentThread(), access, 0, &mut handle) == 0 {
            let win32 = GetLastError();
            if win32 != ERROR_NO_TOKEN {
                return Err(Permission::Unknown {
                    api: "OpenThreadToken",
                    win32,
                });
            }
            if OpenProcessToken(GetCurrentProcess(), access, &mut handle) == 0 {
                return Err(Permission::Unknown {
                    api: "OpenProcessToken",
                    win32: GetLastError(),
                });
            }
        }
        Ok(OwnedHandle::from_raw_handle(handle))
    }
}

pub(super) fn privilege(token: HANDLE) -> Option<Privilege> {
    let mut id = LUID::default();
    let mut returned = 0;
    // A bounded aligned buffer for TOKEN_PRIVILEGES with its variable tail.
    let mut buf = [0u64; 1024];
    // SAFETY: check both returned bytes and entry count before reading the tail.
    unsafe {
        if LookupPrivilegeValueW(null(), SE_SYSTEM_PROFILE_NAME, &mut id) == 0
            || GetTokenInformation(
                token,
                TokenPrivileges,
                buf.as_mut_ptr().cast(),
                size_of_val(&buf) as u32,
                &mut returned,
            ) == 0
        {
            return None;
        }
        let offset = std::mem::offset_of!(TOKEN_PRIVILEGES, Privileges);
        let bytes = (returned as usize).checked_sub(offset)?;
        let count = buf.as_ptr().cast::<u32>().read() as usize;
        if returned as usize > size_of_val(&buf) || count > bytes / size_of::<LUID_AND_ATTRIBUTES>()
        {
            return None;
        }
        let first = buf
            .as_ptr()
            .cast::<u8>()
            .add(offset)
            .cast::<LUID_AND_ATTRIBUTES>();
        for entry in std::slice::from_raw_parts(first, count) {
            if entry.Luid.LowPart == id.LowPart && entry.Luid.HighPart == id.HighPart {
                return Some(if entry.Attributes & SE_PRIVILEGE_ENABLED != 0 {
                    Privilege::Enabled
                } else {
                    Privilege::Disabled
                });
            }
        }
    }
    Some(Privilege::Absent)
}

fn identification() -> Result<OwnedHandle, Permission> {
    let source = effective(TOKEN_DUPLICATE | TOKEN_QUERY)?;
    let mut copy = null_mut();
    // SAFETY: AccessCheck requires an impersonation-type token. Identification
    // level suffices. Never install it on a thread or enable privileges.
    unsafe {
        if DuplicateToken(source.as_raw_handle(), SecurityIdentification, &mut copy) == 0 {
            return Err(Permission::Unknown {
                api: "DuplicateToken",
                win32: GetLastError(),
            });
        }
        Ok(OwnedHandle::from_raw_handle(copy))
    }
}

fn rights<const N: usize>(guid: GUID, masks: [u32; N]) -> [Permission; N] {
    let mut storage = vec![0u64; 8192];
    let mut bytes = (storage.len() * 8) as u32;
    let descriptor = storage.as_mut_ptr().cast();
    // SAFETY: the self-relative descriptor remains in aligned local storage
    // until the last AccessCheck. No parsing or persistence of ACEs or SIDs.
    let win32 = unsafe { EventAccessQuery(&guid, descriptor, &mut bytes) };
    if win32 != ERROR_SUCCESS {
        return [Permission::Unknown {
            api: "EventAccessQuery",
            win32,
        }; N];
    }
    let token = match identification() {
        Ok(token) => token,
        Err(err) => return [err; N],
    };
    masks.map(|mask| {
        // These are specific ETW access bits, never generic access requests.
        let mapping = GENERIC_MAPPING::default();
        let mut used = [0u64; 128];
        let mut len = size_of_val(&used) as u32;
        let mut granted = 0;
        let mut allowed = 0;
        // SAFETY: pointers remain valid, sized and aligned for this synchronous call.
        unsafe {
            if AccessCheck(
                descriptor,
                token.as_raw_handle(),
                mask,
                &mapping,
                used.as_mut_ptr().cast(),
                &mut len,
                &mut granted,
                &mut allowed,
            ) == 0
            {
                return Permission::Unknown {
                    api: "AccessCheck",
                    win32: GetLastError(),
                };
            }
        }
        if allowed != 0 && granted & mask == mask {
            Permission::DescriptorAllows
        } else {
            Permission::DescriptorDenies
        }
    })
}

pub(crate) fn inspect(mut r: Permissions, controls: impl Iterator<Item = u128>) -> Permissions {
    r.session_conflict_check = check_conflicts();
    if let Ok(token) = effective(TOKEN_QUERY) {
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0;
        // SAFETY: fixed-size Windows TOKEN_ELEVATION output buffer.
        if unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TokenElevation,
                std::ptr::addr_of_mut!(elevation).cast(),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            )
        } != 0
        {
            r.elevated = Some(elevation.TokenIsElevated != 0);
        }
        r.system_profile_privilege = privilege(token.as_raw_handle());
    }
    let mut guid = GUID::default();
    // A fresh GUID samples session defaults. The actual capture uses another nonce.
    if unsafe { CoCreateGuid(&mut guid) } >= 0 {
        let masks = [
            TRACELOG_CREATE_REALTIME,
            WMIGUID_QUERY,
            TRACELOG_ACCESS_REALTIME,
        ];
        let names = [
            "TRACELOG_CREATE_REALTIME",
            "WMIGUID_QUERY",
            "TRACELOG_ACCESS_REALTIME",
        ];
        r.session_rights
            .extend(names.into_iter().zip(rights(guid, masks)));
    }
    for id in controls {
        let [enable] = rights(GUID::from_u128(id), [TRACELOG_GUID_ENABLE]);
        r.provider_enable.insert(format!("{id:032x}"), enable);
    }
    r
}
