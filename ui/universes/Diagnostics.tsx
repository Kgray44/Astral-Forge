import { softwareCap, type Preferences } from "./registry";
import type { StageState } from "./emberwild/Stage";
import { useEffect, useState } from "react";

export function Diagnostics({
  stage,
  p,
  transition,
}: {
  stage: StageState;
  p: Preferences;
  transition: number | null;
}) {
  const [heap, set] = useState<number>();
  useEffect(() => {
    const read = () =>
      set(
        (performance as Performance & { memory?: { usedJSHeapSize: number } })
          .memory?.usedJSHeapSize,
      );
    const node = document.querySelector("footer details");
    node?.addEventListener("toggle", read);
    return () => node?.removeEventListener("toggle", read);
  }, []);
  const s = stage.stats;
  const duration = (ms: number | null) =>
    ms ? ms.toFixed(1) + " ms" : "unavailable";
  return (
    <div
      className="ew-report"
      data-skipped-faces={s?.culledFaces}
      data-visibility-bytes={s?.visibilityBytes}
    >
      <strong>
        Presentation ·{" "}
        {p.universe === "astral"
          ? p.flat
            ? "Flat"
            : "Spatial"
          : p.folio || stage.failure
            ? "Folio"
            : p.profile}
      </strong>
      <p>
        Last switch to shell frame {duration(transition)} · Woodland releases{" "}
        {stage.released}
        <br />
        Estimated JS heap at open{" "}
        {heap ? (heap / 1048576).toFixed(1) + " MiB" : "unavailable"}
      </p>
      {s && (
        <p>
          {s.software && (
            <>
              Software rendering · {softwareCap(p)} FPS limit
              {softwareCap(p) > 1 &&
                p.profile !== "Gaming" &&
                p.animation &&
                " · ambient motion up to 1 FPS"}
              {" · reduced scene detail · no sky probe or shadow pass"}
              <br />
            </>
          )}
          First woodland draw {duration(s.initMs)} · {s.frames} frames ·{" "}
          {s.scale.toFixed(2)}×
          <br />
          Last selection to draw submission {duration(s.selectionMs)}
          <br />
          Draw interval median {duration(s.frameMs)} · p95 {duration(s.p95)} ·{" "}
          {s.pacingSamples} intervals
          <br />
          Main thread median {duration(s.submitMs)} · GPU timer{" "}
          {duration(s.gpuMs)}
          <br />
          {s.calls} draw calls · {s.triangles.toLocaleString()} triangles ·{" "}
          {s.particles} particles
          {s.visibilityBytes > 0 && (
            <>
              <br />
              Offscreen grove · {s.culledFaces.toLocaleString()} triangles
              skipped · {Math.ceil(s.visibilityBytes / 1024)} KiB index and
              placement copies
            </>
          )}
          <br />
          {s.programs} shaders · {s.geometries} geometries · {s.textures}{" "}
          textures
          <br />
          Estimated arrays {s.geometryMiB.toFixed(1)} MiB · RGBA textures{" "}
          {s.textureMiB.toFixed(1)} MiB
          <br />
          Depth of field ·{" "}
          {s.lensMiB
            ? s.lensMiB.toFixed(1) + " MiB estimated color and depth"
            : s.lensUnavailable
              ? "HDR buffer unavailable"
              : "inactive"}
        </p>
      )}
      <p>
        Process CPU, GPU load, resident RAM and VRAM unavailable here. Open{" "}
        {p.universe === "emberwild" ? "River" : "Signals"} → Overhead for UI
        timing.
      </p>
    </div>
  );
}
