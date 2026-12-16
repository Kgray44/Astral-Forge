import * as T from "three";
import { HDRLoader } from "three/addons/loaders/HDRLoader.js";

// Esbuild emits two optional local payloads. The script object owns its
// bytes only during decoding. Files also work on an offline file: origin
// without granting the desktop permission to contact a remote host.
function payload(file) {
  return new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = file;
    script.onload = () => {
      const result = script.maps;
      script.remove();
      resolve(result);
    };
    script.onerror = () => {
      script.remove();
      reject(new Error("Material asset missing"));
    };
    document.head.append(script);
  });
}

// Check the complete set before starting a decode. A partial script can
// finish loading successfully but leave a surface without its color map.
export function scanPayload(base, normal, relief) {
  if (typeof base?.sky !== "string" || !base.sky.length)
    throw Error("Missing woodland light probe");
  const maps = [];
  for (const field of ["bark", "stone", "floor"]) {
    for (const suffix of relief ? ["", "Normal"] : [""]) {
      const key = field + suffix;
      const url = (suffix ? normal : base)?.[key];
      if (typeof url !== "string" || !/^data:image\/jpeg;base64,\S+$/.test(url))
        throw Error("Missing woodland map " + key);
      maps.push([key, url]);
    }
  }
  return maps;
}

export async function prepareScans(budget, canBuild) {
  if (!budget.textures) return null;
  const [base, normal] = await Promise.all([
    payload("grove-color.js"),
    budget.textures > 1 ? payload("grove-relief.js") : null,
  ]);
  if (!(await canBuild())) return null;
  const maps = scanPayload(base, normal, budget.textures > 1);
  const images = {};
  await Promise.all(
    maps.map(async ([id, url]) => {
      const pic = new Image();
      pic.src = url;
      await pic.decode();
      if (pic.width !== 1024 || pic.height !== 1024)
        throw Error("Unexpected scan dimensions");
      images[id] = pic;
    }),
  );
  if (!(await canBuild())) return null;
  // Write the decoded bytes directly. Array.from with a mapping callback
  // builds a temporary element list for the entire HDR during each switch.
  const raw = atob(base.sky);
  const data = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) data[i] = raw.charCodeAt(i);
  const hdr = new HDRLoader().parse(data.buffer);
  if (hdr.width !== 1024 || hdr.height !== 512 || !hdr.data)
    throw Error("Invalid woodland light probe");
  const sky = new T.DataTexture(
    hdr.data,
    hdr.width,
    hdr.height,
    T.RGBAFormat,
    hdr.type,
  );
  sky.minFilter = sky.magFilter = T.LinearFilter;
  sky.colorSpace = T.LinearSRGBColorSpace;
  sky.flipY = true;
  sky.needsUpdate = true;
  function map(key) {
    const tex = new T.Texture(images[key]);
    if (!key.endsWith("Normal")) tex.colorSpace = T.SRGBColorSpace;
    tex.wrapS = tex.wrapT = T.RepeatWrapping;
    tex.anisotropy = budget.software ? 1 : budget.tier >= 2 ? 4 : 2;
    tex.needsUpdate = true;
    return tex;
  }
  const result = { sky };
  for (const key of ["bark", "stone", "floor"]) {
    result[key] = {
      color: map(key),
      normal: normal ? map(key + "Normal") : null,
    };
  }
  return result;
}

// An outward view of the same woodland used for environment reflections.
// Only far rays beyond the layered tree geometry reach this dome.
export function canopy(scene, uniforms, sky) {
  const dome = new T.Mesh(
    new T.SphereGeometry(63, 40, 20),
    new T.ShaderMaterial({
      side: T.BackSide,
      depthWrite: false,
      uniforms: { ...uniforms, horizon: { value: sky } },
      vertexShader: `
    varying vec3 ray;
    void main(){
     ray=position;
     gl_Position=projectionMatrix*viewMatrix*vec4(cameraPosition+position,1.);
    }`,
      fragmentShader: `
    #include <common>
    uniform sampler2D horizon;
    uniform float day, warmth, rain, snow, autumn, haze;
    varying vec3 ray;
    void main(){
     vec3 dir=normalize(ray);
     vec3 canopyLight=texture2D(horizon,equirectUv(dir)).rgb;
     float l=dot(canopyLight,vec3(.2126,.7152,.0722));
     vec3 col=mix(canopyLight,l*vec3(1.45,.86,.36),autumn*.76);
     col=mix(col,vec3(l)*vec3(.85,1.,1.22),snow*.86);
     col*=mix(vec3(.045,.117,.30),vec3(1.17,1.25,1.16),day);
     col*=mix(vec3(1.),vec3(1.5,1.02,.62),warmth);
     col=mix(col,mix(vec3(.018,.038,.077),vec3(.55,.67,.73),day),.105+.15*haze+.25*rain);
     gl_FragColor=vec4(col,1.);
     #include <tonemapping_fragment>
     #include <colorspace_fragment>
    }`,
    }),
  );
  dome.frustumCulled = false;
  dome.renderOrder = 3;
  scene.add(dome);
}
