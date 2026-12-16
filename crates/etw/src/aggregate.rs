//! Counts for the six high-volume or system profiles in the one-shot UAC
//! worker. No timeline is built or offered to Sentinel subscribers here.
//! Raw event limits and all ETW loss counters remain independent of the
//! number of distinct counters. Payloads never outlive the callback.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) fn enabled(p: Profile) -> bool {
    p.system() || p == Profile::File
}

pub(crate) fn filter(source: Source, aggregate: bool) -> (u64, &'static [u16]) {
    match (aggregate, source) {
        // Exclude system-wide operation-end traffic and driver rundown.
        (true, Source::File) => (source.filter().0, &[15, 16]),
        (true, Source::Image) => (0, &[]),
        // Count page faults and paging reads. Stray allocation callbacks
        // still consume raw capacity before this second-stage filter.
        (true, Source::Fault) => (0, &[10, 11, 12, 13, 14, 15, 32]),
        _ => source.filter(),
    }
}

#[derive(Default)]
pub(crate) struct Interval {
    pub begin: AtomicU64,
    pub end: AtomicU64,
}

impl Interval {
    fn contains(&self, qpc: u64) -> bool {
        let begin = self.begin.load(Ordering::Acquire);
        let end = self.end.load(Ordering::Acquire);
        begin != 0 && begin <= qpc && (end == 0 || qpc <= end)
    }
}

// This closed mapping is applied only AFTER payload validation. Unknown
// versions and short records contribute a header and a rejection, never
// proof of family delivery. IDs are opcodes for classic providers.
pub(super) fn family(source: Source, id: u16, full: bool) -> Option<&'static str> {
    Some(match (source, id) {
        (Source::Process | Source::Fault, _) => {
            return diagnostic::faults_family(source, id, full).map(|(name, _)| name)
        }
        (Source::Thread, 36) => "cpu.switch",
        (Source::Thread, 50) => "cpu.ready",
        (Source::File, 15) => "file.read",
        (Source::File, 16) => "file.write",
        (Source::DiskIo, 10) => "disk.read",
        (Source::DiskIo, 11) => "disk.write",
        (Source::DiskIo, 12) => "disk.read_init",
        (Source::DiskIo, 13) => "disk.write_init",
        (Source::Perf, 66) => "dpc.thread",
        (Source::Perf, 67) => "isr",
        (Source::Perf, 68) => "dpc",
        (Source::Perf, 69) => "dpc.timer",
        _ => return None,
    })
}

pub(super) const MAX_HEADERS: usize = 24;
const TARGET: u32 = diagnostic::AGGREGATE_TARGET;

#[derive(Default)]
pub(crate) struct Counts {
    headers: Vec<(Source, u16, u8, u32)>,
    decoded: u32,
    total: u32,
    latest: u64,
    kinds: std::collections::BTreeMap<&'static str, u32>,
    pub target: bool,
    pub full_faults: bool,
}
impl Counts {
    pub fn for_scope(full_faults: bool) -> Self {
        Self {
            full_faults,
            ..Self::default()
        }
    }

    pub fn record(&mut self, h: decode::Header, bytes: &[u8], ring: &mut Ring, span: &Interval) {
        if !span.contains(h.qpc) {
            return;
        }
        self.latest = self.latest.max(h.qpc);
        self.total += 1;
        let key = (h.source, h.id, h.version);
        if let Some(entry) = self.headers.iter_mut().find(|e| (e.0, e.1, e.2) == key) {
            entry.3 += 1;
        } else if self.headers.len() < MAX_HEADERS {
            self.headers.push((key.0, key.1, key.2, 1));
        } else {
            ring.loss.dropped += 1;
            return;
        }
        let Some(kind) = h
            .decode(bytes)
            .and_then(|e| family(e.source, e.id, self.full_faults))
        else {
            ring.loss.rejected += 1;
            return;
        };
        self.decoded += 1;
        let n = self.kinds.entry(kind).or_default();
        *n += 1;
        if !self.target && self.decoded >= TARGET && (self.decoded == TARGET || *n == 1) {
            self.target = diagnostic::delivered(
                ring.config.profile,
                self.kinds.iter().map(|(k, n)| (*k, *n)),
            );
        }
    }

