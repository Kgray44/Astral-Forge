import * as T from "three";
import { canopyProjection } from "./woodlandSurface.js";

// The bend begins beyond the old oaks. The minimum inner bank leaves
// the instrument footings and book stand on dry ground across all routes.
export const bank = (x) =>
  0.72 + 0.096 * Math.cos(x * 1.68) + 0.047 * Math.sin(x * 3.49);
export const brook = (x) =>
  1.821 +
  bank(x) * 1.1 +
  0.095 * Math.sin(x * 1.02) -
  Math.max(-x - 5.78, 0) * 1.54;

// Both crests and the river shader follow the intersections of the bronze
// scoop lip with the water plane.
const shaft = 1.015,
  surface = -0.055;
const lipRadius = 1.23,
  lipDepth = 0.049;
const radius = lipRadius + lipDepth / 2;
const dip = Math.acos((shaft - surface) / radius);
export const millSite = {
  x: -2.65,
  shaft,
  surface,
  blades: 16,
  lipRadius,
  lipDepth,
  crossing: radius * Math.sin(dip),
  dip,
};

// One binding per scene. Keep a newly opened scene independent of the
// outgoing one, including when WebGL is being reinitialised.
export function millFlow(scene) {
  return (scene.userData.millFlow ??= {
    moving: true,
    active: { value: 0 },
    beat: { value: new T.Vector2() },
  });
}

