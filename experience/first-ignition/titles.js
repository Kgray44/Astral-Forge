import * as T from "three";
import { run } from "../../branding/source/paths.mjs";
import { acts, ease } from "./choreography.mjs";
import { screen } from "./shaders.js";

function plate(text, lettering, resolution) {
  const canvas = document.createElement("canvas");
  canvas.width = 3072 * resolution;
  canvas.height = 512 * resolution;
  const ctx = canvas.getContext("2d");
  ctx.scale(resolution, resolution);
  ctx.fillStyle = ctx.strokeStyle = "#fff";
  if (lettering) {
    const { width, letters } = run(text, text === "ASTRAL FORGE" ? 40 : 53);
    const scale = 3010 / width;
    ctx.translate(31, 256 - 50 * scale);
    ctx.scale(scale, scale);
    ctx.lineWidth = 7.2;
    ctx.lineJoin = "round";
    letters.forEach(({ x, path }) => {
      ctx.save();
      ctx.translate(x, 0);
      ctx.stroke(new Path2D(path));
      ctx.restore();
    });
  } else {
    const small = text.startsWith("ADAPTIVE");
    ctx.font = small ? "98px Arial" : "italic 124px Georgia";
    ctx.letterSpacing = small ? "23px" : "5px";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.translate(1536, 256);
    ctx.scale(2980 / ctx.measureText(text).width, 1);
    ctx.fillText(text, 0, 0);
  }
  const map = new T.CanvasTexture(canvas);
  map.minFilter = T.LinearMipMapLinearFilter;
  return map;
}
export function titles(scene, u, master) {
  const rows = [
    ...acts,
    ["ASTRAL FORGE", 9.81, 12.88],
    ["ADAPTIVE PERFORMANCE INTELLIGENCE", 10.19, 12.79],
    ["Observe. Understand. Refine. Transcend.", 10.46, 12.7],
  ];
  const planes = rows.map(([text, a, z], i) => {
    const values = {
      ...u,
      letters: { value: plate(text, i < 5, master ? 1 : 0.5) },
      travel: { value: 0 },
      dim: { value: 0 },
      gold: { value: i === 2 ? 1 : i === 6 ? 0.77 : 0 },
      row: { value: [0.787, 0.842, 0.857, 0.866, 0.718, 0.805, 0.875][i] },
      span: { value: [0.53, 0.696, 0.45, 0.634, 0.785, 0.58, 0.51][i] },
    };
    const mat = new T.ShaderMaterial({
      uniforms: values,
      transparent: true,
      depthTest: false,
      depthWrite: false,
      vertexShader: screen
        .replace("void main()", "uniform float row,span,aspect;void main()")
        .replace(
          "position.xy",
          "position.xy*vec2(min(span/aspect,.92),min(span,.92*aspect)/6.)+vec2(0.,1.-row*2.)",
        ),
      fragmentShader: `varying vec2 v;uniform sampler2D letters;uniform float travel,dim,gold;
 void main(){
 float alpha=texture2D(letters,v).a;
 float front=travel*1.34-.13-v.x-.07*(.5-v.y);
 float hot=exp(-abs(front)*19.);
 vec3 tint=mix(vec3(1.,1.13,1.2),vec3(1.19,.912,.56),gold);
 gl_FragColor=vec4(tint+hot*vec3(.74,1.25,1.53),alpha*smoothstep(-.09,.085,front)*dim);
 }`,
    });
    const mesh = new T.Mesh(new T.PlaneGeometry(2, 2), mat);
    mesh.frustumCulled = false;
    mesh.renderOrder = 100 + i;
    scene.add(mesh);
    return (time, hide) => {
      mesh.visible = !hide && time > a && time < z;
      values.travel.value = ease(a, a + 0.68, time);
      values.dim.value = 1 - ease(z - 0.38, z, time);
    };
  });
  return (t, hide) => planes.forEach((p) => p(t, hide));
}
