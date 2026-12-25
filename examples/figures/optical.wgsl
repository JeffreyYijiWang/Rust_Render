// Rust optical mesh path tracer. The seven storage bindings match optical.rs.
@group(0) @binding(0) var<storage,read> cam:array<vec4f>;
@group(0) @binding(1) var<storage,read> tri:array<vec4f>;
@group(0) @binding(2) var<storage,read> nodes:array<vec4f>;
@group(0) @binding(3) var<storage,read> mats:array<vec4f>;
@group(0) @binding(4) var<storage,read> texels:array<u32>;
@group(0) @binding(5) var<storage,read> sky:array<vec4f>;
@group(0) @binding(6) var<storage,read_write> hdr:array<vec4f>;
const PI=3.14159265;
const EPS=0.000025;
const FAR=1e25;
var<private> state:u32;
fn hash(x:u32)->u32{
 var v=x;v=(v^(v>>16u))*0x7feb352du;v=(v^(v>>15u))*0x846ca68bu;return v^(v>>16u);
}
fn rand()->f32{state+=0x9e3779b9u;return f32(hash(state)>>8u)*(1./16777216.);}
fn orient(n:vec3f,z:f32)->vec3f{
 let axis=select(vec3f(1,0,0),vec3f(0,1,0),abs(n.x)>0.9);
 let u=normalize(cross(axis,n));let a=2.*PI*rand();
 return z*n+sqrt(max(0.,1.-z*z))*(cos(a)*u+sin(a)*cross(n,u));
}
struct Hit {t:f32, i:u32, uv:vec2f}
fn trace(o:vec3f,d:vec3f,limit:f32,shadow:bool)->Hit{
 var stack:array<u32,40>;stack[0]=0u;var top=1u;
 var h=Hit(limit,0u,vec2f(0));
 let inv=1./select(d,vec3f(1e-25),abs(d)<vec3f(1e-25));
 while top>0u {
    top--;let i=stack[top]*2u;
    let lo=nodes[i];let hi=nodes[i+1u];
    let a=(lo.xyz-o)*inv;let b=(hi.xyz-o)*inv;
    let near=min(a,b);let far=max(a,b);
    if max(max(near.x,near.y),max(near.z,EPS))>min(min(far.x,far.y),min(far.z,h.t)){continue;}
    if hi.w<0.{
        let l=u32(lo.w);let r=u32(-hi.w);
        let leftFirst=dot(nodes[2u*l].xyz-nodes[2u*r].xyz,d)<0.;
        stack[top]=select(l,r,leftFirst);stack[top+1u]=select(r,l,leftFirst);top+=2u;
    }else{
        for(var j=0u;j<u32(hi.w);j++){
            let k=7u*(u32(lo.w)+j);
            let e=tri[k+1u].xyz;let f=tri[k+2u].xyz;
            let p=cross(d,f);let det=dot(p,e);
            if abs(det)<1e-13 {continue;}
            let s=o-tri[k].xyz;let u=dot(p,s)/det;
            if u<0.||u>1.{continue;}
            let q=cross(s,e);let v=dot(q,d)/det;
            if v<0.||u+v>1.{continue;}
            let t=dot(q,f)/det;
            if t>EPS&&t<h.t{
                h=Hit(t,k,vec2f(u,v));
                if shadow{return h;}
            }
        }
    }
 }
 return h;
}
fn environment(d:vec3f)->vec3f{
 if cam[5].x==0.{return cam[4].xyz;}
 let uv=vec2f(fract(0.5+atan2(d.z,d.x)/(2.*PI)),acos(clamp(d.y,-1.,1.))/PI);
 let xy=vec2u(min(uv*cam[5].xy,cam[5].xy-1.));
 return sky[xy.x+xy.y*u32(cam[5].x)].xyz*cam[5].z;
}
fn pixel(t:vec4f,uv:vec2f)->vec3f{
 let pos=vec2u(fract(uv)*t.zw);
 let idx=u32(t.x)*65536u+u32(t.y)+pos.x+pos.y*u32(t.z);
 return unpack4x8unorm(texels[idx]).rgb;
}
fn fresnel(c:f32,r:f32)->f32{
 let q=1.-r*r*(1.-c*c);
 if q<=0.{return 1.;}
 let t=sqrt(q);
 let a=(r*c-t)/(r*c+t);let b=(c-r*t)/(c+r*t);
 return 0.5*(a*a+b*b);
}
// Thin panes transmit sunlight without bending the outgoing ray.
fn visible(p:vec3f,l:vec3f,limit:f32)->f32{
    var o=p;var left=limit;var trans=1.;
    for(var i=0u;i<u32(cam[2].w);i++){
        let h=trace(o,l,left,false);
        if h.t==left{return trans;}
        let m=4u*u32(tri[h.i].w);
        if mats[m].w!=2.{return 0.;}
        let n=normalize(cross(tri[h.i+1u].xyz,tri[h.i+2u].xyz));
        trans*=1.-fresnel(abs(dot(l,n)),1./mats[m+1u].x);
        o+=l*(h.t+EPS);left-=h.t+EPS;
    }
    return 0.;
}
fn path(eye:vec3f,ray:vec3f)->vec3f{
 var o=eye;var d=ray;
 var throughput=vec3f(1);var sum=vec3f(0);
 let lights=u32(cam[4].w);
 var seeLights=false;
 var indirect=false;
 // Only the selected primary diffuse -> sphere TT -> emitter path is replaced by SMS.
 var receiver=false;
 var sphere=-1;
 var replaceTT=false;
 for(var depth=0u;depth<u32(cam[2].w);depth++){
    let h=trace(o,d,FAR,false);
    if seeLights{
        for(var i=0u;i<lights;i++){
            let b=8u+4u*i;let p=cam[b].xyz;
            let u=cam[b+1u].xyz;let v=cam[b+2u].xyz;
            let ln=cross(u,v);let den=dot(ln,d);
            if den>=0.{continue;}
            let t=dot(p-o,ln)/den;
            let x=o+t*d-p;
            if t>EPS&&t<h.t&&abs(dot(x,u))<dot(u,u)&&abs(dot(x,v))<dot(v,v){
                if depth==3u && replaceTT {return sum;}
                var v=throughput*cam[b+3u].xyz;
                if indirect && cam[5].w>0.{
                    v*=min(1.,cam[5].w/max(1e-10,max(v.x,max(v.y,v.z))));
                }
                return sum+v;
            }
        }
    }
    if h.t==FAR {return sum+throughput*environment(d);}
    let k=h.i;let m=u32(tri[k].w)*4u;
    let base=mats[m];let prop=mats[m+1u];
    let a=tri[k+3u];let b=tri[k+4u];let c=tri[k+5u];
    let bary=vec3f(1.-h.uv.x-h.uv.y,h.uv);
    let normal=a*bary.x+b*bary.y+c*bary.z;
    let uv=vec2f(normal.w,dot(tri[k+6u].xyz,bary));
    let e=tri[k+1u].xyz;let f=tri[k+2u].xyz;
    var gn=normalize(cross(e,f));
    var n=gn;
    if dot(normal.xyz,normal.xyz)>1e-10{n=normalize(normal.xyz);}
    if dot(gn,n)<0.{gn=-gn;}
    let front=dot(gn,d)<0.;
    if !front{gn=-gn;n=-n;}
    if dot(n,d)>=0.{n=gn;}
    let p=o+h.t*d;
    var color=base.xyz;
    if mats[m+2u].z>0.{color*=pow(pixel(mats[m+2u],uv),vec3f(2.2));}
    if mats[m+3u].z>0.{
        let dv=tri[k+6u].xyz;
        let det=(b.w-a.w)*(dv.z-dv.x)-(c.w-a.w)*(dv.y-dv.x);
        if abs(det)>1e-10{
            let tx=(e*(dv.z-dv.x)-f*(dv.y-dv.x))/det;
            let s=normalize(tx-n*dot(tx,n));
            let q=2.*pixel(mats[m+3u],uv)-1.;
            let mapped=normalize(n*q.z+s*q.x+cross(n,s)*q.y*sign(det));
            if dot(mapped,d)<0.&&dot(mapped,gn)>0.{n=mapped;}
        }
    }
    seeLights=true;
    let cosine=clamp(-dot(n,d),0.,1.);
    if base.w>0.{
        let ratio=select(prop.x,1./prop.x,front||base.w==2.);
        let fr=fresnel(cosine,ratio);
        if rand()<fr{
            let w=reflect(d,n);
            d=select(reflect(d,gn),w,dot(w,gn)>0.);
        }else if base.w==1.{
            if depth==1u && receiver && front && mats[m+3u].w == -2. {sphere=i32(m);}
            if depth==2u && !front && sphere==i32(m) {replaceTT=true;}
            let w=refract(d,n,ratio);
            d=select(refract(d,gn,ratio),w,dot(w,gn)<0.);
            throughput*=color*ratio*ratio;
        }else{throughput*=color;}
    }else{
        let spec=prop.y+(1.-prop.y)*prop.w*(0.04+0.96*pow(1.-cosine,5.));
        let diff=(1.-spec)*color;
        if spec<1.||lights>0u{
            var l=cam[6].xyz;var le=vec3f(cam[6].w);var limit=FAR;
            if lights>0u{
                let idx=8u+4u*u32(rand()*f32(lights));
                let u=cam[idx+1u].xyz;let v=cam[idx+2u].xyz;
                let dir=cam[idx].xyz+(2.*rand()-1.)*u+(2.*rand()-1.)*v-p;
                limit=length(dir);l=dir/limit;
                le=cam[idx+3u].xyz*f32(lights)*4.*max(0.,dot(cross(u,v),-l))/dot(dir,dir);
            }
            if dot(gn,l)>0.&&dot(n,l)>0.{
                let nl=dot(n,l);
                var brdf=diff/PI;
                // Sample finite light sources explicitly for the glossy lobe too.
                // This avoids rare, very bright emitter hits on polished surfaces.
                if lights>0u&&spec>0.{
                    let halfDir=normalize(l-d);
                    let nh=max(dot(n,halfDir),0.);
                    let a2=pow(prop.z,4.);
                    let denom=nh*nh*(a2-1.)+1.;
                    let distribution=a2/(PI*denom*denom);
                    let visibility=1./((nl+sqrt(a2+(1.-a2)*nl*nl))*(cosine+sqrt(a2+(1.-a2)*cosine*cosine)));
                    let f0=mix(vec3f(0.04),color,prop.y);
                    let fr=mix(f0,vec3f(1.),pow(1.-clamp(dot(halfDir,l),0.,1.),5.));
                    brdf+=fr*distribution*visibility;
                }
                sum+=throughput*brdf*le*nl*visible(p+gn*EPS,l,limit);
            }
        }
        seeLights=false;
        indirect=true;
        if rand()<spec{
            let alpha=prop.z*prop.z;
            let u=rand();
            let micro=orient(n,sqrt((1.-u)/(1.-u+alpha*alpha*u)));
            let w=reflect(d,micro);
            d=select(reflect(d,gn),w,dot(w,gn)>0.);
            if prop.y>0.{throughput*=mix(color,vec3f(1),pow(1.-cosine,5.));}
        }else{
            receiver=depth==0u && mats[m+3u].w == -1.;
            d=orient(n,sqrt(rand()));throughput*=color;
            if dot(d,gn)<=0.{break;}
        }
    }
    o=p+select(-gn,gn,dot(d,gn)>0.)*EPS;
    if depth>=5u{
        let survive=clamp(max(throughput.x,max(throughput.y,throughput.z)),0.25,0.98);
        if rand()>=survive{break;}
        throughput/=survive;
    }
 }
 return sum;
}
@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) gid:vec3u){
 let dims=vec2u(u32(cam[0].w),u32(cam[1].w));
 if any(gid.xy>=dims){return;}
 let id=gid.x+dims.x*gid.y;
 var total=hdr[id].xyz;
 for(var sample=u32(cam[7].x);sample<u32(cam[7].y);sample++){
    state=hash(id^hash(sample+u32(cam[3].w)));
    let shift=vec2f(f32(hash(id)>>8u),f32(hash(id+1u)>>8u))/16777216.;
    let jitter=fract(shift+vec2f(f32(sample)/cam[7].z,f32(reverseBits(sample))*2.3283064365386963e-10));
    let uv=2.*(vec2f(gid.xy)+jitter)/vec2f(dims)-1.;
    let dir=normalize(cam[1].xyz+uv.x*cam[2].xyz-uv.y*cam[3].xyz);
    total+=path(cam[0].xyz,dir);
 }
 hdr[id]=vec4f(total,1);
}
