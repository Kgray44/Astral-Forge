import { useEffect, useRef, useState } from "react";
import { Orbit, Trees, X, ChevronDown, Check } from "lucide-react";
import {
  universes,
  readPreferences,
  storageKey,
  type Preferences,
  type Universe,
  type Change,
} from "./registry";

export function usePresentation() {
  const [p, set] = useState(readPreferences);
  const [failure, warn] = useState(false);
  useEffect(() => {
    try {
      localStorage.setItem(storageKey, JSON.stringify(p));
      warn(false);
    } catch {
      warn(true);
    }
  }, [p]);
  const change: Change = (fields) =>
    set((current) => ({ ...current, ...fields }));
  return { p, change, failure };
}
export function Gallery({
  p,
  choose,
  saveError,
}: {
  p: Preferences;
  choose: (id: Universe) => void;
  saveError: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const Icon = p.universe === "astral" ? Orbit : Trees;
  return (
    <div className="universe" data-tauri-drag-region="false">
      <button
        aria-label="Presentation universe"
        title="Presentation universe"
        aria-haspopup="dialog"
        onClick={() => ref.current?.showModal()}
      >
        <Icon />
        <span>{universes[p.universe].name}</span>
        <ChevronDown />
      </button>
      {saveError && <small role="alert">Preferences are temporary</small>}
      <dialog ref={ref} aria-label="Choose a universe" className="worlds">
        <button aria-label="Close gallery" onClick={() => ref.current?.close()}>
          <X />
        </button>
        <h2>Choose a universe</h2>
        <p>Stay on the same instrument. Sentinel and Echo keep running.</p>
        <div>
          {(Object.keys(universes) as Universe[]).map((id) => {
            const u = universes[id],
              active = p.universe === id;
            return (
              <button
                key={id}
                data-universe-option={id}
                aria-pressed={active}
                onClick={() => {
                  ref.current?.close();
                  choose(id);
                }}
              >
                <svg aria-hidden="true" viewBox="0 0 320 134">
                  {id === "astral" ? (
                    <g fill="none" stroke="currentColor">
                      {[30, 42, 56].map((r) => (
                        <circle
                          key={r}
                          cx="160"
                          cy="67"
                          r={r}
                          opacity={r === 42 ? 1 : 0.3}
                        />
                      ))}
                      <ellipse
                        cx="160"
                        cy="67"
                        rx="110"
                        ry="26"
                        transform="rotate(-16 160 67)"
                      />
                      <path
                        fill="currentColor"
                        d="M160 29L165 61 190 67 165 73 160 105 155 73 130 67 155 61Z"
                      />
                      <circle cx="251" cy="32" r="5" fill="currentColor" />
                    </g>
                  ) : (
                    <g fill="none" stroke="currentColor">
                      {[0, 1].map((i) => (
                        <path
                          key={i}
                          transform={i ? "translate(320 0) scale(-1 1)" : ""}
                          d="M60 128Q92 102 76 50L47 23 78 41 86 1 93 46 124 16 107 47Q85 64 99 114L128 128Q76 119 60 128Z M30 112L30 60 45 39 33 61 38 112 M117 103V62Q125 31 146 29L144 42Q121 57 124 81L126 103Z"
                          fill="currentColor"
                          fillOpacity=".2"
                        />
                      ))}
                      <path
                        d="M132 115H188L184 106H136ZM138 98H182M160 35L176 64 160 90 144 64Z"
                        fill="currentColor"
                        fillOpacity=".64"
                      />
                      <path
                        d="M160 35L155 64 160 90M144 64H176 M125 100Q90 43 152 18 M177 23Q217 53 196 89"
                        strokeWidth="2"
                      />
                    </g>
                  )}
                </svg>
                <strong>
                  {u.name} {active && <Check aria-label="Selected" />}
                </strong>
                <span>{u.description}</span>
                <small>
                  {u.modes.join("  ·  ")}{" "}
                  {id === "emberwild" ? " · " + p.profile : ""}
                </small>
              </button>
            );
          })}
        </div>
      </dialog>
    </div>
  );
}
