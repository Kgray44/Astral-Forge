// Bake surface properties on the unit sphere. The two sides of the
// longitude seam sample the same field. No network requests or image maps.
export const survey = `
float hash(vec3 p) {
  p=fract(p*vec3(.1031,.103,.0973));
  p+=dot(p,p.yxz+33.33);
  return fract((p.x+p.y)*p.z);
}
float field(vec3 p) {
  vec3 i=floor(p), f=fract(p);
  f=f*f*(3.-2.*f);
  vec3 x=vec3(1,0,0),y=x.zxy,z=x.yzx;
  return mix(mix(mix(hash(i),hash(i+x),f.x),mix(hash(i+y),hash(i+x+y),f.x),f.y),
    mix(mix(hash(i+z),hash(i+z+x),f.x),mix(hash(i+y+z),hash(i+1.),f.x),f.y),f.z);
}
float terrain(vec3 p){
  float v=0., amp=.48;
  for(int i=0;i<7;i++){
    v+=amp*field(p);
    p=mat3(.8,-.6,0.,.48,.64,-.6,.36,.48,.8)*p*2.08+12.4;
    amp*=.52;
  }
  return v;
}
void main(){
  vec2 a=(uv-.5)*vec2(6.2831853,3.14159265);
  vec3 p=vec3(sin(a.x)*cos(a.y),sin(a.y),cos(a.x)*cos(a.y));
  float shelf=terrain(p*3.35+1.62);
  float ridge=1.-abs(terrain(p*21.)*2.-1.);
  float city=step(.53,shelf)*(1.-smoothstep(.54,.59,shelf))*pow(hash(floor(p*330.)),6.);
  // High-altitude shear stretches the fine structure into weather fronts.
  vec3 jet=p*4.4;
  jet.xz+=vec2(.6,-.7)*sin(7.*p.y+1.3*field(6.*p));
  float weather=terrain(jet+1.6*terrain(jet+4.));
  float cloud=smoothstep(.46,.66,weather+.14*(field(96.*p)-.5));
  outColor=vec4(shelf,ridge,city,cloud);
}`;

export const ocean = `
uniform sampler2D atlas;
uniform vec3 phase;
vec2 mapPoint(vec3 p) {
  return .5+vec2(atan(p.x,p.z)*.15915494,asin(clamp(p.y,-1.,1.))*.31830989);
}
mat2 spin(float a){
  float c=cos(a),s=sin(a);
  return mat2(c,s,-s,c);
}
void main(){
  vec2 xy=(uv-.5)/.391;
  float r=length(xy);
  vec3 light=normalize(vec3(-.83,.56,.17));
  vec3 n=vec3(xy,sqrt(max(0.,1.-r*r)));
  float sun=dot(n,light);
  float air=pow(1.-n.z,3.);
  vec3 blue=vec3(.134,.542,1.);
  float radius=1.3/resolution.x;
  if(r>=1.+radius){
    float halo=exp(-max(0.,r-1.)*59.)*smoothstep(-.69,.74,sun);
    outColor=vec4(blue*halo,halo);
    return;
  }
  vec3 p=n;
  p.xy=spin(.31)*p.xy;
  p.yz=spin(phase.y)*p.yz;
  p.xz=spin(phase.x)*p.xz;
  vec2 st=mapPoint(p);
  float lod=clamp(log2(420./resolution.x/max(.1,n.z)),0.,4.);
  vec4 tex=textureLod(atlas,st,lod);
  float land=smoothstep(.522,.538,tex.r);
  float ice=smoothstep(.79,.96,abs(p.y)+.4*(tex.r-.46));
  float relief=clamp((tex.r-.515)*4.+(tex.g-.82)*1.4,0.,1.);
  vec3 continent=mix(vec3(.12,.24,.21),vec3(.68,.55,.39),relief);
  continent+=.34*smoothstep(.7,.9,tex.r);
  vec3 sea=mix(vec3(.012,.063,.15),vec3(.015,.36,.44),smoothstep(.39,.54,tex.r));
  vec3 albedo=mix(mix(sea,continent,land),vec3(.91,.96,1.),ice);
  float day=smoothstep(-.18,.26,sun);
  float diffuse=pow(max(sun,0.),.57);
  vec2 flow=vec2(phase.z,0.);
  float cloud=textureLod(atlas,st+flow,lod).a;
  float shadow=textureLod(atlas,st+flow+vec2(.003,.004),lod).a;
  vec3 rgb=albedo*(.09+diffuse)*(1.-.58*shadow);
  rgb+=vec3(.012,.032,.08)*(1.-day);
  float glint=pow(max(0.,dot(n,normalize(light+vec3(0,0,1)))),65.);
  rgb+=vec3(1.,.88,.65)*glint*.89*(1.-land)*(1.-ice);
  rgb+=vec3(1.,.52,.18)*tex.b*2.2*(1.-day);
  rgb=mix(rgb,vec3(.063,.096,.16)+vec3(1.,.97,.92)*diffuse,cloud*.94);
  rgb+=blue*(.28*day*(1.-n.z)+.72*air*day+.14*air);
  rgb+=vec3(.8,.91,1.)*pow(air,3.)*max(0.,sun);
  rgb+=blue*.17*pow(max(-n.y,0.),4.);
  float cover=1.-smoothstep(1.-radius,1.+radius,r);
  float halo=smoothstep(-.69,.74,sun);
  outColor=mix(vec4(blue*halo,halo),vec4(rgb,1.),cover);
}`;

// A polished optical barrel around the original First Ignition artwork.
// Shallow grooves follow the face rather than the projection plane.
export const iris = `
void main(){
  vec2 q=(uv-.5)*2.33;
  float r=length(q);
  float angle=atan(q.y,q.x+.0001);
  float w=1./resolution.x;
  vec3 n=vec3(q,sqrt(max(0.,1.-r*r)));
  float phase=angle+.42;
  float bands=.5+.5*cos(phase*5.+r*.64);
  float groove=.54+.46*cos(r*306.);
  float spec=pow(bands,5.);
  vec3 steel=vec3(.09,.12,.15)+vec3(.56,.64,.74)*spec;
  steel+=vec3(.84,.52,.24)*pow(.5+.5*sin(angle*3.-1.4),27.);
  float teeth=smoothstep(.64,.93,cos(angle*108.));
  vec3 tint=vec3(.19,.68,1.);
  vec3 face=steel*(.35+.44*groove);
  face+=steel*.57*smoothstep(.962,.998,r);
  face*=1.-.72*smoothstep(.008,.012,.035-abs(r-.89));
  face+=tint*teeth*.64*(1.-smoothstep(.019,.03,abs(r-.89)));
  face+=tint*.91*exp(-abs(r-.805)*168.);
  float flare=pow(max(0.,dot(n,normalize(vec3(-.51,.45,.74)))),83.);
  vec3 glass=vec3(.012,.027,.049)+tint*(.19*pow(r,4.)+.86*exp(-6.*r));
  glass+=vec3(.53,.74,1.)*(.68*flare+.13*exp(-abs(q.x+q.y*.36+.54)*7.));
  glass+=tint*(.38*exp(-abs(r-.72)*90.)+.16*exp(-abs(r-.67)*84.));
  glass+=vec3(1.,.93,.75)*.7*exp(-abs(q.y)*92.-abs(q.x)*2.);
  vec3 rgb=mix(glass,face,smoothstep(.767,.78,r));
  float coverage=1.-smoothstep(1.-2.*w,1.+2.*w,r);
  outColor=vec4(rgb,1.)*coverage;
}`;
