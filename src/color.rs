use crate::math::{Color, Real};
use std::io::{self, Write};

// Convert [0, 1] to [0, 255]
fn channel(value: Real) -> u8 {
    (255.999 * value.clamp(0.0, 1.0)) as u8
}

// Convert linear color to gamma 2.0
fn linear_to_gamma(linear_component: Real) -> Real {
    if linear_component > 0.0 {
        linear_component.sqrt()
    } else {
        0.0
    }
}
pub fn write_color(
    out: &mut impl Write,
    pixel: Color,
) -> io::Result<()> {
    // Apply gamma correction
    let r = linear_to_gamma(pixel.x);
    let g = linear_to_gamma(pixel.y);
    let b = linear_to_gamma(pixel.z);

    // Convert to byte range
    let rbyte = channel(r);
    let gbyte = channel(g);
    let bbyte = channel(b);

    writeln!(out, "{rbyte} {gbyte} {bbyte}")
}

