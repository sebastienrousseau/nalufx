// SPDX-FileCopyrightText: 2024-2026 Sebastien Rousseau
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Allocation time for 20 assets over 250 days, per method.

#[path = "../tests/support/mod.rs"]
mod support;

use criterion::{Criterion, criterion_group, criterion_main};
use nalufx_engine::allocate::{METHODS, by_name};
use std::hint::black_box;

/// Times each method on the same synthetic input.
fn allocate(c: &mut Criterion) {
    let input = support::synthetic(20, 250);
    let mut group = c.benchmark_group("allocate_20x250");
    for name in METHODS {
        let method = by_name(name, None).expect("a known method");
        let _ = group.bench_function(name, |b| b.iter(|| method.allocate(black_box(&input))));
    }
    group.finish();
}

criterion_group!(benches, allocate);
criterion_main!(benches);
