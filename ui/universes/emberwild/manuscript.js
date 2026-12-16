import * as T from "three";
import { random } from "./relics-mesh.js";

// Printed surface and semantic ink share a camera transform. CSS mirrors the
// Y axis, so the X and Z angles reverse. Depth stays in camera space.
export function projection(kind, width, height, fov, lift = 0) {
  const small = width < 880 || height < 570;
  const spread = kind === "book" && !small;
  const side = !small && (kind === "ledger" || kind === "bench");
  const w = small
    ? width * 0.77
    : side
      ? Math.min(width * 0.395, height * 0.67, 610)
      : Math.min(
          width * (spread ? 0.704 : 0.69),
          height * (spread ? 1.17 : 1.22),
        );
  const h = small
    ? height * 0.56
    : side
      ? height * 0.61
      : Math.min(
          height * 0.585,
          Math.max(0.48 * height, w * (spread ? 0.53 : 0.56)),
        );
  const cx = side ? Math.min(0.194 * width, 0.355 * height) : 0,
    cy = height * (lift * 0.106 - 0.007);
  const rx = (spread ? -0.19 : -0.103) - lift * 0.24,
    ry = side ? -0.159 : 0.031,
    rz = side ? -0.027 : 0.013;
  const f = (height * 0.5) / Math.tan((fov * Math.PI) / 360);
  const pose =
    "perspective(" +
    f +
    "px) translate(" +
    cx +
    "px," +
    cy +
    "px) rotateY(" +
    ry +
    "rad) rotateX(" +
    -rx +
    "rad) rotateZ(" +
    -rz +
    "rad) translate(-50%,-50%)";
  return { w, h, cx, cy, rx, ry, rz, f, pose, spread };
}

function vellum(spread) {
  const paper = document.createElement("canvas");
  const w = (paper.width = 1024),
    h = (paper.height = 768),
    c = paper.getContext("2d");
  const rng = random(9181);
  const edge = c.createLinearGradient(0, 0, 0, h);
  for (const [stop, col] of [
    [0, "#b27a3b"],
    [0.046, "#e7c78b"],
    [0.27, "#fff1c6"],
    [0.65, "#efdaaa"],
    [0.94, "#e9c888"],
    [1, "#9d6428"],
  ])
    edge.addColorStop(stop, col);
  c.fillStyle = edge;
  c.fillRect(0, 0, w, h);
  const fold = c.createLinearGradient(0, 0, w, 0);
  for (const [t, a] of [
    [0, 0.57],
    [0.035, 0.04],
    [0.13, 0],
    [0.39, 0.03],
    [0.46, 0.11],
    [0.492, 0.38],
    [0.5, 0.83],
  ]) {
    if (!spread && t > 0.39) continue;
    for (const x of new Set([t, 1 - t]))
      fold.addColorStop(x, "rgba(68,30,7," + a + ")");
  }
  c.fillStyle = fold;
  c.fillRect(0, 0, w, h);
  for (let i = 0; i < 31000; i++) {
    c.fillStyle = i % 4 ? "#ab642011" : "#fff9ac39";
    c.fillRect(w * rng(), h * rng(), rng() * 5 + 0.45, 1.4 * rng() + 0.3);
  }
  for (let i = 0; i < 130; i++) {
    c.fillStyle = "#7338120b";
    c.beginPath();
    c.ellipse(
      w * rng(),
      h * rng(),
      rng() * 20 + 1,
      rng() * 41,
      rng() * Math.PI,
      0,
      2 * Math.PI,
    );
    c.fill();
  }
  for (const side of [-1, 1]) {
    c.save();
    c.translate(side < 0 ? 0 : w, 0);
    c.scale(-side, 1);
    for (const [n, col] of [
      [17, "#8e5924"],
      [22, "#b38750"],
    ]) {
      c.strokeStyle = col;
      c.lineWidth = n === 17 ? 2.2 : 1;
      c.beginPath();
      c.moveTo(spread ? 486 : 512, n);
      c.lineTo(n + 23, n);
      c.lineTo(n, n + 23);
      c.lineTo(n, h - n - 23);
      c.lineTo(n + 23, h - n);
      c.lineTo(spread ? 486 : 512, h - n);
      c.stroke();
    }
    for (const v of [-1, 1]) {
      c.save();
      c.translate(0, v < 0 ? h : 0);
      c.scale(1, v);
      c.fillStyle = "#884621";
      c.strokeStyle = "#75411c";
      c.lineWidth = 2;
      c.beginPath();
      c.moveTo(13, 91);
      c.bezierCurveTo(4, 58, 31, 10, 114, 14);
      c.stroke();
      for (let i = 1; i < 8; i++) {
        const t = i * 0.19;
        c.beginPath();
        c.ellipse(
          14 + 70 * (1 - Math.cos(t)),
          79 - 65 * Math.sin(t),
          8,
          3.6,
          t - 1,
          0,
          Math.PI * 2,
        );
        c.fill();
      }
      c.fillStyle = "#feea99";
      c.beginPath();
      c.arc(21, 21, 5, 0, Math.PI * 2);
      c.fill();
      c.restore();
    }
    c.restore();
  }
  const map = new T.CanvasTexture(paper);
  map.colorSpace = T.SRGBColorSpace;
  return map;
}

