//! Performance benchmarks for JWT operations.
//!
//! Run with: cargo bench --package orthic-user
//!
//! Measures:
//! - Token generation TPS
//! - Token verification TPS
//! - Token pair generation TPS

use chrono::Duration;
use orthic_user::auth::{JwtConfig, JwtService};
use std::time::Instant;

const ITERATIONS: usize = 10000;

fn create_jwt_service() -> JwtService {
    let config = JwtConfig {
        access_token_ttl: Duration::minutes(15),
        refresh_token_ttl: Duration::days(7),
        issuer: "bench-test".to_string(),
        audience: Some("bench-audience".to_string()),
    };
    JwtService::new_hs256(b"benchmark-secret-key-at-least-32", config)
}

fn bench_token_pair_generation() {
    let service = create_jwt_service();

    let start = Instant::now();
    for i in 0..ITERATIONS {
        let _ = service
            .generate_token_pair(
                &format!("user_{}", i),
                "test@example.com",
                Some("org_123"),
                Some("ws_123"),
                vec!["admin".to_string()],
                &format!("sess_{}", i),
            )
            .expect("Failed to generate token pair");
    }
    let elapsed = start.elapsed();

    let tps = ITERATIONS as f64 / elapsed.as_secs_f64();
    println!(
        "Token pair generation: {} ops in {:?} = {:.0} TPS",
        ITERATIONS, elapsed, tps
    );
}

fn bench_token_verification() {
    let service = create_jwt_service();

    // Generate tokens first
    let tokens: Vec<_> = (0..ITERATIONS)
        .map(|i| {
            service
                .generate_token_pair(
                    &format!("user_{}", i),
                    "test@example.com",
                    Some("org_123"),
                    Some("ws_123"),
                    vec!["admin".to_string()],
                    &format!("sess_{}", i),
                )
                .expect("Failed to generate")
                .access_token
                .token
        })
        .collect();

    let start = Instant::now();
    for token in &tokens {
        let _ = service
            .verify_access_token(token)
            .expect("Failed to verify");
    }
    let elapsed = start.elapsed();

    let tps = ITERATIONS as f64 / elapsed.as_secs_f64();
    println!(
        "Token verification: {} ops in {:?} = {:.0} TPS",
        ITERATIONS, elapsed, tps
    );
}

fn bench_mixed_operations() {
    let service = create_jwt_service();

    let start = Instant::now();
    for i in 0..ITERATIONS {
        // Generate token pair
        let pair = service
            .generate_token_pair(
                &format!("user_{}", i),
                "test@example.com",
                Some("org_123"),
                Some("ws_123"),
                vec!["admin".to_string()],
                &format!("sess_{}", i),
            )
            .expect("Failed to generate");

        // Verify access token
        let _ = service
            .verify_access_token(&pair.access_token.token)
            .expect("Failed to verify access");

        // Verify refresh token
        let _ = service
            .verify_refresh_token(&pair.refresh_token.token)
            .expect("Failed to verify refresh");
    }
    let elapsed = start.elapsed();

    let ops_per_iter = 3; // generate + verify access + verify refresh
    let total_ops = ITERATIONS * ops_per_iter;
    let tps = total_ops as f64 / elapsed.as_secs_f64();
    println!(
        "Mixed operations: {} ops ({} iterations) in {:?} = {:.0} TPS",
        total_ops, ITERATIONS, elapsed, tps
    );
}

fn bench_org_token_issuance() {
    let service = create_jwt_service();

    let start = Instant::now();
    for i in 0..ITERATIONS {
        let _ = service
            .issue_token_with_org(
                &format!("user_{}", i),
                Some("test@example.com"),
                "org_123",
                Some("ws_123"),
                Some("admin"),
                Some("sess_bench"),
            )
            .expect("Failed to issue org token");
    }
    let elapsed = start.elapsed();

    let tps = ITERATIONS as f64 / elapsed.as_secs_f64();
    println!(
        "Org token issuance: {} ops in {:?} = {:.0} TPS",
        ITERATIONS, elapsed, tps
    );
}

fn main() {
    println!("=== JWT Performance Benchmarks ===\n");
    println!("Iterations: {}\n", ITERATIONS);

    bench_token_pair_generation();
    bench_token_verification();
    bench_mixed_operations();
    bench_org_token_issuance();

    println!("\n=== Benchmark Complete ===");
}
