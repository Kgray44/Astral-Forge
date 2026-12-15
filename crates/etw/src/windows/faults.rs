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
    pub(super) other_id: u32,
}

impl Traffic {
    pub(super) fn arrival(&mut self, span: &aggregate::Interval) {
        if span.begin.load(Ordering::Acquire) == 0 {
            self.before = self.before.saturating_add(1);
        } else if span.end.load(Ordering::Acquire) != 0 {
            self.after = self.after.saturating_add(1);
        }
    }

    pub(super) fn report(&self, codes: &mut Codes) {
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

/// Round positive excess up. Floor conversion of the active interval alone
/// would hide a fractional microsecond past the deadline.
pub(super) fn overrun(clock: Clock, begin: u64, end: u64) -> Result<u32, Fault> {
    let ticks = end.checked_sub(begin).ok_or(Fault::Invalid)?;
    if ticks == 0 || clock.hz == 0 {
        return Err(Fault::Invalid);
    }
    let elapsed = (u128::from(ticks) * 1_000_000).div_ceil(u128::from(clock.hz));
    Ok(elapsed
        .saturating_sub(WINDOW.as_micros())
        .min(u128::from(u32::MAX)) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(overrun(clock, begin, begin - 1), Err(Fault::Invalid));
        assert_eq!(overrun(clock, begin, begin), Err(Fault::Invalid));
        assert_eq!(overrun(clock, begin, begin + 1_000_000), Ok(0));
        assert_eq!(overrun(clock, begin, begin + 1_000_001), Ok(1));
        assert_eq!(overrun(clock, begin, begin + 1_000_011), Ok(2));
    }
}
