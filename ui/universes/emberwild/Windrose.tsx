import { useEffect, useState } from "react";
import { Trees, LibraryBig, Waves, BookOpen, Hammer } from "lucide-react";

const names = ["Sanctuary", "Archive", "River", "Chronicle", "Workshop"];
const icons = [Trees, LibraryBig, Waves, BookOpen, Hammer];
const angle = (i: number) => 72 * i;
export function Windrose({
  page,
  travel,
}: {
  page: number;
  travel: (page: number) => void;
}) {
  const [at, hover] = useState(-1);
  useEffect(() => {
    function jump(e: KeyboardEvent) {
      if (
        e.defaultPrevented ||
        !e.altKey ||
        e.ctrlKey ||
        e.metaKey ||
        document.querySelector("dialog[open]") ||
        !/^[1-5]$/.test(e.key)
      )
        return;
      e.preventDefault();
      travel(Number(e.key) - 1);
    }
    window.addEventListener("keydown", jump);
    return () => window.removeEventListener("keydown", jump);
  }, [travel]);
  return (
    <nav
      className="ew-rose"
      aria-label="Paths through Emberwild"
      data-tauri-drag-region="false"
    >
      <svg aria-hidden="true" viewBox="-100 -100 200 200">
        <defs>
          <linearGradient id="ew-copper" x2=".48" y2="1">
            <stop stopColor="#fff0a8" />
            <stop offset=".23" stopColor="#ae703a" />
            <stop offset=".4" stopColor="#58341a" />
            <stop offset=".77" stopColor="#ffc87d" />
            <stop offset="1" stopColor="#633616" />
          </linearGradient>
          <radialGradient id="ew-jade">
            <stop stopColor="#e3ffb5" />
            <stop offset=".25" stopColor="#75dc9b" />
            <stop offset=".78" stopColor="#1a625a" />
            <stop offset="1" stopColor="#0a1e18" />
          </radialGradient>
          <radialGradient id="ew-compass">
            <stop stopColor="#301812" />
            <stop offset=".58" stopColor="#0d2723" />
            <stop offset=".88" stopColor="#0a1411" />
            <stop offset="1" stopColor="#663a21" />
          </radialGradient>
        </defs>
        <circle
          r="95"
          stroke="url(#ew-copper)"
          strokeWidth="5"
          fill="url(#ew-compass)"
        />
        <circle
          r="88"
          stroke="#e9c07c"
          strokeDasharray="1.4 4.13"
          fill="none"
          strokeWidth="5"
        />
        <circle r="82" stroke="url(#ew-copper)" strokeWidth="2" fill="none" />
        {names.map((label, i) => (
          <g key={label} transform={"rotate(" + angle(i) + ")"}>
            <path
              d="M-48 -66 A82 82 0 0 1 48 -66 L19 -26 A32 32 0 0 0 -19 -26Z"
              stroke="#a8754288"
              fill={i === page ? "#b076335c" : "none"}
            />
            <path d="M0 -45L8 -9 0 -3 -8 -9Z" fill="url(#ew-copper)" />
            <path d="M0 -42V-5L-7 -10Z" fill="#ffdf94" />
            <path
              transform="rotate(36)"
              d="M0 -94L5 -80 0 -74 -5 -80Z"
              fill="#eed28d"
            />
          </g>
        ))}
        <circle
          r="13"
          fill="url(#ew-jade)"
          stroke="url(#ew-copper)"
          strokeWidth="4"
        />
      </svg>
      {names.map((label, i) => {
        const a = (angle(i) * Math.PI) / 180,
          Icon = icons[i];
        return (
          <button
            key={label}
            title={label + " · Alt+" + (i + 1)}
            aria-keyshortcuts={"Alt+" + (i + 1)}
            style={{
              left: 50 + 30 * Math.sin(a) + "%",
              top: 50 - 30 * Math.cos(a) + "%",
            }}
            aria-pressed={page === i}
            onPointerEnter={() => hover(i)}
            onPointerLeave={() => hover(-1)}
            onFocus={() => hover(i)}
            onBlur={() => hover(-1)}
            onClick={() => travel(i)}
            className={i === 4 ? "ew-workshop" : ""}
          >
            <Icon />
            <span className="ew-sr">{label}</span>
          </button>
        );
      })}
      <span aria-hidden="true">{at < 0 ? "Paths" : names[at]}</span>
    </nav>
  );
}
