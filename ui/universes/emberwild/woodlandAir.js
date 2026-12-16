import * as T from "three";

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

export function river(scene, uniforms, grain, budget, sky) {
  const flow = millFlow(scene);
  flow.moving = !!budget.water;
  const segments = 84;
  const grid = new T.PlaneGeometry(1, 1, segments, 1);
  const pos = grid.getAttribute("position");
  for (let i = 0; i < pos.count; i++) {
    const x = -19 + ((i % (segments + 1)) * 32) / segments;
    const s = i <= segments ? -1 : 1;
    pos.setXYZ(i, x, surface, brook(x) + s * bank(x) * 1.3);
  }
  // Reflections are an analytic approximation. No second scene render.
  const water = new T.ShaderMaterial({
    uniforms: {
      ...uniforms,
      grain: { value: grain },
      horizon: { value: sky ?? null },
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
      FLOW: Number(budget.water),
      GLINT: Number(budget.reflections),
    },
    side: T.DoubleSide,
    vertexShader: /* glsl */ `
      varying vec3 pool;
      varying float depth;
      void main(){
        pool = position;
        depth = uv.y;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.);
      }
    `,
    fragmentShader: /* glsl */ `
      varying vec3 pool;
      varying float depth;
      #include <common>
      uniform sampler2D grain,horizon;
      uniform float groveTime, day, rain, snow, life, warmth, heartGlow;
      uniform vec4 mill;
      uniform vec2 beat;
      uniform float turning;
      void main(){
        vec2 p = pool.xz;
        float t = FLOW == 1 ? groveTime : 0.0;
        vec2 q = vec2(p.x*0.37, p.y*1.76+0.063*sin(1.2*t-p.x*3.6));
        vec3 fine = texture2D(grain,q*0.71-vec2(t*0.108,0.0)).rgb;
        vec3 low = texture2D(grain,q*0.28+vec2(-0.065,0.024)*t).rgb;
        vec2 ripple = (0.29*fine.rg+0.6*low.gr-0.483)*vec2(0.59,0.84);
        #if FLOW == 1
          vec2 cell = fract(5.0*p)-0.5;
          float a = fract(t*1.76 + texture2D(grain,floor(5.0*p)*0.192).r*8.0);
          ripple += 0.32*rain*cell*(1.0-a)*sin(53.0*length(cell)-a*18.0);
        #endif
        vec2 local = p - mill.xy;
        float froth = 0., shadow = 0.;
        bool nearWheel = turning > 0.5 && local.x > -1.8 && local.x < 2.9;
        if(nearWheel) {
          // Short, nearly straight waves leave the immersed blade width.
          // Further downstream they fan out and cross the returning eddy.
          float downstream = max(local.x - mill.z,0.);
          float across = mix(local.y, (.5-depth)*1.83, smoothstep(.1,1.1,downstream));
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
        float glint = smoothstep(0.75,0.91,0.43*fine.b+0.57*low.r);
        float edge = smoothstep(0.12,0.37,min(depth,1.0-depth));
        float bed = texture2D(grain,2.73*p+ripple*0.24).g;
        vec3 base = mix(vec3(0.055,0.069,0.048)*bed,vec3(0.009,0.092,0.084),edge);
        base *= 0.19 + day * 0.9;
        #if GLINT == 1
          vec3 V = normalize(cameraPosition-pool);
          vec3 R = reflect(-V,normalize(vec3(ripple.x,1.0,ripple.y)));
          vec3 sky = mix(vec3(0.037,0.092,0.18),vec3(0.72,1.15,1.32),day);
          sky *= mix(vec3(1.0),vec3(1.42,0.84,0.48),warmth);
          vec3 canopy = texture2D(grain,R.xy*vec2(1.52,0.7)).rgb;
          float forest = smoothstep(0.4,0.74,0.73*canopy.r+0.27*canopy.g);
          float fresnel = pow(1.0-clamp(V.y+ripple.y,0.0,1.0),4.0);
          #if SCANNED == 1
            vec3 reflected = texture2D(horizon,equirectUv(R)).rgb;
            reflected *= mix(vec3(.038,.065,.14),vec3(1.15,1.35,1.46),day);
            reflected *= mix(vec3(1.),vec3(1.52,.91,.59),warmth);
            base = mix(base, mix(reflected,sky,.09+.18*rain),(.21+.69*fresnel)*(.53+.47*edge));
          #else
            base = mix(base,sky,(0.075+0.51*fresnel)*forest*(0.34+0.66*edge));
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
        base += vec3(0.42,0.48,0.46)*glint*(0.17+day);
        base *= 1.-min(.82,shadow);
        base = mix(base,vec3(.62,.91,.86)*(.13+.97*day),froth);
        base = mix(base,vec3(0.42,0.64,0.81)*(0.19+day),snow*(1.0-edge)*0.68);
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
  const light = new T.ShaderMaterial({
    uniforms: { ...uniforms, cloud: { value: grain } },
    transparent: true,
    depthWrite: false,
    blending: T.AdditiveBlending,
    side: T.DoubleSide,
    forceSinglePass: true,
    vertexShader: /* glsl */ `
      varying vec2 ray;
      uniform float west;
      void main(){
        ray=uv;
        vec3 p=position;
        p.x *= 1.0-position.y*0.84;
        vec4 shaft=instanceMatrix*vec4(p,1.0);
        shaft.x += west*(7.48 + 1.39*(shaft.y - 4.46));
        gl_Position=projectionMatrix*modelViewMatrix*shaft;
      }
    `,
    fragmentShader: /* glsl */ `
      varying vec2 ray;
      uniform float day, rain, warmth, groveTime, haze;
      uniform sampler2D cloud;
      void main(){
        float beam = 1.0-smoothstep(0.012,0.49,abs(ray.x-0.5));
        float strength = beam*smoothstep(0.0,0.56,ray.y)*(1.0-smoothstep(0.78,1.0,ray.y));
        vec2 veil = texture2D(cloud,vec2(ray.x*1.92+0.006*groveTime,ray.y*0.13-0.003*groveTime)).rg;
        strength *= smoothstep(0.03,0.81,0.76*veil.r+0.24*veil.g)*(1.0-0.94*rain);
        vec3 hue = mix(vec3(0.79,0.92,0.98),vec3(1.0,0.79,0.52),warmth);
        gl_FragColor=vec4(hue,strength*(0.014+0.163*day+0.034*warmth)*(0.71+0.66*haze));
        #include <colorspace_fragment>
      }
    `,
  });
  const beams = new T.InstancedMesh(mesh, light, 4 + budget.detail * 2);
  // The shader carries the opening across both banks.
  beams.frustumCulled = false;
  const m = new T.Object3D();
  for (let i = 0; i < beams.count; i++) {
    m.position.set(
      i < 4 ? [-3.7, -5.1, -3.8, -2.6][i] : -9 + rand() * 16,
      4.46,
      i < 4 ? -1.1 - rand() * 1.93 : -4.3 - rand() * 5.9,
    );
    m.scale.set(
      i < 4 ? [4.2, 0.38, 0.76, 0.23][i] : rand() * 1.84 + 0.25,
      13.7,
      1,
    );
    m.rotation.z = 0.59 + rand() * 0.036;
    m.updateMatrix();
    beams.setMatrixAt(i, m.matrix);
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
