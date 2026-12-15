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
        if (batch["provider"] != PROVIDER or not epoch[0] or not epoch[1]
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
        if sample["quality"] != "Good" or sample["value"] is None:
            return None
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
