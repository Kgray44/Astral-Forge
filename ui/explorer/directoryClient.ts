import { invoke } from "@tauri-apps/api/core";
import {
  FRAME,
  PROVIDERS,
  initial,
  type Choice,
  type Command,
  type Query,
  type Source,
  type Target,
  type View,
} from "./directory.ts";

declare const __DIRECTORY_WORKER__: string;
type Reply = { error?: string; view: View; choice: Choice; missing: Source[] };
type Events = {
  show: (view: View) => void;
  select: (c: Choice) => void;
  warn: (s: string) => void;
  progress: (s: string) => void;
};

// One file or binary IPC response in flight. Coalesce input and selections
// independently so a slow generation cannot build a backlog of searches.
export class DirectoryClient {
  private worker: Worker;
  private events: Events;
  private queue: { resolve: (r: Reply) => void; reject: (e: Error) => void }[] =
    [];
  private closed = false;
  private timer = 0;
  private query = initial;
  private viewing = false;
  private pending = false;
  private picking = false;
  private requested?: Target;
  private lastManifest = "";
  private native = true;
  private busy = false;
  private visible = true;
  constructor(events: Events) {
    this.events = events;
    const url = URL.createObjectURL(
      new Blob([__DIRECTORY_WORKER__], { type: "text/javascript" }),
    );
    try {
      this.worker = new Worker(url);
    } finally {
      URL.revokeObjectURL(url);
    }
    this.worker.onmessage = ({ data }: { data: Reply }) => {
      const next = this.queue.shift();
      if (data.error) next?.reject(new Error(data.error));
      else next?.resolve(data);
    };
    this.worker.onerror = () => {
      this.events.warn("Directory unavailable · reopen Signals to retry");
      this.close();
    };
  }
  close() {
    this.closed = true;
    clearTimeout(this.timer);
    this.worker.terminate();
    for (const entry of this.queue.splice(0)) entry.reject(new Error("Closed"));
  }
  private send(cmd: Command) {
    return new Promise<Reply>((resolve, reject) => {
      if (this.closed) throw Error("Closed");
      this.worker.postMessage(cmd, cmd.type === "load" ? [cmd.bytes] : []);
      this.queue.push({ resolve, reject });
    });
  }
  async search(query = this.query) {
    this.query = query;
    if (this.viewing) {
      this.pending = true;
      return;
    }
    this.viewing = true;
    try {
      do {
        this.pending = false;
        const q = this.query;
        const { view } = await this.send({ type: "view", query: q });
        if (!this.closed && q === this.query) this.events.show(view);
      } while (this.pending && !this.closed);
    } catch {
      if (!this.closed) this.events.warn("Directory search unavailable");
    } finally {
      this.viewing = false;
    }
  }
  async pick(target: Target) {
    this.requested = target;
    if (this.picking) return;
    this.picking = true;
    try {
      while (this.requested && !this.closed) {
        const target: Target = this.requested;
        this.requested = undefined;
        try {
          const { choice } = await this.send({ type: "pick", target });
          if (!this.closed && !this.requested) this.events.select(choice);
        } catch {
          if (!this.closed)
            this.events.warn("Catalog changed · select a current series");
        }
      }
    } finally {
      this.picking = false;
    }
  }
  async import(files: FileList) {
    if (this.native || this.busy || !files.length) return;
    if (files.length > PROVIDERS) {
      this.events.warn("Choose up to 256 files at once");
      return;
    }
    this.busy = true;
    this.events.warn("");
    let failed = 0,
      reason = "";
    const pending = Array.from(files);
    for (let i = 0; i < pending.length && !this.closed; i++) {
      this.events.progress("Reading " + (i + 1) + " / " + pending.length);
      try {
        if (pending[i].size > FRAME) throw Error("File exceeds 8 MiB");
        await this.send({
          type: "load",
          bytes: await pending[i].arrayBuffer(),
        });
        void this.search();
      } catch (e) {
        failed++;
        reason = e instanceof Error ? e.message : "Unreadable file";
      }
    }
    if (!this.closed) {
      this.events.progress("");
      if (failed) this.events.warn(failed + " rejected · " + reason);
    }
    this.busy = false;
  }
  start(native: boolean, visible: boolean) {
    this.native = native;
    this.visibility(visible);
  }
  visibility(visible: boolean) {
    this.visible = visible;
    clearTimeout(this.timer);
    if (this.native && visible && !this.busy) void this.refresh();
  }
  private async refresh() {
    this.busy = true;
    try {
      const manifest = await invoke<Source[]>("explorer_manifest");
      if (this.closed || !this.visible) return;
      const key = JSON.stringify(manifest);
      if (key === this.lastManifest) return;
      const { missing } = await this.send({ type: "sync", manifest });
      void this.search();
      let failed = 0;
      for (const [i, source] of missing.entries()) {
        if (this.closed || !this.visible) return;
        this.events.progress("Indexing " + (i + 1) + " / " + missing.length);
        try {
          const { provider, revision } = source;
          const bytes = await invoke<ArrayBuffer>("explorer_catalog", {
            provider,
            revision,
          });
          await this.send({ type: "load", bytes, expected: source });
          void this.search();
        } catch {
          failed++;
        }
      }
      if (!this.closed) {
        this.events.warn(
          failed ? failed + " provider updates unavailable · retrying" : "",
        );
        this.lastManifest = failed ? "" : key;
      }
    } catch {
      this.lastManifest = "";
      if (!this.closed)
        this.events.warn("Provider directory offline · retrying");
    } finally {
      this.busy = false;
      if (!this.closed) {
        this.events.progress("");
        if (this.visible)
          this.timer = window.setTimeout(() => this.refresh(), 3000);
      }
    }
  }
}
