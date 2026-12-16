//! The application confirmation is cancellable even while its modal loop is
//! running. The system consent UI is separate and never receives our messages.
use super::*;
use std::cell::RefCell;

const MAX_WAIT: Duration = Duration::from_secs(90);
const EXPIRED: isize = 100;
const TIMER_ERROR: isize = 101;

struct Pending {
    cancel: Cancellation,
    began: Instant,
    limit: Duration,
}

impl Pending {
    fn stop(&self) -> Option<isize> {
        if self.cancel.check().is_err() {
            Some(IDCANCEL as isize)
        } else if self.began.elapsed() >= self.limit {
            Some(EXPIRED)
        } else {
            None
        }
    }
}

thread_local! {
    // No borrowed Rust pointer travels in a window message.
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
}

unsafe extern "system" fn dialog(hwnd: HWND, msg: u32, w: WPARAM, _: LPARAM) -> isize {
    if !matches!(msg, WM_INITDIALOG | WM_TIMER | WM_CLOSE | WM_COMMAND) {
        return 0;
    }
    let stop = PENDING.with(|p| match p.borrow().as_ref() {
        Some(p) => p.stop(),
        None => Some(IDCANCEL as isize),
    });
    let result = match (stop, msg) {
        (Some(code), _) => code,
        (_, WM_INITDIALOG) => {
            if SetTimer(hwnd, 1, 100, None) != 0 {
                SetForegroundWindow(hwnd);
                return 1;
            }
            TIMER_ERROR
        }
        (_, WM_COMMAND) if w == IDYES as usize => IDYES as isize,
        (_, WM_COMMAND) if w == IDCANCEL as usize => IDCANCEL as isize,
        (_, WM_CLOSE) => IDCANCEL as isize,
        _ => return 0,
    };
    KillTimer(hwnd, 1);
    EndDialog(hwnd, result);
    1
}

// Standard DLGTEMPLATE followed by DWORD-aligned DLGITEMTEMPLATEs. Coordinates
// are font-relative dialog units. Cancel is the first tab stop and default.
fn template(profile: Profile, review: Option<&[Profile]>, full: bool) -> Vec<u32> {
    let faults = review.map_or(profile == Profile::Faults, |list| {
        list.contains(&Profile::Faults)
    });
    let extra = if faults { 58 } else { 0 };
    let style =
        WS_POPUP | WS_CAPTION | WS_SYSMENU | (DS_CENTER | DS_MODALFRAME | DS_SETFONT) as u32;
    let mut words = vec![
        style as u16,
        (style >> 16) as u16,
        0,
        0,
        3,
        0,
        0,
        284,
        124 + extra,
        0,
        0,
    ];
    words.extend(wide("Astral Forge · ETW diagnostic"));
    words.push(9);
    words.extend(wide("Segoe UI"));
    let mut item = |style: u32, rect: [u16; 4], id: u16, class: u16, text: &str| {
        if words.len() % 2 == 1 {
            words.push(0);
        }
        let style = style | WS_CHILD | WS_VISIBLE;
        words.extend([style as u16, (style >> 16) as u16, 0, 0]);
        words.extend(rect);
        words.extend([id, 0xffff, class]);
        words.extend(wide(text));
        words.push(0);
    };
    let mut prompt = match review {
        None => format!(
            "Allow one {profile:?} trace for up to 2 seconds?\r\n\r\n\
             Windows will request administrator access for a separate process. \
             Only counts and diagnostic status return. No permanent settings change.\r\n\r\n\
             Continue only in a cleared testing window."
        ),
        Some(list) => format!(
            "Run these diagnostics once?\r\n{list:?}\r\n\r\n\
             The installed Astral Forge service runs each for up to 2 seconds and exits. \
             Only counts and status return. Stop cancels the remaining requests."
        ),
    };
    if full {
        prompt.push_str(
            "\r\n\r\nFull Faults includes virtual allocation and free events, page and hard faults, \
             paging reads, and process and thread context. Up to 100 ms active. \
             Setup and shutdown events count toward the limit.",
        );
    } else if faults {
        prompt.push_str(
            "\r\n\r\nFaults checks page faults, including hard faults, for up to 100 ms active. \
             Includes paging reads and process and thread context. \
             Excludes virtual allocation and free events.",
        );
    }
    item(0, [12, 9, 260, 82 + extra], 0xffff, 0x82, &prompt);
    item(
        WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        [209, 98 + extra, 63, 17],
        IDCANCEL as u16,
        0x80,
        "Cancel",
    );
    item(
        WS_TABSTOP,
        [110, 98 + extra, 93, 17],
        IDYES as u16,
        0x80,
        if review.is_some() {
            "Run diagnostics"
        } else {
            "Continue to Windows"
        },
    );
    words
        .chunks(2)
        .map(|pair| u32::from(pair[0]) | (u32::from(pair.get(1).copied().unwrap_or(0)) << 16))
        .collect()
}

