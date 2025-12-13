//! Benchmark different approaches for getting location info.
//!
//! Run with: cargo run --example where_bench --release -p orthic-common

use std::hint::black_box;
use std::time::Instant;

const ITERATIONS: u64 = 10_000_000;

// Approach 1: Manual const (current)
const WHERE_MANUAL: &str = "module::function";

// Approach 2: Macro using file!(), line!()
macro_rules! where_macro {
    () => {
        concat!(file!(), ":", line!(), ":", column!())
    };
}

// Approach 3: #[track_caller] with Location
#[track_caller]
fn get_location() -> &'static std::panic::Location<'static> {
    std::panic::Location::caller()
}

// Approach 4: Format at runtime (bad approach for comparison)
fn format_location_runtime(file: &str, line: u32) -> String {
    format!("{}:{}", file, line)
}

fn main() {
    println!("Benchmarking {} iterations each\n", ITERATIONS);

    // 1. Manual const
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        black_box(WHERE_MANUAL);
    }
    let manual_time = start.elapsed();
    println!("1. Manual const:        {:?}", manual_time);

    // 2. Macro (compile-time)
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        black_box(where_macro!());
    }
    let macro_time = start.elapsed();
    println!("2. Macro file:line:     {:?}", macro_time);

    // 3. #[track_caller]
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        let loc = get_location();
        black_box(loc.file());
        black_box(loc.line());
    }
    let track_caller_time = start.elapsed();
    println!("3. #[track_caller]:     {:?}", track_caller_time);

    // 4. Runtime format (baseline for comparison)
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        let s = format_location_runtime("service.rs", 42);
        black_box(s);
    }
    let runtime_format_time = start.elapsed();
    println!("4. Runtime format:      {:?}", runtime_format_time);

    println!("\n--- Summary ---");
    println!("Manual const is the baseline (fastest)");
    println!(
        "Macro overhead: {:.2}x",
        macro_time.as_nanos() as f64 / manual_time.as_nanos() as f64
    );
    println!(
        "#[track_caller] overhead: {:.2}x",
        track_caller_time.as_nanos() as f64 / manual_time.as_nanos() as f64
    );
    println!(
        "Runtime format overhead: {:.2}x",
        runtime_format_time.as_nanos() as f64 / manual_time.as_nanos() as f64
    );

    // Show actual values
    println!("\n--- Output examples ---");
    println!("Manual:         {}", WHERE_MANUAL);
    println!("Macro:          {}", where_macro!());
    let loc = get_location();
    println!(
        "track_caller:   {}:{}:{}",
        loc.file(),
        loc.line(),
        loc.column()
    );
}