export function river(scene, uniforms, grain, budget, sky, terrainHeight) {
  const flow = millFlow(scene);
  flow.moving = !!budget.water;
  // Sample the same triangles that hold the reeds and gravel. Keep signed
  // depths through interpolation so a dry vertex moves the waterline inland
  // or out as the bank slopes, without an extra depth pass or texture.
  const segments = 84,
    rows = 6;
  const grid = new T.PlaneGeometry(1, 1, segments, rows);
  grid.deleteAttribute("normal");
  const pos = grid.getAttribute("position");
  const column = new T.BufferAttribute(new Float32Array(pos.count), 1);
  grid.setAttribute("waterDepth", column);
  // Distance along the thalweg rather than world X. A wave keeps its speed
  // round the bend and the same strand stays within the narrowing banks.
  const uv = grid.getAttribute("uv");
  let distance = 0,
    previous = brook(-19);
  for (let i = 0; i <= segments; i++) {
    const x = -19 + (i * 32) / segments;
    const center = brook(x),
      width = bank(x) * 1.3;
    if (i) distance += Math.hypot(32 / segments, center - previous);
    previous = center;
    for (let j = 0; j <= rows; j++) {
      const k = i + j * (segments + 1);
      const z = center + width * ((2 * j) / rows - 1);
      pos.setXYZ(k, x, surface, z);
      column.setX(k, surface - terrainHeight(x, z));
      uv.setX(k, distance);
    }
  }
  // The grove floor already carries the red-channel bedrock and plant
  // footprints. An isolated river or the no-occlusion setting omits them.
  const contacts = budget.occlusion
    ? scene.children.find((node) => node.material?.aoMap)?.material.aoMap
    : null;
  // Reflections are an analytic approximation. No second scene render.
  const water = new T.ShaderMaterial({
    uniforms: {
      ...uniforms,
      grain: { value: grain },
      horizon: { value: sky ?? null },
      footprints: { value: contacts ?? null },
      mill: {
        value: new T.Vector4(
          millSite.x,
          brook(millSite.x),
          millSite.crossing,
          shaft - surface,
        ),
      },
      turning: flow.active,
      beat: flow.beat,
    },
    defines: {
      SCANNED: Number(!!sky),
      CONTACTS: Number(!!contacts),
      FLOW: Number(budget.water),
      GLINT: Number(budget.reflections),
    },
    side: T.DoubleSide,
    vertexShader: /* glsl */ `
      varying vec3 pool;
      varying vec2 course;
      attribute float waterDepth;
      varying float submerged;
      void main(){
        submerged = waterDepth;
        pool = position;
        course = uv;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.);
      }
    `,
    fragmentShader: /* glsl */ `
      varying vec3 pool;
      varying vec2 course;
      #include <common>
      uniform sampler2D grain,horizon,footprints;
      varying float submerged;
      uniform float groveTime, day, rain, snow, life, warmth, heartGlow, haze;
      uniform vec3 groveSun;
      ${canopyProjection}
      uniform vec4 mill;
      uniform vec2 beat;
      uniform float turning;
      void main(){
        vec2 p = pool.xz;
        float t = FLOW == 1 ? groveTime : 0.0;
        float acrossBed = (.5-course.y)*2.6;
        float deep = smoothstep(.008,.50,submerged);
        float bankLine = 1.-smoothstep(.025,.185,submerged);
        // Blend two moving scales instead of shearing a texture by elapsed
        // time. The swifter centre pulls past the quieter margin indefinitely.
        float run = course.x - t*.58;
        float curl = sin(run*3.13+acrossBed*4.1);
        vec3 low = texture2D(grain,vec2(run*.133,acrossBed*.43+.034*curl),2.0).rgb;
        vec2 q = vec2((course.x-t*.265)*.284,acrossBed*.91+.073*(low.r-.55));
        vec3 fine = texture2D(grain,q,1.65).rgb;
        float fold = sin(9.87*run + 2.3*acrossBed + 4.6*low.g + curl);
        vec2 ripple = (.23*(fine.rg-.5)+.39*(low.gr-.52))*vec2(.58,.76);
        ripple += vec2(.033*fold,.038*curl) * (.38+.62*deep);
        float obstacle = 0., lee = 0.;
        #if CONTACTS == 1
          vec2 atlas = (p+vec2(10.,8.))/vec2(20.,14.);
          float inside = 1.-smoothstep(.47,.5,abs(atlas.x-.5));
          obstacle = (1.-texture2D(footprints,atlas).r)*inside;
          // The flow just behind a rock breaks into a short, bright tail.
          float trail = (1.-texture2D(footprints,atlas-vec2(.009,0.)).r)*inside;
          lee = max(0.,trail-obstacle);
          ripple += vec2(.09*fold,.14*curl)*lee;
        #endif
        #if FLOW == 1
          if (rain > .001) {
            vec2 drop = p*4.7;
            vec2 seed = texture2D(grain,floor(drop)*.192).rg;
            vec2 cell = fract(drop)-.5 + .21*(seed-.5);
            float a = fract(t*1.76 + seed.r*8.);
            float r = length(cell);
            float ring = (1.-smoothstep(.015,.082,abs(r-.37*a)))*(1.-a);
            ripple += 1.18*rain*cell*ring;
          }
        #endif
        vec2 local = p - mill.xy;
        float froth = 0., shadow = 0.;
        bool nearWheel = turning > 0.5 && local.x > -1.8 && local.x < 2.9;
        if(nearWheel) {
          // Short, nearly straight waves leave the immersed blade width.
          // Further downstream they fan out and cross the returning eddy.
          float downstream = max(local.x - mill.z,0.);
          float across = mix(local.y, acrossBed*.704, smoothstep(.1,1.1,downstream));
          vec2 offset = vec2(abs(local.x)-mill.z, max(abs(across)-.194,0.));
          float d = length(offset);
          float pulse = local.x < 0. ? beat.x : beat.y;
          float wave = cos(31.*d - pulse + .72*(low.b-.5));
          float crest = (1.-smoothstep(.02,.83,d)) * (.65+.35*wave);
          vec2 piles = abs(local) - vec2(.666,.551);
          float slip = length(piles);
          float bow = 1.-smoothstep(.095,.27,slip);
          ripple += .22 * (crest * vec2(sign(local.x),sign(across)) * wave
                    + bow * piles * 5.);
          shadow = .73 * (1.-smoothstep(.22,1.0,length(local*vec2(.88,1.8))))
                 + .54 * bow;
          float wake = (1.-smoothstep(.0,2.2,downstream)) * smoothstep(.33,.73,local.x);
          float cut = abs(abs(across + .08*(low.r-.5)) - .16 - .19*downstream);
          float seam = (1.-smoothstep(.0,.16,cut)) * wake;
          float aerated = smoothstep(.34,.82,.46*low.r+.54*fine.b);
          froth = clamp(aerated*(1.47*crest + seam + .33*bow)
                     + .35*crest*crest + .12*seam, 0., .96);
        }
        // The stones remain stationary below the refracted image. Depth
        // absorbs warm light first while broken caustics run along the bed.
        vec3 gravel = texture2D(grain,p*.89 + ripple*(.021+.073*deep),1.21).rgb;
        vec3 bed = mix(vec3(.042,.051,.026),vec3(.29,.239,.128),gravel.g);
        bed *= .48+.78*gravel.r;
        float caustic = 1.-smoothstep(.01,.13,abs(low.r-.61+.14*fold+.19*(fine.g-.5)));
        bed += vec3(.15,.18,.109)*caustic*day*(1.-.84*rain);
        // The same projected gaps that dapple the soil cross the stream.
        // Keep sunlight fixed in the clearing while the current travels.
        vec2 veil = texture2D(grain, canopyUv(pool, groveSun)).rg;
        float opening = smoothstep(.37,.714,dot(veil,vec2(.62,.38)));
        float direct = opening*(.28+.72*day)*(1.-.67*rain);
        float column = deep*(.78+.22*gravel.g);
        vec3 through = mix(vec3(.92,.95,.82),vec3(.25,.43,.36),column);
        vec3 base = bed*through + vec3(.006,.020,.015)*column;
        base *= (.13 + day * .95) * (1.-.49*bankLine);
        base *= mix(vec3(.43,.52,.60),vec3(1.44,1.28,1.01),direct);
        float glint = smoothstep(.71,.97,.30*fine.b+.54*low.r+.16*fold);
        #if GLINT == 1
          vec3 V = normalize(cameraPosition-pool);
          vec3 R = reflect(-V,normalize(vec3(ripple.x,1.0,ripple.y)));
          vec3 sky = mix(vec3(0.037,0.092,0.18),vec3(0.72,1.15,1.32),day);
          sky *= mix(vec3(1.0),vec3(1.42,0.84,0.48),warmth);
          float fresnel = pow(1.0-clamp(V.y+ripple.y,0.0,1.0),4.0);
          #if SCANNED == 1
            vec3 reflected = texture2D(horizon,equirectUv(R),1.75).rgb;
            reflected *= mix(vec3(.038,.065,.14),vec3(1.15,1.35,1.46),day);
            reflected *= mix(vec3(1.),vec3(1.52,.91,.59),warmth);
            base = mix(base, mix(reflected,sky,.06+.15*rain),(.18+.61*fresnel)*(.46+.54*deep));
          #else
            vec3 canopy = texture2D(grain,R.xy*vec2(1.52,0.7),1.7).rgb;
            float forest = smoothstep(0.4,0.74,0.73*canopy.r+0.27*canopy.g);
            base = mix(base,sky,(.075+.51*fresnel)*forest*(.34+.66*deep));
          #endif
          // Intersect the reflected view with the near rim. Only the dark
          // wheel and the broken gold moulding are visible in the ripples.
          if (nearWheel && local.y > .215 && R.z < -.05) {
            float travel = (.215-local.y)/R.z;
            float rim = length(vec2(local.x+R.x*travel,R.y*travel-mill.w));
            float timber = 1.-smoothstep(.07,.19,abs(rim-1.05));
            float lip = 1.-smoothstep(.014,.052,abs(rim-1.));
            base = mix(base, (vec3(.056,.021,.009)+lip*vec3(.37,.19,.057))*(.24+day),
                       .69*timber);
          }
          float reflectedX=p.x+R.x*2.36/max(0.16,R.y);
          float heart = exp(-2.53*abs(reflectedX))*(0.37+0.71*fine.b);
          base += (0.37+life*0.42)*heartGlow*heart*vec3(1.0,0.45,0.11);
        #endif
        float skim = smoothstep(.48,.85,fine.r*.69 + low.g*.31 + .09*curl);
        froth = max(froth,skim*(.10*bankLine+.67*lee));
        base += mix(vec3(.48,.64,.82),vec3(.98,.72,.42),warmth)*glint*(.09+day)*(.19+.81*direct);
        base *= 1.-min(.84,shadow+.71*obstacle);
        base = mix(base,vec3(.78,.86,.78)*(.13+.97*day),froth);
        base = mix(base,vec3(.42,.64,.81)*(.19+day),snow*bankLine*.68);
        float distanceFade = smoothstep(8.,23.,length(cameraPosition-pool));
        base = mix(base,mix(vec3(.018,.047,.084),vec3(.31,.42,.38),day),
                   distanceFade*haze*(.35+.42*rain));
        gl_FragColor = vec4(base,1.0);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }
    `,
  });
  scene.add(new T.Mesh(grid, water));
}