    pub fn finish(
        self,
        ring: Ring,
        span: &Interval,
        clock: Clock,
        codes: &mut Codes,
    ) -> Result<Summary, Fault> {
        let a = span.begin.load(Ordering::Acquire);
        let b = span.end.load(Ordering::Acquire);
        if a == 0 || b <= a || self.latest > b {
            return Err(Fault::Invalid);
        }
        let active_us = clock.micros(b - a).ok_or(Fault::Invalid)?;
        let full = ring.full();
        codes.extend([
            ("aggregate.headers".into(), self.total),
            ("aggregate.decoded".into(), self.decoded),
            ("aggregate.callbacks".into(), ring.seen),
            ("aggregate.target_met".into(), u32::from(self.target)),
        ]);
        for (source, id, version, n) in self.headers {
            codes.insert(format!("header.{source:?}.{id}.v{version}"), n);
        }
        Ok(Summary {
            counts: self.kinds,
            retained: 0,
            loss: ring.loss,
            active_us,
            limit_reached: full,
            ..Summary::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn header(source: Source, id: u16, version: u8, qpc: u64) -> decode::Header {
        decode::Header {
            source,
            id,
            opcode: id as u8,
            version,
            qpc,
            cpu: 0,
            pid: 0,
            tid: 0,
            width: 8,
        }
    }
    fn fixture(p: Profile) -> (Ring, Counts, Interval, Clock) {
        (
            Ring::new(diagnostic::config(p).unwrap()),
            Counts::default(),
            Interval::default(),
            Clock {
                qpc: 1,
                hz: 1_000_000,
                uncertainty_us: 1,
            },
        )
    }
    #[test]
    fn selected_only_for_six_profiles_and_no_rundown_or_ends() {
        assert_eq!(PROFILES.into_iter().filter(|p| enabled(*p)).count(), 6);
        assert_eq!(filter(Source::File, true).1, &[15, 16]);
        assert!(filter(Source::File, false).1.contains(&24));
        assert!(filter(Source::Image, true).1.is_empty());
        assert!(!filter(Source::Image, false).1.is_empty());
        for p in PROFILES.into_iter().filter(|p| enabled(*p)) {
            for &s in p.sources() {
                for &id in filter(s, true).1 {
                    assert!(family(s, id, false).is_some());
                }
            }
        }
    }
    #[test]
    fn faults_diagnostic_preserves_process_context_and_omits_allocation() {
        let sources = Profile::Faults.sources();
        assert_eq!(sources, &[Source::Process, Source::Fault]);
        assert_eq!(filter(Source::Process, true), (0x30, &[1, 2, 3, 4][..]));
        assert_eq!(
            filter(Source::Process, true),
            filter(Source::Process, false)
        );
        assert_eq!(filter(Source::Fault, true).1, &[10, 11, 12, 13, 14, 15, 32]);
        assert_eq!(
            filter(Source::Fault, false).1,
            &[10, 11, 12, 13, 14, 15, 32, 98, 99]
        );
        for id in [10, 11, 12, 13, 14, 15, 32] {
            assert!(family(Source::Fault, id, false).is_some());
        }
        for id in [98, 99] {
            assert!(family(Source::Fault, id, false).is_none());
            // The normal timeline decoder continues to accept both opcodes.
            assert!(header(Source::Fault, id, 2, 10).decode(&[0; 24]).is_some());
        }
    }

    #[test]
    fn full_scope_counts_both_allocation_versions_only_inside_the_window() {
        let (mut ring, _, span, _) = fixture(Profile::Faults);
        let mut counts = Counts::for_scope(true);
        span.begin.store(10, Ordering::Release);
        span.end.store(90, Ordering::Release);
        for id in [98, 99] {
            for version in [1, 2, 3, 4] {
                for tick in [9, 11, 91] {
                    let h = header(Source::Fault, id, version, tick);
                    counts.record(h, &[0; 24], &mut ring, &span);
                }
            }
        }
        assert_eq!(counts.total, 8);
        assert_eq!(counts.decoded, 4);
        assert_eq!(counts.kinds["memory.virtual_alloc"], 2);
        assert_eq!(counts.kinds["memory.virtual_free"], 2);
        assert_eq!(ring.loss.rejected, 4);
    }

    #[test]
    fn preactivation_and_out_of_range_records_cannot_satisfy_a_probe() {
        let (mut r, mut c, span, clock) = fixture(Profile::Scheduling);
        c.record(header(Source::Thread, 36, 5, 5), &[0; 24], &mut r, &span);
        span.begin.store(10, Ordering::Release);
        span.end.store(90, Ordering::Release);
        for qpc in [9, 91] {
            c.record(header(Source::Thread, 36, 5, qpc), &[0; 24], &mut r, &span);
        }
        let s = c.finish(r, &span, clock, &mut Codes::new()).unwrap();
        assert_eq!(s.active_us, 80);
        assert!(s.counts.is_empty());
        assert!(!s.limit_reached);
        let (r, c, span, clock) = fixture(Profile::Scheduling);
        assert!(matches!(
            c.finish(r, &span, clock, &mut Codes::new()),
            Err(Fault::Invalid)
        ));
    }
    #[test]
    fn version_five_requires_fixed_prefix_and_unknowns_are_only_headers() {
        let (mut r, mut c, span, clock) = fixture(Profile::Scheduling);
        span.begin.store(10, Ordering::Release);
        let mut payload = [0; 24];
        payload[..8].copy_from_slice(&[7, 0, 0, 0, 9, 0, 0, 0]);
        let dec = header(Source::Thread, 36, 5, 15).decode(&payload).unwrap();
        assert_eq!(dec.tid, 7);
        assert!(matches!(dec.data, decode::Data::Switch { old: 9 }));
        c.record(
            header(Source::Thread, 36, 5, 12),
            &payload[..23],
            &mut r,
            &span,
        );
        c.record(header(Source::Thread, 36, 6, 13), &payload, &mut r, &span);
        c.record(header(Source::Thread, 99, 5, 14), &payload, &mut r, &span);
        c.record(header(Source::Thread, 36, 5, 15), &payload, &mut r, &span);
        span.end.store(90, Ordering::Release);
        let mut codes = Codes::new();
        let s = c.finish(r, &span, clock, &mut codes).unwrap();
        assert_eq!(s.loss.rejected, 3);
        assert_eq!(codes["aggregate.headers"], 4);
        assert_eq!(codes["header.Thread.36.v6"], 1);
        assert_eq!(codes["aggregate.decoded"], 1);
        assert_eq!(s.counts["cpu.switch"], 1);
    }
    #[test]
    fn target_requires_all_families_and_drain_still_counts_late_losses() {
        let (mut r, mut c, span, clock) = fixture(Profile::Scheduling);
        span.begin.store(10, Ordering::Release);
        for _ in 0..TARGET {
            c.record(header(Source::Thread, 36, 5, 10), &[0; 24], &mut r, &span);
        }
        assert!(!c.target);
        c.record(header(Source::Thread, 50, 2, 15), &[1; 8], &mut r, &span);
        assert!(c.target);
        assert!(!r.full() && r.data.is_empty());
        span.end.store(90, Ordering::Release);
        c.record(header(Source::Thread, 50, 2, 90), &[1; 8], &mut r, &span);
        r.loss.events = 1;
        let s = c.finish(r, &span, clock, &mut Codes::new()).unwrap();
        assert_eq!(s.counts["cpu.ready"], 2);
        assert_eq!(s.retained, 0);
        assert!(s.loss.incomplete());
    }
    #[test]
    fn histogram_and_callback_capacity_fail_closed() {
        let (mut r, mut c, span, clock) = fixture(Profile::Scheduling);
        span.begin.store(10, Ordering::Release);
        for version in 0..=MAX_HEADERS as u8 {
            c.record(
                header(Source::Thread, 36, version, 10),
                &[0; 24],
                &mut r,
                &span,
            );
        }
        assert_eq!(c.headers.len(), MAX_HEADERS);
        span.end.store(15, Ordering::Release);
        r.seen = 131072;
        let s = c.finish(r, &span, clock, &mut Codes::new()).unwrap();
        assert_eq!(s.loss.dropped, 1);
        assert!(s.limit_reached && s.loss.incomplete());
    }
}
