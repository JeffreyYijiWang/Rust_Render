use crate::math::{Real, Vec3};

use rand::{Rng, RngExt};

// Random point within a pixel
pub fn sample_square(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(rng.random::<Real>() - 0.5, rng.random::<Real>() - 0.5, 0.0)
}

// Uniformly distributed random unit vector
pub fn random_unit_vector(rng: &mut impl Rng) -> Vec3 {
    loop {
        let v = Vec3::new(
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
            rng.random_range(-1.0..1.0),
        );

        let len_squared = v.length_squared();

        if len_squared > 1e-160 && len_squared <= 1.0 {
            return v / len_squared.sqrt();
        }
    }
}

// Uniform hemisphere sampling
pub fn random_on_hemisphere(normal: Vec3, rng: &mut impl Rng) -> Vec3 {
    let direction = random_unit_vector(rng);

    if direction.dot(normal) > 0.0 {
        direction
    } else {
        -direction
    }
}

// Each stratum has area 1/count. Non-square counts use rows of unequal
// height so every requested sample contributes the same weight.
pub fn cell(count: usize, index: usize) -> (Vec3, Vec3) {
    let rows = count.isqrt();
    let cols = count / rows;
    let extra = count % rows;
    let split = extra * (cols + 1);
    let (width, col) = if index < split {
        (cols + 1, index % (cols + 1))
    } else {
        (cols, (index - split) % cols)
    };
    let size = Vec3::new(1. / width as f64, width as f64 / count as f64, 0.);
    let center = Vec3::new(
        (col as f64 + 0.5) * size.x - 0.5,
        ((index - col) as f64 + 0.5 * width as f64) / count as f64 - 0.5,
        0.,
    );
    (center, size)
}
#[cfg(test)]
pub fn strata(count: usize) -> Vec<(Vec3, Vec3)> {
    (0..count).map(|i| cell(count, i)).collect()
}
