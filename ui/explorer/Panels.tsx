import { useEffect, useMemo, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  comparableTapes,
  frameRecording,
  readSequence,
  type FrameSequence,
} from "./frames.ts";
import { AlertTriangle, ArrowUpRight } from "lucide-react";
import {
  Book,
  good,
  pretty,
  time,
  summary,
  sourceOf,
  type Trial,
  type Series,
} from "./model.ts";
import { self } from "./performance.ts";
import { Session, sources, useBeat } from "./session.ts";
import { readRecording, compareTrials } from "./recordings.ts";

type Panel = { session: Session; open: (key: string) => void };
export function Providers({ session, open }: Panel) {
  const b = useBeat(session);
  const groups = useMemo(() => sources(b), [b, b.catalog]);
  const [selected, pick] = useState("");
  const [page, go] = useState(0);
  const names = [...groups.keys()],
    name = groups.has(selected) ? selected : names[0];
  const group = groups.get(name) ?? [],
    info = b.providers.get(name);
  const [periods, change] = useState(new Map(b.periods));
  const counts = new Map<string, number>();
  for (const s of group) {
    const q = session.read(s).quality;
    counts.set(q, (counts.get(q) ?? 0) + 1);
  }
  return (
    <div className="split">
      <div>
        <label>Provider directory · {names.length}</label>
        {names.slice(page * 24, page * 24 + 24).map((key) => (
          <button
            className="entry"
            key={key}
            onClick={() => pick(key)}
            aria-pressed={name === key}
          >
            {key}
            <small>{groups.get(key)!.length} signals</small>
          </button>
        ))}
        <Pager {...{ page, go }} count={names.length} />
      </div>
      <div>
        <h2>{name ?? "Awaiting discovery"}</h2>
        <p>
          {info
            ? "Version " +
              info.version +
              " · generation " +
              info.generation +
              " · " +
              info.modes.join(", ")
            : "Phase 1 source group · availability inferred from observations"}
        </p>
        <p>
          {info?.health
            ? "Health · " +
              info.health.state +
              " · " +
              (info.health.last_fault ?? "No reported fault")
            : "No independent health report"}
        </p>
        <div className="row">
          {[...counts].map(([q, n]) => (
            <small key={q} className={good(q) ? "ok" : "warn"}>
              {n} {q}
            </small>
          ))}
        </div>
        {info && (
          <details>
            <summary>Dependencies, privileges and diagnostics</summary>
            <pre>{JSON.stringify(info, null, 2)}</pre>
          </details>
        )}
        {b.live && name && (
          <>
            <label>Provider configuration</label>
            <div className="row">
              <select
                aria-label="Dashboard sampling"
                value={periods.get(name) ?? 0}
                onChange={(e) => {
                  const next = new Map(b.periods);
                  next.set(name, Number(e.target.value));
                  b.periods = next;
                  change(next);
                }}
              >
                <option value={0}>Every observed sample</option>
                {[2, 5, 10].map((v) => (
                  <option key={v} value={v}>
                    Every {v} seconds
                  </option>
                ))}
              </select>
            </div>
            <p>
              Controls trace sampling for this source in Explorer. The latest
              value stays current. Save a dashboard to keep this setting. Native
              acquisition stays under Sentinel control.
            </p>
          </>
        )}
        <label>Capability details</label>
        <Directory key={name} {...{ group, session, open }} />
      </div>
    </div>
  );
}
function Pager({
  page,
  go,
  count,
}: {
  page: number;
  go: (i: number) => void;
  count: number;
}) {
  return count > 24 ? (
    <div className="row">
      <button disabled={!page} onClick={() => go(page - 1)}>
        Previous
      </button>
      <small>
        {page + 1} / {Math.ceil(count / 24)}
      </small>
      <button disabled={(page + 1) * 24 >= count} onClick={() => go(page + 1)}>
        Next
      </button>
    </div>
  ) : null;
}
function Directory({ group, session, open }: Panel & { group: Series[] }) {
  const [page, go] = useState(0);
  return (
    <>
      {group.slice(page * 24, page * 24 + 24).map((s) => (
        <button className="entry" key={s.key} onClick={() => open(s.key)}>
          {s.name}
          <small>
            {s.state} · {session.read(s).quality}
          </small>
        </button>
      ))}
      <Pager {...{ page, go }} count={group.length} />
    </>
  );
}
export function Timeline({ session, open }: Panel) {
  const b = useBeat(session);
  const [page, go] = useState(0);
  const findings = [...b.channels.values()].filter(
    (s) => !good(session.read(s).quality) && s.provider !== self,
  );
  const events = [...b.events].reverse().sort((a, c) => c.us - a.us);
  return (
    <div className="split">
      <div>
        <label>
          <AlertTriangle />
          Findings · {findings.length}
        </label>
        <p>
          Latest exceptions by source. Missing values are excluded from plots.
        </p>
        {session.error && b.live && <p role="alert">{session.error}</p>}
        {findings.slice(page * 24, page * 24 + 24).map((s) => (
          <button key={s.key} className="entry" onClick={() => open(s.key)}>
            <span>
              {s.name}
              <small>{sourceOf(s)}</small>
            </span>
            <span className="warn">{session.read(s).quality}</span>
          </button>
        ))}
        <Pager {...{ page, go }} count={findings.length} />
      </div>
      <div>
        <label>Event timeline · local time</label>
        {b.discarded > 0 && (
          <p>{b.discarded} earlier notices outside the 256-event buffer.</p>
        )}
        {!events.length && <p>No events in this window.</p>}
        {events.map((e, i) => (
          <div className="event" key={i}>
            <small
              title={
                e.us ? new Date(e.us / 1000).toISOString() : "No timestamp"
              }
            >
              {e.us ? time(e.us) : "—"}
            </small>
            <div>
              <strong>{e.title}</strong>
              <p>{e.detail}</p>
            </div>
            {e.key && (
              <button
                aria-label={"Inspect " + e.title}
                onClick={() => open(e.key!)}
              >
                <ArrowUpRight />
              </button>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}
export function Overhead({ session, open }: Panel) {
  const b = useBeat(session),
    snapshot = b.snapshot;
  return (
    <div className="split">
      <div>
        <label>Sentinel · current run</label>
        <dl>
          <dt>Storage</dt>
          <dd>{snapshot?.storage ?? "Waiting"}</dd>
          <dt>Saved</dt>
          <dd>{snapshot?.saved ?? "—"}</dd>
          <dt>Dropped</dt>
          <dd>{snapshot?.dropped ?? "—"}</dd>
          <dt>Faults</dt>
          <dd>{snapshot?.faults ?? "—"}</dd>
          <dt>Catalog</dt>
          <dd>{b.channels.size}</dd>
          <dt>Trace subscriptions</dt>
          <dd>{b.watched.size}</dd>
          <dt>Retained points</dt>
          <dd>
            {[...b.channels.values()].reduce((n, s) => n + s.points.length, 0)}
          </dd>
          <dt>Visual refresh</dt>
          <dd>{session.period} ms</dd>
          <dt>Native interval</dt>
          <dd>{snapshot?.latest?.interval ?? "—"} ms</dd>
        </dl>
        <p>
          Measures this Explorer window while visible. Heap is a browser
          estimate. Frame callbacks do not establish display frame rate.
        </p>
      </div>
      <div>
        <label>Interface · Sentinel v1</label>
        {[...b.channels.values()]
          .filter((s) => s.provider === self)
          .map((s) => (
            <button key={s.key} className="entry" onClick={() => open(s.key)}>
              <span>
                {s.name}
                <small>
                  {
                    (s.raw as { descriptor: { description: string } })
                      .descriptor.description
                  }
                </small>
              </span>
              <strong data-cost={s.id}>
                {s.latest?.number != null
                  ? pretty(s.latest.number) + " " + s.unit
                  : session.read(s).quality}
              </strong>
            </button>
          ))}
        <p>
          Click a measurement to inspect its provenance or pin it. Interaction
          timing appears only in windows with input.
        </p>
      </div>
    </div>
  );
}
function TapeComparison({ files }: { files: Recording[] }) {
  const [page, go] = useState(0);
  const left = files[0].book,
    right = files[1].book;
  const matches = [...left.channels.values()].flatMap((s) => {
    const other = right.channels.get(s.key);
    if (
      !other ||
      s.unit !== other.unit ||
      s.kind !== "Gauge" ||
      other.kind !== s.kind ||
      s.origin !== other.origin ||
      s.source !== other.source
    )
      return [];
    const [a, b] = [s, other].map(
      (x) =>
        x.raw as {
          provider_version: string;
          descriptor: { original_id: string; semantics: string };
          device: unknown;
        },
    );
    if (
      a.provider_version !== b.provider_version ||
      a.descriptor.original_id !== b.descriptor.original_id ||
      a.descriptor.semantics !== b.descriptor.semantics ||
      JSON.stringify(a.device) !== JSON.stringify(b.device)
    )
      return [];
    const base = summary(s.points),
      candidate = summary(other.points);
    return base && candidate ? [{ s, base, candidate }] : [];
  });
  return (
    <>
      <p>
        Gauge means · file 2 minus file 1. Verify workload and machine identity
        before interpreting. {matches.length} compatible series.
      </p>
      <table>
        <thead>
          <tr>
            <th>Gauge</th>
            <th>Base</th>
            <th>Candidate</th>
            <th>Δ</th>
          </tr>
        </thead>
        <tbody>
          {matches
            .slice(page * 24, page * 24 + 24)
            .map(({ s, base, candidate }) => (
              <tr key={s.key}>
                <th>
                  {s.name} · {s.unit}
                  <small>
                    n = {base.count} / {candidate.count}
                  </small>
                </th>
                <td>{pretty(base.mean)}</td>
                <td>{pretty(candidate.mean)}</td>
                <td>{pretty(candidate.mean - base.mean)}</td>
              </tr>
            ))}
        </tbody>
      </table>
      <Pager {...{ page, go }} count={matches.length} />
    </>
  );
}
export type Recording = {
  id?: string;
  sequence?: FrameSequence;
  book: Book;
  format: string;
  name: string;
};
export function Recordings({
  files,
  update,
  load,
  book,
}: {
  files: Recording[];
  update: (files: Recording[]) => void;
  load: (b: Book) => void;
  book: Book;
}) {
  const [message, say] = useState(""),
    [busy, setBusy] = useState(false);
  const job = useRef<AbortController | null>(null);
  const [a, first] = useState(0),
    [b, second] = useState(-1);
  useEffect(() => () => job.current?.abort(), []);
  const grouped = files.some((f) => f.sequence);
  const inspecting = files.some((f) => frameRecording(f.book) && !f.sequence);
  async function add(file?: File) {
    if (busy || grouped || files.length >= 2 || (!file && files.length > 0))
      return;
    const task = new AbortController();
    job.current = task;
    setBusy(true);
    say("");
    try {
      if (!file) {
        const payload = await invoke<ArrayBuffer>("open_graphics_sequence");
        const next = await readSequence(payload, task.signal);
        if (!task.signal.aborted) update(next);
      } else {
        const data = await readRecording(file, task.signal);
        if (!task.signal.aborted)
          update([...files, { ...data, name: file.name }]);
      }
    } catch (e) {
      if (task.signal.aborted || e === "Cancelled") return;
      if (!file) {
        say(
          e === "Conflict"
            ? "A recording is excluded, inconsistent or already being opened."
            : e === "Exhausted"
              ? "The sequence exceeds the recording limits."
              : "Could not verify the full sequence. Choose the first run’s sequence.json with all original files present.",
        );
      } else
        say(
          e instanceof Error && !(e instanceof TypeError)
            ? e.message
            : "Invalid recording",
        );
    } finally {
      if (!task.signal.aborted) setBusy(false);
    }
  }
  const runs = files.flatMap((f, i) =>
    f.book.trials.map((trial) => ({
      f,
      trial,
      label:
        i +
        1 +
        " / " +
        trial.name +
        " · run " +
        (trial.rep + 1) +
        (trial.end ? "" : " · incomplete"),
    })),
  );
  const match =
    b >= 0
      ? b
      : runs.findIndex(
          (r, i) =>
            i !== a && r.trial.name === runs[a]?.trial.name && r.trial.end,
        );
  const left = runs[a],
    right = runs[match];
  function metrics(trial: Trial, r: Recording) {
    return [...r.book.channels.values()].flatMap((s) => {
      const values = summary(
        s.points.filter(
          (p) => p.us >= trial.start && trial.end && p.us <= trial.end,
        ),
      );
      return values ? [{ s, values }] : [];
    });
  }
  return (
    <div className="split">
      <div>
        <label>Local recordings · {files.length} / 2</label>
        <p>
          Open a Sentinel v1 tape or First Light lab, Phase 1 batch or Sentinel
          v1 response JSONL. Up to 8 MiB per file. Recordings stay in memory.
        </p>
        {isTauri() && (
          <>
            <button
              disabled={busy || !!files.length}
              onClick={() => void add()}
            >
              Open frame sequence
            </button>
            <p>
              Select sequence.json from the first capture. Both runs must pass
              together. Close open recordings first.
            </p>
          </>
        )}
        <div className="row">
          <input
            aria-label="Open recording"
            type="file"
            accept=".jsonl,.ndjson,.json"
            disabled={busy || grouped || files.length >= 2}
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (file) void add(file);
            }}
          />
          {busy && (
            <button
              onClick={() => {
                job.current?.abort();
                setBusy(false);
              }}
            >
              Cancel import
            </button>
          )}
        </div>
        {message && <p role="alert">{message}</p>}
        {files.map((f, i) => (
          <div className="record" key={i}>
            <strong>
              {i + 1} / {f.name}
            </strong>
            <p>
              {f.format} {f.id} · {f.book.channels.size} metrics ·{" "}
              {f.book.samples} observations{" "}
              {f.book.complete === false ? "· Incomplete" : ""}
            </p>
            {f.sequence ? (
              <p>
                Sequence verified · {i + 1} / {f.sequence.count} ·{" "}
                <span title={f.sequence.sha256}>
                  SHA-256 {f.sequence.sha256.slice(0, 12)}…
                </span>
              </p>
            ) : frameRecording(f.book) ? (
              <p>Unverified sequence · inspection only</p>
            ) : null}
            {f.book.last > 0 && (
              <p>
                {new Date(f.book.first / 1000).toLocaleString()} –{" "}
                {time(f.book.last)}
              </p>
            )}
            <div className="row">
              <button onClick={() => load(f.book)}>Explore recording</button>
              <button
                disabled={
                  busy ||
                  (grouped
                    ? files.some((x) => x.book === book)
                    : book === f.book)
                }
                onClick={() => {
                  first(0);
                  second(-1);
                  update(grouped ? [] : files.filter((x) => x !== f));
                }}
              >
                {grouped ? "Close sequence" : "Close file"}
              </button>
            </div>
          </div>
        ))}
      </div>
      <div>
        <label>Benchmark comparison</label>
        {inspecting ? (
          <p>
            Detached frame recordings cannot be compared. Open the sequence in
            the desktop to verify every capture.
          </p>
        ) : comparableTapes(files) ? (
          <>
            {grouped && (
              <p>
                Sequence checks verify file integrity. Separate processes remain
                distinct, even for repeated workloads.
              </p>
            )}
            <TapeComparison files={files} />
          </>
        ) : grouped ? (
          <p>
            This sequence contains one capture. Select Explore recording to
            inspect it.
          </p>
        ) : !runs.length ? (
          <p>
            Load two Sentinel tapes or a First Light lab recording to compare
            runs.
          </p>
        ) : (
          <>
            <div className="row">
              {[a, match].map((n, i) => (
                <select
                  key={i}
                  aria-label={i ? "Candidate run" : "Baseline run"}
                  value={n}
                  onChange={(e) => {
                    if (i) second(+e.target.value);
                    else {
                      first(+e.target.value);
                      second(-1);
                    }
                  }}
                >
                  {n < 0 && <option value={-1}>Choose a run</option>}
                  {runs.map((r, j) => (
                    <option value={j} key={j}>
                      {r.label}
                    </option>
                  ))}
                </select>
              ))}
            </div>
            {left &&
            right &&
            left !== right &&
            left.trial.name === right.trial.name &&
            left.trial.end &&
            right.trial.end &&
            left.f.book.complete &&
            right.f.book.complete ? (
              <>
                <p>
                  Candidate minus baseline. Descriptive only. Check power,
                  drivers and cooling before attributing differences.
                </p>
                <table>
                  <thead>
                    <tr>
                      <th>Result / sample mean</th>
                      <th>Base</th>
                      <th>Candidate</th>
                      <th>Δ</th>
                    </tr>
                  </thead>
                  <tbody>
                    {compareTrials(left.trial, right.trial).map((d) => (
                      <tr key={d.id}>
                        <th>
                          {d.id} · {d.unit}
                        </th>
                        <td>{pretty(d.a)}</td>
                        <td>{pretty(d.b)}</td>
                        <td>{pretty(d.delta)}</td>
                      </tr>
                    ))}
                    {metrics(left.trial, left.f).map(({ s, values }) => {
                      const candidate = right.f.book.channels.get(s.key);
                      const stats =
                        candidate &&
                        summary(
                          candidate.points.filter(
                            (p) =>
                              p.us >= right.trial.start &&
                              p.us <= right.trial.end!,
                          ),
                        );
                      return (
                        stats && (
                          <tr key={s.key}>
                            <th>
                              {s.name} · {s.unit}
                              <small>
                                n = {values.count} / {stats.count}
                              </small>
                            </th>
                            <td>{pretty(values.mean)}</td>
                            <td>{pretty(stats.mean)}</td>
                            <td>{pretty(stats.mean - values.mean)}</td>
                          </tr>
                        )
                      );
                    })}
                  </tbody>
                </table>
              </>
            ) : (
              <p>
                Choose two different, completed runs of the same case from
                complete recordings.
              </p>
            )}
          </>
        )}
      </div>
    </div>
  );
}
