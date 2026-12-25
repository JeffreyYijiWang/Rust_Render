@group(0) @binding(0) var<storage,read> p:array<u32>;
@group(0) @binding(1) var<storage,read> hdr:array<vec4f>;
@group(0) @binding(2) var<storage,read_write> rgba:array<u32>;
@compute @workgroup_size(8,8)
fn main(@builtin(global_invocation_id) id:vec3u){
 if id.x>=p[0] || id.y>=p[1]{return;}
 let pixel=hdr[id.y*p[0]+id.x];
 let c=pixel.xyz/max(1.,pixel.w);
 let valid=all(c>=vec3f(0.)) && all(c<vec3f(3.4e38));
 var x=clamp(c*exp2(bitcast<f32>(p[5])),vec3f(0.),vec3f(1e12));
 if p[3]==1u{x=x/(1.+x);}
 if p[3]==2u{x=x*(2.51*x+0.03)/(x*(2.43*x+0.59)+0.14);}
 x=min(x,vec3f(1.));
 if p[4]==0u{x=sqrt(x);}
 if p[4]==1u{x=pow(x,vec3f(1./2.2));}
 if p[4]==2u{x=select(1.055*pow(x,vec3f(1./2.4))-0.055,12.92*x,x<=vec3f(0.0031308));}
 if !valid{x=select(vec3f(0.),vec3f(1.,0.,1.),p[6]!=0u);}
 rgba[id.y*p[2]+id.x]=pack4x8unorm(vec4f(x,1.));
}
