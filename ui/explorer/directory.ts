import { catalogEntries, type Catalog } from "./sentinel.ts";
import { requireValid as check } from "./model.ts";

export const PAGE = 128,
  FRAME = 8 * 1024 * 1024,
  PROVIDERS = 256;
const SERIES = 131072,
  BYTES = 128 * 1024 * 1024;
export type Source = {
  provider: string;
  generation: number;
  revision: number;
  count: number;
  bytes: number;
};
export const groups = {
  domain: "Domain",
  device: "Device",
  family: "Family",
  provider: "Provider",
  source: "Source",
  unit: "Unit",
  state: "Capability",
  origin: "Class",
};
export type Group = keyof typeof groups;
export type Filter = { field: Group; value: string; label: string };
export type Query = {
  text: string;
  filters: Filter[];
  group: Group | "";
  page: number;
};
export const initial: Query = { text: "", filters: [], group: "", page: 0 };
export type Target = Pick<Source, "provider" | "revision"> & { id: string };
export type Choice = { target: Target; catalog: Catalog };
export type Row = {
  name: string;
  sub: string;
  label: string;
  state: string;
  unit: string;
  target?: Target;
  filter?: Filter;
};
type Item = {
  d: Catalog["metrics"][number];
  device: Catalog["devices"][number];
  search: string;
  state: string;
  source: Source;
  deviceKey: string;
};
type Slot = { source: Source; catalog: Catalog; items: Item[] };
type Result = { count: number; rows: Item[] | Row[] };
export type Command =
  | { type: "sync"; manifest: Source[] }
  | { type: "load"; bytes: ArrayBuffer; expected?: Source }
  | { type: "pick"; target: Target }
  | { type: "view"; query: Query };

function facet(i: Item, field: Group): string {
  switch (field) {
    case "domain":
      return i.device.kind;
    case "device":
      return i.deviceKey;
    case "family":
      return i.d.taxonomy;
    case "provider":
      return i.source.provider;
    case "state":
      return i.state;
    case "origin":
      return i.d.class;
    default:
      return i.d[field];
  }
}
const normalize = (s: string) => s.toLowerCase().normalize("NFC");

// Lives in a dedicated worker. Retain one generation per source, one result
// index for page navigation and no sample history or retired task records.
function extract(bytes: ArrayBuffer): Catalog {
  const input = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  let latest: Catalog | undefined;
  function read(frame: any) {
    check(frame?.version === 1 && frame.body, "Expected Sentinel v1");
    const body = frame.body;
    const c: Catalog =
      body.Ok?.Catalog ?? body.catalog ?? (body.metrics ? body : undefined);
    if (!c) return;
    check(
      !latest ||
        (c.provider === latest.provider && c.generation > latest.generation),
      "Expected one provider with increasing generations",
    );
    latest = c;
  }
  try {
    read(JSON.parse(input));
  } catch (e) {
    if (!(e instanceof SyntaxError)) throw e;
    let lines = 0;
    for (let pos = 0; pos < input.length;) {
      const end = input.indexOf("\n", pos);
      const line = input.slice(pos, end < 0 ? input.length : end).trim();
      if (line) {
        check(++lines <= 65536, "Too many envelopes");
        read(JSON.parse(line));
      }
      if (end < 0) break;
      pos = end + 1;
    }
  }
  check(latest, "No catalog in file");
  return latest;
}

