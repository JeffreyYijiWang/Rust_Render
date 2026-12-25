use crate::{
    hittable::HitRecord,
    math::{Color, Vec3},
    sampling::random_unit_vector,
};
use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};
use serde::Deserialize;
use std::{error::Error, path::Path, sync::Arc};

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TextureConfig {
    Color([f64; 3]),
    Pattern(Pattern),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Pattern {
    Checker {
        scale: f64,
        even: Box<TextureConfig>,
        odd: Box<TextureConfig>,
    },
    Image {
        path: String,
        #[serde(default)]
        wrap: bool,
        #[serde(default)]
        bilinear: bool,
    },
    Noise {
        scale: f64,
    },
}

#[derive(Debug)]
pub enum Texture {
    Solid(Color),
    Checker(f64, Arc<Texture>, Arc<Texture>),
    Image(image::RgbImage, bool, bool),
    Marble(f64, Box<Perlin>),
}

impl TextureConfig {
    pub fn build(self, dir: &Path) -> Result<Arc<Texture>, Box<dyn Error>> {
        Ok(Arc::new(match self {
            Self::Color(c) => Texture::Solid(c.into()),
            Self::Pattern(Pattern::Checker { scale, even, odd }) => {
                if scale <= 0.0 {
                    return Err("Checker scale must be positive".into());
                }
                Texture::Checker(scale, even.build(dir)?, odd.build(dir)?)
            }
            Self::Pattern(Pattern::Image {
                path,
                wrap,
                bilinear,
            }) => {
                let file = dir.join(path);
                let image = image::open(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                Texture::Image(image.into_rgb8(), wrap, bilinear)
            }
            Self::Pattern(Pattern::Noise { scale }) => {
                Texture::Marble(scale, Box::new(Perlin::new()))
            }
        }))
    }
}

impl Texture {
    pub fn value(&self, hit: &HitRecord) -> Color {
        self.value_linear(hit, false)
    }
    pub fn value_linear(&self, hit: &HitRecord, srgb: bool) -> Color {
        match self {
            Self::Solid(c) => *c,
            Self::Checker(scale, even, odd) => {
                let cell = (hit.p / *scale).floor();
                if cell.element_sum().rem_euclid(2.) == 0. {
                    even.value_linear(hit, srgb)
                } else {
                    odd.value_linear(hit, srgb)
                }
            }
            Self::Image(img, wrap, bilinear) => {
                let (u, v) = hit.uv;
                let index = |x: i64, n: u32| {
                    if *wrap {
                        x.rem_euclid(n as i64) as u32
                    } else {
                        x.clamp(0, n as i64 - 1) as u32
                    }
                };
                let sample = |x, y| {
                    Color::from_array(
                        img.get_pixel(index(x, img.width()), index(y, img.height()))
                            .0
                            .map(|c| {
                                let x = c as f64 / 255.;
                                if !srgb {
                                    x
                                } else if x <= 0.04045 {
                                    x / 12.92
                                } else {
                                    ((x + 0.055) / 1.055).powf(2.4)
                                }
                            }),
                    )
                };
                let x = u * img.width() as f64;
                let y = (1. - v) * img.height() as f64;
                if !*bilinear {
                    return sample(x.floor() as i64, y.floor() as i64);
                }
                let (x, y) = (x - 0.5, y - 0.5);
                let (i, j) = (x.floor() as i64, y.floor() as i64);
                let row = |k| sample(i, k).lerp(sample(i + 1, k), x - i as f64);
                row(j).lerp(row(j + 1), y - j as f64)
            }
            Self::Marble(scale, noise) => {
                let mut p = hit.p;
                let mut sum = 0.;
                let mut weight = 1.;
                for _ in 0..7 {
                    sum += weight * noise.sample(p);
                    weight *= 0.5;
                    p *= 2.;
                }
                Color::splat(0.5 * (1. + (scale * hit.p.z + 10. * sum.abs()).sin()))
            }
        }
    }
}

#[derive(Debug)]
pub struct Perlin {
    gradients: [Vec3; 256],
    perm: [[usize; 256]; 3],
}
impl Perlin {
    #[cfg(any(feature = "gpu", feature = "vulkan"))]
    pub fn upload(words: &mut Vec<u32>) {
        let p = Self::new();
        for a in p.perm {
            words.extend(a.map(|x| x as u32));
        }
        for g in p.gradients {
            words.extend(g.to_array().map(|x| (x as f32).to_bits()));
        }
    }
    fn new() -> Self {
        let mut rng = StdRng::seed_from_u64(123);
        let gradients = std::array::from_fn(|_| random_unit_vector(&mut rng));
        let perm = std::array::from_fn(|_| {
            let mut p: [usize; 256] = std::array::from_fn(|i| i);
            p.shuffle(&mut rng);
            p
        });
        Self { gradients, perm }
    }
    fn sample(&self, p: Vec3) -> f64 {
        let base = p.floor();
        let local = p - base;
        let smooth = local * local * (Vec3::splat(3.) - 2. * local);
        let mut sum = 0.;
        // Blend the gradient projections at the eight lattice corners.
        for i in 0..8 {
            let mut hash = 0;
            let mut weight = 1.;
            let mut delta = local;
            for axis in 0..3 {
                let bit = (i >> axis) & 1;
                hash ^= self.perm[axis][((base[axis] as i64 as usize & 255) + bit) & 255];
                weight *= if bit == 1 {
                    smooth[axis]
                } else {
                    1. - smooth[axis]
                };
                delta[axis] -= bit as f64;
            }
            sum += weight * self.gradients[hash].dot(delta);
        }
        sum
    }
}
