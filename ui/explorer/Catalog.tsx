import {
  useDeferredValue,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  ArrowUpRight,
  Check,
  ChevronRight,
  History,
  Network,
  Plus,
  Search,
} from "lucide-react";
import { Title, Loads } from "motion-kit";
import { Plot } from "./Charts";
import {
  windowRows,
  pretty,
  good,
  SECOND,
  type Series,
  nativeKey,
} from "./model.ts";
import { Session, useBeat } from "./session.ts";

type Props = {
  session: Session;
  animate: boolean;
  list: Series[];
  selected: string;
  choose: (s: string) => void;
  keys: string[];
  toggle: (k: string) => void;
  inspect: (id: string) => void;
};
function format(value: string) {
  return value.length > 10 &&
    value.includes(".") &&
    Number.isFinite(Number(value))
    ? pretty(Number(value))
    : value;
}
function Inspector({
  s,
  session,
  keys,
  toggle,
  inspect,
  animate,
}: { s: Series } & Omit<Props, "selected" | "choose" | "list">) {
  const book = useBeat(session),
    { age, quality, value } = session.read(s);
  const end = book.live ? Date.now() * 1000 : book.last;
  const points = s.points.filter(
    (p) => p.us >= end - 60 * SECOND && p.us <= end,
  );
  const live = book.live && ["Phase 1", "phase1.sentinel"].includes(s.provider);
  const loads = ["busy", "gpu", "memory"]
    .map((id) => book.channels.get(nativeKey(id)))
    .map((x) =>
      x && x.unit === "%" && good(session.read(x).quality)
        ? x.latest?.number
        : null,
    );
  return (
    <div className="instrument">
      <label>{book.live ? "Signal inspection" : "Recorded signal"}</label>
      <section key={s.key}>
        <h2>{animate ? <Title text={s.name} /> : s.name}</h2>
        <p>
          {s.domain} / {s.label} / {s.family}
        </p>
        <div className="readout" title={value}>
          {format(value)} <small>{s.unit}</small>
        </div>
        <div className="row">
          <b className={good(quality) ? "ok" : "warn"}>{quality}</b>
          <small>
            {age != null
              ? (age / SECOND).toFixed(1) + " s old"
              : book.live
                ? "Waiting"
                : "Replay"}{" "}
            · {s.origin}
          </small>
        </div>
        {s.latest && (
          <p>
            {new Date(s.latest.us / 1000).toLocaleString()} · sample{" "}
            {s.latest.seq}
          </p>
        )}
        <Plot {...{ points, end }} start={end - 60 * SECOND} stale={s.stale} />
        <div className="ticks">
          <span>−60 s</span>
          <span>{points.length} samples</span>
        </div>
        <div className="row">
          <button
            onClick={() => toggle(s.key)}
            aria-pressed={keys.includes(s.key)}
          >
            {keys.includes(s.key) ? <Check /> : <Plus />}
            {keys.includes(s.key) ? "On dashboard" : "Add to dashboard"}
          </button>
          {live && (
            <button onClick={() => inspect(s.id)}>
              History
              <ArrowUpRight />
            </button>
          )}
        </div>
        <dl>
          <dt>Source</dt>
          <dd>{s.source}</dd>
          <dt>Provider</dt>
          <dd>{s.provider}</dd>
          <dt>Identity</dt>
          <dd>{s.id}</dd>
          <dt>Device</dt>
          <dd>{s.device}</dd>
          <dt>Type</dt>
          <dd>
            {s.kind} · {s.state}
          </dd>
          <dt>Evidence</dt>
          <dd>{s.verification}</dd>
          <dt>Stale after</dt>
          <dd>{s.stale / SECOND} s</dd>
        </dl>
        <details>
          <summary>Raw provenance</summary>
          <p>
            Last observation ·{" "}
            {["Phase 1", "phase1.sentinel"].includes(s.provider)
              ? "milliseconds"
              : s.provider === "First Light"
                ? "seconds"
                : "microseconds"}
          </p>
          <pre>
            {JSON.stringify(
              { channel: s.raw, reading: s.latest?.raw },
              null,
              2,
            )}
          </pre>
        </details>
        {animate && live && loads.every((n) => n != null) && (
          <div className="loads">
            <Loads cpu={loads[0]!} gpu={loads[1]!} ram={loads[2]!} />
          </div>
        )}
      </section>
    </div>
  );
}
function Rows({
  session,
  list,
  selected,
  choose,
  keys,
  toggle,
  inspect,
}: Props) {
  const book = useBeat(session);
  const el = useRef<HTMLDivElement>(null);
  const [top, scroll] = useState(0),
    [height, resize] = useState(512);
  useLayoutEffect(() => {
    const node = el.current!;
    const observer = new ResizeObserver(() => resize(node.clientHeight));
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    el.current!.scrollTop = 0;
    scroll(0);
  }, [list]);
  const [first, last] = windowRows(list.length, top, height);
  const pendingFocus = useRef<number | null>(null);
  useLayoutEffect(() => {
    if (pendingFocus.current == null) return;
    const button = el.current?.querySelector<HTMLButtonElement>(
      '[data-index="' + pendingFocus.current + '"]',
    );
    if (button) {
      button.focus({ preventScroll: true });
      pendingFocus.current = null;
    }
  });
  function move(index: number) {
    const node = el.current!;
    const target = Math.max(0, Math.min(list.length - 1, index));
    pendingFocus.current = target;
    choose(list[target].key);
    if (target * 64 < top || target * 64 + 64 > top + height)
      node.scrollTop = target * 64;
    scroll(node.scrollTop);
  }
  return (
    <div
      ref={el}
      className="catalog-scroll"
      role="region"
      aria-label="Metric results"
      onScroll={(e) => scroll(e.currentTarget.scrollTop)}
    >
      {!list.length && (
        <p className="blank">
          {book.channels.size
            ? "No matches. Clear the filters to see all metrics."
            : "Waiting for discovery…"}
        </p>
      )}
      <div style={{ height: list.length * 64, position: "relative" }}>
        {list.slice(first, last).map((s, i) => {
          const { value, quality, age } = session.read(s);
          const native =
            book.live && ["Phase 1", "phase1.sentinel"].includes(s.provider);
          return (
            <div
              key={s.key}
              className="metric-row"
              style={{ top: (first + i) * 64 }}
              data-selected={selected === s.key}
            >
              <button
                type="button"
                className="pick"
                data-index={first + i}
                aria-pressed={selected === s.key}
                onClick={() => choose(s.key)}
                onKeyDown={(e) => {
                  const next = (
                    {
                      ArrowDown: first + i + 1,
                      ArrowUp: first + i - 1,
                      Home: 0,
                      End: list.length - 1,
                      PageDown: first + i + Math.floor(height / 64),
                      PageUp: first + i - Math.floor(height / 64),
                    } as Record<string, number>
                  )[e.key];
                  if (next != null) {
                    e.preventDefault();
                    move(next);
                  }
                }}
              >
                <span>
                  {s.name}
                  <small>
                    {s.label} · {s.id}
                  </small>
                </span>
                <small className="source-label">
                  {s.source}
                  <small>{s.origin}</small>
                </small>
                <span className="reading" title={value}>
                  {format(value)} {s.unit}
                  <small>
                    {age != null ? (age / SECOND).toFixed(1) + " s" : s.kind}
                  </small>
                </span>
              </button>
              {native ? (
                <button
                  className={"signal " + (good(quality) ? "ok" : "warn")}
                  aria-label={"History for " + s.name}
                  title="Inspect history"
                  onClick={() => inspect(s.id)}
                >
                  {quality}
                  <History />
                </button>
              ) : (
                <small className={good(quality) ? "ok" : "warn"}>
                  {quality}
                </small>
              )}
              <button
                aria-label={"Pin " + s.name}
                aria-pressed={keys.includes(s.key)}
                onClick={() => toggle(s.key)}
              >
                {keys.includes(s.key) ? <Check /> : <Plus />}
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
type Facet = "domain" | "device" | "family" | "unit" | "source" | "state";
const facets: Record<Facet, string> = {
  domain: "Domain",
  device: "Device",
  family: "Category",
  unit: "Unit",
  source: "Source",
  state: "Capability",
};
function Topology({
  list,
  drill,
}: {
  list: Series[];
  drill: (filters: Partial<Record<Facet, string>>) => void;
}) {
  const [path, select] = useState<string[]>([]);
  const [page, go] = useState(0);
  const level = (["domain", "device", "family"] as const)[path.length];
  const groups = useMemo(() => {
    const map = new Map<
      string,
      { name: string; count: number; available: number }
    >();
    for (const s of list) {
      if (
        (path[0] && s.domain !== path[0]) ||
        (path[1] && (s.canonical ?? s.device) !== path[1])
      )
        continue;
      const token = level === "device" ? (s.canonical ?? s.device) : s[level];
      const entry = map.get(token) ?? {
        name: level === "device" ? s.label + " · " + s.device : s[level],
        count: 0,
        available: 0,
      };
      entry.count++;
      if (s.state === "Available") entry.available++;
      map.set(token, entry);
    }
    return [...map];
  }, [list, path, level]);
  function visit(next: string[]) {
    select(next);
    go(0);
  }
  return (
    <div className="hardware">
      <div className="row">
        {["Overview", ...path].map((part, i) => (
          <button key={i} onClick={() => visit(path.slice(0, i))}>
            {i === 2
              ? (list.find((s) => (s.canonical ?? s.device) === part)?.label ??
                "Device")
              : part}
          </button>
        ))}
      </div>
      <label>
        {facets[level]} · {groups.length}
      </label>
      {!groups.length && <p>No matches in this branch.</p>}
      {groups.slice(page * 24, page * 24 + 24).map(([key, g]) => (
        <button
          className="entry"
          key={key}
          onClick={() => {
            if (level === "family")
              drill({ domain: path[0], device: path[1], family: key });
            else visit([...path, key]);
          }}
        >
          <span>{g.name}</span>
          <small>
            {g.available} / {g.count} available
          </small>
          <ChevronRight />
        </button>
      ))}
      {groups.length > 24 && (
        <div className="row">
          <button disabled={!page} onClick={() => go(page - 1)}>
            Previous
          </button>
          <button
            disabled={(page + 1) * 24 >= groups.length}
            onClick={() => go(page + 1)}
          >
            Next
          </button>
        </div>
      )}
    </div>
  );
}
export function Catalog(props: Props) {
  const [tree, browse] = useState(false);
  const [filter, search] = useState(""),
    [filters, set] = useState<Partial<Record<Facet, string>>>({});
  const query = useDeferredValue(filter).trim().toLowerCase();
  const { list, selected, choose } = props;
  const { results, options } = useMemo(() => {
    const words = query.split(/\s+/);
    let results = list.filter((s) =>
      words.every(
        (q) =>
          s.search.includes(q) ||
          s.state.toLowerCase().includes(q) ||
          s.latest?.quality.toLowerCase().includes(q),
      ),
    );
    const options = (Object.keys(facets) as Facet[]).map((f) => {
      const choices = new Map<string, string>();
      for (const s of results) {
        if (choices.size >= 150) break;
        choices.set(
          f === "device" ? (s.canonical ?? s.device) : s[f],
          f === "device" ? s.label + " · " + s.device : s[f],
        );
      }
      if (filters[f])
        results = results.filter(
          (s) =>
            (f === "device" ? (s.canonical ?? s.device) : s[f]) === filters[f],
        );
      return { f, choices };
    });
    return { results, options };
  }, [list, query, filters]);
  const s = results.find((v) => v.key === selected) ?? results[0];
  useLayoutEffect(() => {
    if (s && s.key !== selected) choose(s.key);
  }, [s, selected, choose]);
  return (
    <div className="catalog-body">
      <div className="catalog-pane">
        <div className="row filter catalog-find">
          <div className="find">
            <Search />
            <input
              aria-label="Search metrics"
              placeholder="Find a sensor, device, source or ID"
              maxLength={150}
              value={filter}
              onChange={(e) => {
                search(e.target.value);
              }}
            />
          </div>
          <button
            aria-pressed={tree}
            onClick={() => {
              browse(!tree);
              set({});
            }}
          >
            <Network />
            Hardware
          </button>
          <button
            onClick={() => {
              search("");
              browse(false);
              set({});
            }}
          >
            Clear
          </button>
        </div>
        {tree ? (
          <Topology
            key={query}
            list={results}
            drill={(next) => {
              set(next);
              browse(false);
            }}
          />
        ) : (
          <>
            <div className="facets">
              {options.map(({ f, choices }, i) => (
                <select
                  key={f}
                  aria-label={facets[f]}
                  value={filters[f] ?? ""}
                  onChange={(e) => {
                    const next = { ...filters, [f]: e.target.value };
                    for (const o of options.slice(i + 1)) delete next[o.f];
                    set(next);
                  }}
                >
                  <option value="">{facets[f]}</option>
                  {filters[f] && !choices.has(filters[f]!) && (
                    <option value={filters[f]}>{filters[f]} · absent</option>
                  )}
                  {[...choices].map(([v, label]) => (
                    <option value={v} key={v}>
                      {label}
                    </option>
                  ))}
                  {choices.size >= 150 && (
                    <option disabled>Search to narrow the list</option>
                  )}
                </select>
              ))}
            </div>
            <div className="hierarchy">
              <span>
                {results.length.toLocaleString()} /{" "}
                {list.length.toLocaleString()} METRICS
              </span>
              {s && (
                <>
                  <ChevronRight />
                  {s.domain}
                  <ChevronRight />
                  {s.label}
                  <ChevronRight />
                  {s.family}
                </>
              )}
            </div>
            <Rows {...props} list={results} selected={s?.key ?? ""} />
          </>
        )}
      </div>
      {s ? (
        <Inspector {...props} s={s} />
      ) : (
        <p className="blank">Select a signal to inspect its origin.</p>
      )}
    </div>
  );
}
