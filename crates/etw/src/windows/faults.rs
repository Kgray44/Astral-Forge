//! Short active interval for the fixed aggregate Faults diagnostic only.
use super::*;

pub(super) const WINDOW: Duration = Duration::from_micros(diagnostic::FAULTS_WINDOW_US as u64);

/// Require the entire interval inside the original setup-inclusive budget.
/// Do not publish an active marker for a dead or already saturated reader.
pub(super) fn admit(
    cancel: &Cancellation,
    finished: bool,
    saturated: bool,
    now: Instant,
    outer: Instant,
) -> Result<Instant, Fault> {
    cancel.check()?;
    if finished {
        return Err(Fault::Disconnected);
    }
    if saturated {
        return Err(Fault::Exhausted);
    }
    let stop = now + WINDOW;
    if stop > outer {
        return Err(Fault::Timeout);
    }
    Ok(stop)
}

// These counters describe arrival at the reader, independently of the event
// timestamp. A buffered in-window event can arrive during stop or drain.
#[derive(Default)]
pub(super) struct Traffic {
    before: u32,
    after: u32,
    pub(super) other_source: u32,
    other_id: u32,
    filtered: [u32; diagnostic::FILTERED.len()],
}

impl Traffic {
    pub(super) fn arrival(&mut self, span: &aggregate::Interval) {
        if span.begin.load(Ordering::Acquire) == 0 {
            self.before = self.before.saturating_add(1);
        } else if span.end.load(Ordering::Acquire) != 0 {
            self.after = self.after.saturating_add(1);
        }
    }

    // Called only after the provider GUID matched and the ID was excluded.
    // Count numeric PageFault v2 header matches only. They are candidates
    // for virtual allocation rundown. Never parse excluded payloads.
    pub(super) fn excluded(&mut self, source: Source, id: u16, version: u8) {
        self.other_id = self.other_id.saturating_add(1);
        let slot = match (source, id, version) {
            (Source::Process, _, _) => 0,
            (Source::Fault, 128, 2) => 1,
            (Source::Fault, 129, 2) => 2,
            (Source::Fault, _, _) => 3,
            _ => return, // Unexpected source leaves the partition incomplete.
        };
        self.filtered[slot] = self.filtered[slot].saturating_add(1);
    }

    pub(super) fn report(&self, codes: &mut Codes) {
        for (key, count) in diagnostic::FILTERED.into_iter().zip(self.filtered) {
            codes.insert(key.into(), count);
        }
        codes.extend([
            ("faults.before_begin".into(), self.before),
            ("faults.after_end".into(), self.after),
            ("faults.other_source".into(), self.other_source),
            ("faults.other_id".into(), self.other_id),
        ]);
    }
}

pub(super) fn micros(d: Duration) -> u32 {
    d.as_micros().min(u128::from(u32::MAX)) as u32
}

/// Setup and elapsed share the exact same QPC origin as the active interval.
/// Two separately floored subintervals can sum to one microsecond less.
pub(super) fn timing(
    clock: Clock,
    origin: u64,
    begin: u64,
    end: u64,
    codes: &mut Codes,
) -> Result<(), Fault> {
    let from_origin = |tick: u64| {
        let ticks = tick.checked_sub(origin).ok_or(Fault::Invalid)?;
        let us = clock.micros(ticks).ok_or(Fault::Invalid)?;
        u32::try_from(us).map_err(|_| Fault::Invalid)
    };
    codes.extend([
        ("faults.setup_us".into(), from_origin(begin)?),
        ("faults.elapsed_us".into(), from_origin(end)?),
        ("faults.overrun_us".into(), overrun(clock, begin, end)?),
    ]);
    Ok(())
}

