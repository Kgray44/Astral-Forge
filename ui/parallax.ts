import { useEffect } from "react";

// Write only to the surfaces that move. No app-wide style invalidation,
// React renders or permanent animation loop for pointer tracking.
export function useParallax(active: boolean) {
  useEffect(() => {
    if (!active) return;
    const targets = document.querySelectorAll<HTMLElement>(
      ".spatial-ui .sun, .spatial-ui .node, .spatial-ui aside, .spatial-ui .strip, .spatial-ui nav"
    );
    let raf = 0, x = 0, y = 0;
    function update() {
      raf = 0;
      for (const target of targets) {
        target.style.setProperty("--pan", x.toFixed(3));
        target.style.setProperty("--lift", y.toFixed(3));
      }
    }
    function move(event: PointerEvent) {
      if (event.pointerType !== "mouse" || event.buttons ||
          (event.target instanceof Element && event.target.closest(".globeGrip"))) return;
      x = 2 * event.clientX / innerWidth - 1;
      y = 2 * event.clientY / innerHeight - 1;
      if (!raf) raf = requestAnimationFrame(update);
    }
    function reset() {
      x = y = 0;
      if (!raf) raf = requestAnimationFrame(update);
    }
    window.addEventListener("pointermove", move);
    document.documentElement.addEventListener("pointerleave", reset);
    return () => {
      window.removeEventListener("pointermove", move);
      document.documentElement.removeEventListener("pointerleave", reset);
      cancelAnimationFrame(raf);
      for (const target of targets) {
        target.style.removeProperty("--pan");
        target.style.removeProperty("--lift");
      }
    };
  }, [active]);
}
