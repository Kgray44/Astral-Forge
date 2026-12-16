import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import { createWoodland } from "./universes/emberwild/woodland.js";
import { canopyProjection } from "./universes/emberwild/woodlandSurface.js";
import { capstan } from "./universes/emberwild/relics-instruments.js";
import { createRelics } from "./universes/emberwild/relics.js";
import { createRelicShade } from "./universes/emberwild/relic-shade.js";

// Synthetic readings. Exercise real geometry, raycasts and texture invalidation.
// Capture drawing commands in place of a DOM. No GPU or font claims here.
function canvas() {
  const words = [];
  const outlines = [];
  const noop = () => {};
  const ctx = {
    fillText: (text) => words.push(text),
    strokeText(text) {
      outlines.push({ text, ink: this.strokeStyle, width: this.lineWidth });
    },
    fillRect: noop,
    clearRect: () => {
      words.length = 0;
      outlines.length = 0;
    },
    createRadialGradient: () => ({ addColorStop: noop }),
    setTransform: noop,
    beginPath: noop,
    moveTo: noop,
    bezierCurveTo: noop,
    stroke: noop,
    save: noop,
    restore: noop,
    scale: noop,
  };
  return { words, outlines, getContext: () => ctx };
}
const frame = () => ({
  motion: false,
  weather: { sun: 1, rain: 0, snow: 0 },
  page: 0,
  dt: 1 / 60,
  time: 0,
  intensity: 0.5,
  selected: "",
  data: {
    activity: 0.32,
    cpu: 0.2,
    thermal: 0.6,
    wind: 0.1,
    warnings: [],
    relics: [
      "cpu",
      "gpu",
      "memory",
      "storage",
      "network",
      "igpu",
      "battery",
      "thermal",
    ].map((family, i) => ({
      id: String(i),
      family,
      label: family,
      metric: {
        name: "Sample",
        source: "Synthetic",
        value: 1,
        quality: "Measured",
      },
      level: 0.2,
      incoming: i === 3 ? 0.2 : null,
      outgoing: i === 3 ? 0.33 : null,
      reading: "1.0 %",
      quality: "Measured",
      details: [],
    })),
  },
});
const camera = new T.PerspectiveCamera(42, 16 / 9, 0.12, 95);
camera.position.set(0, 3.25, 10);
camera.lookAt(0, 2.45, 0);
camera.updateMatrixWorld();
function create(tier, shade, canopy) {
  const scene = new T.Scene(),
    ray = new T.Raycaster();
  const input = frame();
  const relics = createRelics(
    scene,
    {
      tier,
      detail: tier,
      textures: tier,
      particles: tier,
    },
    shade,
    canopy,
  );
  function update() {
    relics.update(input);
    scene.updateMatrixWorld(true);
  }
  function pick(id) {
    const focus = relics.focus(id);
    assert.ok(focus);
    const ndc = focus.clone().project(camera);
    assert.ok(Math.abs(ndc.x) < 1 && Math.abs(ndc.y) < 1);
    ray.setFromCamera(ndc, camera);
    return relics.pick(ray);
  }
  update();
  return { scene, relics, input, update, pick };
}

