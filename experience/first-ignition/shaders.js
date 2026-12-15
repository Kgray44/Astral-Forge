export const screen = `
varying vec2 v;
void main(){v=uv;gl_Position=vec4(position.xy,0.,1.);}
`;
const noise = `
float hash(vec2 uv){
 vec3 a=fract(vec3(uv.xyx)*vec3(.1031,.1030,.0973));
 a+=dot(a,a.yzx+33.33);
 return fract((a.x+a.y)*a.z);
}
float n(vec2 p){
 vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
 return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);
}
float fb(vec2 p){
 float r=0.,a=.5;
 for(int i=0;i<7;i++){
 r+=a*n(p);p=mat2(1.62,1.23,-1.23,1.62)*p+17.31;a*=.51;
 }
 return r;
}
`;
export const cloud =
  `
varying vec2 v;
` +
  noise +
  `
void main(){
 vec2 p=(v-.5)*vec2(4.6,2.7);
 vec2 q=p+vec2(fb(2.*p),fb(p*2.+4.5))*.71;
 float w=fb(q*3.+fb(q*5.)),band=exp(-abs(p.y-.27*p.x+.23*sin(p.x*2.)+.46*(w-.5))*3.);
 float gas=pow(max(w-.21,0.),2.3)*band;
 float thin=pow(max(0.,fb(q*vec2(4.,8.)+w*2.)-.4),2.);
 vec3 col=vec3(.008,.017,.042)+vec3(.06,.13,.26)*w*w;
 col+=vec3(.45,.94,1.42)*gas+vec3(.34,.65,.82)*thin*band;
 col*=.39+.61*smoothstep(.19,.58,fb(q*6.-w));
 gl_FragColor=vec4(col,1.);
}
`;
export const sky = `
varying vec2 v;uniform sampler2D gas;uniform float time,aspect,flash,core,forge;
void main(){
 vec2 p=(v-.5)*vec2(aspect,1.);
 vec2 coord=.5+(v-.5)*(.95-.078*smoothstep(0.,5.,time))+.016*vec2(sin(time*.4),cos(time*.6));
 #ifdef NATIVE_SKY
 // Gently curl the original gas around two off-axis centres. Keep the
 // engraved mark, stars, camera, master film and title pass untouched.
 vec2 a=p-vec2(-.38,-.08), b=p-vec2(.43,.15);
 vec2 flow=vec2(-a.y,a.x)*exp(-9.*dot(a,a))*sin(.35*time)
          -vec2(-b.y,b.x)*exp(-10.*dot(b,b))*sin(.29*time+.7);
 coord+=.095*flow/vec2(aspect,1.);
 #endif
 vec3 color=texture2D(gas,coord).rgb;
 color*=vec3(.48,.72,.68)*(1.-.22*smoothstep(8.6,10.4,time))+flash*.48;
 color+=vec3(.008,.036,.058)*exp(-4.*length(p));
 color+=vec3(.25,.064,.006)*exp(-3.8*length(p+vec2(.1,.15)))*forge;
 gl_FragColor=vec4(color*smoothstep(.16,2.15,time),1.);
}
`;
export const metalVertex = `
varying vec3 pos,N,V;
uniform float birth,kind;
uniform vec3 origin;
void main(){
 pos=position+origin;
 vec3 pt=position;
 if(kind>3.5){
 vec2 r=pos.xy;
 vec2 compact=r*min(1.,26./max(1.,length(r)));
 pt.xy=mix(compact,r,vec2(smoothstep(.18,1.,birth),birth))-origin.xy;
 }
 vec4 mv=modelViewMatrix*vec4(pt,1.);
 V=-mv.xyz;
 N=normalMatrix*normal;
 gl_Position=projectionMatrix*mv;
}
`;
export const metalFragment =
  `
varying vec3 pos,N,V;
uniform float time,fire,flash,kind,heat,birth,core;
` +
  noise +
  `
void main(){
 vec2 p=pos.xy;
 vec3 normal=normalize(N)*(gl_FrontFacing?1.:-1.);
 vec3 eye=normalize(V);
 float edge=1.-abs(normal.z);
 float grain=n(p*vec2(.072,2.5))*.6+n(p*.8)*.4;
 float stria=fb(p*vec2(.004,.052)+grain*.12);
 normal=normalize(normal+vec3(.047*(grain-.5),.09*(stria-.5),0));
 vec3 r=reflect(-eye,normal);
 float fres=pow(1.-abs(dot(normal,eye)),2.);
 float key=pow(max(0.,dot(r,normalize(vec3(-.47,.68,.76)))),7.);
 float strip=pow(max(0.,1.-abs(r.x+.33*r.y+.22*sin(time*.74)+.13)),13.);
 float rim=pow(max(0.,dot(r,normalize(vec3(.73,-.33,.15)))),5.);
 float l=length(p);
 vec3 cyan=vec3(.027,.65,1.);
 vec3 gold=vec3(1.,.335,.039);
 vec3 color=vec3(.057,.106,.163)*(.57+stria*.78);
 color+=vec3(.61,.82,.95)*(.36*key+strip*.25+fres*.36+rim*.56);
 float glint=pow(max(0.,1.-abs(r.y-.64)),10.);
 color+=vec3(.74,.94,1.)*glint*.49;
 color*=.56+.25*grain+.45*stria;
 color+=vec3(.35,.64,.96)*pow(max(0.,1.-abs(r.x-.61*r.y-.42)),46.)*.51;
 float etched=smoothstep(.7,.85,n(p*vec2(.012,1.25)));
 color*=1.-etched*.18;
 float phase=atan(p.y,p.x);
 if(kind<.5){
 float trace=exp(-abs(phase-1.57)*.64);
 float shock=exp(-6.*abs(3.5*(time-8.78)-acos(cos(phase-1.57))));
 color+=cyan*(.048+pow(abs(p.x/335.),4.)*.61+.19*strip+shock*3.+.35*trace);
 float along=acos(sin(phase));
 float front=(time-3.02)*2.36;
 if(front<along)discard;
 color+=cyan*2.1*exp(-13.*abs(front-along));
 color*=smoothstep(2.97,4.52,time);
 }else if(kind<3.5){
 float seam=abs(fract((p.y+.052*abs(p.x)+320.)/95.+.5)-.5)*95.;
 float molten=fire*fire*(.064+.12*stria+2.15*exp(-.26*seam)+.44*edge);
 float lode=exp(-abs(p.x)*.012-abs(p.y+201.)*.006);
 float base=exp(-abs(p.x)*.016-abs(p.y+420.)*.031);
 color*=.83-.55*fire;
 color+=vec3(1.,.145,.009)*molten+gold*((.56+heat)*lode+base*1.12+.52*flash);
 color+=vec3(1.,.5,.085)*pow(max(molten-.8,0.),1.42);
 color+=cyan*exp(-.006*l)*(.27+.98*flash);
 if(kind>2.5)color+=gold*(.84+.35*stria+1.45*exp(-.01*abs(p.x)))+vec3(.14,.06,0.);
 else if(kind>1.5)color*=.57;
 }else{
 color+=cyan*(.29*exp(-.018*l)+.32*edge+.035);
 color+=vec3(.6,.84,1.)*exp(-abs(.79*p.x+.5*p.y-85.*sin(time*1.4))*.012)*.23;
 color+=gold*smoothstep(39.,233.,-p.y)*1.83;
 if(kind>4.5)color=cyan*(1.48+.44*sin(time*2.))+vec3(2.,2.,1.85)*exp(-l*.024)+gold*smoothstep(30.,122.,-p.y);
 color+=flash*vec3(.23,.54,.76);
 }
 gl_FragColor=vec4(color,1.);
}
`;
// Four radii of halation from mip levels of the scene-linear intensity buffer.
export const finish =
  `
varying vec2 v;uniform sampler2D film;
uniform float time,aspect,radius,flash,core,focus;
` +
  noise +
  `
void main(){
 vec2 q=(v-.5)*vec2(aspect,1.);
 vec3 col=texture2D(film,v).rgb;
 vec3 bloom=textureLod(film,v,1.7+radius).rgb*.27+textureLod(film,v,3.4+radius).rgb*.39
 +textureLod(film,v,5.3+radius).rgb*.63+textureLod(film,v,6.7+radius).rgb*.57;
 col+=max(vec3(0.),bloom-.18)*.35;
 // Anamorphic response follows the projected center through the dolly.
 vec2 f=q+vec2(0.,focus);
 float spike=exp(-12.*abs(f.x)-440.*abs(f.y))+.23*exp(-4.*abs(f.x)-143.*abs(f.y));
 float fan=atan(f.y,f.x);
 float rays=pow(.5+.5*sin(fan*49.+sin(13.*fan+.31*time)*5.),8.);
 col+=vec3(.24,.71,1.)*(spike+(.05+.18*flash)*rays*exp(-10.*length(f)))*smoothstep(.15,1.14,time)*(.35+flash*1.36);
 col*=1.-.48*smoothstep(.34,1.12,length(q));
 col=col/(1.+max(vec3(0.),col-.7)*.91);
 col*=1.-.12*smoothstep(.16,.32,-q.y)*(1.-smoothstep(9.8,10.1,time));
 col+=.014*(hash(gl_FragCoord.xy+floor(time*24.))-.5);
 gl_FragColor=vec4(col,1.);
}
`;
