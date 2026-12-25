use crate::math::{Real, Vec3};

use rand::{Rng, RngExt};


// Random point within a pixel
pub fn sample_square(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(
        rng.random::<Real>() - 0.5,
        rng.random::<Real>() - 0.5,
        0.0,
    )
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
pub fn random_on_hemisphere(
    normal: Vec3,
    rng: &mut impl Rng,
) -> Vec3 {
    let direction = random_unit_vector(rng);

    if direction.dot(normal) > 0.0 {
        direction
    } else {
        -direction
    }
}
