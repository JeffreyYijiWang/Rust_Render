#version 460
#extension GL_EXT_ray_tracing : require
#include "common.glsl"
layout(location=0) rayPayloadInEXT vec2 hit;
hitAttributeEXT vec2 attr;
void main(){hit=vec2(float(gl_PrimitiveID+(gl_HitKindEXT>=254u?int(cam.extra.x):0)),gl_HitTEXT);}
