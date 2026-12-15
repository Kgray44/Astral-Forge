"""Receipt producer for a trusted controller. No launcher or admission authority."""

from contextlib import contextmanager
from copy import deepcopy
import json
import os
import re
import uuid

import graphics as g


def _require(ok):
    if not ok:
        raise ValueError("Invalid pacing evidence")


def _ticks(values):
    return all(type(t) is int and 0 < t < 2**64 for t in values)


def _clear(folder):
    for name in ("excluded.json", "incomplete.json"):
        _require(not (folder / name).exists())


def _write(path, data, limit=65536):
    _require(len(json.dumps(data, allow_nan=False, indent=2)) <= limit)
    g.write(path, data)
    return g.digest(path, limit)


def _source(events, meta):
    _require(g.digest(events) == meta["sha256"])
    with events.open("rb") as stream:
        catalog = json.loads(stream.readline(65536))["body"]
    kinds = {
        item["verification"]
        for item in catalog["metrics"]
        if item["state"] == "Available"
    }
    _require(kinds in ({"Synthetic"}, {"Observed"}))
    return kinds.pop()


class _Pair:
    def __init__(self, study, session, final_check):
        self.study = study
        self.root = study.root
        self.session = session
        self.final_check = final_check
        self.arms = []
        self.busy = None

    def arm(self, *, phase, pid, creation_ticks, chain, package_sha256, setup_sha256,
            window_qpc, scene_qpc, scene_source, admitted, isolated, foreground,
            cleanup_verified, presenting_owner_verified):
        """Bind independent controller evidence to the just-closed capture."""
        pending = g._owner.pending
        i = len(self.arms)
        _require(len(pending) == i + 1 and i < 2 and g._owner.root == self.root)
        run, meta = next(reversed(pending.items()))
        _require(meta["complete"] is True and meta["run"] == run)
        _require(type(phase) is int and phase == self.study.order[i])
        _require(pid == meta["pid"] and creation_ticks == meta["creationTicks"])
        _require(all(value is True for value in (
            admitted, isolated, foreground, cleanup_verified, presenting_owner_verified
        )))
        _require(all(re.fullmatch("[0-9a-f]{64}", d) for d in (package_sha256, setup_sha256)))
        _require(isinstance(chain, str) and 0 < len(chain) <= 128)
        _require(scene_source in ("renderer-submission", "synthetic-submission"))
        _require(len(window_qpc) == 5 and _ticks(window_qpc))
        pre, ready, start, end, clean = window_qpc
        hz = meta["qpcHz"]
        _require(_ticks([hz]) and pre < ready < start < end < clean)
        _require(start - ready >= 10 * hz and end - start == 20 * hz)
        _require(2 <= len(scene_qpc) <= 32768 and _ticks(scene_qpc))
        _require(all(x < y for x, y in zip(scene_qpc, scene_qpc[1:])))
        _require(ready <= scene_qpc[0] <= start and end <= scene_qpc[-1] <= clean)
        _require(any(start <= t < start + hz for t in scene_qpc))
        _require(any(end - hz <= t < end for t in scene_qpc))
        self.arms.append((scene_source, dict(
            run=run, phase=phase, session=self.session, pid=pid, creationTicks=creation_ticks,
            chain=chain, packageSha256=package_sha256, setupSha256=setup_sha256,
            windowQpc=list(window_qpc), sceneQpc=list(scene_qpc), admitted=admitted,
            isolated=isolated, foreground=foreground, cleanupVerified=cleanup_verified,
            presentingOwnerVerified=presenting_owner_verified,
        )))

    def check(self):
        # Mandatory final owner / interference check inside the lease, after teardown.
        result = self.final_check()
        _require(result["cleanupVerified"] is True and len(self.arms) == 2)
        self.busy = deepcopy(result["busyQpc"])

    def publish(self, pending):
        # Called only by qualification_slot after successful outer release.
        _require(not g._owner.active and len(pending) == len(self.arms) == 2)
        _clear(self.root)
        study = self.study
        first = self.arms[0][1]["windowQpc"][0]
        last = self.arms[1][1]["windowQpc"][-1]
        for source, arm in self.arms:
            run = arm["run"]
            meta = pending[run]
            directory = self.root / run
            _clear(directory)
            _require("production" not in meta and "surfaceSha256" not in meta)
            _require(not (directory / "surface.json").exists())
            _require(meta["traceReleased"] is True and meta["consoleExitCode"] == 0)
            _require(meta["environment"].get("ac") is True)
            observed = meta["sessionObservation"]
            _require(observed["ownObserved"] is True and observed["conflict"] is False)
            _require(observed.get("otherPresentMon") is False)
            cfg = meta["conditions"]
            _require(cfg["v2"] is True and cfg["seconds"] == 22)
            _require(cfg["display"] is not None and cfg["refreshHz"] and cfg["uiIntervalMs"])
            kind = _source(directory / "events.jsonl", meta)
            _require(source == {"Synthetic": "synthetic-submission",
                                "Observed": "renderer-submission"}[kind])
            context = (kind, meta["boot"], meta["qpcHz"], meta["readerSha256"],
                       meta["environment"], cfg, arm["setupSha256"])
            if study.context is None:
                study.context = deepcopy(context)
            _require(context == study.context)
            role = (arm["packageSha256"], meta["application"])
            _require(study.roles.setdefault(arm["phase"], role) == role)
            task = (arm["pid"], arm["creationTicks"])
            _require(task not in study.tasks)
            study.tasks.add(task)
            _require(arm["windowQpc"][0] >= study.last_cleanup)
            study.last_cleanup = arm["windowQpc"][-1]
        _require(study.roles[0][0] != study.roles[1][0])
        _require(last - first <= 170 * study.context[2])
        study.spans.append((first, last))
        study.check_busy(self.busy)
        links = []
        for _, arm in self.arms:
            run = arm["run"]
            folder = self.root / run
            manifest = dict(pending[run], sequenceRuns=[run])
            digest = _write(folder / "complete.json", manifest)
            arm["manifestSha256"] = digest
            link = _write(folder / "arm.json", arm, 1 << 20)
            links.append(dict(run=run, sha256=link))
        for _, arm in self.arms:
            run = arm["run"]
            _write(self.root / run / "sequence.json", {run: arm["manifestSha256"]})
        study.pairs.append(dict(session=self.session, complete=True,
                                cleanupVerified=True, busyQpc=self.busy, arms=links))


