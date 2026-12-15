"""Attended T5 monitor. Only a positive activation signal selects running limits."""

from dataclasses import dataclass


@dataclass
class CaptureWindow:
    next_index: int = 1
    checked: bool = False
    passive: bool = True
    started: float | None = None

    def running(self, now):
        if self.started is not None and not 0 <= now - self.started < 2:
            self.started = None
        return self.started is not None

    def advance(self, action, index, now):
        self.passive = False
        previous = self.started
        self.started = None  # every end, malformed or out-of-order message is strict
        if index != self.next_index or not 1 <= index <= 9:
            raise InterruptedError("profile order")
        if action == "check" and not self.checked and previous is None:
            self.checked = True
        elif action == "active" and self.checked and previous is None:
            self.started = now
            self.checked = False
        elif action == "end":
            self.checked = False
            self.passive = True
            self.next_index += 1
        else:
            raise InterruptedError("unexpected trace transition")

    def waitable(self, reason):
        # During a prompt, a reversible condition holds dispatch until
        # the separate strict post-consent check. Never wait in a capture.
        return self.passive and not self.checked and self.started is None and reason in (
            "thermal hold", "power hold", "contention"
        )

    def observe(self, lab, data, now, *, profiles=()):
        # Always run the shared manual stop, WHEA, reserve, power, hardware
        # and stale-input checks. Interactive approval is expected here.
        watch = lab.watch(data, False)
        if watch not in (None, "interactive", "thermal hold", "power hold", "contention"):
            raise InterruptedError(watch)
        # Bind to the entire fixed request. A batch containing Faults keeps
        # the ordinary start policy. Never alter the observation passed to watch.
        if profiles == ("Faults",):
            return lab.faults_admission(data, self.running(now))
        return lab.admission(data, self.running(now))