export function shafts(scene, uniforms, budget, rand, grain) {
  const mesh = new T.PlaneGeometry(1, 1);
  // Share the existing instanced draw between openings in the canopy and
  // thin banks of vapour. Depth testing leaves the instruments in front.
  const count = 2 + budget.detail;
  const light = new T.ShaderMaterial({
    uniforms: { ...uniforms, cloud: { value: grain } },
    defines: { SHAFT_COUNT: count },
    transparent: true,
    depthWrite: false,
    side: T.DoubleSide,
    forceSinglePass: true,
    vertexShader: /* glsl */ `
      varying vec3 ray;
      varying float opening;
      uniform float west, haze;
      void main(){
        bool mist = gl_InstanceID >= SHAFT_COUNT;
        ray = vec3(uv,mist ? float(gl_InstanceID-SHAFT_COUNT+1) : 0.);
        vec3 p=position;
        if(!mist) p.x *= 1.0-position.y*0.76;
        vec4 shaft=instanceMatrix*vec4(p,1.0);
        if(!mist) shaft.x += west*(7.48 + 1.39*(shaft.y - 4.46));
        opening = shaft.x-mix(-.86,.86,west);
        gl_Position = mist && haze<=0. ? vec4(2.,2.,2.,1.) :
          projectionMatrix*modelViewMatrix*shaft;
      }
    `,
    fragmentShader: /* glsl */ `
      varying vec3 ray;
      varying float opening;
      uniform float day, rain, snow, warmth, groveTime, haze;
      uniform sampler2D cloud;
      void main(){
        float amber = warmth*(1.-.76*rain);
        float moisture = .56*rain + .28*haze + .16*snow;
        vec3 air = mix(vec3(.051,.117,.221),vec3(.66,.84,.87),day);
        vec3 light = mix(vec3(.81,.94,1.),vec3(1.17,.78,.34),amber);
        vec3 hue;
        float alpha;
        if (ray.z > .5) {
          // Separate drifts at the gate, stream and banks. Low frequencies
          // move with the air, while finer folds trail across the bank.
          vec2 drift = ray.xy*vec2(1.28,.38) + ray.z*vec2(.333,.173);
          drift.x -= groveTime*(.008+.0019*ray.z);
          vec2 hazeMap = texture2D(cloud,drift,2.8).rg;
          float folds = texture2D(cloud,drift*vec2(1.94,1.18)
            + vec2(-.005*groveTime,.063*hazeMap.g),2.1).r;
          float density = smoothstep(.19,.86,.61*hazeMap.r+.39*folds);
          float h = ray.y-.48+.22*(hazeMap.g-.5)+.11*(folds-.5);
          float bank = 1.-smoothstep(.015,.39,abs(h));
          bank *= 1.-smoothstep(.19,.5,abs(ray.x-.5));
          float sunlit = 1.-smoothstep(.3,4.9,abs(opening));
          hue = mix(air,light,(.16+.54*sunlit)*day*(1.-.52*rain));
          alpha = haze*bank*(.31+.69*density)*(.24+.19*moisture+.14*amber);
          // The veil over the near shallows stays translucent at full fog.
          if (ray.z>1.5 && ray.z<2.5) alpha *= .63;
        } else {
          // Sunlight diffuses into a broad halo in damp air. The canopy
          // occludes the direct component as rain thickens.
          vec2 veil = texture2D(cloud,vec2(ray.x*1.21+.005*groveTime,
            ray.y*.083-.0018*groveTime),2.25).rg;
          float x = abs(ray.x-.5+.031*(veil.g-.5));
          float beam = 1.-smoothstep(.0,.22+.16*moisture,x);
          float halo = 1.-smoothstep(.0,.48,x);
          float scatter = smoothstep(.09,.82,.72*veil.r+.28*veil.g);
          float strength = mix(beam,halo,.43+.39*moisture)*(.43+.57*scatter);
          strength *= smoothstep(.065,.48,ray.y)*(1.-smoothstep(.74,1.,ray.y));
          hue = mix(light,air,.12+.63*rain);
          alpha = strength*(.014+.25*day+.109*amber)*(.51+.84*haze)*(1.-.77*rain);
        }
        gl_FragColor=vec4(hue,alpha);
        #include <colorspace_fragment>
      }
    `,
  });
  const beams = new T.InstancedMesh(mesh, light, count * 2);
  // The shader carries the opening across both banks.
  beams.frustumCulled = false;
  const m = new T.Object3D();
  const banks = [
    [-1.24, 1.14, -5.74, 16.8, 3.12, -0.085],
    [0.29, 0.185, brook(0.29) - 0.21, 8.91, 0.54, -0.026],
    [-3.68, 0.62, -2.41, 11.55, 1.93, 0.123],
    [4.96, 0.87, -3.63, 8.75, 2.27, -0.12],
    [0.6, 2.09, -9.46, 21.56, 4.72, 0.106],
  ];
  for (let i = 0; i < count; i++) {
    m.position.set(
      [-3.7, -5.1, -2.32, -3.83, -6.41][i],
      4.46,
      -1.34 - rand() * 2.43,
    );
    m.scale.set([4.96, 0.81, 1.16, 0.49, 1.85][i], 13.7, 1);
    m.rotation.set(0, 0, 0.59 + rand() * 0.036);
    m.updateMatrix();
    beams.setMatrixAt(i, m.matrix);

    const [x, y, z, w, h, angle] = banks[i];
    m.position.set(x, y, z);
    m.scale.set(w, h, 1);
    m.rotation.set(0, angle, 0);
    m.updateMatrix();
    beams.setMatrixAt(i + count, m.matrix);
  }
  scene.add(beams);
}

