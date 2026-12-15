import { useEffect, useRef, useState } from "react";
import type { ExplorerNavigation } from "../../explorer/Explorer";
import "./bindings.css";

const numerals = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII"];

// A kingfisher in profile, inked into the roll. Each wing is a thumb stop.
function Feather() {
  return (
    <svg viewBox="0 0 90 42" aria-hidden="true">
      <path
        fill="#923f17"
        d="M10 38Q25 26 32 12T60 8L88 14 59 14Q54 31 39 31L31 36 35 30 21 32Z"
      />
      <path
        fill="#084a45"
        d="M2 39L16 26Q19 16 34 10 47 -4 60 8L81 13 58 11 47 9 39 18Q33 31 2 39Z"
      />
      <path
        d="M47 8q-4 12 10 5M39 12Q26 22 15 33M34 19Q30 25 22 29"
        stroke="#ffe7a9"
        strokeWidth="1.6"
        fill="none"
      />
      <circle cx="52" cy="7.5" r="2.3" fill="#151e15" stroke="#ffe7a9" />
      <path
        d="M19 37Q59 29 77 36M55 34q6-10 14-9-4 7-14 9"
        fill="#174532"
        stroke="#174532"
      />
    </svg>
  );
}

export function RiverIndex({
  sections,
  active,
  available: max,
  laneCount,
  open,
}: ExplorerNavigation) {
  const [unbound, unfold] = useState(false);
  const clasp = useRef<HTMLButtonElement>(null);
  // An out-of-band request (e.g. Observation) must reveal its destination.
  useEffect(() => unfold(false), [active, max]);
  function turn(index: number) {
    if (index >= max || index < 0) return;
    unfold(false);
    open(index);
    clasp.current?.focus({ preventScroll: true });
    const scroll = clasp.current?.closest(".explorer");
    if (scroll) scroll.scrollTop = 0;
  }
  function wing(direction: number) {
    const index = (active + direction + max) % max;
    const title =
      (direction < 0 ? "Previous" : "Next") + " · " + sections[index];
    return (
      <button
        type="button"
        aria-label={title}
        title={title}
        className="ew-wing"
        onClick={() => turn(index)}
      >
        <svg viewBox="0 0 54 26" aria-hidden="true">
          <path d="M1 13Q14 11 22 1Q20 7 16 11L53 13 16 15Q20 19 22 25Q14 15 1 13Z" />
          <path d="M18 11Q32 0 43 6Q34 6 18 11M18 15Q32 26 43 20Q34 20 18 15" />
        </svg>
      </button>
    );
  }
  return (
    <div
      className="ew-register"
      role="group"
      aria-label="Telemetry explorer"
      data-index={unbound}
      onKeyDown={(e) => {
        if (e.key === "Escape" && unbound) {
          e.preventDefault();
          unfold(false);
          clasp.current?.focus();
        }
      }}
    >
      <div className="ew-quills">
        {wing(-1)}
        <button
          ref={clasp}
          aria-label={"Register index · " + sections[active]}
          aria-expanded={unbound}
          onClick={() => unfold(!unbound)}
        >
          <Feather />
          <span>
            <small>
              {unbound ? "Return to" : "Index"} · {numerals[active]}
            </small>
            {sections[active]}
          </span>
        </button>
        {wing(1)}
      </div>
      {unbound && (
        <ol>
          {sections.map((name, i) => (
            <li key={name}>
              <button
                aria-pressed={active === i}
                disabled={i >= max}
                onClick={() => turn(i)}
              >
                <i aria-hidden="true">{numerals[i]}</i>
                {name}
                {name === "Dashboard" && <small>{laneCount}</small>}
                {i >= max && <small>Live only</small>}
              </button>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
