import { cadenceLabel } from "./stream.ts";
import { useState } from "react";
import { EtwDiagnostic } from "./EtwDiagnostic";
import { invoke } from "@tauri-apps/api/core";
import type { Selection } from "../contract.ts";
import { type Session, useBeat } from "./session.ts";

const profiles = [
  "Dormant",
  "Passive",
  "Standard",
  "Engineering",
  "Gaming",
  "Benchmark",
  "DeepTrace",
  "Microarchitecture",
  "Forensic",
  "Custom",
  "Graphics",
  "Windows",
];
export function Observation({ session }: { session: Session }) {
  const b = useBeat(session),
    snap = b.snapshot,
    current = snap?.observation;
  const [choice, choose] = useState<Selection>();
  const [error, say] = useState("");
  const [busy, lock] = useState(false);
  if (!b.live || !current || !snap?.policy)
    return <p>Observation settings require the native collector.</p>;
  const v = choice ?? current,
    policy = snap.policy;
  const providers = session.stream.providers;
  const rotating = providers.filter(p => p.health?.diagnostics.rotation_pages != null);
  async function apply(selection: Selection) {
    lock(true);
    try {
      await invoke("observation", { selection });
      choose(undefined);
      say("");
    } catch {
      say("Policy unavailable. Your previous settings remain in effect.");
    } finally {
      lock(false);
    }
  }
  async function read(source: string) {
    lock(true);
    try {
      const n = await invoke<number>("sample_once", { source });
      say(
        source +
          " · " +
          n +
          " signals received. Another read is available in 30 seconds.",
      );
      await session.pull();
    } catch (e) {
      say(
        source +
          " · " +
          (e === "Exhausted" ? "Wait 30 seconds before retrying." : String(e)),
      );
    } finally {
      lock(false);
    }
  }
  return (
    <div className="split observation">
      <div>
        <label>Observation · version {v.version}</label>
        <h2>{current.profile.replace("DeepTrace", "Deep Trace")}</h2>
        <div className="row">
          <select
            aria-label="Observation profile"
            value={v.profile}
            onChange={(e) => choose({ ...v, profile: e.target.value })}
          >
            {profiles.map((p) => (
              <option value={p} key={p}>
                {p.replace("DeepTrace", "Deep Trace")}
              </option>
            ))}
          </select>
          <button disabled={busy || !choice} onClick={() => apply(v)}>
            Apply profile
          </button>
        </div>
        {v.profile === "Custom" && (
          <div className="row">
            <label>
              Core interval{" "}
              <select
                value={v.custom_seconds}
                onChange={(e) =>
                  choose({ ...v, custom_seconds: Number(e.target.value) })
                }
              >
                {[1, 2, 3, 5, 10].map((n) => (
                  <option value={n} key={n}>
                    {n} s
                  </option>
                ))}
              </select>
            </label>
            <label>
              <input
                type="checkbox"
                checked={v.sensors}
                onChange={(e) => choose({ ...v, sensors: e.target.checked })}
              />{" "}
              Add battery details and enable display snapshots
            </label>
          </div>
        )}
        {v.profile === "Windows" && <p>Rotate through bounded Windows snapshots of processes,
          threads, displays, audio and events. Local history can include app and device names.
          Coverage depends on limits and permissions. Apply Standard to stop.</p>}
        {v.profile === "Graphics" ? (
          <p>DXCore reads the busiest observed engine on each GPU every two seconds.
            With all display adapters awake, Graphics checks NVIDIA power and supported temperature at most once every five seconds.
            Other sensor tools can prevent this read. No administrator prompt is required.
            Driver temperature and capacity can take over a minute. Partial coverage
            may understate usage. This can increase power consumption. Apply Standard to stop.</p>
        ) : <label>
          <input
            type="checkbox"
            checked={v.adaptive}
            onChange={(e) => choose({ ...v, adaptive: e.target.checked })}
          />{" "}
          Slow optional reads during light CPU use
        </label>}
        <p>
          Changes apply until exit and start a new observation run. The tray
          pause takes priority. Profiles never authorize tuning, tracing or
          physical tests.
        </p>
        {current.profile !== "Windows" && policy.sources.some((s) =>
          ["Audio", "Events", "Display"].includes(s),
        ) && (
          <>
            <label>Read once · 30 s minimum interval per source</label>
            <div className="row">
              {policy.sources
                .filter((s) => ["Audio", "Events", "Display"].includes(s))
                .map((s) => (
                  <button
                    key={s}
                    disabled={busy || snap.paused || !!choice}
                    onClick={() => read(s)}
                  >
                    Read {s.toLowerCase()}
                  </button>
                ))}
            </div>
          </>
        )}
        <p role="status">{error}</p>
        {!policy.diagnostics.includes("ETW") && (
          <p>For a short Windows diagnostic, choose Deep Trace and apply the profile.
            You can request Windows approval for a single capture there.
            GPU usage is available separately under Graphics.</p>
        )}
        {policy.diagnostics.includes("ETW") && (
          <EtwDiagnostic disabled={busy || snap.paused || !!choice} />
        )}
        <label>Active policy</label>
        <p>
          {policy.core_seconds
            ? "Core every " +
              policy.core_seconds +
              " s · up to " +
              policy.series.toLocaleString() +
              " series"
            : "Collection suspended"}
        </p>
        <p>
          {policy.retention}{" "}
          {policy.flush > 0 &&
            "· " +
              snap.days +
              " days · " +
              snap.mib +
              " MiB · flush within " +
              policy.flush +
              " s"}
        </p>
        <p>
          {policy.diagnostics.length
            ? "Eligible for separate admission · " +
              policy.diagnostics.join(", ")
            : "No diagnostic sessions permitted"}
        </p>
        <p>
          {snap.storage} · {snap.saved} batches saved
          {!snap.losses && " · " + snap.dropped + " dropped"}
        </p>
        {snap.losses && (
          <>
            <label>Since startup</label>
            <p>
              {snap.losses.failed_ticks} failed collection cycles
              <br />
              Unsaved batches · {snap.losses.queue_full} queue full ·{" "}
              {snap.losses.writer_closed} writer offline ·{" "}
              {snap.losses.append_failed} write rejected
            </p>
          </>
        )}
        <label>Current subscription</label>
        <p>
          {session.stream.missedBatches} live batches missed
          <br />
          Scheduler · {session.stream.skipped} periods skipped ·{" "}
          {session.stream.dropped} readings dropped
        </p>
      </div>
      <div>
        <label>Provider lifecycle</label>
        <p>{providers.filter(p => p.status === "Active").length} active providers
          {" · "}{providers.reduce((sum,p) => sum + p.metrics,0).toLocaleString()} registered signals.
          Catalog shows individual readings and their quality.</p>
        {rotating.length > 0 && <p>
          {rotating.length} rotating groups · {rotating.reduce((sum,p) =>
            sum + (p.health?.diagnostics.selected ?? 0), 0)} selected across the latest pages.
          Catalog shows the latest page of each group. A pass can cover many pages. Earlier pages age out of the live view.
        </p>}
        {session.error && <p role="alert">{session.error}</p>}
        {session.stream.providers.map((p) => (
          <div className="provider-state" key={p.provider}>
            <strong>{p.provider}</strong>
            <small className={p.status === "Active" ? "ok" : ""}>
              {p.status}
              {p.retry_ms != null
                ? " · retry in " + Math.ceil(p.retry_ms / 1000) + " s"
                : ""}
            </small>
            <small>
              {p.dependency}
              {p.metrics ? " · " + p.metrics + " signals" : ""}
            </small>
            {p.policy_us != null && <small>{cadenceLabel(p)}</small>}
          </div>
        ))}
      </div>
    </div>
  );
}
