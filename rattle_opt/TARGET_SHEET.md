# Target Sheet — `sparkjsdev/spark`

## 1. Integration & Policy Rules
- **Upstream repository:** `https://github.com/sparkjsdev/spark`
- **Inspected commit:** `6af54f082c6d11a39418e6ca50a17bccb45170c6` (`upstream/main`)
- **PR base branch:** `main`
- **Root license:** `MIT` (`LICENSE`, Copyright © 2025 WORLD LABS TECHNOLOGIES, INC.)
- **Target file license:** `rust/spark-lib/src/ordering.rs` (no per-file header; covered by workspace `license = "MIT"` in `rust/Cargo.toml:12`)
- **Copyleft check:** Permissive (`MIT`). Safe to publish `rattle-opt` after running `sanitize_rattle_opt.py`.
- **CLA / DCO / AI policy:** No `CONTRIBUTING*`, `AGENTS.md`, `CLAUDE.md`, or `.github/PULL_REQUEST_TEMPLATE*` exist in the checkout. No AI ban or DCO requirement detected.
- **Formatters & lints:** Biome (`biome.json`) for JS/TS; Rust uses `[workspace.lints.clippy]` in `rust/Cargo.toml` (`cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings`). No `rustfmt.toml` present; keep edits rustfmt-clean and minimal.
- **CI workflows:** `.github/workflows/ci-linux.yml` runs `npm run lint`, `npm run build:wasm`, `npm run types`, `npm run test`, `npm run test:rust` (`cargo test --locked --manifest-path rust/Cargo.toml --workspace`).
- **Open overlapping PRs (checked via `gh pr list`):**
  - `#539`, `#537` touch `rust/spark-lib/src/chunk_tree.rs` (do NOT touch `chunk_tree.rs`).
  - `#428` touches `test/browser/orderings.spec.ts` (unrelated).
  - **Zero** open PRs touch `rust/spark-lib/src/ordering.rs`.

## 2. Target Functions & Shipped Callers
- **File:** `rust/spark-lib/src/ordering.rs`
- **Public symbols:**
  - `morton_coord16_to_index([x, y, z]: [u16; 3]) -> u64` — called by `rust/spark-lib/src/chunk_tree.rs:577` (`chunk_tree_morton`).
  - `morton_coord24_to_index([x, y, z]: [u32; 3]) -> u128` — called by `rust/spark-lib/src/chunk_tree.rs:253` (`old_make_batches`) and `chunk_tree.rs:302` (`morton_tree`).
  - `morton_coord32_to_index([x, y, z]: [u32; 3]) -> u128` — public library API; calls `expand3_21`.
  - `morton_coord64_to_index([x, y, z]: [u64; 3]) -> [u64; 3]` — called by `rust/spark-lib/src/tiny_lod.rs:59` (`compute_lod_tree`, invoked by `rust/build-lod/src/main.rs:224` and `spark-rs`).
- **Subtlety caught on inspection:** `expand3_24(x: u32)` in `ordering.rs:28-37` actually expands all 32 bits of `x: u32` (not just 24 bits), because mask `0x3ff0000000000000000ffffffffu128` covers bits `0..31` and `64..95`. Therefore the BMI2 split for `morton_coord24_to_index` uses `lo = x & 0x1f_ffff` and `hi = x >> 21` (full 11 high bits, not masked to 3 bits) so it agrees with the shipped implementation for every `u32` input in `0..=u32::MAX`.

## 3. Execution Targets & Backends
- **Native x86-64 Linux (default release profile: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`):**
  - Host CPU: `AMD Ryzen 9 7900X3D 12-Core Processor` (has `bmi1`, `bmi2`, `avx2`, `avx512*`; Zen 4 has fast hardware 3-cycle `_pdep_u64`).
  - Toolchain: `rustc 1.101.0`, `cargo 1.101.0` (workspace MSRV `1.89`).
  - Runtime dispatch via `#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]` and `std::arch::is_x86_feature_detected!("bmi2")` with portable shift-mask fallback for non-BMI2 x86 and all other architectures (`wasm32`, `aarch64`, etc.).
- **Note on pre-Zen 3 AMD CPUs:** AMD Zen 1/Zen 2 CPUs execute `pdep` in microcode (~18 cycles), which may be slower than the shift-mask chain. Documented honestly in the PR description.
- **WASM (`wasm32-unknown-unknown`):** `cfg` excludes x86 BMI2 path completely; uses unchanged shift-mask fallback.

## 4. Numerical Contract
- **Regime A (Exact integer bit-interleaving):** Bit-for-bit identical integer output on every input domain:
  - `morton_coord16_to_index`: `[u16; 3] -> u64`
  - `morton_coord24_to_index`: `[u32; 3] -> u128` (all `u32` inputs, not only `< 2^24`)
  - `morton_coord32_to_index`: `[u32; 3] -> u128`
  - `morton_coord64_to_index`: `[u64; 3] -> [u64; 3]` (192-bit little-endian limbs)

## 5. Verification Coverage
- Native x86-64 Linux:
  - Rattle proofs (`rattle_opt/`): `bazel test` on `//base:... //opt:...` (0 axioms, `proved = True`, `#![total]`, 0 `unsafe`), `dup_scan.py` (0 duplicates of `dsp_core`), planted-bug check, `objdump -d` check, direct Rust FFI parity harness vs `libspark_rattle.so`.
  - Native Rust backport: `cargo test --locked --manifest-path rust/Cargo.toml -p spark-lib`, workspace `cargo test --locked --manifest-path rust/Cargo.toml --workspace`, `cargo clippy --manifest-path rust/Cargo.toml -p spark-lib --all-targets -- -D warnings`, planted-bug checks, pinned CPU-0 (`taskset -c 0`) interleaved benchmark (>=30 rounds after warmup).
  - Non-BMI2 fallback tested directly in unit tests against BMI2 path and independent bit-by-bit reference.
  - WASM / ARM64: not executed unless `wasm32-unknown-unknown` target is installed.
