fn main() {
    let iterations: usize = std::env::var("GTOR_BENCH_ITERATIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1000);
    let report = gtor_core::benchmark::run_all_with(iterations);
    println!("{}", gtor_core::benchmark::render(&report));
}
