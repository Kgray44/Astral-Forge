import assert from "node:assert/strict";
import test from "node:test";
import { PerspectiveCamera, Vector3, Euler } from "three";
import { projection } from "./universes/emberwild/manuscript.js";

test("Ink on a lifted object shares the projection of the model at all window sizes", () => {
  for (const [width, height] of [
    [640, 600],
    [680, 700],
    [1100, 700],
    [1440, 900],
    [2560, 1080],
    [1920, 1080],
    [3840, 2160],
  ]) {
    const camera = new PerspectiveCamera(42, width / height, 0.12, 95);
    for (const kind of ["ledger", "book", "bench", "scroll"]) {
      for (const raise of [0, 0.1, 1]) {
        const { w, h, rx, ry, rz, cx, cy, f, spread } = projection(
          kind,
          width,
          height,
          camera.fov,
          raise,
        );
        assert.equal(spread, kind === "book" && width >= 880);
        for (const u of [-0.5, 0.5])
          for (const v of [-0.5, 0.5]) {
            const surface = new Vector3(u * w, -v * h, 0)
              .applyEuler(new Euler(rx, ry, rz, "YXZ"))
              .add(new Vector3(cx, -cy, -f))
              .multiplyScalar(0.68 / f)
              .project(camera);
            const ink = new Vector3(u * w, v * h, 0).applyEuler(
              new Euler(-rx, ry, -rz, "YXZ"),
            );
            const screenX = (ink.x + cx) / (1 - ink.z / f),
              screenY = (ink.y + cy) / (1 - ink.z / f);
            assert.ok(Math.abs((surface.x * width) / 2 - screenX) < 1e-6);
            assert.ok(Math.abs((surface.y * height) / 2 + screenY) < 1e-6);
            if (!raise)
              assert.ok(
                Math.abs(surface.x) < 0.96 && Math.abs(surface.y) < 0.9,
              );
          }
      }
    }
  }
});
