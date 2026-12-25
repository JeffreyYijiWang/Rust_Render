//! Run the numerical exercises with cargo run --release --example monte_carlo.
use rand::{RngExt, SeedableRng, distr::Open01, rngs::StdRng};
use std::f64::consts::{PI, SQRT_2, TAU};

fn main() {
    let mut rng = StdRng::seed_from_u64(42);
    let side = 1000;
    let n = (side * side) as f64;
    let mut circle = [0_u32; 2];
    let mut integrals = [0.; 9];
    for i in 0..side * side {
        let u: f64 = rng.sample(Open01);
        let v: f64 = rng.sample(Open01);
        let x = ((i % side) as f64 + u) / side as f64;
        let y = ((i / side) as f64 + v) / side as f64;
        circle[0] += u32::from(u * u + v * v < 1.);
        circle[1] += u32::from(x * x + y * y < 1.);

        // Sample x^2 on [0,2] with uniform, piecewise, linear and quadratic PDFs.
        let x = 2. * u;
        integrals[0] += 2. * x * x;
        let (left, width) = if u < 0.5 {
            (0., SQRT_2)
        } else {
            (SQRT_2, 2. - SQRT_2)
        };
        integrals[1] += 2. * width * (left + width * v).powi(2);
        let linear = 2. * u.sqrt();
        integrals[2] += linear.powi(2) / (linear / 2.);
        let quadratic = 2. * u.cbrt();
        integrals[3] += quadratic.powi(2) / (3. * quadratic.powi(2) / 8.);
        integrals[4] += 2. * x.sin().powi(5);
        integrals[5] += 2. * x.sin().ln();

        // Only z matters for these rotationally symmetric integrands.
        integrals[6] += 4. * PI * (2. * u - 1.).powi(2);
        integrals[7] += TAU * u.powi(3);
        let z = u.sqrt();
        integrals[8] += z.powi(3) / (z / PI);
    }
    println!(
        "Pi estimates for random and stratified samples  {:?}",
        circle.map(|hits| 4. * hits as f64 / n)
    );
    for (name, sum) in [
        "x² uniform",
        "x² piecewise",
        "x² linear",
        "x² quadratic",
        "sin⁵(x)",
        "ln(sin(x))",
        "cos² sphere",
        "cos³ uniform hemisphere",
        "cos³ cosine hemisphere",
    ]
    .into_iter()
    .zip(integrals)
    {
        println!("{name:26} {:.7}", sum / n);
    }

    let mut points: Vec<_> = (0..10000)
        .map(|_| {
            let x = rng.random_range(0.0..TAU);
            (x, (-x / TAU).exp() * x.sin().powi(2))
        })
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = points.iter().map(|p| p.1).sum();
    let mut cumulative = 0.;
    for (x, w) in &points {
        cumulative += w;
        if cumulative >= total / 2. {
            println!(
                "Estimated area {:.6}, halfway point {:.6}",
                TAU * total / points.len() as f64,
                x
            );
            break;
        }
    }
}