// A pair of tapered brass leaves hugs each corner. Form them together so
// the bevel and its rolled lip catch the light in a single draw.
export function ferrules() {
  const plates = [];
  for (const sx of [-1, 1])
    for (const sy of [-1, 1]) {
      const plate = new T.Shape();
      const path = [
        [0.397, 0.513],
        [0.433, 0.528],
        [0.463, 0.521],
        [0.507, 0.533],
        [0.526, 0.512],
        [0.517, 0.463],
        [0.524, 0.432],
        [0.513, 0.39],
        [0.502, 0.429],
        [0.505, 0.453],
        [0.49, 0.477],
        [0.464, 0.501],
        [0.433, 0.506],
      ];
      for (const [i, [x, y]] of path.entries()) {
        if (!i) plate.moveTo(sx * x, sy * y);
        else plate.lineTo(sx * x, sy * y);
      }
      plate.closePath();
      plates.push(plate);
    }
  return new T.ExtrudeGeometry(plates, {
    depth: 0.048,
    bevelSize: 0.003,
    bevelThickness: 0.006,
    bevelSegments: 2,
    steps: 1,
  }).translate(0, 0, -0.037);
}

// Woven split tail, with a thread of gold on each selvedge. It bends over
// the lower board of the binding instead of intersecting its fore edge.
export function bookmark() {
  const cloth = new T.PlaneGeometry(1, 1, 12, 16);
  const pos = cloth.attributes.position,
    dye = [];
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i),
      t = 0.5 - pos.getY(i);
    const hem = Math.abs(x) > 0.4;
    const thread = hem ? new T.Color(0xf6c676) : new T.Color(0x932218);
    const lustre =
      0.8 + 0.17 * Math.cos(x * 12 + t * 4) + 0.05 * Math.sin(t * 43);
    dye.push(thread.r * lustre, thread.g * lustre, thread.b * lustre);
    pos.setXYZ(
      i,
      -0.352 + 0.041 * x + 0.008 * Math.sin(6 * t),
      -0.481 - 0.154 * t + (0.019 - 0.038 * Math.abs(x)) * t ** 8,
      -0.019 - 0.062 * t * t + 0.003 * Math.sin(9 * x - 3 * t),
    );
  }
  cloth.setAttribute("color", new T.Float32BufferAttribute(dye, 3));
  cloth.computeVertexNormals();
  return cloth;
}