export class DirectoryIndex {
  private slots = new Map<string, Slot>();
  private revision = 0;
  private cache?: { key: string; result: Result };
  private count = 0;
  private bytes = 0;
  private drop(slot: Slot) {
    this.slots.delete(slot.source.provider);
    this.count -= slot.items.length;
    this.bytes -= slot.source.bytes;
    this.cache = undefined;
  }
  sync(manifest: Source[]) {
    check(manifest.length <= PROVIDERS);
    const next = new Map(manifest.map((m) => [m.provider, m]));
    check(next.size === manifest.length);
    for (const slot of this.slots.values()) {
      const source = next.get(slot.source.provider);
      if (!source || source.revision !== slot.source.revision) this.drop(slot);
    }
    return manifest.filter((m) => !this.slots.has(m.provider));
  }
  load(bytes: ArrayBuffer, expected?: Source) {
    check(bytes.byteLength <= FRAME, "Catalog exceeds 8 MiB");
    const catalog = extract(bytes);
    const { provider, generation, metrics } = catalog;
    const old = this.slots.get(provider);
    check(old || this.slots.size < PROVIDERS, "Provider limit reached");
    check(
      !expected ||
        (provider === expected.provider &&
          generation === expected.generation &&
          metrics.length === expected.count &&
          expected.bytes === bytes.byteLength),
      "Provider changed during discovery",
    );
    const entries = catalogEntries(catalog, old?.source.generation);
    const size = this.bytes - (old?.source.bytes ?? 0) + bytes.byteLength;
    const count = this.count - (old?.items.length ?? 0) + entries.length;
    check(
      size <= BYTES && count <= SERIES,
      "Directory full · 131,072 series or 128 MiB",
    );
    const source = expected ?? {
      provider,
      generation,
      count: entries.length,
      revision: ++this.revision,
      bytes: bytes.byteLength,
    };
    const keys = new Map(
      catalog.devices.map((device) => [
        device.local_id,
        JSON.stringify([provider, source.revision, device.local_id]),
      ]),
    );
    const items = entries.map(
      ({ raw: { descriptor: d, device }, state, kind }) => ({
        d,
        device,
        state,
        source,
        deviceKey: keys.get(device.local_id)!,
        search: normalize(
          [
            provider,
            device.kind,
            device.label,
            device.local_id,
            d.id,
            d.name,
            d.original_id,
            d.taxonomy,
            d.source,
            d.class,
            d.unit,
            d.original_unit,
            d.verification,
            kind,
            state,
          ].join("\n"),
        ),
      }),
    );
    this.cache = undefined;
    this.slots.set(provider, { catalog, items, source });
    this.bytes = size;
    this.count = count;
  }
  pick(target: Target): Choice {
    const slot = this.slots.get(target.provider);
    check(
      slot && target.revision === slot.source.revision,
      "Provider changed · select again",
    );
    const item = slot.items.find((i) => i.d.id === target.id);
    check(item, "Series gone");
    // Keep the selected descriptor, anchor and provider context only.
    const {
      provider,
      provider_version,
      generation,
      modes,
      dependencies,
      conflicts,
      privileges,
    } = slot.catalog;
    return {
      target,
      catalog: {
        provider,
        provider_version,
        generation,
        modes,
        dependencies,
        conflicts,
        privileges,
        devices: [item.device],
        metrics: [item.d],
      },
    };
  }
  private match({ text, filters, group }: Query): Result {
    const words = normalize(text.trim()).split(/\s+/).filter(Boolean);
    const key = JSON.stringify([words, filters, group]);
    if (this.cache?.key === key) return this.cache.result;
    const rows: Item[] = [];
    const buckets = new Map<string, { first: Item; count: number }>();
    let count = 0;
    const provider = filters.find((f) => f.field === "provider");
    for (const slot of this.slots.values()) {
      if (provider && provider.value !== slot.source.provider) continue;
      for (const i of slot.items) {
        if (
          !filters.every((f) => facet(i, f.field) === f.value) ||
          !words.every((w) => i.search.includes(w))
        )
          continue;
        count++;
        if (!group) rows.push(i);
        else {
          const value = facet(i, group);
          const found = buckets.get(value);
          if (found) found.count++;
          else buckets.set(value, { first: i, count: 1 });
        }
      }
    }
    const result = {
      count,
      rows: !group
        ? rows
        : Array.from(buckets, ([value, { first, count }]): Row => {
            const label = group === "device" ? first.device.label : value;
            return {
              name: label,
              sub:
                group === "device"
                  ? first.source.provider + " · " + first.device.local_id
                  : groups[group],
              label: count.toLocaleString() + " series",
              state: "",
              unit: "",
              filter: { field: group, value, label },
            };
          }),
    };
    this.cache = { key, result };
    return result;
  }
  view(query: Query) {
    const { count, rows } = this.match(query);
    const pages = Math.max(1, Math.ceil(rows.length / PAGE)),
      page = Math.min(pages - 1, Math.max(0, query.page));
    const slice = rows.slice(page * PAGE, (page + 1) * PAGE).map((i): Row => {
      if (!("d" in i)) return i;
      const { provider, revision } = i.source;
      return {
        name: i.d.name,
        sub: provider + " · " + i.d.id,
        label: i.device.label,
        state: i.state,
        unit: i.d.unit,
        target: { provider, revision, id: i.d.id },
      };
    });
    return {
      count,
      rows: slice,
      page,
      pages,
      length: rows.length,
      total: this.count,
      bytes: this.bytes,
      sources: Array.from(this.slots.values(), (s) => s.source),
    };
  }
}
export type View = ReturnType<DirectoryIndex["view"]>;
