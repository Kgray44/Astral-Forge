import { useLayoutEffect, useRef } from "react";

// The shell handles 3D orbit and angular momentum. Capture on its own
// surface so its native listeners keep receiving moves beyond the rim.
export function GlobeGrip({ children, active }) {
  const grip = useRef();
  useLayoutEffect(() => {
    if (!active) return;
    const wrap = grip.current;
    const surface = wrap.querySelector(".astral-shell") ?? wrap;
    const center = wrap.closest(".sun");
    let drag, angle = 0;
    function start(e) {
      if (!e.isPrimary || e.button !== 0 || drag) {
        e.stopImmediatePropagation();
        return;
      }
      surface.setPointerCapture(e.pointerId);
      drag = { id: e.pointerId, x: e.clientX, y: e.clientY, angle };
      center.dataset.grabbed = "true";
    }
    function move(e) {
      if (!drag || e.pointerId !== drag.id) return;
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
      // Radial resistance keeps the projection tethered to its source.
      const k = 22 / (92 + Math.hypot(dx, dy));
      center.style.setProperty("--pull", dx * k + "px " + dy * k + "px");
      if (surface === wrap) {
        angle = drag.angle + dx * .6 + dy * .25;
        wrap.style.rotate = angle + "deg";
      }
    }
    function end(e) {
      if (!drag || (e.pointerId != null && drag.id !== e.pointerId)) return;
      const { id } = drag;
      drag = undefined;
      if (surface.hasPointerCapture(id)) surface.releasePointerCapture(id);
      delete center.dataset.grabbed;
      center.style.removeProperty("--pull");
      if (e.type === "blur" || e.type === "lostpointercapture")
        surface.dispatchEvent(new PointerEvent("pointercancel", { pointerId: id }));
    }
    surface.addEventListener("pointerdown", start, true);
    surface.addEventListener("pointermove", move);
    surface.addEventListener("pointerup", end);
    surface.addEventListener("pointercancel", end);
    surface.addEventListener("lostpointercapture", end);
    window.addEventListener("blur", end);
    return () => {
      end({ type: "blur" });
      surface.removeEventListener("pointerdown", start, true);
      surface.removeEventListener("pointermove", move);
      surface.removeEventListener("pointerup", end);
      surface.removeEventListener("pointercancel", end);
      surface.removeEventListener("lostpointercapture", end);
      window.removeEventListener("blur", end);
    };
  }, [active]);
  return <div ref={grip} className="globeGrip" title={active ? "Drag to spin · Release to coast" : undefined}>
    {children}
  </div>;
}
