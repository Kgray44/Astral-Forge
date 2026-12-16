// A fixed orthographic instrument plane. Coordinates match the 800 x 600
// telemetry overlay. Only a resize, selection or cable state repaints it.
export const alloy = `
uniform vec4 channels[8]; // linear display tint and link state
uniform int focus;
const float tau = 6.2831853;
const vec3 ice = vec3(.26,.71,1.);
const vec3 bronze = vec3(1.,.63,.31);
vec4 result;
float aa;
float noiseAt(vec2 p) {
  vec3 h=fract(vec3(p.xyx)*vec3(.1031,.103,.0973));
  h+=dot(h,h.yzx+33.33);
  return fract((h.x+h.y)*h.z);
}
float edge(float d) {return 1.-smoothstep(-aa,aa,d);}
float strip(float r,float w) {return edge(abs(r)-w);}
float fall(float d,float w) {float t=d/w; return 1./(1.+t*t);}
void over(vec3 rgb,float alpha) {
  float a=clamp(alpha,0.,1.);
  result = mix(result,vec4(rgb,1.),a);
}
void shine(vec3 tint,float power) {
  result.rgb+=tint*power;
  result.a=max(result.a,max(max(result.r,result.g),result.b));
}
// Reflection cards in the same light rig for the bevels and dark steel.
// The diffuse brush runs around the lathe. A microfacet highlight follows
// the changing surface normal, not the cursor.
vec3 metal(vec3 n, vec2 xy, float brush, float roughness) {
  vec3 v=vec3(0.,0.,1.);
  vec3 l=normalize(vec3(-.76,-.59,.43));
  vec3 h=normalize(v+l);
  float nv=max(dot(n,v),.01), nl=max(dot(n,l),0.);
  float nh=clamp(dot(n,h),0.,1.);
  float a2=roughness*roughness;
  float k=pow(roughness+1.,2.)*.125;
  float d=a2/(3.14159*pow(nh*nh*(a2-1.)+1.,2.));
  float g=nl/(nl*(1.-k)+k)/(nv*(1.-k)+k);
  vec3 refl=reflect(-v,n);
  float t=dot(refl,vec3(.8,-.3,.52))+xy.x*.38+xy.y*.19;
  vec3 cards=vec3(.48,.68,.89)*(.7*fall(t+.06,.045)+.28*fall(t+.12,.18)+.21*fall(t-.63,.16));
  cards+=vec3(.99,.79,.57)*(.68*fall(t-.86,.025)+.16*fall(t-.83,.075));
  cards+=vec3(.25,.58,1.)*fall(t+.58,.09);
  return (vec3(.038,.058,.087)+nl*vec3(.09,.11,.138)+cards+
    vec3(.42,.6,.82)*min(1.,.09*d*g)+.14*pow(1.-min(nv,1.),4.))*brush;
}
// Radial cross-section of a turned part, including the recessed channel,
// front fascia, chamfer and machined ticks. q is position on its top plane.
void rim(vec2 p,float R,float tilt,float width,float height,vec3 tint,float lit,float divisions) {
  vec2 q=vec2(p.x,p.y/tilt);
  float r=length(q), u=R-r;
  if(u < -height/tilt-6. || u > width+5.)return;
  vec2 radial=q/max(.001,r);
  float a=atan(q.y,q.x)/tau+.5;
  float grooves=noiseAt(vec2(floor(r*1.4),floor(a*19.)));
  float grain=noiseAt(floor(gl_FragCoord.xy));
  float brush=.85+.18*grooves+.1*grain;
  float join=abs(fract(a*divisions*.125)-.5);
  float seam=1.-smoothstep(.004,.016,join);
  float slot=1.-smoothstep(.32,.49,abs(fract(a*divisions*.5)-.5));
  vec3 side=vec3(radial.x,radial.y*tilt,radial.y*sqrt(1.-tilt*tilt));
  vec3 top=vec3(0.,-sqrt(1.-tilt*tilt),tilt);
  float y=p.y-tilt*sqrt(max(0.,R*R-p.x*p.x));
  if(p.y>0. && abs(p.x)<R+aa) {
    float h=y/height;
    float mask=edge(abs(p.x)-R)*edge(-y)*edge(y-height);
    vec3 wall=metal(side,radial,brush,.41)*(.33+.46*step(.64,h));
    wall+=strip(y-height+.6,.45)*vec3(.35,.43,.52);
    wall+=strip(y-height*.43,.57)*mix(.36*tint,1.3*tint,slot)*lit;
    wall+=slot*fall(h-.45,.31)*tint*.19*lit;
    over(wall*(1.-.72*seam),mask);
  }
  float coverage=edge(max(-u,u-width)*mix(1.,tilt,abs(radial.y)));
  if(coverage<=.001)return;
  float bevel=1.-smoothstep(0.,min(width*.3,2.6),min(u,width-u));
  vec3 n=normalize(top+side*(u<width*.5 ? 1. : -1.)*bevel*1.65);
  vec3 base=metal(n,radial,brush,.27);
  float t=u/width;
  base*=.61+.39*bevel;
  base+=vec3(.26,.21,.14)*fall(radial.x-.6*radial.y-.28,.11)*bevel;
  base+=vec3(.38,.45,.53)*strip(u-.9,.47)*(.25+.75*pow(.5+.5*cos(a*tau*3.+.8),4.));
  base*=1.-.56*strip(u-width*.66,width*.105);
  float tick=abs(fract(a*divisions)-.5);
  float index=step(.8,fract(a*divisions/4.));
  base+=vec3(.34,.43,.51)*(1.-smoothstep(.027,.136,tick))*strip(u-width*.31,width*(.065+.083*index));
  float line=strip(u-width*.67,.61);
  vec3 accent=mix(tint,bronze,step(.935,fract(a*3.+.14))*step(125.,R));
  base+=accent*lit*(.12*fall(u-width*.67,3.)+line*(.36+.9*slot));
  over(base*(1.-.77*seam),coverage);
}
void main(){
  vec2 p=vec2(uv.x,1.-uv.y)*vec2(800.,600.)-vec2(400.,350.);
  aa=max(.42,420./resolution.x);
  vec2 plane=vec2(p.x,p.y/.605);
  float r=length(plane);
  float a=atan(plane.y,plane.x+.0001);
  result=vec4(0.);
  float radius=r+noiseAt(floor(gl_FragCoord.xy))*.6;
  // Smoky, translucent sapphire with etched radial divisions, shadow
  // falloff under each rim and short reflections of the eight sockets.
  float floorMask=edge(r-383.);
  float grid=strip(abs(fract(radius/38.)-.5)*38.,.33)
      +strip(abs(fract(a*48./tau)-.5)*r*.13,.28);
  vec3 floorLight=vec3(.018,.047,.082)+ice*(.025+.09*grid+.12*fall(r-150.,19.));
  floorLight+=vec3(.14,.19,.24)*fall(plane.x+plane.y*.4+178.,58.);
  over(floorLight,floorMask*(.67+.13*grid));
  over(vec3(.006,.011,.023),(.8*fall(r-362.,20.)+.62*fall(r-253.,11.))*floorMask);
  rim(p,384.,.605,17.,10.,ice,.79,224.);
  rim(p,352.,.605,5.,4.,bronze,.28,160.);
  rim(p,261.,.605,10.,6.,ice,.7,152.);
  // Project onto each curved conduit in a local orthogonal frame.
  // Three Newton steps invert the quadratic also used by the data pulses.
  for(int i=0;i<8;i++){
    float phi=(float(i)+.5)*tau/8.;
    vec2 dest=vec2(317.*cos(phi),194.*sin(phi));
    vec2 bend=vec2(-.68*dest.y,.44*dest.x);
    float t=clamp(dot(p,dest)/dot(dest,dest),0.,1.);
    for(int j=0;j<3;j++){
      vec2 tangent=dest+bend*(1.-2.*t);
      t=clamp(t-dot(t*dest+bend*t*(1.-t)-p,tangent)/dot(tangent,tangent),0.,1.);
    }
    vec2 offset=p-t*dest-bend*t*(1.-t);
    vec2 tangent=normalize(dest+bend*(1.-2.*t));
    float d=dot(offset,vec2(-tangent.y,tangent.x));
    float dist=length(offset);
    vec3 color=channels[i].rgb;
    bool selected=focus==i;
    float energy=channels[i].a*(selected?1.:.57);
    if(dist<27.){
      over(vec3(.002,.008,.016),fall(dist,7.)*.95);
      over(vec3(.032,.067,.089)+vec3(.32,.43,.54)*fall(d+2.5,.64),edge(dist-4.));
      float strand=strip(d,selected?1.65:.84)*edge(dist-2.);
      shine(color,energy*(strand+.53*fall(dist,1.7)+.17*fall(dist,7.)));
    }
    vec2 s=p-dest;
    if(abs(s.x)<77. && abs(s.y)<110.){
      float dr=length(vec2(s.x,s.y/.32));
      float sr=length(vec2(s.x,(s.y-7.)/.42));
      over(vec3(.002,.007,.018),.93*edge((sr-57.)*.08));
      over(vec3(.012,.027,.054),edge(dr-50.));
      rim(s,51.,.32,15.,8.,color,energy,64.);
      over(color*.16,edge(dr-33.));
      shine(color,energy*(.62*strip(dr-28.,1.25)+.83*exp(-dr*dr*.0026)));
      // Light diffuses into the glass. No solid white cone.
      float h=max(-s.y,0.);
      float l=s.x/(19.+h*.57);
      float beam=exp(-l*l*1.7-h*.048)*edge(s.y);
      shine(color,(beam*.46+fall(dr,23.)*.16)*energy);
    }
  }
  vec2 c=p-vec2(0.,14.);
  float dock=length(vec2(c.x,c.y/.444));
  over(vec3(.002,.009,.017),edge(dock-148.)*.99);
  rim(c,148.,.444,25.,15.,ice,.77,112.);
  rim(c-vec2(0.,-6.),120.,.444,14.,10.,bronze,.75,96.);
  rim(c-vec2(0.,-13.),103.,.444,16.,12.,ice,1.1,88.);
  float lens=length(vec2(p.x,p.y/.403));
  over(vec3(.014,.039,.068)+ice*.31*fall(lens-71.,6.)+ice*.12*strip(lens-58.,.93),edge(lens-85.));
  shine(ice,.86*strip(lens-78.,1.25)+.24*fall(lens-76.,4.)+.66*fall(lens,32.));
  float z=max(0.,-p.y);
  shine(ice,.55*exp(-abs(p.x)*.071-z*.024)*edge(p.y)+.5*fall(lens,7.));
  float shaft=p.x/(41.+z*.34);
  shine(ice,.72*exp(-shaft*shaft*2.-z*.021)*edge(p.y)+.35*fall(lens,14.));
  outColor=clamp(result,0.,1.);
}`;
