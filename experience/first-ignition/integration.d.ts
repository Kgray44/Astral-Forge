export type Kind =
  | "application"
  | "collector"
  | "power"
  | "network"
  | "telemetry"
  | "inventory"
  | "cpu"
  | "gpu"
  | "igpu"
  | "npu"
  | "memory"
  | "storage"
  | "thermal"
  | "cooling"
  | "environment"
  | "profiles"
  | "core";
export type Status =
  | "pending"
  | "unsupported"
  | "denied"
  | "disconnected"
  | "unknown"
  | "paused"
  | "available"
  | "unavailable"
  | "stale"
  | "error";
export interface Sample {
  kind: Kind;
  status: Status;
  seq: number;
  at: number;
  activity?: number;
}
export interface InitEvent extends Sample {
  boot: string;
  simulated: boolean;
}
export type Snapshot = Readonly<Partial<Record<Kind, Readonly<Sample>>>>;
export interface Source {
  readonly simulated: boolean;
  read(): Snapshot;
  subscribe(fn: () => void): () => void;
}
export function createPort(
  boot: string,
  simulated?: boolean,
): { publish(event: InitEvent): boolean; source: Source };
export function device(state: Snapshot, key: Kind): Sample | { status: Status };
