use std::{hint::black_box, time::Instant};
pub fn run<T>(name: &str, mut op: impl FnMut() -> T) {
    for _ in 0..512 {
        black_box(op());
    }
    let mut trials = [0.; 5];
    for t in &mut trials {
        let start = Instant::now();
        for _ in 0..10000 {
            black_box(op());
        }
        *t = start.elapsed().as_secs_f64() * 1e5;
    }
    trials.sort_by(f64::total_cmp);
    println!(
        "{name},{:.3},{:.0},{:.3},{:.3}",
        trials[2],
        1e9 / trials[2],
        trials[0],
        trials[4]
    );
}
pub fn header() {
    println!("kernel,median_ns,operations_per_s,min_ns,max_ns")
}
