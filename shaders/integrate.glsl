uint state;
uint hash32(uint v){v=(v^(v>>16))*0x7feb352du;v=(v^(v>>15))*0x846ca68bu;return v^(v>>16);}
float rnd(){state+=0x9e3779b9u;return float(hash32(state)>>8)/16777216.;}
#include "brdf.glsl"
vec3 orient(vec3 n,float z){
 vec3 u=normalize(cross(abs(n.x)>.9?vec3(0,1,0):vec3(1,0,0),n));
 float phi=2.*pi*rnd();return z*n+sqrt(max(0.,1.-z*z))*(cos(phi)*u+sin(phi)*cross(n,u));
}
vec3 normalAt(Shape s,vec3 p,float time){
 return s.tags.x==0?normalize(p-mix(s.a.xyz,s.b.xyz,time)):normalize(cross(s.b.xyz,s.c.xyz));
}
float noise3(vec3 p,uint off){
 ivec3 base=ivec3(floor(p));vec3 f=fract(p),t=f*f*(3.-2.*f);
 float sum=0.;
 for(int i=0;i<8;i++){
 ivec3 b=ivec3(i&1,(i>>1)&1,i>>2);
 uvec3 v=uvec3(base+b)&255u;
 uint k=pixels[off+v.x]^pixels[off+256+v.y]^pixels[off+512+v.z];
 uint pos=off+768+3*k;
 vec3 g=uintBitsToFloat(uvec3(pixels[pos],pixels[pos+1],pixels[pos+2]));
 vec3 w=mix(1.-t,t,vec3(b));
 sum+=w.x*w.y*w.z*dot(g,f-vec3(b));
 }
 return sum;
}
int closestMedium(vec3 o,vec3 d,float time,out float t){
 int j=closest(o,d,time,t);
 if(j<0)t=1e29;
 for(uint i=cam.options.w;i<cam.options.w+cam.extra.y;i++){
 Shape m=objects[i];vec3 a=m.a.xyz-o;float lo,hi;
 if(m.tags.x==3){
 float b=dot(a,d);vec3 delta=a-b*d;float disc=m.b.x*m.b.x-dot(delta,delta);if(disc<=0.)continue;
 lo=b-sqrt(disc);hi=b+sqrt(disc);
 }else{
 vec3 x=m.c.xyz;mat3 inv=transpose(mat3(x,vec3(0,1,0),cross(x,vec3(0,1,0))));
 vec3 q=inv*a,dir=inv*d;
 vec3 u=(q-m.b.xyz)/(dir+vec3(1e-23)),v=(q+m.b.xyz)/(dir+vec3(1e-23));
 vec3 l=min(u,v),h=max(u,v);
 lo=max(max(l.x,l.y),l.z);hi=min(min(h.x,h.y),h.z);
 }
 lo=max(.001,lo);
 if(hi<=lo||lo>=t)continue;
 float k=lo-log(max(rnd(),1e-20))/m.a.w;
 if(k<min(hi,t)){j=int(i);t=k;}
 }
 return j;
}
vec3 colorAt(Mat m,Shape s,vec3 p,vec3 n){
 if(m.props.y==2.){float sum=0.,f=1.;for(int i=0;i<7;i++){sum+=noise3(p*f,floatBitsToUint(m.props.w))/f;f*=2.;}return vec3(.5+.5*sin(m.props.z*p.z+10.*abs(sum)));}
 if(m.props.y==1.){ivec3 q=ivec3(floor(p/m.props.z));return ((q.x+q.y+q.z)&1)==0?m.color.xyz:m.odd.xyz;}
 if(m.props.y==3.){
 vec2 uv=vec2(.5+atan(-n.z,n.x)/(2.*pi),acos(clamp(n.y,-1.,1.))/pi);
 if(s.tags.x!=0){vec3 w=cross(s.b.xyz,s.c.xyz);w/=dot(w,w);uv=vec2(dot(w,cross(p-s.a.xyz,s.c.xyz)),1.-dot(w,cross(s.b.xyz,p-s.a.xyz)));}
 uvec2 size=uvec2(m.dims.xy),q=min(uvec2(clamp(uv,0.,1.)*m.dims.xy),size-1u);
 return unpackUnorm4x8(pixels[floatBitsToUint(m.props.w)+q.y*size.x+q.x]).xyz;}
 return m.color.xyz;
}
vec3 choose(vec3 p,float time){
 Shape s=objects[lights[min(uint(rnd()*cam.options.z),cam.options.z-1)]];
 if(s.tags.x!=0)return normalize(s.a.xyz+rnd()*s.b.xyz+rnd()*s.c.xyz-p);
 vec3 axis=mix(s.a.xyz,s.b.xyz,time)-p;float k=s.a.w*s.a.w/dot(axis,axis);
 return k>=1.?orient(vec3(0,0,1),2.*rnd()-1.):orient(normalize(axis),1.-rnd()*k/(1.+sqrt(1.-k)));
}
float pdf(vec3 p,vec3 d,float time){
 float sum=0.;
 for(uint i=0;i<cam.options.z;i++){
 uint j=lights[i];Shape s=objects[j];float t=intersectShape(j,p,d,time);if(t<=.001)continue;
 if(s.tags.x==0){vec3 a=mix(s.a.xyz,s.b.xyz,time)-p;float k=s.a.w*s.a.w/dot(a,a);sum+=k>=1.?1./(4.*pi):(1.+sqrt(1.-k))/(2.*pi*k);}
 else sum+=t*t/abs(dot(d,cross(s.b.xyz,s.c.xyz)));
 }
 return sum/max(1u,cam.options.z);
}
float weight(float a,float b){return cam.options.x==7?a/(a+b):a*a/(a*a+b*b);}
vec3 integrate(vec3 o,vec3 d,float time){
 vec3 sum=vec3(0),beta=vec3(1);float ew=1.;uint mode=cam.options.x;
 for(uint i=0;i<cam.dims.z;i++){
 float t;int j=closestMedium(o,d,time,t);
 if(j<0){sum+=beta*(cam.sky.w>0.?cam.sky.xyz:mix(vec3(1),vec3(.5,.7,1),.5*(d.y+1.)));break;}
 Shape s=objects[j];Mat m=materials[s.tags.y];o+=t*d;
 bool volume=m.color.w==4.;vec3 n=volume?vec3(0,1,0):normalAt(s,o,time);vec3 color=colorAt(m,s,o,n);bool front=dot(n,d)<0.;if(!front)n=-n;
 if(mode==1)return n*.5+.5;
 if(mode==2)return color;
 if(mode==3)return vec3(1./(1.+t));
 if(m.color.w==3.){if(front||m.odd.w==0.)sum+=beta*ew*color;break;}

 if(m.color.w>=5.){
 Mat b=materials[s.tags.y+1],lum=materials[s.tags.y+2];
 mat3 basisBR=axes(n,b.dims.w);
 vec3 v=transpose(basisBR)*(-d);
 float eta=front||b.dims.z>0.?b.props.y:1./b.props.y;
 bool classic=m.dims.w==0.;
 sum+=beta*ew*lum.color.xyz;
 if(classic)sum+=beta*color*lum.props.xyz;
 ew=1.;
 for(uint k=0;k<cam.extra.w;k++){
 Mat pt=materials[uint(materials.length())-cam.extra.w+k];vec3 delta=pt.color.xyz-o*pt.color.w,wi=normalize(delta);float dist;
 int ob=closestMedium(o,wi,time,dist);
 if(ob<0||(pt.color.w>0.&&dist>=length(delta)))sum+=beta*evalBR(m,b,v,transpose(basisBR)*wi,eta).xyz*pt.props.xyz/(pt.color.w>0.?dot(delta,delta):1.);
 }
 bool direct=cam.options.z>0&&((mode>=4&&mode<=7)||classic);
 if(direct){
 vec3 wi=choose(o,time);float prob=pdf(o,wi,time),st;
 vec4 f=evalBR(m,b,v,transpose(basisBR)*wi,eta);
 if(prob>0.&&biggest(f.xyz)>0.){
 int k=closestMedium(o,wi,time,st);
 if(k>=0){
 Shape light=objects[k];Mat emit=materials[light.tags.y];
 vec3 sn=normalAt(light,o+wi*st,time);
 if(emit.color.w==3.&&(emit.odd.w==0.||dot(sn,wi)<0.))sum+=beta*colorAt(emit,light,o+wi*st,sn)*f.xyz*((classic||mode<=5)?1.:weight(prob,f.w))/prob;
 }
 }
 }
 if(classic||mode==4||i+1>=cam.dims.z)break;
 vec3 l=proposeBR(m,b,v,eta);if(l.z==0.)break;
 d=normalize(basisBR*l);
 if(mirrorBR(m))beta*=mix(color,vec3(1.),fifth(v.z));
 else{
 vec4 f=evalBR(m,b,v,l,eta);
 if(f.w<=0.)break;
 beta*=f.xyz/f.w;
 if(direct){float q=pdf(o,d,time);if(q>0.)ew=mode==5?0.:weight(f.w,q);}
 }
 }else{
 if(m.color.w==0.){
 for(uint k=0;k<cam.extra.w;k++){
 Mat pt=materials[uint(materials.length())-cam.extra.w+k];vec3 delta=pt.color.xyz-o*pt.color.w,wi=normalize(delta);float dist;
 int ob=closestMedium(o,wi,time,dist);
 if(ob<0||(pt.color.w>0.&&dist>=length(delta)))sum+=beta*color*max(dot(wi,n),0.)/pi*pt.props.xyz/(pt.color.w>0.?dot(delta,delta):1.);
 }
 }
 if(i+1>=cam.dims.z)break;
 ew=1.;beta*=color;
 if(m.color.w==2.){
 float eta=front?1./m.props.x:m.props.x,c=clamp(-dot(n,d),0.,1.),r=(1.-eta)/(1.+eta);
 d=eta*eta*(1.-c*c)>1.||rnd()<r*r+(1.-r*r)*pow(1.-c,5.)?reflect(d,n):refract(d,n,eta);
 }else if(m.color.w==1.){
 d=reflect(d,n)+m.props.x*orient(vec3(0,0,1),2.*rnd()-1.);if(dot(d,n)<=0.)break;
 }else if(mode==10&&!volume){
 d=orient(n,rnd());beta*=2.*dot(n,d);
 }else if(cam.options.z>0&&(mode==8||mode==9)){
 float a=mode==9?1.:.5;d=rnd()<a?choose(o,time):orient(n,volume?2.*rnd()-1.:sqrt(rnd()));float b=volume?1./(4.*pi):dot(n,d)/pi;if(b<=0.)break;
 beta*=b/((1.-a)*b+a*pdf(o,d,time));
 }else{
 bool direct=cam.options.z>0&&mode>=4&&mode<=7;
 if(direct){
 vec3 l=choose(o,time);float b=volume?1./(4.*pi):dot(n,l)/pi,p=pdf(o,l,time),st;
 if(b>0.&&p>0.){int k=closestMedium(o,l,time,st);
 if(k>=0){Shape light=objects[k];Mat emit=materials[light.tags.y];
 vec3 sn=normalAt(light,o+l*st,time);
 if(emit.color.w==3.&&(emit.odd.w==0.||dot(sn,l)<0.))sum+=beta*colorAt(emit,light,o+l*st,sn)*b/p*(mode<=5?1.:weight(p,b));}}
 if(mode==4)break;}
 d=orient(n,volume?2.*rnd()-1.:sqrt(rnd()));
 if(direct){float p=pdf(o,d,time);if(p>0.)ew=mode==5?0.:weight(volume?1./(4.*pi):max(0.,dot(n,d))/pi,p);}
 }
 }
 d=normalize(d);
 if(i+1>=cam.options.y){float chance=clamp(max(beta.x,max(beta.y,beta.z)),.05,.95);if(rnd()>=chance)break;beta/=chance;}
 }
 return sum;
}
void main(){
 uvec2 id=PIXEL;if(any(greaterThanEqual(id,cam.dims.xy)))return;
 uint index=id.y*cam.dims.x+id.x;
 vec3 sum=cam.batch.x==0?vec3(0):hdr[index].xyz;
 for(uint s=cam.batch.x;s<cam.batch.y;s++){
 state=hash32(index^hash32(s^cam.batch.z)^cam.batch.w);
 vec2 jitter=vec2(rnd(),rnd());
 if(cam.extra.z!=0){uint count=cam.dims.w,rows=uint(sqrt(float(count))),cols=count/rows,cut=(count%rows)*(cols+1),width=s<cut?cols+1:cols,col=s<cut?s%width:(s-cut)%cols;jitter=vec2((float(col)+jitter.x)/width,(float(s-col)+jitter.y*width)/count);}
 vec2 uv=vec2(id)+jitter-.5;
 float phi=2.*pi*rnd();vec3 o=cam.eye.xyz+sqrt(rnd())*(cos(phi)*cam.lu.xyz+sin(phi)*cam.lv.xyz);
 float time=shutter(index,s);
 vec3 d=normalize(cam.corner.xyz+uv.x*cam.du.xyz+uv.y*cam.dv.xyz-o);
 vec3 result=integrate(o,d,time);
 if(!any(isnan(result))&&!any(isinf(result)))sum+=result;
 }
 hdr[index]=vec4(sum,cam.batch.y);
}
