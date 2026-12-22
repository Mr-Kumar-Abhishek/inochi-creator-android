# Software Development Life Cycle (SDLC)

## SDLC Workflow

```mermaid
flowchart LR
    Req["1. Requirements\n(User Story + REQ-ID)"] --> Arch["2. Design\n(Crate & Wire Spec)"]
    Arch --> TDD["3. TDD Red-Green-Refactor\n(tdd_suite.rs + lib)"]
    TDD --> Fuzz["4. Fuzz & Mutation\n(proptest + cargo-mutants)"]
    Fuzz --> CI["5. CI Quality Gates\n(Tests + arm64-v8a APK)"]
    CI --> Rel["6. Release & Retro\n(Artifact + Sprint Log)"]
```

## Lifecycle Phases

1. **Requirements & Backlog Grooming**: Every feature or bugfix is written as an Agile user story in `docs/agile-sprints.md` with explicit acceptance criteria and a `REQ-*` identifier.
2. **Architecture & Design**: Changes respect crate boundaries (`inochi-core` stays platform-agnostic; `inochi-render` stays UI-agnostic; `inochi-android` owns `egui`/JNI/lifecycle).
3. **Test-Driven Development (TDD)**:
   - **Red**: Write a failing test tagged with `req_<area>_<nn>_*` in `crates/inochi-core/tests/tdd_suite.rs` (or `camera.rs` for renderer math).
   - **Green**: Implement the minimal clean code to pass.
   - **Refactor**: Remove duplication and verify `cargo test` remains green.
4. **Hardening (Fuzz + Mutation)**:
   - Run `proptest` fuzzers against parsers, triangulators, and evaluators.
   - Run `cargo-mutants` on `inochi-core` and add assertions in `mutation_killers.rs` for any surviving mutant.
5. **CI Verification**:
   - `Android APK CI` runs `inochi-core` tests, `inochi-render` WGSL validation, `inochi-android` check, `cargo-ndk` `arm64-v8a` build, and Gradle APK assembly.
   - `Quality Gates` runs extended `proptest` fuzzing (`PROPTEST_CASES=512`) and `cargo-mutants` mutation analysis.

## Definition of Ready (DoR) & Definition of Done (DoD)

- **Definition of Ready**: User story has acceptance criteria, `REQ-*` IDs, story point estimate, and identified target crate(s).
- **Definition of Done**:
  - `cargo test -p inochi-core` and `cargo test -p inochi-render` pass with zero failures.
  - `cargo check -p inochi-android` passes with zero warnings/errors.
  - Requirement is covered in `docs/tdd-guide.md` traceability matrix.
  - Both GitHub Actions workflows (`Android APK CI` and `Quality Gates`) pass on `main` with Node 24-compatible actions (no Node 20 deprecation warnings).
  - Downstream toolchains are pinned via `rust-toolchain.toml` (`stable`) and `.nvmrc` (`24` for `nvm use`).
  - Sprint run log updated in `docs/agile-sprints.md`.
