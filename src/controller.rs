use crate::camera::Camera;
use glam::{DQuat, DVec3};

pub fn move_by(c: &mut Camera, x: f64, y: f64, z: f64) {
    let front = (c.lookat - c.lookfrom).normalize();
    let up = c.vup.normalize();
    let delta = x * front.cross(up).normalize() + y * up + z * front;
    if delta.is_finite() {
        c.lookat += delta;
        c.lookfrom += delta;
    }
}
pub fn rotate(c: &mut Camera, yaw: f64, pitch: f64, orbit: bool) {
    let d = c.lookat - c.lookfrom;
    let up = c.vup.normalize();
    let right = d.cross(up).normalize();
    let angle = d.normalize().dot(up).clamp(-1., 1.).asin();
    let pitch = (angle + pitch).clamp(-1.56, 1.56) - angle;
    let next = DQuat::from_axis_angle(up, yaw) * DQuat::from_axis_angle(right, pitch) * d;
    if next.is_finite() && next.length_squared() > 1e-16 {
        if orbit {
            c.lookfrom = c.lookat - next
        } else {
            c.lookat = c.lookfrom + next
        }
    }
}
pub fn scale(c: &mut Camera, factor: f64) {
    let height = c.initialize().image_height;
    let dim = |v: usize| ((v as f64 * factor).round() as usize).max(1);
    c.image_width = dim(c.image_width);
    c.height = Some(dim(height));
}
pub fn smooth(current: DVec3, input: DVec3, dt: f64, damping: f64) -> DVec3 {
    let next = current.lerp(input, 1. - (-dt * damping).exp());
    if next.length_squared() < 1e-6 {
        DVec3::ZERO
    } else {
        next
    }
}
