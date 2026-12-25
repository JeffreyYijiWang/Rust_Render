struct Camera { eye:vec4f, corner:vec4f, du:vec4f, dv:vec4f, lu:vec4f, lv:vec4f, sky:vec4f, dims:vec4u, batch:vec4u, options:vec4u, extra:vec4u }
struct Shape { a:vec4f,b:vec4f,c:vec4f,tags:vec4u }
struct Node { lo:vec4f,hi:vec4f,links:vec4u }
struct Mat { color:vec4f, props:vec4f, odd:vec4f, dims:vec4f }
struct Hit { t:f32, id:u32, n:vec3f, uv:vec2f }
@group(0) @binding(0) var<storage,read> cam:Camera;
@group(0) @binding(1) var<storage,read> shapes:array<Shape>;
@group(0) @binding(2) var<storage,read> nodes:array<Node>;
@group(0) @binding(3) var<storage,read> mats:array<Mat>;
@group(0) @binding(4) var<storage,read> pixels:array<u32>;
@group(0) @binding(5) var<storage,read> lights:array<u32>;
@group(0) @binding(6) var<storage,read_write> hdr:array<vec4f>;
const PI=3.14159265;
const FAR=1e30;
var<private> state:u32;
var<private> time:f32;
fn hash(x:u32)->u32{
 var v=x;v=(v^(v>>16u))*0x7feb352du;v=(v^(v>>15u))*0x846ca68bu;return v^(v>>16u);
}
fn rand()->f32{state+=0x9e3779b9u;return f32(hash(state)>>8u)*(1./16777216.);}
fn orient(n:vec3f,z:f32)->vec3f{
 let axis=select(vec3f(1,0,0),vec3f(0,1,0),abs(n.x)>0.9);
 let u=normalize(cross(axis,n));let a=2.*PI*rand();
 return z*n+sqrt(max(0.,1.-z*z))*(cos(a)*u+sin(a)*cross(n,u));
}
fn center(p:Shape)->vec3f{return mix(p.a.xyz,p.b.xyz,time);}
fn intersect(id:u32,o:vec3f,d:vec3f)->Hit{
 let p=shapes[id];
 var h=Hit(FAR,id,vec3f(0),vec2f(0));
 if p.tags.x==0u{
 let diff=center(p)-o;let b=dot(diff,d);let r=p.a.w;
 let disc=r*r-dot(diff-b*d,diff-b*d);
 if disc<0.{return h;}
 let root=sqrt(disc);var t=b-root;if t<=0.001{t=b+root;}
 if t<=0.001{return h;}
 let n=normalize(t*d-diff);
 return Hit(t,id,n,vec2f(0.5+atan2(-n.z,n.x)/(2.*PI),acos(clamp(-n.y,-1.,1.))/PI));
 }
 let u=p.b.xyz;let v=p.c.xyz;let n=cross(u,v);let den=dot(n,d);
 if abs(den)<1e-9{return h;}
 let t=dot(n,p.a.xyz-o)/den;if t<=0.001{return h;}
 let w=n/dot(n,n);let q=o+t*d-p.a.xyz;
 let a=dot(w,cross(q,v));let b=dot(w,cross(u,q));
 if min(a,b)<0.||max(a,b)>1.||(p.tags.x==2u&&a+b>1.){return h;}
 return Hit(t,id,normalize(n),vec2f(a,b));
}
fn trace(o:vec3f,d:vec3f)->Hit{
 var stack:array<u32,64>;stack[0]=0u;var top=1u;
 var hit=Hit(FAR,0u,vec3f(0),vec2f(0));
 let inv=1./select(d,vec3f(1e-25),abs(d)<vec3f(1e-25));
 while top>0u{
 top--;let node=nodes[stack[top]];
 let a=(node.lo.xyz-o)*inv;let b=(node.hi.xyz-o)*inv;
 let near=min(a,b);let far=max(a,b);
 if max(max(near.x,near.y),max(near.z,0.001))>min(min(far.x,far.y),min(far.z,hit.t)){continue;}
 if node.links.y==0u{
 stack[top]=node.links.z;stack[top+1u]=node.links.x;top+=2u;
 }else{
 for(var i=0u;i<node.links.y;i++){
 let h=intersect(node.links.x+i,o,d);if h.t<hit.t{hit=h;}
 }
 }
 }
 for(var i=cam.options.w;i<cam.options.w+cam.extra.y;i++){
 let m=shapes[i];let delta=m.a.xyz-o;var lo=0.;var hi=0.;
 if m.tags.x==3u{
 let b=dot(delta,d);let e=delta-b*d;let disc=m.b.x*m.b.x-dot(e,e);if disc<=0.{continue;}
 lo=b-sqrt(disc);hi=b+sqrt(disc);
 }else{
 let x=m.c.xyz;let r=transpose(mat3x3f(x,vec3f(0,1,0),cross(x,vec3f(0,1,0))));
 let q=r*delta;let dir=r*d+vec3f(1e-23);
 let u=(q-m.b.xyz)/dir;let v=(q+m.b.xyz)/dir;let l=min(u,v);let h=max(u,v);
 lo=max(max(l.x,l.y),l.z);hi=min(min(h.x,h.y),h.z);
 }
 lo=max(0.001,lo);if hi<=lo||lo>=hit.t{continue;}
 let t=lo-log(max(rand(),1e-20))/m.a.w;
 if t<min(hi,hit.t){hit=Hit(t,i,vec3f(0,1,0),vec2f(0));}
 }
 return hit;
}
fn noise(p:vec3f,off:u32)->f32{
 let base=vec3i(floor(p));let f=fract(p);let t=f*f*(3.-2.*f);
 var sum=0.;
 for(var i=0u;i<8u;i++){
 let b=vec3u(i&1u,(i>>1u)&1u,i>>2u);
 let v=(vec3u(base)+b)&vec3u(255);let k=pixels[off+v.x]^pixels[off+256u+v.y]^pixels[off+512u+v.z];
 let pos=off+768u+3u*k;
 let grad=bitcast<vec3f>(vec3u(pixels[pos],pixels[pos+1u],pixels[pos+2u]));
 let w=select(1.-t,t,b==vec3u(1));
 sum+=w.x*w.y*w.z*dot(grad,f-vec3f(b));
 }
 return sum;
}
fn tex(m:Mat,p:vec3f,uv:vec2f)->vec3f{
 if m.props.y==1.{let q=vec3i(floor(p/m.props.z));return select(m.color.xyz,m.odd.xyz,((q.x+q.y+q.z)&1)!=0);}
 if m.props.y==2.{var sum=0.;var freq=1.;for(var i=0;i<7;i++){sum+=noise(p*freq,bitcast<u32>(m.props.w))/freq;freq*=2.;}
 return vec3f(0.5+0.5*sin(m.props.z*p.z+10.*abs(sum)));}
 if m.props.y==3.{let size=vec2u(m.dims.xy);let q=min(vec2u(vec2f(uv.x,1.-uv.y)*m.dims.xy),size-vec2u(1));
 return unpack4x8unorm(pixels[bitcast<u32>(m.props.w)+q.y*size.x+q.x]).xyz;}
 return m.color.xyz;
}
fn choose(p:vec3f)->vec3f{
 let j=min(u32(rand()*f32(cam.options.z)),cam.options.z-1u);
 let s=shapes[lights[j]];
 if s.tags.x==0u{
 let a=center(s)-p;let k=s.a.w*s.a.w/dot(a,a);
 if k>=1.{return orient(vec3f(0,0,1),2.*rand()-1.);}
 return orient(normalize(a),1.-rand()*k/(1.+sqrt(1.-k)));
 }
 return normalize(s.a.xyz+rand()*s.b.xyz+rand()*s.c.xyz-p);
}
fn pdf(p:vec3f,d:vec3f)->f32{
 var sum=0.;
 for(var i=0u;i<cam.options.z;i++){
 let j=lights[i];let s=shapes[j];let h=intersect(j,p,d);
 if h.t==FAR{continue;}
 if s.tags.x==0u{
 let a=center(s)-p;let k=s.a.w*s.a.w/dot(a,a);
 if k>=1.{sum+=1./(4.*PI);}else{sum+=(1.+sqrt(1.-k))/(2.*PI*k);}
 }else{sum+=h.t*h.t/abs(dot(d,cross(s.b.xyz,s.c.xyz)));}
 }
 return sum/f32(max(1u,cam.options.z));
}
fn weight(a:f32,b:f32)->f32{
 if cam.options.x==5u||cam.options.x==4u{return 1.;}
 if cam.options.x==7u{return a/(a+b);}
 return a*a/(a*a+b*b);
}
fn path(origin:vec3f,dir:vec3f)->vec3f{
 var o=origin;var d=dir;var beta=vec3f(1);var result=vec3f(0);var ew=1.;
 let mode=cam.options.x;
 for(var i=0u;i<cam.dims.z;i++){
 let h=trace(o,d);
 if h.t==FAR{
 let sky=mix(vec3f(1),vec3f(0.5,0.7,1),0.5*(d.y+1.));
 result+=beta*select(sky,cam.sky.xyz,cam.sky.w>0.);break;}
 let mat=mats[shapes[h.id].tags.y];let volume=mat.color.w==4.;let front=dot(h.n,d)<0.;let n=select(-h.n,h.n,front);
 o+=h.t*d;let color=tex(mat,o,h.uv);
 if mode==1u{return n*0.5+0.5;}
 if mode==2u{return color;}
 if mode==3u{return vec3f(1./(1.+h.t));}
 if mat.color.w==3.{if front||mat.odd.w==0.{result+=ew*beta*color;}break;}

 if mat.color.w>=5.{
 let j=shapes[h.id].tags.y;
 let b=mats[j+1u];
 let lum=mats[j+2u];
 let basisBR=axes(n,b.dims.w);
 let v=transpose(basisBR)*(-d);
 let eta=select(1./b.props.y,b.props.y,front||b.dims.z>0.);
 let classic=mat.dims.w==0.;
 result+=beta*ew*lum.color.xyz;
 if classic{result+=beta*color*lum.props.xyz;}
 ew=1.;
 for(var k=0u;k<cam.extra.w;k++){
 let pt=mats[cam.extra.x+k];
 let delta=pt.color.xyz-o*pt.color.w;
 let wi=normalize(delta);
 if trace(o,wi).t>=select(FAR,length(delta),pt.color.w>0.){result+=beta*evalBR(mat,b,v,transpose(basisBR)*wi,eta).xyz*pt.props.xyz/select(1.,dot(delta,delta),pt.color.w>0.);}
 }
 let direct=cam.options.z>0u&&((mode>=4u&&mode<=7u)||classic);
 if direct{
 let wi=choose(o);
 let prob=pdf(o,wi);
 let f=evalBR(mat,b,v,transpose(basisBR)*wi,eta);
 if prob>0.&&biggest(f.xyz)>0.{
 let s=trace(o,wi);
 if s.t<FAR{
 let m=mats[shapes[s.id].tags.y];
 if m.color.w==3.&&(m.odd.w==0.||dot(wi,s.n)<0.){
 result+=beta*tex(m,o+wi*s.t,s.uv)*f.xyz*select(weight(prob,f.w),1.,classic)/prob;
 }
 }
 }
 }
 if classic||mode==4u||i+1u==cam.dims.z{break;}
 let l=proposeBR(mat,b,v,eta);
 if l.z==0.{break;}
 d=normalize(basisBR*l);
 if mirrorBR(mat){beta*=mix(color,vec3f(1.),fifth(v.z));}
 else{
 let f=evalBR(mat,b,v,l,eta);
 if f.w<=0.{break;}
 beta*=f.xyz/f.w;
 if direct{let q=pdf(o,d);if q>0.{ew=select(weight(f.w,q),0.,mode==5u);}}
 }
 }else{
 if mat.color.w==0.{
 for(var k=0u;k<cam.extra.w;k++){
 let pt=mats[cam.extra.x+k];
 let delta=pt.color.xyz-o*pt.color.w;
 let wi=normalize(delta);
 if trace(o,wi).t>=select(FAR,length(delta),pt.color.w>0.){result+=beta*color*max(dot(wi,n),0.)/PI*pt.props.xyz/select(1.,dot(delta,delta),pt.color.w>0.);}
 }
 }
 if i+1u==cam.dims.z{break;}
 ew=1.;beta*=color;
 if mat.color.w==2.{
 let eta=select(mat.props.x,1./mat.props.x,front);let c=clamp(-dot(d,n),0.,1.);
 let r=(1.-eta)/(1.+eta);let prob=r*r+(1.-r*r)*pow(1.-c,5.);
 if eta*eta*(1.-c*c)>1.||rand()<prob{d=reflect(d,n);}else{d=refract(d,n,eta);}
 }else if mat.color.w==1.{
 d=normalize(reflect(d,n)+mat.props.x*orient(vec3f(0,0,1),rand()*2.-1.));if dot(d,n)<=0.{break;}
 }else if mode==10u&&!volume{
 d=orient(n,rand());beta*=2.*dot(n,d);
 }else if cam.options.z>0u&&(mode==8u||mode==9u){
 let a=select(0.5,1.,mode==9u);if rand()<a{d=choose(o);}else{d=orient(n,select(sqrt(rand()),2.*rand()-1.,volume));}
 let b=select(max(0.,dot(d,n))/PI,0.25/PI,volume);if b<=0.{break;}
 beta*=b/((1.-a)*b+a*pdf(o,d));
 }else{
 let direct=cam.options.z>0u&&mode>=4u&&mode<=7u;
 if direct{
 let l=choose(o);let b=select(dot(n,l)/PI,0.25/PI,volume);let p=pdf(o,l);
 if b>0.&&p>0.{
 let s=trace(o,l);
 if s.t<FAR{let m=mats[shapes[s.id].tags.y];
 if m.color.w==3.&&(m.odd.w==0.||dot(l,s.n)<0.){result+=beta*tex(m,o+l*s.t,s.uv)*(b*weight(p,b)/p);}
 }}
 if mode==4u{break;}
 }
 d=orient(n,select(sqrt(rand()),2.*rand()-1.,volume));
 if direct{let p=pdf(o,d);if p>0.{ew=select(weight(select(max(dot(n,d),0.)/PI,0.25/PI,volume),p),0.,mode==5u);}}
 }
 d=normalize(d);
 }
 if i+1u>=cam.options.y{let chance=clamp(max(beta.x,max(beta.y,beta.z)),0.05,0.95);if rand()>=chance{break;}beta/=chance;}
 }
 return result;
}
@compute @workgroup_size(WG_X,WG_Y,1)
fn main(@builtin(global_invocation_id) id:vec3u){
 if any(id.xy>=cam.dims.xy){return;}
 let index=id.y*cam.dims.x+id.x;
 var total=hdr[index].xyz;
 for(var s=cam.batch.x;s<cam.batch.y;s++){
 state=hash(index^hash(s^cam.batch.z)^cam.batch.w);
 var jitter=vec2f(rand(),rand());
 if cam.extra.z!=0u{
 let count=cam.dims.w;let rows=u32(sqrt(f32(count)));let cols=count/rows;let cut=(count%rows)*(cols+1u);
 let width=select(cols,cols+1u,s<cut);let col=select((s-cut)%cols,s%width,s<cut);
 jitter=vec2f((f32(col)+jitter.x)/f32(width),(f32(s-col)+jitter.y*f32(width))/f32(count));
 }
 let q=vec2f(id.xy)+jitter-0.5;
 let angle=2.*PI*rand();let o=cam.eye.xyz+sqrt(rand())*(cos(angle)*cam.lu.xyz+sin(angle)*cam.lv.xyz);
 time=mix(cam.eye.w,cam.corner.w,rand());
 let d=normalize(cam.corner.xyz+q.x*cam.du.xyz+q.y*cam.dv.xyz-o);
 let value=path(o,d);total+=select(vec3f(0),value,abs(value)<vec3f(FAR));
 }
 hdr[index]=vec4f(total,f32(cam.batch.y));
}
