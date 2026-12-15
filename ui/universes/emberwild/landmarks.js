import * as T from "three";

// The water clock, bound volume and solar dial share the same brass casting.
export function createLandmarks(scene) {
  const group = new T.Group(),
    river = new T.Group(),
    book = new T.Group(),
    bench = new T.Group();
  scene.add(group);
  group.add(river, book, bench);
  const material = (color, metalness = 0, roughness = 0.77) =>
    new T.MeshStandardMaterial({ color, roughness, metalness });
  const brass = material(0xca904c, 0.72, 0.36),
    wood = material(0x573322),
    edge = material(0x3b241b),
    vellum = material(0xebcca1);
  const azure = material(0x66cccc, 0.2, 0.26);
  azure.emissive.set(0x25556b);
  const cube = new T.BoxGeometry(),
    ring = new T.TorusGeometry(1, 0.027, 8, 72),
    gem = new T.OctahedronGeometry(1);
  const post = new T.CylinderGeometry(0.86, 1, 1, 12);
  function put(parent, g, m, x, y, z, w, h = w, d = w) {
    const mesh = new T.Mesh(g, m);
    mesh.position.set(x, y, z);
    mesh.scale.set(w, h, d);
    mesh.castShadow = mesh.receiveShadow = true;
    parent.add(mesh);
    return mesh;
  }
  function panel(parent, x, y, z, width, height, ink, paper) {
    const canvas = document.createElement("canvas");
    canvas.width = 768;
    canvas.height = 384;
    const ctx = canvas.getContext("2d");
    const map = new T.CanvasTexture(canvas);
    map.colorSpace = T.SRGBColorSpace;
    const face = new T.MeshStandardMaterial({
      map,
      roughness: 0.86,
      emissiveMap: map,
      emissive: 0x585349,
    });
    put(parent, new T.PlaneGeometry(width, height), face, x, y, z);
    let previous;
    return (lines) => {
      const key = lines.join("\n");
      if (key === previous) return;
      previous = key;
      ctx.fillStyle = paper;
      ctx.fillRect(0, 0, 768, 384);
      const shade = ctx.createLinearGradient(0, 0, 768, 0);
      for (const [x, c] of [
        [0, "#38190088"],
        [0.07, "#0000"],
        [0.7, "#fff1"],
        [1, "#5b381b44"],
      ])
        shade.addColorStop(x, c);
      ctx.fillStyle = shade;
      ctx.fillRect(0, 0, 768, 384);
      ctx.strokeStyle = ink;
      ctx.lineWidth = 3;
      ctx.strokeRect(16, 16, 736, 352);
      ctx.textAlign = "center";
      ctx.fillStyle = ink;
      lines.forEach((line, i) => {
        ctx.font =
          i === 0
            ? "bold 49px Georgia"
            : i === 1
              ? "italic 44px Georgia"
              : "32px Georgia";
        ctx.fillText(line, 384, 98 + i * 101, 675);
      });
      map.needsUpdate = true;
    };
  }
  for (const x of [-1.88, 1.88]) {
    put(river, post, edge, x, 0.94, 0, 0.21, 2.6, 0.21);
    for (const y of [0.55, 1.1, 2.18])
      put(river, post, brass, x, y, 0, 0.25, 0.09, 0.25);
    put(river, gem, azure, x, 2.53, 0, 0.16, 0.35, 0.16);
  }
  put(river, cube, edge, 0, 1.65, 0, 3.74, 1.55, 0.25);
  const clock = panel(river, 0, 1.65, 0.134, 3.47, 1.4, "#e6e7ba", "#183938");
  const race = put(river, ring, brass, -2.85, 1.15, 0.06, 1.16);
  for (let i = 0; i < 12; i++) {
    const a = (i * Math.PI) / 6;
    put(
      race,
      cube,
      wood,
      Math.cos(a) * 0.56,
      Math.sin(a) * 0.56,
      0,
      1,
      0.065,
      0.23,
    ).rotation.z = a;
    put(
      race,
      cube,
      brass,
      Math.cos(a),
      Math.sin(a),
      0,
      0.16,
      0.09,
      0.38,
    ).rotation.z = a;
  }
  put(book, post, wood, 0, 0.62, 0, 0.48, 1.44, 0.48);
  const lectern = new T.Group();
  book.add(lectern);
  lectern.position.y = 1.65;
  lectern.rotation.x = -0.44;
  put(lectern, cube, edge, 0, 0, -0.2, 4.73, 2.18, 0.24);
  let content;
  for (const sign of [-1, 1]) {
    const page = new T.Group();
    lectern.add(page);
    page.rotation.y = sign * 0.115;
    put(page, cube, wood, sign * 1.08, 0, 0, 2.2, 2.02, 0.15);
    put(page, cube, vellum, sign * 1.055, 0, 0.11, 2.07, 1.92, 0.14);
    const write = panel(
      page,
      sign * 1.055,
      0,
      0.19,
      2.06,
      1.9,
      "#512f18",
      "#ecd6aa",
    );
    if (sign > 0) content = write;
    else write(["❦", "The Chronicle", "E C H O"]);
  }
  put(lectern, cube, brass, 0, 0, 0.08, 0.065, 2.1, 0.1);
  for (const x of [-1.88, 1.88])
    put(bench, post, wood, x, 0.52, 0, 0.16, 1.08, 0.17);
  for (let i = -3; i <= 3; i++)
    put(bench, cube, i % 2 ? wood : edge, 0, 1, i * 0.36, 4.7, 0.24, 0.35);
  put(bench, post, brass, 0, 1.23, 0, 0.7, 0.2, 0.7);
  const dial = new T.Group();
  bench.add(dial);
  dial.position.y = 2.22;
  put(dial, ring, brass, 0, 0, 0, 1);
  put(dial, ring, brass, 0, 0, 0, 0.79).rotation.y = 0.73;
  const arm = put(dial, ring, brass, 0, 0, 0, 0.91);
  for (let i = 0; i < 36; i++) {
    const a = (i * Math.PI) / 18;
    put(
      dial,
      cube,
      brass,
      Math.sin(a) * 0.93,
      Math.cos(a) * 0.93,
      0,
      0.025,
      i % 3 === 0 ? 0.2 : 0.09,
      0.043,
    ).rotation.z = -a;
  }
  const lens = put(dial, gem, azure, 0, 0, 0, 0.29, 0.57, 0.29);
  for (const x of [1.28, 1.62, 1.9]) {
    put(bench, post, vellum, -x, 1.29, x - 1.3, 0.12, 1.18, 0.12).rotation.x =
      1.55;
    put(bench, post, brass, -x, 1.29, x - 1.3, 0.132, 0.09, 0.132).rotation.x =
      1.55;
    put(
      bench,
      gem,
      azure,
      x,
      1.53,
      x - 1.3,
      0.16,
      0.21 + (2 - x) * 0.46,
      0.16,
    ).rotation.z = 1.61 - x;
  }
  return {
    update({ page, time, weather, data, chapter }) {
      river.visible = page === 2;
      book.visible = page === 3;
      bench.visible = page === 4;
      if (river.visible) {
        race.rotation.z = time * 0.23;
        const entries = data.relics
          .filter((r) => r.observed != null && r.metric.value != null)
          .slice(0, 2);
        clock([
          "✧   Present signals   ✧",
          ...entries.map(
            (r) => r.label + "   " + r.reading + " · " + r.quality,
          ),
        ]);
      }
      if (book.visible)
        content(
          chapter
            ? [chapter.name, chapter.line, chapter.stamp]
            : ["Echo", "Select a window", "Recorded readings"],
        );
      if (bench.visible) {
        arm.rotation.x = weather.sun * 2.4 + 0.22;
        lens.rotation.y = time * 0.35;
        azure.color.set(0x4975b4).lerp(new T.Color(0xfbc376), weather.sun);
      }
    },
    dispose() {},
  };
}
