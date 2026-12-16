import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  budget,
  type SceneHandle,
  type SceneInput,
  type SceneStats,
} from "../registry";
import { startSound } from "./audio";

export type StageState = {
  stats?: SceneStats;
  failure?: string;
  mounted: boolean;
  released: number;
};
export const initial: StageState = { mounted: false, released: 0 };
export function Stage({
  input,
  status,
  notify,
}: {
  input: SceneInput;
  status: StageState;
  notify: (fn: (prev: StageState) => StageState) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const handle = useRef<SceneHandle | null>(null);
  const latest = useRef(input);
  const b = JSON.stringify(budget(input.preferences));
  const folio = input.preferences.folio;
  const [attempt, retry] = useState(0);
  useLayoutEffect(() => {
    latest.current = input;
    handle.current?.update(input);
  }, [input]);
  useEffect(() => {
    if (folio) return;
    let alive = true,
      failed = false;
    const canvas = document.createElement("canvas");
    const fail = (reason: string) => {
      if (!alive) return;
      failed = true;
      handle.current = null;
      if (alive)
        notify((prev) => ({
          ...prev,
          stats: undefined,
          mounted: false,
          failure: reason,
        }));
    };
    notify((prev) => ({ released: prev.released, mounted: true }));
    host.current?.append(canvas);
    import("./renderer.js")
      .then(({ mount }) => {
        if (alive) {
          const instance = mount(
            canvas,
            latest.current,
            JSON.parse(b),
            (stats) => {
              if (alive) notify((prev) => ({ ...prev, stats }));
            },
            fail,
          );
          if (!failed) handle.current = instance;
        }
      })
      .catch(() => fail("Woodland assets failed to load"));
    return () => {
      alive = false;
      handle.current?.dispose();
      handle.current = null;
      canvas.remove();
      notify((prev) => ({ mounted: false, released: prev.released + 1 }));
    };
  }, [b, folio, attempt, notify]);
  return (
    <>
      {!folio && <div ref={host} aria-hidden="true" className="ew-canvas" />}
      <div className="ew-notices">
        {input.data.warnings.length > 0 && (
          <div className="ew-alert" role="alert">
            {input.data.warnings.join(" · ")}
          </div>
        )}
        {!folio && status.failure && (
          <div className="ew-failure" role="status">
            {status.failure}. Folio available.
            {status.failure.startsWith("Software rendering") ? (
              <button
                data-enable-software
                onClick={async () => {
                  const { enableSoftware } = await import("./renderer.js");
                  enableSoftware();
                  retry((n) => n + 1);
                }}
              >
                Enable 3D this session
              </button>
            ) : (
              <button onClick={() => retry((n) => n + 1)}>Retry woodland</button>
            )}
          </div>
        )}
        <Sound input={input} />
      </div>
      {!folio && !status.failure && !status.stats && (
        <span className="ew-load" role="status">
          Opening the grove…
        </span>
      )}
    </>
  );
}
export function Sound({ input }: { input: SceneInput }) {
  const sound = useRef<ReturnType<typeof startSound> | null>(null);
  const [blocked, set] = useState(false);
  const active = input.visible && !input.blurred && input.preferences.sound;
  useEffect(() => {
    if (!active) return;
    let alive = true;
    try {
      const source = startSound();
      sound.current = source;
      const resume = () =>
        source
          .resume()
          .then(() => {
            if (alive) set(false);
          })
          .catch(() => {
            if (alive) set(true);
          });
      set(true);
      void resume();
      window.addEventListener("pointerdown", resume, { once: true });
      window.addEventListener("keydown", resume, { once: true });
      return () => {
        alive = false;
        window.removeEventListener("pointerdown", resume);
        window.removeEventListener("keydown", resume);
        source.close();
        sound.current = null;
      };
    } catch {
      set(true);
    }
  }, [active]);
  useEffect(() => {
    sound.current?.update(
      input.preferences,
      input.page,
      input.selected,
      input.data.activity,
    );
  }, [input]);
  return active && blocked ? (
    <small role="status">Audio unavailable or waiting for interaction</small>
  ) : null;
}