/// Round positive excess up. Floor conversion of the active interval alone
/// would hide a fractional microsecond past the deadline.
fn overrun(clock: Clock, begin: u64, end: u64) -> Result<u32, Fault> {
    let ticks = end.checked_sub(begin).ok_or(Fault::Invalid)?;
    if ticks == 0 || clock.hz == 0 {
        return Err(Fault::Invalid);
    }
    let elapsed = (u128::from(ticks) * 1_000_000).div_ceil(u128::from(clock.hz));
    Ok(elapsed
        .saturating_sub(WINDOW.as_micros())
        .min(u128::from(u32::MAX)) as u32)
}

// Keep both updates outside the only interval that may contribute evidence.
// Request the complete replacement mask. Zero LogFileMode would disable the
// real-time stream. No filename, session name or caller-provided mask.
fn update_properties(guid: u128, flags: u32) -> Properties {
    let mut p = Properties::new();
    p.prop.Wnode.Guid = GUID::from_u128(guid);
    p.prop.EnableFlags = flags;
    p.prop.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    p
}

fn verify(p: &EVENT_TRACE_PROPERTIES, guid: u128, flags: u32) -> Result<u32, Fault> {
    if guid == 0
        || number(p.Wnode.Guid) != guid
        || p.EnableFlags != flags
        || p.LogFileMode != (EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE)
    {
        return Err(Fault::Conflict);
    }
    if p.BufferSize == 0
        || p.MaximumBuffers == 0
        || p.MaximumBuffers.saturating_mul(p.BufferSize) > 8192
    {
        return Err(Fault::Exhausted);
    }
    if p.EventsLost != 0 || p.RealTimeBuffersLost != 0 || p.LogBuffersLost != 0 {
        return Err(Fault::Exhausted);
    }
    Ok(p.EnableFlags)
}

pub(super) fn verify_active(owned: &mut Owned<'_>) -> Result<u32, Fault> {
    verify(&owned.query()?, owned.guid, diagnostic::FULL_MASK)
}

#[derive(Clone, Copy)]
pub(super) enum Phase {
    Enter,
    Leave,
}

