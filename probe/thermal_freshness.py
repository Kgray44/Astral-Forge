"""Display a T2 SM2 reading only while its publisher is current.

Observation only. No hardware access, workload admission or temperature limits.
The SM2 timestamp covers the publisher, not individual sensor registers.
"""

import math

SECOND = 1_000_000
PROVIDER = "hardware.hwinfo"
CPU = "f0000501.0:01000000.current"
GPU = "e0002000.0:01000000.current"


class Publisher:
    """One bound SM2 series within a boot, run and catalog generation."""

    def __init__(self, metric, period_us, stale_us):
        if metric not in (CPU, GPU) or any(
            type(v) is not int or v <= 0 for v in (period_us, stale_us)
        ):
            raise ValueError("Invalid SM2 binding")
        self.metric = metric
        self.period_us = period_us
        # Allow one missed period plus the whole-second clock granularity.
        # Never extend a shorter upstream expiry.
        self.expiry_us = min(2 * period_us + SECOND, stale_us)
        self.epoch = self.last = self.tick = self.value = None

    def read(self, now_us):
        """Use the batch's monotonic clock, including time spent in transport."""
        if self.value is None:
            return None
        if (type(now_us) is not int or now_us < self.last[0]
                or now_us - self.tick >= self.expiry_us):
            self.value = None
        return self.value

    def update(self, batch):
        # A rejected packet must never leave the last good value visible.
        previous, self.value = self.value, None
        stamp = batch["stamp"]
        mono, utc = stamp["mono_us"], stamp["utc_us"]
        seq = batch["sequence"]
        epoch = stamp["boot"], stamp["run"], batch["generation"]
        if (batch["provider"] != PROVIDER or batch["provider_version"] != "0.1.0/SM2.1"
                or type(batch["gap"]) is not bool
                or not all(isinstance(s, str) and s.strip() for s in epoch[:2])
                or any(type(n) is not int or n < 1 for n in (mono, utc, seq, epoch[2]))
                or self.epoch not in (None, epoch)):
            raise ValueError("SM2 source changed, rebind required")
        if self.last:
            earlier, wall, number = self.last
            if (mono <= earlier or seq <= number or utc < wall
                    or abs((utc - wall) - (mono - earlier)) > SECOND // 2):
                raise ValueError("SM2 clock or sequence discontinuity")
            if batch["gap"] or seq != number + 1:
                previous = None
        self.epoch, self.last = epoch, (mono, utc, seq)
        sample, = (s for s in batch["samples"] if s["id"] == self.metric)
        if type(sample["interval_us"]) is not int or sample["interval_us"] != 0:
            raise ValueError("Expected an instantaneous SM2 field")
        if sample["quality"] != "Good" or sample["value"] is None:
            return None
        if type(sample["value"]) is not dict or set(sample["value"]) != {"Gauge"}:
            raise ValueError("Expected a single SM2 gauge")
        age, value = sample["age_us"], sample["value"]["Gauge"]
        if (type(age) is not int or not 0 <= age <= min(mono, utc)
                or type(value) not in (int, float) or not math.isfinite(value)):
            raise ValueError("Invalid SM2 reading")
        tick = mono - age
        if self.tick is not None and tick <= self.tick:
            # A repeated poll can only age the existing value. It cannot
            # refresh a deadline, fill a gap or resurrect an expired value.
            if tick == self.tick and previous == value:
                self.value = previous
        else:
            self.tick, self.value = tick, value
        return self.read(mono)


class CpuContinuity:
    """Timing-only veto for an already bound Tctl/Tdie stream. Never authorizes work."""

    def __init__(self):
        self.last_now = self.poll = self.anchor = self.sequence = None
        self.epoch = None
        self.invalidate()

    def invalidate(self):
        # Keep the high-water marks across loss and catalog replacement.
        self.deadline = None
        self.advances = 0

    def inspect(self, now_us):
        """Check even when the publisher is silent. Use the T0 monotonic domain."""
        if type(now_us) is not int or now_us < (self.last_now or 0):
            self.invalidate()
            raise ValueError("Invalid delivery clock")
        self.last_now = now_us
        if self.deadline is None or now_us >= self.deadline:
            self.invalidate()
            return "hold"
        return "tracking" if self.advances >= 4 else "warming"

    def update(self, feed, batch, now_us):
        self.inspect(now_us)
        try:
            value = feed.update(batch)
            mono, utc, seq = feed.last
            if (feed.metric != CPU or now_us < mono
                    or batch["provider_version"] != "0.1.0/SM2.1"):
                raise ValueError("Unexpected CPU feed or delivery time")
        except Exception:
            self.invalidate()
            raise
        if self.epoch != feed.epoch:
            self.invalidate()
            changed_clock = self.epoch and feed.epoch[:2] != self.epoch[:2]
            retired = self.epoch and feed.epoch[2] <= self.epoch[2]
            if not batch["gap"] or changed_clock or retired:
                raise ValueError("Expected a new catalog in the same clock domain")
            self.epoch = feed.epoch
        if batch["gap"] or self.sequence is None or seq != self.sequence + 1:
            self.invalidate()
        self.sequence = seq
        if value is None:
            self.invalidate()
            return "hold"
        anchor = feed.tick
        poll = utc - (mono - anchor)
        if self.anchor == anchor:
            # The UTC projection can jitter slightly for an identical poll.
            if abs(poll - self.poll) > SECOND // 2:
                self.invalidate()
            return self.inspect(now_us)
        if (poll % SECOND or (self.anchor is not None
                              and (anchor < self.anchor or poll <= self.poll))):
            self.invalidate()
            return "hold"
        # The clock allowance applies to age at delivery. Continuity requires
        # consecutive publisher ticks, as in T2's thermal::Shadow.
        if self.poll is not None and poll - self.poll > feed.period_us:
            self.invalidate()
        self.anchor, self.poll = anchor, poll
        # A prompt read of an old poll still fails. A repeated poll above
        # keeps its original silence deadline without counting as an advance.
        if now_us - anchor >= min(feed.period_us + SECOND, feed.expiry_us):
            self.invalidate()
            return "hold"
        if self.deadline is not None:
            self.advances += 1
        self.deadline = anchor + feed.expiry_us
        return self.inspect(now_us)
