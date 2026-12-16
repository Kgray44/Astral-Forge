"""Short, real WebView2 observations on a disposable GitHub runner only."""

import json
import os
from pathlib import Path
import sys
import time

import psutil
import win32api
import win32con
import win32gui
import win32process

from emberwild_titles import fields as parse_fields, read_title, renderer
from hosted_cost import suspend, window_title
from machine_lease import qualification_lease
from native_check import environment, enrolled_process, finish, observe_cost


def run():
    if (
        os.environ.get("GITHUB_ACTIONS") != "true"
        or os.environ.get("ASTRAL_RUNNER_KIND") != "github-hosted"
    ):
        raise RuntimeError("Requires a disposable hosted Windows runner")
    battery = psutil.sensors_battery()
    hardware = dict(
        windows_build=sys.getwindowsversion().build,
        python=sys.version.split()[0],
        logical_processors=psutil.cpu_count(),
        ram_mib=psutil.virtual_memory().total // 1048576,
        primary_logical_px=[win32api.GetSystemMetrics(i) for i in (0, 1)],
        plugged_in=battery.power_plugged if battery else None,
    )
    print("Hosted environment", json.dumps(hardware, allow_nan=False), flush=True)
    folder = Path(os.environ["RUNNER_TEMP"]) / "af-emberwild"
    folder.mkdir()
    env = environment()
    env.update(
        AF_EMBERWILD_OUTPUT="1",
        AF_SMOKE_MEMORY="1",
        WEBVIEW2_USER_DATA_FOLDER=str(folder / "webview"),
    )
    started = time.monotonic()
    app = enrolled_process([Path("native/target/debug/astral-forge.exe")], env)

    def check():
        if app.poll() is not None or time.monotonic() - started > 210:
            raise InterruptedError("Hosted time limit or desktop stopped")

    def stage(label, count, alternate=None):
        expected = [(label, count)] if alternate is None else [(label, count), alternate]
        deadline = time.monotonic() + 48
        while time.monotonic() < deadline:
            check()
            hits = []

            def visit(hwnd, _):
                if win32process.GetWindowThreadProcessId(hwnd)[1] == app.pid:
                    title = read_title(hwnd)
                    if title.startswith("AF test "):
                        hits.append((hwnd, title))

            win32gui.EnumWindows(visit, None)
            if any(title.startswith("AF test failed EW ") for _, title in hits):
                raise RuntimeError(f"Hosted smoke failed while awaiting {label}")
            if len(hits) > 1:
                raise RuntimeError("Ambiguous hosted smoke window")
            for hwnd, title in hits:
                for request, length in expected:
                    values = parse_fields(title, request, length)
                    if values is not None:
                        if (win32process.GetWindowThreadProcessId(hwnd)[1] != app.pid
                                or read_title(hwnd) != title):
                            raise RuntimeError(f"Hosted window changed during {request}")
                        return hwnd, title, values
            time.sleep(0.05)
        raise RuntimeError("Unconfirmed stage " + label)

    def sample(name, hwnd, title, minimized=False):
        def verify():
            check()
            if window_title(app, hwnd, minimized=minimized) != title:
                raise InterruptedError("Hosted view changed during sample")

        time.sleep(1)
        row = observe_cost(name, 6, verify, app)
        if not minimized:
            _, _, width, height = win32gui.GetClientRect(hwnd)
            row["client_px"] = [width, height]
        if row["cpu"] is None:
            print("CPU unavailable for changing process tree", name, flush=True)
        return row

    def receipt(row):
        print("Hosted Emberwild", json.dumps(row, allow_nan=False), flush=True)

    try:
        hwnd, title, fields = stage("EW policy", 2, ("EW automatic", 1))
        if title.startswith("AF test EW automatic "):
            row = sample("automatic Folio", hwnd, title)
            row.update(arm=-1, setup_ms=int(fields[0]), software_detected=True)
            receipt(row)
            _, _, fields = stage("EW policy", 2)
        policy, entry = fields
        assert policy in ("emulated", "native")
        print("Hosted motion policy and entry ms", policy, int(entry), flush=True)
        arm = 0
        interruptions = 0
        for sequence in (
            ("Eco", "Balanced", "Immersive", "Showcase"),
            ("Showcase", "Immersive", "Balanced", "Eco"),
            ("Immersive", "Eco", "Balanced", "Showcase", "Gaming"),
        ):
            for profile in sequence:
                arm += 1
                hwnd, title, values = stage(f"EW {arm} {profile}", 2)
                kind, setup = renderer(values, profile)
                # Keep on-demand Gaming separate from a failed 3D context.
                row = sample(profile if kind != "folio" else kind, hwnd, title)
                _, _, fields = stage(f"EW draw {arm}", 8)
                draws, p95, acquisition, software, unavailable, checks, age_max, transit_max = fields
                assert 0 < int(checks) <= 25
                assert 0 <= int(age_max) <= 999999 and 0 <= int(transit_max) <= 999999
                interruptions += int(unavailable)
                if int(unavailable):
                    _, _, (state, offset, age, transit, spacing) = stage(f"EW miss {arm}", 5)
                    assert state in (
                        "Stale", "Disconnected", "Waiting", "Paused",
                        "Dormant", "Incompatible", "Unknown",
                    )
                    row["first_miss"] = dict(
                        state=state,
                        offset_ms=int(offset),
                        displayed_age_ms=int(age),
                        last_snapshot_transit_ms=int(transit),
                        check_interval_ms=int(spacing),
                    )
                row.update(
                    arm=arm,
                    requested=profile,
                    renderer=kind,
                    software_detected=software == "sw",
                    nonlive_checks=int(unavailable),
                    timing_checks=int(checks),
                    max_displayed_age_ms=int(age_max),
                    max_snapshot_transit_ms=int(transit_max),
                    setup_ms=int(setup),
                    draws_6s=int(draws) if kind != "folio" else None,
                    draw_p95_ms=None if p95 == "na" else float(p95),
                    last_acquisition_us=None
                    if acquisition == "na"
                    else int(acquisition),
                )
                receipt(row)
                if arm == 2:
                    main, _, _ = stage("9 minimized", 0)
                    title, elapsed = suspend(app, main, 9)
                    row = sample("minimized", main, title, minimized=True)
                    row.update(suspension_ms=1000 * elapsed, prior_renderer=kind)
                    receipt(row)
                    win32gui.ShowWindow(main, win32con.SW_RESTORE)
            _, _, (leave, back) = stage(f"EW switch {arm}", 2)
            print(
                "Hosted switch ms to Astral and back", int(leave), int(back), flush=True
            )
        _, _, fields = stage("EW series", 10)
        proof_keys = (
            "compared", "marked", "initial", "new_generation", "irregular_interval",
            "clock_discontinuity", "no_predecessor", "unknown", "unavailable", "max_interval_ms",
        )
        proof = dict(zip(proof_keys, map(int, fields), strict=True))
        print("Hosted Core cross-check", json.dumps(proof), flush=True)
        _, _, fields = stage("EW counts", 5)
        saved, dropped, faults, points, gaps = map(int, fields)
        print(
            "Hosted Echo saved dropped faults, contiguous Core records, gap markers",
            saved,
            dropped,
            faults,
            points,
            gaps,
            flush=True,
        )
        assert saved >= points > 0 and dropped == faults == 0
        assert proof["compared"] == points and proof["marked"] == gaps
        assert all(0 <= proof[key] <= gaps for key in proof_keys[2:8])
        assert proof["initial"] <= 1 and proof["max_interval_ms"] >= 0
        assert proof["no_predecessor"] == proof["unknown"] == proof["unavailable"] == 0
        assert not interruptions, (
            f"Non-live status on {interruptions} quarter-second checks"
        )
    finally:
        finish(app)


if __name__ == "__main__":
    with qualification_lease():
        run()