pub(super) fn switch(
    owned: &mut Owned<'_>,
    proof: &mut diagnostic::FullFaults,
    phase: Phase,
    mut guard: impl FnMut() -> Result<(), Fault>,
) -> Result<(), Fault> {
    if !owned.active || owned.handle.Value == 0 || owned.handle.Value == u64::MAX {
        return Err(Fault::Conflict);
    }
    let base = system_flags(Profile::Faults, true);
    let all = system_flags(Profile::Faults, false);
    if (base, all) != (diagnostic::BASE_MASK, diagnostic::FULL_MASK) {
        return Err(Fault::Invalid);
    }
    let (old, new) = match phase {
        Phase::Enter => (base, all),
        Phase::Leave => (all, base),
    };
    guard()?;
    let before = verify(&owned.query()?, owned.guid, old)?;
    match phase {
        Phase::Enter => proof.baseline = Some(before),
        Phase::Leave => proof.after_end = Some(before),
    }
    let mut props = update_properties(owned.guid, new);
    guard()?;
    let code = unsafe {
        ControlTraceW(
            owned.handle,
            null(),
            std::ptr::addr_of_mut!(props).cast(),
            EVENT_TRACE_CONTROL_UPDATE,
        )
    };
    match phase {
        Phase::Enter => proof.enable_status = Some(code),
        Phase::Leave => proof.restore_status = Some(code),
    }
    check(code)?;
    guard()?;
    let after = verify(&owned.query()?, owned.guid, new)?;
    guard()?;
    match phase {
        Phase::Enter => proof.before_begin = Some(after),
        Phase::Leave => proof.restored = Some(after),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_owned_handle_update_configuration_and_readback() {
        let guid = 0x1234;
        let base = system_flags(Profile::Faults, true);
        let full = system_flags(Profile::Faults, false);
        assert_eq!(base, diagnostic::BASE_MASK);
        assert_eq!(full, diagnostic::FULL_MASK);
        for mask in [base, full] {
            let mut p = update_properties(guid, mask).prop;
            assert_eq!(p.LogFileNameOffset, 0);
            assert_eq!(p.Wnode.Flags, WNODE_FLAG_TRACED_GUID);
            assert_eq!(number(p.Wnode.Guid), guid);
            assert_eq!(p.LogFileMode, EVENT_TRACE_REAL_TIME_MODE);
            assert_eq!(p.EnableFlags, mask);
            p.BufferSize = 64;
            p.MaximumBuffers = 64;
            assert!(verify(&p, guid, mask).is_err());
            p.LogFileMode |= EVENT_TRACE_SYSTEM_LOGGER_MODE;
            assert_eq!(verify(&p, guid, mask), Ok(mask));
            assert!(verify(&p, guid + 1, mask).is_err());
            assert!(verify(&p, guid, mask ^ EVENT_TRACE_FLAG_VIRTUAL_ALLOC).is_err());
            for change in [
                |p: &mut EVENT_TRACE_PROPERTIES| p.LogFileMode |= EVENT_TRACE_FILE_MODE_SEQUENTIAL,
                |p: &mut EVENT_TRACE_PROPERTIES| p.LogFileMode = EVENT_TRACE_SYSTEM_LOGGER_MODE,
                |p: &mut EVENT_TRACE_PROPERTIES| p.EventsLost = 1,
                |p: &mut EVENT_TRACE_PROPERTIES| p.LogBuffersLost = 1,
                |p: &mut EVENT_TRACE_PROPERTIES| p.RealTimeBuffersLost = 1,
                |p: &mut EVENT_TRACE_PROPERTIES| p.MaximumBuffers = 129,
            ] {
                let mut bad = p;
                change(&mut bad);
                assert!(verify(&bad, guid, mask).is_err());
            }
        }
    }

    #[test]
    fn require_a_live_reader_and_full_window_before_notification() {
        let cancel = Cancellation::default();
        let start = Instant::now();
        let outer = start + Duration::from_secs(2);
        let last = outer - WINDOW;
        let check = |at, done, full| admit(&cancel, done, full, at, outer);
        assert_eq!(check(start, false, false), Ok(start + WINDOW));
        assert_eq!(check(last, false, false), Ok(outer));
        assert_eq!(
            check(last + Duration::from_nanos(1), false, false),
            Err(Fault::Timeout)
        );
        assert_eq!(check(outer, false, false), Err(Fault::Timeout));
        assert_eq!(check(start, true, false), Err(Fault::Disconnected));
        assert_eq!(check(start, false, true), Err(Fault::Exhausted));
        cancel.cancel();
        assert_eq!(check(start, false, false), Err(Fault::Cancelled));
    }

    #[test]
    fn measured_excess_includes_one_tick_and_excludes_setup_and_drain() {
        let clock = Clock {
            qpc: 1,
            hz: 10_000_000,
            uncertainty_us: 1,
        };
        let begin = 19_000_000;
        let mut codes = Codes::new();
        timing(clock, 5, begin, begin + 900_005, &mut codes).unwrap();
        assert_eq!(codes["faults.setup_us"], 1_899_999);
        assert_eq!(codes["faults.elapsed_us"], 1_990_000);
        assert_eq!(codes["faults.overrun_us"], 0);
        assert_eq!(
            timing(clock, begin + 1, begin, begin + 2, &mut codes),
            Err(Fault::Invalid)
        );
        assert_eq!(overrun(clock, begin, begin - 1), Err(Fault::Invalid));
        assert_eq!(overrun(clock, begin, begin), Err(Fault::Invalid));
        assert_eq!(overrun(clock, begin, begin + 1_000_000), Ok(0));
        assert_eq!(overrun(clock, begin, begin + 1_000_001), Ok(1));
        assert_eq!(overrun(clock, begin, begin + 1_000_011), Ok(2));
    }
}
