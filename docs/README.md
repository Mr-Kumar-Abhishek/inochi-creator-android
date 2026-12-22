# Inochi Creator for Android — Developer Documentation

Welcome to the developer documentation for **Inochi Creator for Android**, a clean-room Rust + `wgpu` + `egui` port of Inochi Creator targeting Android (`arm64-v8a`).

## Documentation Index

| Document | Scope |
|---|---|
| [Architecture Guide](architecture.md) | Crate boundaries, `.inp`/`.inx` binary format, `wgpu` renderer, Android `NativeActivity` + SAF JNI bridge, touch gestures |
| [SDLC Process](sdlc.md) | End-to-end Software Development Life Cycle, Definition of Ready/Done, quality gates, branching & release workflow |
| [Agile Sprints & Backlog](agile-sprints.md) | Product backlog, story points, and documented Sprint 1–3 execution runs & retrospectives |
| [TDD Guide & Traceability](tdd-guide.md) | Red-Green-Refactor workflow and Requirement-to-Test Traceability Matrix (`REQ-*`) |
| [Fuzz & Mutation Testing](fuzz-and-mutation-testing.md) | `proptest` fuzzing, nightly `cargo-fuzz` targets, `cargo-mutants` workflow, and mutant-killing practices |
| [Privacy Policy & Data Safety](privacy-policy.md) | Google Play Data Safety disclosure (offline SAF-only, zero collection) |

## Quick Commands

```bash
# Run unit tests, TDD suite, proptest fuzzers, and mutation-killers
cargo test -p inochi-core
cargo test -p inochi-render

# Type-check Android shell
cargo check -p inochi-android

# Extended fuzz run (512 cases per property)
PROPTEST_CASES=512 cargo test -p inochi-core --test fuzz_proptest

# Mutation testing (requires: cargo install --locked cargo-mutants)
cargo mutants -p inochi-core --timeout 60
```