class Study:
    """One in-memory study. A failed pair permanently closes this producer."""

    def __init__(self):
        self.root = g.CAPTURES / ("pacing-" + uuid.uuid4().hex)
        self.pairs = []
        self.spans = []
        self.roles = {}
        self.tasks = set()
        self.context = None
        self.last_cleanup = 0
        self.closed = False

    @property
    def order(self):
        return ((0, 1), (1, 0), (0, 1))[len(self.pairs)]

    def check_busy(self, intervals):
        _require(isinstance(intervals, list) and len(intervals) <= 256)
        for busy in [intervals] + [p["busyQpc"] for p in self.pairs]:
            for lo, hi in busy:
                _require(_ticks([lo, hi]) and lo < hi)
                _require(all(hi <= a or lo >= b for a, b in self.spans))

    @contextmanager
    def pair(self, session, *, final_check):
        _require(not self.closed and len(self.pairs) < 3)
        self.closed = True
        _require(re.fullmatch("[0-9a-f]{32}", session) and callable(final_check))
        _require(all(p["session"] != session for p in self.pairs))
        pair = _Pair(self, session, final_check)
        count = len(self.pairs)
        with g.qualification_slot(expected=2, final_check=pair.check, _pacing=pair):
            yield pair.arm
        _require(len(self.pairs) == count + 1)
        self.closed = False

    def finish(self, *, late_busy_qpc):
        """Publish once, after the controller's last interference review."""
        _require(not self.closed and len(self.pairs) == 3)
        self.closed = True
        self.check_busy(late_busy_qpc)
        self.pairs[-1]["busyQpc"].extend(deepcopy(late_busy_qpc))
        _clear(self.root)
        for pair in self.pairs:
            for link in pair["arms"]:
                directory = self.root / link["run"]
                _clear(directory)
                _require(g.digest(directory / "arm.json", 1 << 20) == link["sha256"])
        marker = self.root / "pacing.json"
        # The Rust reader recognizes only pacing.json. Even a late fsync failure
        # must leave an unrecognized staging name. Windows rename refuses replacement.
        staged = self.root / "pacing.pending"
        _write(staged, dict(version=1, synthetic=self.context[0] == "Synthetic", pairs=self.pairs))
        _clear(self.root)
        _require(not os.path.lexists(marker))
        staged.rename(marker)
        return marker