test("Emberwild relics", async (t) => {
  const previous = globalThis.document;
  globalThis.document = { createElement: canvas };
  t.after(() => {
    if (previous) globalThis.document = previous;
    else delete globalThis.document;
  });
  await t.test("the canopy crosses the seal, gems, hinges and engraving", () => {
    const forestScene = new T.Scene();
    const shade = createRelicShade();
    const forest = createWoodland(forestScene, {
      tier: 1,
      plants: 1,
      detail: 1,
      textures: 1,
      particles: 0,
      occlusion: true,
      water: true,
      shadows: true,
    }, null, shade);
    const { scene, input, relics } = create(1, shade, forest.canopy);
    try {
      const ground = forestScene.children.find((mesh) => mesh.material.aoMap);
      const floor = { ...T.ShaderLib.standard, uniforms: {} };
      ground.material.onBeforeCompile(floor);
      const receivers = new Set();
      scene.traverse(({ material }) => {
        if (material?.isShaderMaterial || (material?.isMeshStandardMaterial && material.map))
          receivers.add(material);
      });
      let gems = 0, faces = 0, rock = 0, bronze = 0;
      for (const material of receivers) {
        const shader = material.isShaderMaterial
          ? { vertexShader: material.vertexShader,
              fragmentShader: material.fragmentShader, uniforms: {} }
          : { ...T.ShaderLib.standard, uniforms: {} };
        material.onBeforeCompile(shader);
        const u = shader.uniforms;
        assert.equal(u.leafCover.value, ground.material.map);
        assert.equal(u.groveSun, floor.uniforms.groveSun);
        assert.equal(u.skyDay, floor.uniforms.day);
        assert.equal(u.skyRain, floor.uniforms.rain);
        assert.ok(shader.vertexShader.includes(canopyProjection));
        assert.match(shader.vertexShader, /leafUv = canopyUv\(/);
        assert.equal(shader.fragmentShader.split("texture2D(leafCover,").length, 2);
        if (material.isShaderMaterial) {
          assert.match(shader.fragmentShader, /getShadowMask\(\) \* .*clearingLight/);
          gems++;
        } else {
          assert.match(shader.fragmentShader, /reflectedLight.directSpecular \*=/);
          if (u.toolpaths) {
            assert.match(shader.fragmentShader, /float pathTime/);
            faces++;
          } else if (u.shadeStones) rock++;
          else if (shader.fragmentShader.includes("fileMarks")) bronze++;
        }
      }
      assert.deepEqual([gems, faces, rock, bronze], [9, 12, 1, 1]);
      for (const west of [0, 1]) {
        input.weather.west = west;
        input.weather.rain = west;
        forest.update(input);
        assert.equal(forest.canopy.groveSun.value.x, west * 18 - 9);
        assert.equal(forest.canopy.skyRain.value, west);
      }
    } finally {
      relics.dispose();
      forest.dispose();
    }
  });
  await t.test(
    "stone shade follows physical mountings and clears on a route change",
    () => {
      const shade = createRelicShade();
      const { scene, input, update, relics } = create(1, shade);
      const shader = { ...T.ShaderLib.standard, uniforms: {} };
      shade.receive(new T.MeshStandardMaterial()).onBeforeCompile(shader);
      assert.match(shader.vertexShader, /modelMatrix \* vec4\(transformed/);
      assert.match(shader.fragmentShader, /outgoingLight \*= mix/);
      const { casters, shadeStones, shadeDrift } = shader.uniforms;
      const positions = shadeStones.value;
      const plate = scene.getObjectByName("cpu inlay");
      assert.equal(casters.value, 8);
      assert.ok(
        plate.castShadow &&
          plate.receiveShadow &&
          plate.material.depthWrite &&
          plate.material.depthTest,
      );
      const match = () => {
        const origin = plate.getWorldPosition(new T.Vector3());
        const disc = positions[0];
        assert.ok(
          origin.distanceTo(new T.Vector3(disc.x, disc.y, disc.z)) < 1e-6,
        );
      };
      match();
      input.weather.west = 0;
      input.selected = "0";
      input.motion = true;
      input.dt = 0.14;
      const start = positions[0].clone();
      update();
      match();
      assert.ok(positions[0].z > start.z && shadeDrift.value.x > 0);
      input.dt = 0.35;
      input.weather.west = 1;
      update();
      match();
      assert.ok(shadeDrift.value.x < 0 && positions[0].w > start.w);
      assert.equal(casters.value, 1);
      input.page = 2;
      update();
      assert.equal(casters.value, 0);
      assert.equal(shadeStones.value, positions);
      relics.dispose();
    },
  );
  await t.test(
    "the eight mountings retain 24 depth casters and compact lit faces",
    () => {
      const { scene, input, update, relics } = create(1);
      const parts = scene
        .getObjectsByProperty("type", "Mesh")
        .filter((mesh) => mesh.userData.relicId != null);
      assert.equal(parts.filter((part) => part.castShadow).length, 24);
      for (const row of input.data.relics) {
        const housing = parts.filter(
          (part) => part.userData.relicId === row.id,
        );
        assert.equal(housing.length, 4);
        for (const part of housing) {
          assert.equal(part.castShadow, !part.name.endsWith(" mechanism"));
          assert.ok(
            part.receiveShadow &&
              part.material.depthTest &&
              part.material.depthWrite,
          );
          const { index, attributes } = part.geometry;
          if (part.name.endsWith(" mineral")) {
            assert.equal(attributes.uv, undefined);
            continue;
          }
          assert.ok(index.array.every((i) => i < attributes.position.count));
          assert.equal(attributes.normal.count, attributes.position.count);
          assert.equal(attributes.uv.count, attributes.position.count);
          if (!part.name.endsWith(" inlay")) continue;
          const bytes = Object.values(attributes).reduce(
            (sum, attr) => sum + attr.array.byteLength,
            index.array.byteLength,
          );
          // The same eight bands of forty quads, formerly six 44-byte
          // position/color/normal/uv records per quad.
          assert.equal(index.count, 8 * 40 * 6);
          assert.ok(bytes < index.count * 44 * 0.75);
          assert.equal(part.material.roughnessMap, null);
        }
      }
      const face = scene.getObjectByName("cpu inlay");
      const shader = {
        fragmentShader: T.ShaderLib.standard.fragmentShader,
        uniforms: {},
      };
      face.material.onBeforeCompile(shader);
      const section = shader.uniforms.stoneSection.value;
      const oldWidth = section.z;
      assert.match(shader.fragmentShader, /length\(dFdx\(vViewPosition\)\)/);
      assert.doesNotMatch(
        shader.fragmentShader,
        /totalEmissiveRadiance \+= diffuseColor/,
      );
      input.data.relics[0].family = "network";
      update();
      assert.notEqual(section.z, oldWidth);
      assert.ok(
        face.material.emissiveMap.image.words.includes(
          input.data.relics[0].reading,
        ),
      );
      relics.dispose();
    },
  );
  await t.test(
    "each supported tier exposes eight distinct targets in both arrangements",
    () => {
      for (let tier = 0; tier < 4; tier++) {
        const { scene, relics, input, update, pick } = create(tier);
        for (const page of [0, 1]) {
          input.page = page;
          update();
          for (const row of input.data.relics)
            assert.equal(pick(row.id), row.id);
          scene.traverseVisible((obj) => {
            if (obj.isMesh)
              assert.ok(
                obj.geometry.attributes.position.array.every(Number.isFinite),
              );
          });
        }
        input.data.relics.length = 1;
        update();
        assert.equal(relics.focus("1"), null);
        relics.dispose();
      }
    },
  );
  await t.test(
    "the amber Heart is a closed shell with shared grain and live warning light",
    () => {
      const { scene, relics, input, update } = create(1);
      const seed = scene.getObjectByName("Amber seed");
      const { geometry, material } = seed;
      const {
        index,
        attributes: { position, normal },
      } = geometry;
      assert.equal(position.count, 86);
      assert.equal(index.count, 168 * 3);
      assert.equal(normal.count, position.count);
      const edges = new Set();
      for (let i = 0; i < index.count; i++) {
        const a = index.getX(i);
        const b = index.getX(i % 3 === 2 ? i - 2 : i + 1);
        assert.ok(a < position.count && a !== b);
        edges.add(a + "," + b);
      }
      assert.equal(edges.size, index.count);
      for (const edge of edges)
        assert.ok(edges.has(edge.split(",").reverse().join(",")));
      const ray = new T.Raycaster(
        new T.Vector3(0, 2.73, 3),
        new T.Vector3(0, 0, -1),
      );
      assert.ok(ray.intersectObject(seed).length > 0);
      for (const mesh of seed.parent.getObjectsByProperty("type", "Mesh")) {
        for (const attr of Object.values(mesh.geometry.attributes))
          assert.ok(attr.array.every(Number.isFinite));
      }
      const { strata, heat, energy, keyDirection, daylight } =
        material.uniforms;
      const grain = scene.getObjectByName("cpu inlay").material.map;
      assert.equal(strata.value, grain);
      assert.equal(
        seed.parent.getObjectsByProperty("type", "PointLight").length,
        1,
      );
      assert.equal(heat.value, 0);
      input.data.activity = null;
      input.data.warnings = ["Test warning"];
      input.weather.west = 0.1;
      input.weather.rain = 1;
      update();
      assert.equal(energy.value, 0.33);
      assert.equal(heat.value, 1);
      assert.ok(keyDirection.value.x < 0 && daylight.value < 0.3);
      input.data.warnings = [];
      input.data.activity = 0.5;
      input.weather.west = 0.9;
      input.weather.rain = 0;
      update();
      assert.equal(heat.value, 0);
      assert.ok(energy.value > 0.33 && keyDirection.value.x > 0);
      assert.equal(seed.geometry, geometry);
      assert.equal(seed.material, material);
      relics.dispose();
    },
  );
  await t.test(
    "inlay refreshes preserve the mesh and repeated frames reuse the texture",
    () => {
      const { scene, relics, input, update } = create(1);
      const plate = scene
        .getObjectsByProperty("type", "Mesh")
        .find((m) => m.userData.relicId === "0");
      const {
        geometry,
        material: { emissiveMap: mask },
      } = plate;
      const v = mask.version;
      update();
      assert.equal(mask.version, v);
      input.data.relics[0].reading = "42.1 %";
      update();
      assert.ok(mask.image.words.includes("42.1 %"));
      assert.equal(plate.geometry, geometry);
      Object.assign(input.data.relics[0], {
        reading: "—",
        quality: "Stale",
        level: null,
      });
      update();
      assert.ok(mask.image.words.includes("Stale"));
      assert.ok(!mask.image.words.includes("42.1 %"));
      let released = 0;
      geometry.addEventListener("dispose", () => released++);
      input.data.relics[0].family = "cooling";
      update();
      assert.equal(released, 1);
      relics.dispose();
    },
  );
  await t.test(
    "heat belongs to one identified adapter and expires with its sensor",
    () => {
      const { scene, relics, input, update } = create(1);
      const gpu = scene
        .getObjectsByProperty("type", "Mesh")
        .find((m) => m.userData.relicId === "1");
      const heat = gpu.parent.children.find((m) => m.material.uniforms?.heat)
        .material.uniforms.heat;
      const sensor = input.data.relics[7];
      sensor.id = "temp";
      input.data.relics[1].metric.device = "adapter-a";
      sensor.metric.device = "adapter-b";
      update();
      assert.equal(heat.value, 0);
      sensor.metric.device = "adapter-a";
      update();
      assert.equal(heat.value, sensor.level);
      sensor.level = null;
      update();
      assert.equal(heat.value, 0);
      relics.dispose();
    },
  );
  await t.test(
    "inspection clears the sightline and removes covered ray targets",
    () => {
      const { scene, relics, input, update, pick } = create(1);
      const present = () => {
        const ids = new Set();
        scene.traverseVisible((obj) => {
          if (obj.userData.relicId) ids.add(obj.userData.relicId);
        });
        return [...ids];
      };
      input.selected = "0";
      update();
      assert.deepEqual(present(), ["0"]);
      assert.equal(relics.focus("3"), null);
      assert.equal(pick("0"), "0");
      input.selected = "2";
      input.page = 1;
      update();
      assert.deepEqual(present(), ["2"]);
      assert.equal(pick("2"), "2");
      input.selected = "";
      input.page = 0;
      input.heart = true;
      update();
      assert.deepEqual(present(), []);
      input.heart = false;
      update();
      assert.equal(present().length, 8);
      assert.equal(pick("3"), "3");
      relics.dispose();
    },
  );
  await t.test(
    "physical cores come from explicit IDs and ungrouped LPs stay unassigned",
    () => {
      const { scene, relics, input, update } = create(1);
      const logical = (index, name) => ({
        key: "lp.0," + index,
        metric: {
          name: name + " · LP 0," + index,
          unit: "%",
          value: 12,
          quality: "Measured",
        },
        reading: "12.0 %",
      });
      input.selected = "0";
      input.data.relics[0].details = [
        logical(0, "Core 10"),
        logical(1, "Core 10"),
        logical(2, "Processor"),
        logical(3, "Core 31"),
      ];
      update();
      const petals = scene
        .getObjectsByProperty("type", "Mesh")
        .filter((m) => m.material.emissiveMap && !m.userData.relicId);
      assert.equal(petals.length, 4);
      const mount = scene.getObjectByName("lens spindle");
      const frame = mount.geometry;
      const full = frame.index.count;
      assert.equal(frame.drawRange.count, full);
      const words = petals.flatMap((m) => m.material.emissiveMap.image.words);
      assert.ok(words.includes("Core 10") && words.includes("Core 31"));
      assert.ok(words.includes("LP 0,1"));
      assert.ok(!words.includes("LP 0,2"));
      assert.ok(words.includes("Processor · LP 0,2"));
      const selected = scene.getObjectByName("cpu inlay");
      assert.ok(
        selected.material.emissiveMap.image.words.includes("Synthetic"),
      );
      assert.ok(
        selected.parent.position.distanceTo(new T.Vector3(-1.2, 2.37, 1.94)) <
          1e-6,
      );
      input.data.relics[0].details.push(logical(8, "Core 42"));
      input.detailPage = 1;
      update();
      assert.ok(petals[0].material.emissiveMap.image.words.includes("Core 42"));
      assert.equal(petals.filter((m) => m.visible).length, 1);
      const one = frame.drawRange.count;
      assert.ok(one > 0 && one < full && one % 3 === 0);
      const exposed = new T.Box3();
      for (let i = 0; i < one; i++) {
        const point = new T.Vector3().fromBufferAttribute(
          frame.attributes.position,
          frame.index.getX(i),
        );
        exposed.expandByPoint(point);
      }
      // The upper rim and the bridge remain. No empty right or lower rim.
      assert.ok(exposed.max.y > 1 && exposed.min.x < -1.9);
      assert.ok(exposed.max.x < 0.7 && exposed.min.y > -0.3);
      const temperature = input.data.relics[0].details[4];
      temperature.key = "die";
      temperature.metric.name = "CPU die temperature";
      update();
      const face = petals[0].material.emissiveMap.image.words;
      assert.ok(face.includes("CPU die") && face.includes("temperature"));
      input.journal = true;
      update();
      assert.ok(petals.every((m) => !m.visible));
      assert.equal(mount.parent.visible, false);
      input.journal = false;
      input.detailPage = 0;
      update();
      assert.equal(mount.parent.visible, true);
      assert.equal(mount.geometry, frame);
      assert.equal(frame.drawRange.count, full);
      relics.dispose();
    },
  );
  await t.test(
    "four carved leaves reuse the primary lamp, grain and cutter on publication",
    () => {
      const { scene, relics, input, update } = create(1);
      const row = input.data.relics[0];
      input.selected = row.id;
      row.details = Array.from({ length: 4 }, (_, i) => ({
        key: "power." + i,
        metric: { ...row.metric, name: "Power " + i, unit: "W" },
        reading: "1.0 W",
      }));
      update();
      const primary = scene.getObjectByName("cpu inlay");
      const leaves = scene
        .getObjectsByProperty("type", "Mesh")
        .filter(
          (m) => m.visible && m.material.emissiveMap && !m.userData.relicId,
        );
      assert.equal(leaves.length, 4);
      const grain = primary.material.map.image;
      assert.equal(grain.data.byteLength, 256 * 256 * 4);
      assert.ok(
        grain.data.some((value, i) => i % 4 === 3 && value !== grain.data[3]),
      );
      const lamps = scene.getObjectsByProperty("type", "PointLight");
      const offsets = new Set();
      const shaders = [primary, ...leaves].map(({ material }) => {
        assert.equal(material.map, primary.material.map);
        assert.equal(material.toolpaths, primary.material.toolpaths);
        assert.ok(material.emissiveMap.premultiplyAlpha);
        const { outlines } = material.emissiveMap.image;
        assert.ok(outlines.length >= 3);
        assert.ok(outlines.every((o) => o.width <= 1.5 && o.ink !== "#000"));
        const shader = {
          fragmentShader: T.ShaderLib.standard.fragmentShader,
          uniforms: {},
        };
        material.onBeforeCompile(shader);
        assert.match(shader.fragmentShader, /perturbNormalArb/);
        assert.match(shader.fragmentShader, /float pathTime/);
        assert.ok(
          lamps.some(
            (lamp) => lamp.position === shader.uniforms.readingLamp.value,
          ),
        );
        offsets.add(shader.uniforms.stoneOffset.value.toArray().join());
        return shader;
      });
      assert.equal(offsets.size, 5);
      assert.equal(
        new Set(shaders.map((s) => s.uniforms.readingLamp.value)).size,
        1,
      );
      for (const leaf of leaves) {
        const { position } = leaf.geometry.attributes;
        assert.equal(position.count, 28 * 3 * 6);
        assert.ok(position.array.every(Number.isFinite));
        if (leaf !== leaves[0])
          assert.notDeepEqual(
            position.array,
            leaves[0].geometry.attributes.position.array,
          );
      }
      const masks = leaves.map((leaf) => leaf.material.emissiveMap);
      const versions = masks.map((mask) => mask.version);
      input.motion = true;
      input.time = 1;
      row.details[0].reading = "1.4 W";
      row.details[0].metric.value = 1.4;
      update();
      assert.ok(masks[0].image.words.includes("1.4 W"));
      assert.equal(shaders[1].uniforms.digits.value[2], 4);
      assert.equal(shaders[1].uniforms.chiselTime.value, 0);
      input.time += 0.35;
      update();
      assert.equal(shaders[1].uniforms.chiselTime.value, 1);
      assert.deepEqual(
        masks.map((mask) => mask.version),
        [versions[0] + 1, ...versions.slice(1)],
      );
      relics.dispose();
    },
  );
  await t.test(
    "receive and transmit lanes travel opposite directions and stop without reallocation",
    () => {
      const { scene, relics, input, update } = create(1);
      input.motion = true;
      update();
      const points = scene.getObjectByProperty("type", "Points");
      const { position, color } = points.geometry.attributes;
      const toward = 18,
        away = 24;
      const a = position.getX(toward),
        b = position.getX(away);
      input.time += 0.1;
      update();
      assert.ok(position.getX(toward) > a && position.getX(away) < b);
      input.data.relics[3].incoming = 0;
      update();
      assert.equal(color.getX(toward), 0);
      assert.ok(color.getX(away) > 0);
      assert.equal(points.geometry.attributes.position, position);
      input.page = 2;
      update();
      assert.equal(relics.particles, 0);
      relics.dispose();
    },
  );
  await t.test(
    "a 340 ms toolpath cuts changed digits and immediately shows final readings",
    () => {
      const { scene, relics, input, update } = create(1);
      const face = scene.getObjectByName("cpu inlay");
      const mask = face.material.emissiveMap;
      const shader = {
        fragmentShader: T.ShaderLib.standard.fragmentShader,
        uniforms: {},
      };
      face.material.onBeforeCompile(shader);
      assert.match(shader.fragmentShader, /float pathTime/);
      const { chiselTime, digits, toolpaths } = shader.uniforms;
      // A reading must drive actual surface relief before lighting. A
      // painted highlight over the settled number would leave a flat cut.
      const source = shader.fragmentShader;
      assert.doesNotMatch(source, /trace digit/);
      const path = source.indexOf("bite = smoothstep");
      const groove = source.indexOf("float groove = cut * bite");
      const normal = source.indexOf("perturbNormalArb(-vViewPosition");
      assert.ok(path > 0 && path < groove && groove < normal);
      assert.match(source, /dFdx\(relief\)/);
      assert.match(source, /textureLod\(toolpaths,sampleAt,0\.\)/);
      assert.ok(toolpaths.value.isDataTexture);
      assert.equal(chiselTime.value, 1);
      const row = input.data.relics[0];
      input.motion = true;
      input.time = 4;
      row.reading = "1.9 %";
      row.metric.value = 1.9;
      update();
      assert.ok(mask.image.words.includes("1.9 %"));
      assert.equal(chiselTime.value, 0);
      assert.equal(digits.value[2], 9);
      assert.equal(digits.value.filter((v) => v >= 0).length, 1);
      const version = mask.version;
      input.time += 0.17;
      update();
      assert.ok(Math.abs(chiselTime.value - 0.5) < 0.001);
      assert.equal(mask.version, version);
      input.time += 0.19;
      update();
      assert.equal(chiselTime.value, 1);
      row.reading = "2.0 %";
      row.metric.value = 2;
      update();
      assert.equal(chiselTime.value, 0);
      Object.assign(row, { reading: "—", quality: "Stale", level: null });
      row.metric.value = null;
      update();
      assert.equal(chiselTime.value, 1);
      assert.ok(mask.image.words.includes("Stale"));
      Object.assign(row, {
        reading: "9.0 %",
        quality: "Measured",
        level: 0.09,
      });
      row.metric.value = 9;
      update();
      assert.equal(chiselTime.value, 1);
      input.motion = false;
      row.reading = "4.0 %";
      row.metric.value = 4;
      update();
      assert.equal(chiselTime.value, 1);
      assert.ok(mask.image.words.includes("4.0 %"));
      relics.dispose();
    },
  );
  await t.test("storage and thermal mechanisms never cross the number", () => {
    const { scene, input, update, relics } = create(1);
    const row = input.data.relics[3];
    const plate = scene.getObjectByName("storage inlay");
    const mechanism = scene.getObjectByName("storage mechanism");
    const origin = new T.Vector3(), point = new T.Vector3();
    const ray = new T.Raycaster();
    let samples = 0;
    function check(near) {
      for (const side of [-1, 0, 1]) {
        if (near) origin.set(side * 0.494, 2.37 + side * 0.16, 6.94);
        else origin.set(side * 0.95, 3.25 + side * 0.32, 10);
        for (const x of [-0.55, 0, 0.55]) {
          for (const y of [-0.08, 0.07, 0.17]) {
            point.set(x, y, 0.23).applyMatrix4(plate.matrixWorld);
            ray.set(origin, point.sub(origin).normalize());
            const [hit] = ray.intersectObjects(plate.parent.children, false);
            assert.ok(hit?.object === plate, row.family + " covered at " + [x, y, side]);
            samples++;
          }
        }
      }
    }
    input.intensity = row.level = 1;
    for (const family of ["storage", "thermal"]) {
      row.family = family;
      input.motion = true;
      input.dt = Math.PI / (12 * 0.54);
      for (let step = 1; step <= 24; step++) {
        update();
        assert.equal(mechanism.rotation.z, 0);
        assert.equal(mechanism.position.x, family === "storage" ? capstan.x : 0);
        check(false);
        if (step !== 12) continue;
        assert.ok(Math.abs(mechanism.rotation.y - Math.PI) < 1e-6);
        input.selected = row.id;
        for (let j = 0; j < 3; j++) {
          update();
          check(true);
          assert.ok(Math.abs(mechanism.rotation.y - Math.PI) < 1e-6);
        }
        input.selected = "";
        input.motion = false;
        update();
        input.motion = true;
      }
    }
    row.family = "cpu";
    update();
    assert.equal(mechanism.rotation.y, 0);
    assert.equal(mechanism.position.length(), 0);
    assert.ok(mechanism.rotation.z > 0);
    assert.equal(samples, 1458);
    relics.dispose();
  });
  await t.test(
    "distinct craftwork occupies multiple depths and returning restores its mount",
    () => {
      const { scene, relics, input, update } = create(2);
      const homes = input.data.relics.map((r) => relics.focus(r.id).clone());
      assert.equal(new Set(homes.map((p) => p.z)).size, 4);
      const signatures = input.data.relics.map(
        (r) =>
          scene.getObjectByName(r.family + " casting").geometry.attributes
            .position.count,
      );
      assert.ok(new Set(signatures).size >= 6);
      input.motion = true;
      input.selected = "3";
      for (let i = 0; i < 30; i++) update();
      const active = scene.getObjectByName("storage inlay").parent;
      assert.ok(
        active.position.distanceTo(new T.Vector3(-1.2, 2.37, 1.94)) < 1e-6,
      );
      input.selected = "";
      for (let i = 0; i < 30; i++) update();
      assert.ok(active.position.distanceTo(homes[3]) < 0.03);
      relics.dispose();
    },
  );
});
