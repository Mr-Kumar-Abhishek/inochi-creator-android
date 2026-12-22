# Fuzz Testing & Mutation Testing Guide

## 1. Fuzz Testing

We use a **two-tier fuzzing strategy**:

### Tier 1: Deterministic Property-Based Fuzzing (`proptest` — Stable Rust)
Runs in every `cargo test -p inochi-core` invocation and in the `Quality Gates` CI workflow (`PROPTEST_CASES=512`).

File: `crates/inochi-core/tests/fuzz_proptest.rs`
- `fuzz_read_puppet_arbitrary_bytes`: Feeds random byte slices (`0..2048` bytes) to `read_puppet`.
- `fuzz_read_puppet_valid_magic_mutated_payload`: Prefixes `TRNSRTS\0` before random bytes to reach deep JSON/section parsing.
- `fuzz_import_psd_arbitrary_bytes`: Feeds arbitrary bytes to `import_psd`.
- `fuzz_delaunay_triangulation_invariants`: Generates random 2D point clouds (`3..32` vertices) and verifies triangle index bounds & `indices.len() % 3 == 0`.
- `fuzz_parameter_evaluation_always_finite`: Fuzzes parameter ranges, values, and keyframe values and verifies finite outputs.

Run locally:
```bash
PROPTEST_CASES=512 cargo test -p inochi-core --test fuzz_proptest
```

### Tier 2: Coverage-Guided `libFuzzer` (`cargo-fuzz` — Nightly Rust)
Located in `fuzz/` (excluded from the default Cargo workspace so stable builds stay clean).

Targets:
- `fuzz_inp_parser` (`fuzz/fuzz_targets/fuzz_inp_parser.rs`)
- `fuzz_psd_import` (`fuzz/fuzz_targets/fuzz_psd_import.rs`)
- `fuzz_delaunay_mesh` (`fuzz/fuzz_targets/fuzz_delaunay_mesh.rs`)

Run locally with nightly Rust:
```bash
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run fuzz_inp_parser -- -max_total_time=60
cargo +nightly fuzz run fuzz_psd_import -- -max_total_time=60
cargo +nightly fuzz run fuzz_delaunay_mesh -- -max_total_time=60
```

---

## 2. Mutation Testing (`cargo-mutants`)

Mutation testing verifies that our test suite actually catches subtle bugs (flipped signs, off-by-one `<` vs `<=`, wrong arithmetic operators, deleted return values).

Configuration: `mutants.toml`
Mutation-killing suites:
- `crates/inochi-core/tests/mutation_killers.rs`
- `crates/inochi-render/src/camera.rs` (`#[cfg(test)]`)

Run locally:
```bash
cargo install --locked cargo-mutants
cargo mutants -p inochi-core --timeout 60
```

### Triage Workflow for Surviving Mutants
1. Inspect `mutants.out/missed.txt` after a run.
2. Determine if the surviving mutant is:
   - **Equivalent** (e.g., `<=` vs `<` at an exact floating-point equality that doesn't change output) — document or mark `#[mutants::skip]` only if truly equivalent.
   - **Uncovered behavior** — add a targeted assertion in `crates/inochi-core/tests/mutation_killers.rs` and re-run.