export function falling(scene, uniforms, budget, rand) {
  const count = [0, 360, 780, 1500][budget.particles];
  const pool = { leaves: 0, drops: 0, motes: 0 };
  if (!count) return pool;
  const positions = new Float32Array(count * 3);
  for (let i = 0; i < positions.length; i += 3) {
    positions[i] = rand();
    positions[i + 1] = rand();
    positions[i + 2] = rand();
    const z = positions[i + 2];
    if (z < 0.075) pool.leaves++;
    else if (z > 0.32) pool.drops++;
    else pool.motes++;
  }
  const geo = new T.BufferGeometry();
  geo.setAttribute("position", new T.BufferAttribute(positions, 3));
  const drift = new T.ShaderMaterial({
    uniforms,
    transparent: true,
    depthWrite: false,
    vertexShader: /* glsl */ `
      uniform float groveTime, day, rain, snow, autumn, breeze;
      varying float kind, angle, fade;
      void main() {
        float t = groveTime;
        bool weather = position.z > 0.32;
        bool leaf = position.z < 0.075;
        float fall = leaf ? 0.037 : weather ? mix(1.09,0.105,snow) : -0.012;
        float h = fract(position.y - t*fall*(0.68+0.42*position.x));
        vec3 p = vec3(position.x*20.0-10.0, h*9.0, fract(position.z*5.6)*14.0-10.0);
        float sway = (0.53+breeze)*sin(0.63*t+position.z*83.1);
        p.x += weather ? -h*1.12 : sway;
        angle = t*2.45+position.y*40.0;
        float focus = smoothstep(0.0,0.08,h)*(1.0-smoothstep(0.86,1.0,h));
        fade = focus * (weather ? max(rain,snow) : leaf ? autumn : 0.62+0.23*sin(angle*0.55));
        kind = leaf ? 0.0 : weather ? 1.0+snow : 3.0;
        vec4 eye = modelViewMatrix*vec4(p,1.);
        gl_PointSize = clamp((leaf ? 112.0 : weather ? 155.0 : 94.0)/-eye.z, 2.0,22.0);
        gl_Position = fade>0.001 ? projectionMatrix*eye : vec4(2.,2.,2.,1.);
      }
    `,
    fragmentShader: /* glsl */ `
      varying float kind, angle, fade;
      uniform float day;
      void main(){
        vec2 q = gl_PointCoord-0.5;
        float d = length(q);
        vec4 c;
        if(kind<0.5){
          vec2 r = mat2(cos(angle),-sin(angle),sin(angle),cos(angle))*q;
          c = vec4(0.82,0.36,0.035,1.0-smoothstep(0.28,0.36,length(r*vec2(1.8,0.82))));
        } else if(kind<2.5){
          float line = (1.0-smoothstep(0.008,0.065,abs(q.x-q.y*0.16))) * max(0.0,1.0-2.0*d);
          c = vec4(0.72,0.87,1.0,mix(line*0.66,1.0-smoothstep(0.055,0.21,d),kind-1.0));
        } else{
          c=vec4(1.0,0.89,0.57,(1.0-smoothstep(0.02,0.18,d))+0.27*max(0.0,1.0-2.0*d));
        }
        gl_FragColor = vec4(c.rgb*(kind>2.5 ? 1.0 : 0.45+day*0.55),c.a*fade);
        #include <colorspace_fragment>
      }
    `,
  });
  const points = new T.Points(geo, drift);
  points.frustumCulled = false;
  scene.add(points);
  return pool;
}
