import * as T from "three";

// The bed turns back through the grove beneath the fallen branch.
export const brook = (x) =>
  2.3 + 0.26 * Math.sin(1.07 * x) - Math.max(-x - 2, 0) * 1.02;
export const bank = (x) =>
  0.83 + 0.12 * Math.cos(x * 1.74) + 0.21 * Math.cos(x * 0.43);

export function river(scene, uniforms, grain, budget) {
  const segments = 84;
  const grid = new T.PlaneGeometry(1, 1, segments, 1);
  const pos = grid.getAttribute("position");
  for (let i = 0; i < pos.count; i++) {
    const x = -19 + ((i % (segments + 1)) * 32) / segments;
    const s = i <= segments ? -1 : 1;
    pos.setXYZ(i, x, -0.055, brook(x) + s * bank(x) * 1.3);
  }
  // Reflections are an analytic approximation. No second scene render.
  const water = new T.ShaderMaterial({
    uniforms: { ...uniforms, grain: { value: grain } },
    defines: { FLOW: Number(budget.water), GLINT: Number(budget.reflections) },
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
      uniform sampler2D grain;
      uniform float groveTime, day, rain, snow, life, warmth;
      void main(){
        vec2 p = pool.xz;
        float t = FLOW == 1 ? groveTime : 0.0;
        vec2 q = vec2(p.x * 0.44, p.y * 2.3);
        float f = texture2D(grain,q*0.68-vec2(t*0.14,0.0)).r;
        float g = texture2D(grain,q*0.25+vec2(-0.08,0.05)*t).r;
        vec2 ripple = vec2(f,g)-0.55;
        #if FLOW == 1
          vec2 cell = fract(5.0*p)-0.5;
          float a = fract(t*1.76 + texture2D(grain,floor(5.0*p)*0.192).r*8.0);
          ripple += 0.32*rain*cell*(1.0-a)*sin(53.0*length(cell)-a*18.0);
        #endif
        float glint = smoothstep(0.69,0.86,0.5*(f+g));
        float edge = smoothstep(0.12,0.37,min(depth,1.0-depth));
        vec3 base = mix(vec3(0.007,0.021,0.018),vec3(0.018,0.106,0.095),edge);
        base *= 0.19 + day * 0.9;
        #if GLINT == 1
          vec3 V = normalize(cameraPosition-pool);
          vec3 R = reflect(-V,normalize(vec3(ripple.x,1.0,ripple.y)));
          vec3 sky = mix(vec3(0.037,0.092,0.18),vec3(0.72,1.15,1.32),day);
          sky *= mix(vec3(1.0),vec3(1.42,0.84,0.48),warmth);
          float forest = smoothstep(0.44,0.77,texture2D(grain,R.xy*vec2(1.96,0.73)).r);
          base = mix(base,sky,(0.076+0.31*pow(1.0-V.y,3.0))*forest*(0.45+0.55*edge));
          float heart = exp(-2.7*abs(p.x+ripple.x*3.4));
          base += (0.57+life*0.66)*heart*vec3(1.0,0.39,0.064);
        #endif
        base += vec3(0.35,0.57,0.68)*glint*(0.34+day);
        base = mix(base,vec3(0.42,0.64,0.81)*(0.19+day),snow*(1.0-edge)*0.68);
        gl_FragColor = vec4(base,1.0);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
      }
    `,
  });
  scene.add(new T.Mesh(grid, water));
}

export function shafts(scene, uniforms, budget, rand) {
  const mesh = new T.PlaneGeometry(1, 1);
  const light = new T.ShaderMaterial({
    uniforms,
    transparent: true,
    depthWrite: false,
    blending: T.AdditiveBlending,
    side: T.DoubleSide,
    forceSinglePass: true,
    vertexShader: /* glsl */ `
      varying vec2 ray;
      void main(){
        ray=uv;
        vec3 p=position;
        p.x *= 1.0-position.y*0.84;
        gl_Position=projectionMatrix*modelViewMatrix*instanceMatrix*vec4(p,1.0);
      }
    `,
    fragmentShader: /* glsl */ `
      varying vec2 ray;
      uniform float day, rain, warmth, groveTime, haze;
      void main(){
        float beam = 1.0-smoothstep(0.012,0.49,abs(ray.x-0.5));
        float strength = beam*smoothstep(0.0,0.56,ray.y)*(1.0-smoothstep(0.78,1.0,ray.y));
        strength *= (0.83 + 0.14*sin(groveTime*0.21+36.0*ray.x)) * (1.0-0.94*rain);
        vec3 hue = mix(vec3(0.79,0.92,0.98),vec3(1.0,0.73,0.37),warmth);
        gl_FragColor=vec4(hue,strength*(0.014+0.163*day+0.034*warmth)*(0.71+0.66*haze));
        #include <colorspace_fragment>
      }
    `,
  });
  const beams = new T.InstancedMesh(mesh, light, 4 + budget.detail * 2);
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
          c=vec4(1.0,0.86,0.34,(1.0-smoothstep(0.02,0.18,d))+0.27*max(0.0,1.0-2.0*d));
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