function build(kind, spread, map) {
  const holder = new T.Group(),
    roll = kind === "scroll",
    book = kind === "book";
  const mat = (color, metalness = 0) =>
    new T.MeshStandardMaterial({
      color,
      metalness,
      roughness: 0.45,
      emissive: new T.Color(color).multiplyScalar(0.28),
    });
  const gilding = mat(0xe3ad59, 0.6),
    hide = mat(book ? 0x86341c : 0x395342),
    wood = mat(0x843a17),
    pages = mat(0xe3bb76),
    ribbon = mat(0xffffff);
  ribbon.vertexColors = true;
  ribbon.roughness = 0.94;
  ribbon.emissive.set(0x230502);
  const box = new T.BoxGeometry(),
    cylinder = new T.CylinderGeometry(1, 1, 1, 20);
  const list = new Map(),
    dummy = new T.Object3D();
  function part(g, m, x, y, z, w, h, d, angle = 0) {
    const key = g.uuid + m.uuid;
    if (!list.has(key)) list.set(key, { g, m, items: [] });
    dummy.position.set(x, y, z);
    dummy.scale.set(w, h, d);
    dummy.rotation.z = angle;
    dummy.updateMatrix();
    list.get(key).items.push(dummy.matrix.clone());
  }
  if (!roll) {
    part(box, hide, 0, -0.012, -0.059, 1.052, 1.064, 0.043);
    for (let i = 0; i < 5; i++)
      part(
        box,
        i % 2 ? wood : pages,
        0,
        -0.006,
        -0.037 + i * 0.004,
        1.017 - 0.003 * i,
        1.025 - 0.004 * i,
        0.0044,
      );
    const pin = new T.IcosahedronGeometry(1, 1);
    holder.add(new T.Mesh(ferrules(), gilding));
    holder.add(new T.Mesh(bookmark(), ribbon));
    for (const sx of [-1, 1]) {
      for (const sy of [-1, 1]) {
        part(pin, hide, sx * 0.506, sy * 0.509, 0.015, 0.012, 0.014, 0.006);
        part(pin, gilding, sx * 0.506, sy * 0.509, 0.018, 0.008, 0.01, 0.007);
        part(pin, gilding, sx * 0.517, sy * 0.291, -0.007, 0.009, 0.022, 0.012);
      }
    }
    if (spread) part(box, wood, 0, 0, -0.028, 0.064, 1.11, 0.035);
  } else {
    for (const side of [-1, 1]) {
      const y = 0.508 * side;
      part(cylinder, wood, 0, y, 0, 0.032, 1.105, 0.034, Math.PI / 2);
      part(cylinder, pages, 0, y, 0, 0.042, 1, 0.042, Math.PI / 2);
      for (const end of [-1, 1]) {
        part(
          cylinder,
          hide,
          end * 0.516,
          y,
          0,
          0.046,
          0.031,
          0.046,
          Math.PI / 2,
        );
        part(cylinder, wood, end * 0.547, y, 0, 0.03, 0.046, 0.03, Math.PI / 2);
        for (const [x, r] of [
          [0.503, 0.054],
          [0.529, 0.05],
          [0.543, 0.036],
          [0.562, 0.039],
        ]) {
          part(cylinder, gilding, end * x, y, 0, r, 0.009, r, Math.PI / 2);
        }
      }
    }
  }
  for (const { g, m, items } of list.values()) {
    const batch = new T.InstancedMesh(g, m, items.length);
    items.forEach((mx, i) => batch.setMatrixAt(i, mx));
    holder.add(batch);
  }
  const paper = new T.PlaneGeometry(1, 1, 64, 32),
    points = paper.attributes.position;
  for (let i = 0; i < points.count; i++) {
    const x = points.getX(i),
      y = points.getY(i);
    const curl = spread
      ? Math.sin(Math.PI * Math.pow(Math.abs(x) * 2, 0.56)) * 0.022 -
        0.012 * Math.exp(-Math.abs(x) * 31)
      : 0.005 * Math.cos(x * 9);
    points.setZ(
      i,
      curl +
        (roll ? 0.021 * Math.pow(2 * y, 12) : 0.004 * Math.cos(y * 14 + x * 4)),
    );
    points.setY(
      i,
      y +
        0.004 * Math.sin(9 * x + 3 * y) +
        0.002 * Math.sin(72 * x) * Math.pow(y * 2, 8),
    );
  }
  paper.computeVertexNormals();
  const ink = new T.MeshBasicMaterial({
    map,
    toneMapped: false,
    fog: false,
  });
  holder.add(new T.Mesh(paper, ink));
  return { holder, ink };
}

export function manuscript(camera, host) {
  const forms = new Map();
  const papers = new Map();
  let previous,
    current,
    raised = 0,
    transform = "";
  return function update(frame, width, height) {
    const { sheet, weather, motion, dt } = frame;
    const key =
      sheet === "book" && width >= 880 && height >= 570 ? "spread" : sheet;
    if (key !== previous) {
      if (current) current.holder.visible = false;
      previous = key;
      raised = 1;
      if (sheet) {
        if (!forms.has(key)) {
          const spread = key === "spread";
          if (!papers.has(spread)) papers.set(spread, vellum(spread));
          const form = build(sheet, spread, papers.get(spread));
          camera.add(form.holder);
          forms.set(key, form);
        }
        current = forms.get(key);
        current.holder.visible = true;
      } else host.removeAttribute("data-manuscript");
    }
    if (!sheet) return;
    raised = motion ? Math.max(0, raised - dt * 2.2) : 0;
    const { holder, ink } = current;
    const { w, h, cx, cy, rx, ry, rz, f, pose } = projection(
      sheet,
      width,
      height,
      camera.fov,
      raised ** 3,
    );
    const s = 0.68 / f;
    holder.position.set(cx * s, -cy * s, -0.68);
    holder.rotation.set(rx, ry, rz, "YXZ");
    holder.scale.set(s * w, s * h, s * h);
    ink.color.setRGB(
      0.87 + 0.13 * weather.sun,
      0.87 + 0.11 * weather.sun,
      0.93 - 0.15 * weather.warmth,
    );
    const signature = pose + w + "," + h;
    if (transform !== signature) {
      transform = signature;
      host.style.setProperty("--ew-w", w + "px");
      host.style.setProperty("--ew-h", h + "px");
      host.style.setProperty("--ew-pose", pose);
    }
    if (host.dataset.manuscript !== sheet) host.dataset.manuscript = sheet;
  };
}
