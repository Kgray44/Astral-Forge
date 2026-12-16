import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ShieldCheck, Square } from "lucide-react";

const profiles = {
  Lifecycle: "Process and thread starts and stops",
  Disk: "Disk reads and writes",
  File: "File activity without paths",
  Network: "TCP and UDP activity without addresses",
  Scheduling: "Thread switches and ready events",
  Interrupts: "Interrupt and deferred procedure calls",
  Faults: "Page faults, including hard faults, with paging reads and process and thread context.",
  FrameContext: "Scheduling, disk and interrupts without PresentMon",
  DiskRequests: "Disk request initiation and completion",
};
type Profile = keyof typeof profiles;
type ApprovalRoute = "Auto" | "WindowsOnce";
type Result = {
  outcome: string;
  failure: {
    stage: string;
    fault: string;
    windows_code: number | null;
    worker_exit: number | null;
  } | null;
  report: null | {
    profile: Profile;
    active_us: number | null;
    counts: Record<string, number>;
    diagnostics: Record<string, number>;
    loss: Record<string, number | boolean> | null;
    privilege_before: string | null;
    temporary_enable: boolean;
    restored: boolean;
    session_clear: boolean;
    limit_reached: boolean;
  };
};
const messages: Record<string, string> = {
  Observed: "Requested events observed",
  MissingEvents: "Capture ended without all requested event families",
  Incomplete: "Capture incomplete. Review limits and loss below.",
  Denied: "Access denied. No Windows settings were changed.",
  Conflict: "Another session has priority",
  Cancelled: "Diagnostic cancelled",
  Timeout: "Diagnostic timed out",
  CleanupUnconfirmed: "Cleanup unconfirmed. Check session ownership before retrying.",
  Exhausted: "Resource budget unavailable",
  Disconnected: "Worker disconnected. Check session cleanup.",
  Failed: "Diagnostic failed. Review session ownership before retrying.",
};

export function EtwDiagnostic({ disabled }: { disabled: boolean }) {
  const [profile, select] = useState<Profile>("Lifecycle");
  const [running, setRunning] = useState(false);
  const [status, setStatus] = useState("");
  const [result, setResult] = useState<Result>();
  const active = useRef(false);
  const blocked = disabled || result?.outcome === "CleanupUnconfirmed";
  async function stop() {
    if (!active.current) return;
    setStatus("Stopping… Dismiss any open consent prompt.");
    try {
      await invoke("etw_stop");
    } catch {
      setStatus("Stop request unconfirmed. The worker has a fixed deadline.");
    }
  }
  useEffect(() => () => {
    if (active.current) void invoke("etw_stop").catch(() => {});
  }, []);

  async function run(route: ApprovalRoute) {
    if (active.current || blocked) return;
    active.current = true;
    setRunning(true);
    setResult(undefined);
    setStatus(route === "WindowsOnce"
      ? "Review the diagnostic, then respond to the Windows prompt…"
      : "Waiting for approval or a capture of up to two seconds…");
    try {
      const data = await invoke<Result>("etw_once", { profile, route });
      setResult(data);
      const key = data.outcome === "NoReport" ? data.failure?.fault ?? "Failed" : data.outcome;
      setStatus(messages[key] ?? "Diagnostic unavailable. Check the stage below.");
    } catch (e) {
      setStatus(messages[String(e)] ?? "Diagnostic unavailable. Check collector health.");
    } finally {
      active.current = false;
      setRunning(false);
    }
  }
  const report = result?.report;
  return (
    <section className="etw-review" aria-label="Windows event tracing">
      <h3><ShieldCheck size={18} /> Windows diagnostic</h3>
      <p>Collect event counts and status for up to two seconds. By default,
        Astral Forge uses the installed diagnostics service when available.
        Otherwise Windows asks for administrator approval.</p>
      <div className="row">
        <select aria-label="ETW profile" disabled={running || blocked}
          value={profile} onChange={(e) => {
            select(e.target.value as Profile);
            setResult(undefined);
            setStatus("");
          }}>
          {Object.keys(profiles).map((p) => <option key={p}>{p}</option>)}
        </select>
        {running ? (
          <button className="etw-stop" onClick={stop}><Square size={12} /> Stop diagnostic</button>
        ) : (
          <>
            <button type="button" disabled={blocked}
              onClick={() => run("Auto")}>Review and run…</button>
            <button type="button" disabled={blocked} aria-describedby="etw-windows-once"
              onClick={() => run("WindowsOnce")}>
              <ShieldCheck size={14} aria-hidden="true" /> Request Windows approval once…
            </button>
          </>
        )}
      </div>
      <p>{profiles[profile]}</p>
      {profile === "Faults" && (
        <p>Windows approval once uses a maximum of 100 ms of active tracing and excludes
          virtual allocation and free events. Review and run may use an older installed
          service that includes those events for up to two seconds.</p>
      )}
      <p id="etw-windows-once">Choose Windows approval to use UAC for this capture
        even when the service is installed. Only the diagnostic worker runs
        as administrator.</p>
      <strong role="status">{status}</strong>
      {result?.failure && (
        <p>Stopped at {result.failure.stage} · {result.failure.fault}
          {result.failure.windows_code != null && ` · Windows code ${result.failure.windows_code}`}
          {result.failure.worker_exit != null && ` · Worker exit ${result.failure.worker_exit}`}
        </p>
      )}
      {report && (
        <div>
          <p>{report.profile} · {report.active_us == null ? "No active interval" :
            Math.round(report.active_us / 1000) + " ms active"} · {Object.values(report.counts)
            .reduce((a, n) => a + n, 0).toLocaleString()} {
            report.diagnostics["aggregate.decoded"] != null ? "decoded events counted" : "retained events"}</p>
          {report.profile === "Faults" && (
            <p>{report.diagnostics["faults.page_faults_only.window_us"] === 100_000 &&
              report.diagnostics["faults.window_us"] == null
              ? "Page fault diagnostic only. Virtual allocation and free events were outside the requested scope."
              : "Page fault scope unconfirmed or from an earlier worker. This result cannot verify the full profile."}</p>
          )}
          {(report.diagnostics["faults.overrun_us"] ?? 0) > 0 && (
            <p>Active time exceeded the 100 ms ceiling by {report.diagnostics["faults.overrun_us"]} µs.</p>
          )}
          {report.diagnostics["aggregate.target_stop"] === 1 && (
            <p>Capture ended early after 2,048 decoded events and delivery of all requested families.</p>
          )}
          {(report.diagnostics["duration.overrun_us"] ?? 0) > 0 && (
            <p>Active time exceeded the request by {report.diagnostics["duration.overrun_us"]} µs.</p>
          )}
          <p>{report.session_clear ? "Session check clear" : "Session check unresolved"} · {
            !report.restored ? "Privilege restoration unconfirmed" :
            report.temporary_enable ? "Profiling privilege restored" : "No privilege adjustment"}</p>
          <details>
            <summary>Event counts and Windows results</summary>
            <dl>
              {Object.entries({ ...report.counts, ...report.diagnostics, ...report.loss,
                "Limit reached": report.limit_reached,
                "Profiling privilege at start": report.privilege_before ?? "Unknown" })
                .map(([name, value]) => <div key={name}>
                  <dt>{name}</dt><dd>{String(value)}</dd>
                </div>)}
            </dl>
          </details>
        </div>
      )}
    </section>
  );
}