pub(super) fn confirm_full(cancel: &Cancellation) -> Result<(), AttemptFailure> {
    display(template(Profile::Faults, None, true), cancel, MAX_WAIT)
}

pub(super) fn confirm(profile: Profile, cancel: &Cancellation) -> Result<(), AttemptFailure> {
    show(profile, cancel, MAX_WAIT)
}

fn show(profile: Profile, cancel: &Cancellation, limit: Duration) -> Result<(), AttemptFailure> {
    display(template(profile, None, false), cancel, limit)
}
pub(super) fn review(profiles: &[Profile], cancel: &Cancellation) -> Result<(), AttemptFailure> {
    display(
        template(profiles[0], Some(profiles), false),
        cancel,
        MAX_WAIT,
    )
}
fn display(data: Vec<u32>, cancel: &Cancellation, limit: Duration) -> Result<(), AttemptFailure> {
    PENDING.with(|slot| {
        if slot.borrow().is_some() {
            return Err(at("confirmation")(Fault::Conflict));
        }
        slot.replace(Some(Pending {
            cancel: cancel.clone(),
            began: Instant::now(),
            limit,
        }));
        // SAFETY: the aligned, UTF-16, in-memory template stays live for this
        // synchronous call. Only this dialog's callback can end this dialog.
        let answer = unsafe {
            DialogBoxIndirectParamW(
                null_mut(),
                data.as_ptr().cast(),
                null_mut(),
                Some(dialog),
                0,
            )
        };
        let err = unsafe { GetLastError() };
        slot.take();
        match answer {
            EXPIRED => Err(at("confirmation")(Fault::Timeout)),
            TIMER_ERROR => Err(at("confirmation_timer")(Fault::Failed)),
            -1 | 0 => Err(os_failure("DialogBoxIndirectParamW", Fault::Failed, err)),
            x if x == IDYES as isize => cancel.check().map_err(at("after_confirmation")),
            _ => Err(at("confirmation")(Fault::Cancelled)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disclose_fault_scope_in_single_and_list_reviews_before_approval() {
        let text = |p, list| {
            let words: Vec<u16> = template(p, list, false)
                .into_iter()
                .flat_map(|n| [n as u16, (n >> 16) as u16])
                .collect();
            String::from_utf16_lossy(&words)
        };
        let full: Vec<u16> = template(Profile::Faults, None, true)
            .into_iter()
            .flat_map(|n| [n as u16, (n >> 16) as u16])
            .collect();
        let notice = String::from_utf16_lossy(&full);
        assert!(notice.contains("Full Faults includes virtual allocation and free"));
        assert!(notice.contains("Continue to Windows"));
        assert!(!notice.contains("Excludes"));
        let single = text(Profile::Faults, None);
        let batch = text(Profile::Lifecycle, Some(&diagnostic::PROFILES));
        for prompt in [&single, &batch] {
            assert!(prompt.contains("including hard faults"));
            assert!(prompt.contains("up to 100 ms active"));
            assert!(prompt.contains("Excludes virtual allocation and free events"));
            assert!(prompt.contains("Cancel"));
        }
        assert!(single.contains("Continue to Windows"));
        assert!(batch.contains("Run diagnostics"));
        assert!(!text(Profile::File, None).contains("page faults"));
    }

    #[test]
    fn expired_or_cancelled_confirmation_never_reaches_the_shell() {
        // EndDialog during initialization, before Windows shows the dialog.
        let token = Cancellation::default();
        let expired = show(Profile::Lifecycle, &token, Duration::ZERO).unwrap_err();
        assert_eq!(expired.fault, Fault::Timeout);
        token.cancel();
        let stopped = confirm(Profile::Faults, &token).unwrap_err();
        assert_eq!(stopped.fault, Fault::Cancelled);
        PENDING.with(|s| assert!(s.borrow().is_none()));
    }
}
