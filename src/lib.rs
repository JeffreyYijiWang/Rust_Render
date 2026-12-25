#![crate_name = "render"]
pub mod benchmark;
pub mod brdf;
pub mod bvh;
pub mod camera;
pub mod color;
pub mod controller;
pub mod geometry;
pub mod hittable;
pub mod materials;
pub mod math;
pub mod parser;
pub mod pdf;
pub mod ray;
pub mod sampling;
pub mod sphere;
pub mod texture;

pub mod compare;
pub mod diffusion;
pub mod dispatch;
pub mod environment;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod integrator;
pub mod optics;
pub mod output;
#[cfg(any(feature = "gpu", feature = "vulkan"))]
pub mod packed;
pub mod progressive;
pub mod renderer;
#[cfg(test)]
mod scene_tests;
pub mod settings;
pub mod sms;
#[cfg(feature = "viewer")]
pub mod viewer;
#[cfg(feature = "vulkan")]
pub mod vulkan;
