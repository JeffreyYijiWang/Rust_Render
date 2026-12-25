struct Shape{vec4 a,b,c;uvec4 tags;};
struct Mat{vec4 color,props,odd,dims;};
layout(binding=0,std430) readonly buffer Params{vec4 eye,corner,du,dv,lu,lv,sky;uvec4 dims,batch,options,extra;} cam;
layout(binding=1,std430) readonly buffer Shapes{Shape objects[];};
layout(binding=2,std430) readonly buffer Materials{Mat materials[];};
layout(binding=3,std430) readonly buffer Textures{uint pixels[];};
layout(binding=4,std430) readonly buffer Lights{uint lights[];};
layout(binding=5,std430) buffer Image{vec4 hdr[];};
layout(binding=6) uniform accelerationStructureEXT world;
const float pi=3.14159265;
float intersectShape(uint id,vec3 o,vec3 d,float time){
 Shape s=objects[id];
 if(s.tags.x==0){
 vec3 a=mix(s.a.xyz,s.b.xyz,time)-o;float b=dot(a,d);
 vec3 v=a-b*d;float det=s.a.w*s.a.w-dot(v,v);
 if(det<0.)return -1.;
 float r=sqrt(det);return b-r>.001?b-r:b+r;
 }
 vec3 n=cross(s.b.xyz,s.c.xyz);float den=dot(n,d);
 if(abs(den)<1e-8)return -1.;
 float t=dot(n,s.a.xyz-o)/den;
 vec3 p=o+t*d-s.a.xyz;vec3 w=n/dot(n,n);
 float u=dot(w,cross(p,s.c.xyz)),v=dot(w,cross(s.b.xyz,p));
 return min(u,v)<0.||max(u,v)>1.||(s.tags.x==2&&u+v>1.)?-1.:t;
}

float shutter(uint index,uint sampleId){
 uint v=index*0x9e3779b9u+sampleId*0x85ebca6bu+cam.batch.z;
 v=(v^(v>>16))*0x7feb352du;v=(v^(v>>15))*0x846ca68bu;
 return mix(cam.eye.w,cam.corner.w,float((v^(v>>16))>>8)/16777216.);
}
