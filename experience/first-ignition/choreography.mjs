export const reveal = 12.4,
  arrival = 14.3;
export const acts = [
  ["OBSERVE.", 0.74, 2.88],
  ["UNDERSTAND.", 2.92, 5.08],
  ["REFINE.", 5.15, 7.74],
  ["TRANSCEND.", 7.86, 9.97],
];
export const hits = [5.57, 6.07, 6.57, 7.07];
export const mix = (a, b, t) => a + (b - a) * t;
export function ease(a, b, t) {
  const u = Math.min(1, Math.max(0, (t - a) / (b - a)));
  return u * u * (3 - 2 * u);
}
export function cue(t, wake = false) {
  const gather = ease(1.9, 4.65, t),
    forge = ease(4.35, 5.98, t),
    lift = ease(6.47, 8.67, t);
  const birth = ease(7.64, 8.85, t),
    seal = ease(8.45, 10.34, t),
    core = ease(reveal, arrival, t);
  return {
    gather,
    forge,
    lift,
    birth,
    seal,
    core,
    flash: Math.exp(-(((t - 8.87) / 0.31) ** 2)),
    heat: hits.reduce((v, h) => v + Math.exp(-(((t - h) / 0.14) ** 2)), 0),
    height: wake
      ? mix(1480, 1080, core)
      : 1390 -
        410 * ease(0, 3, t) -
        106 * gather -
        131 * forge +
        650 * lift +
        363 * seal -
        676 * core,
    aim: wake
      ? -110 * (1 - core)
      : -92 * gather - 319 * forge + 210 * lift - 106 * seal + 307 * core,
    angle: wake ? 0 : -0.54 * gather + 1.05 * forge - 0.51 * lift,
    pitch: wake ? 0 : 0.81 * gather - 0.44 * forge - 0.37 * lift,
  };
}
export const modes = {
  "First Ignition": arrival,
  Awakening: 1.85,
  Reconnection: 0.76,
  Performance: 1.55,
  "Reduced motion": 0.42,
  Instant: 0,
};
export const startup = (pref, seen, reduced) =>
  reduced && pref !== "Instant"
    ? "Reduced motion"
    : Object.hasOwn(modes, pref)
      ? pref
      : seen
        ? "Awakening"
        : "First Ignition";
