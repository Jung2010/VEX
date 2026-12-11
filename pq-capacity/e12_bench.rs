//! E12 benchmark: verification cost of SHRINCS (stateful + stateless) against
//! BIP-340 Schnorr, per signature and per byte. Prints JSON lines.
//! Build/run inside a clone of https://github.com/AppliedPQC/shrincs-rs:
//!   cp e12_bench.rs <clone>/examples/ && cargo run --release --example e12_bench
use shrincs::{keygen, params::*, sign, verify, Structure};
use std::time::Instant;

fn bench_verify(n: u32, sig: &[u8], msg: &[u8], pk: &[u8; 48]) -> f64 {
    for _ in 0..5 {
        assert!(verify(msg, sig, b"", pk));
    }
    let t = Instant::now();
    for _ in 0..n {
        assert!(verify(msg, sig, b"", pk));
    }
    t.elapsed().as_secs_f64() * 1e6 / n as f64
}

fn main() {
    let seed = [0u8; SEED_SIZE];
    let msg = [0u8; 32];

    // balanced(5): fixed 612 B signatures, 32 counters
    let (sk_b, pk_b) = keygen(&seed, Structure::balanced(5).unwrap()).unwrap();
    let sig_b = sign(&msg, b"", &sk_b, Some(0), None).unwrap();
    let t_b = bench_verify(2000, &sig_b, &msg, &pk_b);
    println!("{{\"cfg\":\"stateful_balanced_d5\",\"sig_bytes\":{},\"us_per_verify\":{:.3}}}", sig_b.len(), t_b);

    // unbalanced(255): first signature is the 548 B minimum
    let (sk_u, pk_u) = keygen(&seed, Structure::unbalanced(255)).unwrap();
    let sig_u0 = sign(&msg, b"", &sk_u, Some(0), None).unwrap();
    let t_u0 = bench_verify(2000, &sig_u0, &msg, &pk_u);
    println!("{{\"cfg\":\"stateful_unbalanced_d255_first\",\"sig_bytes\":{},\"us_per_verify\":{:.3}}}", sig_u0.len(), t_u0);

    // unbalanced(255) at counter 255: largest stateful signature (~4619 B)
    let sig_u255 = sign(&msg, b"", &sk_u, Some(255), None).unwrap();
    let t_u255 = bench_verify(2000, &sig_u255, &msg, &pk_u);
    println!("{{\"cfg\":\"stateful_unbalanced_d255_last\",\"sig_bytes\":{},\"us_per_verify\":{:.3}}}", sig_u255.len(), t_u255);

    // stateless fallback: 5777 B
    let sig_s = sign(&msg, b"", &sk_b, None, None).unwrap();
    let t_s = bench_verify(500, &sig_s, &msg, &pk_b);
    println!("{{\"cfg\":\"stateless_5777\",\"sig_bytes\":{},\"us_per_verify\":{:.3}}}", sig_s.len(), t_s);

    // unbalanced(8): a mid shape
    let (sk_8, pk_8) = keygen(&seed, Structure::unbalanced(8)).unwrap();
    let sig_8 = sign(&msg, b"", &sk_8, Some(0), None).unwrap();
    let t_8 = bench_verify(2000, &sig_8, &msg, &pk_8);
    println!("{{\"cfg\":\"stateful_unbalanced_d8_first\",\"sig_bytes\":{},\"us_per_verify\":{:.3}}}", sig_8.len(), t_8);
}
