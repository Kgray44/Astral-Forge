import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  ChevronsLeft,
  ChevronLeft,
  ChevronRight,
  ChevronsRight,
  FolderOpen,
  Search,
  Workflow,
  X,
} from "lucide-react";
import {
  Book,
  current,
  nativeKey,
  requireValid as check,
  windowRows,
} from "./model.ts";
import { Sentinel, type Batch } from "./sentinel.ts";
import { type Session, useBeat } from "./session.ts";
import { Plot } from "./Charts";
import {
  groups,
  initial,
  PAGE,
  type Choice,
  type Filter,
  type Query,
  type Row,
  type View,
} from "./directory.ts";
import { DirectoryClient } from "./directoryClient.ts";

function Selected({
  session,
  choice,
  native,
  visible,
}: {
  session: Session;
  choice?: Choice;
  native: boolean;
  visible: boolean;
}) {
  const live = useBeat(session);
  const stream = useMemo(() => {
    if (!choice) return;
    const book = new Book(true, 1),
      wire = new Sentinel(book);
    wire.catalog(choice.catalog);
    const s = Array.from(book.channels.values())[0];
    book.watch([s.key]);
    return { book, wire, s };
  }, [choice]);
  useEffect(() => {
    if (!native || !choice || !stream || stream.s.state !== "Available") return;
    const { book, wire, s } = stream;
    if (!visible || live.snapshot?.paused) {
      wire.interrupted.add(s.provider);
      book.status = live.snapshot?.paused ? "Paused" : "Suspended";
      return;
    }
    let cancelled = false,
      timer = 0;
    const period = Math.max(
      250,
      Math.ceil(choice.catalog.metrics[0].cadence.default_us / 1000),
    );
    async function poll() {
      const t = performance.now();
      try {
        const frame = await invoke<{ version: number; body: Batch } | null>(
          "explorer_live",
          { ...choice!.target },
        );
        if (cancelled) return;
        if (!frame) {
          book.status = "Missing";
          wire.interrupted.add(s.provider);
        } else {
          const b = frame.body;
          check(
            frame.version === 1 &&
              b.samples.length === 1 &&
              b.samples[0].id === s.id,
          );
          const prev = wire.last.get(s.provider);
          // Repeated latest replies must never rejuvenate an old reading.
          if (
            !prev ||
            prev.sequence !== b.sequence ||
            prev.stamp.run !== b.stamp.run ||
            prev.stamp.boot !== b.stamp.boot
          ) {
            wire.batch(b);
            s.age = (s.age ?? 0) + Math.ceil((performance.now() - t) * 1000);
            book.status = "Live";
          }
        }
      } catch (e) {
        if (cancelled) return;
        wire.interrupted.add(s.provider);
        book.status = typeof e === "string" ? e : "Invalid";
      }
      if (!cancelled)
        timer = window.setTimeout(poll, Math.min(2147483647, period));
    }
    void poll();
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [stream, choice, native, visible, live.snapshot?.paused]);
  const s = stream?.s ?? live.channels.get(nativeKey("busy"));
  const reading =
    s &&
    (stream
      ? current(s, native, performance.now(), stream.book.status)
      : session.read(s));
  const end = s?.latest?.us ?? 0,
    start = end - 30_000_000;
  return (
    <div className="instrument" data-samples={stream?.book.samples ?? 0}>
      <label>
        {choice
          ? native
            ? "SELECTED SERIES"
            : "CATALOG ONLY"
          : "SYSTEM CORE · LIVE"}
      </label>
      <h2>{s?.name ?? "Waiting for Sentinel"}</h2>
      {s && reading && (
        <>
          <small>
            {s.provider} · {s.label} · {s.origin}
          </small>
          {(!stream || native) && (
            <>
              <div className="readout">
                {reading.value} <small>{s.unit}</small>
              </div>
              <p className={reading.quality === "Good" ? "ok" : "warn"}>
                {reading.quality} {s.latest && " · " + s.latest.us + " µs UTC"}
              </p>
              <Plot
                points={s.points.filter((p) => p.us >= start)}
                {...{ start, end, stale: s.stale }}
              />
            </>
          )}
          {choice ? (
            <>
              <p>
                {s.family} · {s.kind} · {s.state} · {s.verification}
              </p>
              <p>{choice.catalog.metrics[0].description}</p>
              <small>
                {s.source} · generation {choice.catalog.generation}
              </small>
              {!native && (
                <p>
                  Open the original trace in Recordings to inspect observations.
                </p>
              )}
              <details>
                <summary>Raw provenance</summary>
                <pre>
                  {JSON.stringify(
                    { catalog: choice.catalog, reading: s.latest?.raw },
                    null,
                    2,
                  )}
                </pre>
              </details>
            </>
          ) : (
            <p>
              Choose a series to inspect its origin and availability. Only the
              selected live series requests updates.
            </p>
          )}
        </>
      )}
    </div>
  );
}

function WindowedRows({
  view,
  choose,
  choice,
}: {
  view: View;
  choose: (r: Row) => void;
  choice?: Choice;
}) {
  const pane = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0),
    [height, resize] = useState(520);
  const focus = useRef<number | null>(null);
  useLayoutEffect(() => {
    const el = pane.current!;
    const observer = new ResizeObserver(() => resize(el.clientHeight));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    if (focus.current != null) {
      pane.current
        ?.querySelector<HTMLButtonElement>('[data-row="' + focus.current + '"]')
        ?.focus({ preventScroll: true });
      focus.current = null;
    }
  });
  const [from, to] = windowRows(view.rows.length, scroll, height);
  return (
    <div
      className="catalog-scroll"
      ref={pane}
      onScroll={(e) => setScroll(e.currentTarget.scrollTop)}
    >
      <div style={{ position: "relative", height: view.rows.length * 64 }}>
        {view.rows.slice(from, to).map((row, n) => {
          const i = n + from;
          const selected =
            !!choice &&
            choice.target.revision === row.target?.revision &&
            choice.target.id === row.target.id;
          return (
            <div
              className="metric-row"
              key={i}
              style={{ top: i * 64 }}
              data-selected={selected}
            >
              <button
                className="pick"
                data-row={i}
                aria-pressed={row.target ? selected : undefined}
                onClick={() => choose(row)}
                onKeyDown={(e) => {
                  const next = (
                    {
                      Home: 0,
                      End: view.rows.length - 1,
                      ArrowUp: i - 1,
                      ArrowDown: i + 1,
                    } as Record<string, number>
                  )[e.key];
                  if (
                    !Number.isInteger(next) ||
                    next < 0 ||
                    next >= view.rows.length
                  )
                    return;
                  e.preventDefault();
                  const el = pane.current!;
                  el.scrollTop = Math.max(
                    next * 64 + 64 - el.clientHeight,
                    Math.min(el.scrollTop, next * 64),
                  );
                  const ready = el.querySelector<HTMLButtonElement>(
                    '[data-row="' + next + '"]',
                  );
                  if (ready) ready.focus({ preventScroll: true });
                  else {
                    focus.current = next;
                    setScroll(el.scrollTop);
                  }
                }}
              >
                <span title={row.name}>
                  {row.name}
                  <small>{row.sub}</small>
                </span>
                <span>
                  {row.label}
                  <small>{row.unit}</small>
                </span>
                <small className={row.state === "Available" ? "ok" : "warn"}>
                  {row.state || "Explore →"}
                </small>
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}

type Props = { session: Session; visible: boolean };
export function Directory(props: Props) {
  const [mode, setMode] = useState({ native: true, id: 0 });
  return (
    <Browse
      key={mode.id}
      {...props}
      native={mode.native}
      reset={(native) => setMode({ native, id: mode.id + 1 })}
    />
  );
}
function Browse({
  session,
  visible,
  native,
  reset,
}: Props & { native: boolean; reset: (native: boolean) => void }) {
  const [view, show] = useState<View>(),
    [query, change] = useState<Query>(initial);
  const [choice, select] = useState<Choice>(),
    [warning, warn] = useState(""),
    [progress, report] = useState("");
  const client = useRef<DirectoryClient | null>(null);
  const picker = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const c = new DirectoryClient({ show, select, warn, progress: report });
    client.current = c;
    c.start(native, visible);
    return () => c.close();
  }, [native]);
  useEffect(() => client.current?.visibility(visible), [visible]);
  function update(patch: Partial<Query>) {
    const next = { ...query, page: 0, ...patch };
    change(next);
    void client.current?.search(next);
  }
  function filter(f: Filter) {
    update({
      filters: [...query.filters.filter((x) => x.field !== f.field), f],
      group:
        f.field === "domain" ? "device" : f.field === "device" ? "family" : "",
    });
  }
  const active =
    choice &&
    view?.sources.some(
      (s) =>
        s.provider === choice.target.provider &&
        s.revision === choice.target.revision,
    );
  const page = view?.page ?? 0,
    pages = view?.pages ?? 1;
  return (
    <div
      className="directory"
      data-count={view?.count}
      data-total={view?.total}
      data-bytes={view?.bytes}
      data-page={page}
    >
      <div className="row directory-tools">
        <button aria-pressed={native} onClick={() => !native && reset(true)}>
          Registered
        </button>
        <button aria-pressed={!native} onClick={() => native && reset(false)}>
          Local catalogs
        </button>
        {!native && (
          <>
            <input
              type="file"
              multiple
              hidden
              ref={picker}
              aria-label="Catalog files"
              onChange={(e) => {
                const files = e.currentTarget.files;
                if (files?.length) void client.current?.import(files);
                e.currentTarget.value = "";
              }}
            />
            <button
              disabled={!!progress}
              onClick={() => picker.current?.click()}
            >
              <FolderOpen /> Add files
            </button>
            <button onClick={() => reset(false)}>Discard</button>
          </>
        )}
        <span role="status">
          {progress ||
            (view?.sources.length ?? 0) +
              " providers · " +
              (view?.total ?? 0).toLocaleString() +
              " series"}
        </span>
      </div>
      {warning && <p role="alert">{warning}</p>}
      <div className="catalog-body">
        <div className="catalog-pane">
          <div className="row">
            <label className="find">
              <Search />
              <input
                aria-label="Search directory"
                placeholder="Search names, native IDs, units, devices…"
                maxLength={150}
                value={query.text}
                onChange={(e) => update({ text: e.target.value })}
              />
            </label>
            <select
              aria-label="Group directory"
              value={query.group}
              onChange={(e) =>
                update({ group: e.target.value as Query["group"] })
              }
            >
              <option value="">All series</option>
              {Object.entries(groups).map(([field, label]) => (
                <option key={field} value={field}>
                  By {label.toLowerCase()}
                </option>
              ))}
            </select>
            <button onClick={() => update(initial)}>Clear</button>
          </div>
          <div className="hierarchy">
            <button onClick={() => update({ group: "domain", filters: [] })}>
              <Workflow /> Topology
            </button>
            {query.filters.map((f) => (
              <button
                key={f.field}
                onClick={() =>
                  update({ filters: query.filters.filter((x) => x !== f) })
                }
              >
                {f.label}
                <X />
              </button>
            ))}
            <span>{view?.count.toLocaleString() ?? 0} matched</span>
          </div>
          {!view?.total ? (
            <div className="directory-intro">
              <Workflow />
              <h2>
                {native ? "Provider directory" : "Browse local discovery"}
              </h2>
              <p>
                {native
                  ? "Registered Sentinel providers appear here as they connect. System Core is live in Catalog."
                  : "Add Sentinel v1 catalogs, response streams or tapes. Only metadata is indexed. Files stay on this device and close when you leave this view."}
              </p>
              {native && (
                <button onClick={() => reset(false)}>
                  <FolderOpen /> Browse local catalogs
                </button>
              )}
            </div>
          ) : !view.rows.length ? (
            <p>
              No matching series. Clear filters to explore the full directory.
            </p>
          ) : (
            <WindowedRows
              key={JSON.stringify([
                page,
                query.text,
                query.filters,
                query.group,
              ])}
              view={view}
              choice={active ? choice : undefined}
              choose={(r) =>
                r.filter
                  ? filter(r.filter)
                  : r.target && void client.current?.pick(r.target)
              }
            />
          )}
          <div className="row paging">
            <button
              aria-label="First directory page"
              disabled={!page}
              onClick={() => update({ page: 0 })}
            >
              <ChevronsLeft />
            </button>
            <button
              aria-label="Previous directory page"
              disabled={!page}
              onClick={() => update({ page: page - 1 })}
            >
              <ChevronLeft />
            </button>
            <span>
              {view?.length
                ? (page * PAGE + 1).toLocaleString() +
                  "–" +
                  (page * PAGE + view.rows.length).toLocaleString() +
                  " of " +
                  view.length.toLocaleString()
                : "0"}{" "}
              {query.group ? "groups" : "series"}
            </span>
            <button
              aria-label="Next directory page"
              disabled={page + 1 >= pages}
              onClick={() => update({ page: page + 1 })}
            >
              <ChevronRight />
            </button>
            <button
              aria-label="Last directory page"
              disabled={page + 1 >= pages}
              onClick={() => update({ page: pages - 1 })}
            >
              <ChevronsRight />
            </button>
          </div>
        </div>
        <div className="directory-side">
          {choice && (
            <div className="row">
              <button onClick={() => select(undefined)}>
                <X />{" "}
                {active
                  ? "Close selection"
                  : "Selection retired · catalog changed"}
              </button>
            </div>
          )}
          <Selected
            session={session}
            choice={active ? choice : undefined}
            native={native}
            visible={visible}
          />
        </div>
      </div>
    </div>
  );
}
