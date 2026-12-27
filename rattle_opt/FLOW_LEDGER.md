# Flow Ledger — `sparkjsdev/spark`

## Step 1: Baseline & Preliminary Benchmark
- **Branch:** `rattle-opt` at `6af54f082c6d11a39418e6ca50a17bccb45170c6` (`upstream/main`).
- **License:** MIT (permissive).
- **Baseline tests:** `cargo test --locked --manifest-path rust/Cargo.toml -p spark-lib --lib` → `20 passed; 0 failed` (0.90s run, 9.91s build).
- **Open PR check:** `#539`, `#537` touch `chunk_tree.rs`; `#428` touches `test/browser/orderings.spec.ts`; zero open PRs touch `rust/spark-lib/src/ordering.rs`.
- **Edge-case catch:** `expand3_24` in `ordering.rs:28-37` expands all 32 bits of `u32`, not just 24 bits. BMI2 split keeps full `x >> 21` (11 high bits) for exact equivalence on all `u32`.

## Step 2: Rattle Proofs & FFI Bridge
- Reuses `@rattle_dsp_proofs//dsp_core` (`expand_bits2_u64`, `expand_bits2_u64x4`, `load_u64x4`, `store_u64x4`, `Rattle.dsp_core.specs.Morton.{expand2_u64, morton64_spec, shl64}`) and `@rattle_dsp_proofs//spatial_hpc/arborx:arborx_kernels` (`morton64_batch_base`, `morton64_batch_opt`).
- All crates `#![targets("x86_64-linux")]`, `#![total]`, `proved = True`, **0 axioms**, **0 `unsafe`** (outside `#[unsafe(no_mangle)]` C ABI exports in `src/lib.rt`).
- **Verification:**
  - `bazel test --disk_cache="$RATTLE_BAZEL_DISK_CACHE" --jobs=2 --nocache_test_results //base/... //opt/...` → `//base:spark_base_test PASSED`, `//opt:spark_opt_test PASSED`
  - `bazel build --disk_cache="$RATTLE_BAZEL_DISK_CACHE" --jobs=2 //:spark_bridge //:libspark_rattle.so` → `Build completed successfully` (1.832s)
  - `dup_scan.py --min 2 --extra .../rattle_opt` → **0 duplicates** of `dsp_core`
  - `objdump -d bazel-bin/libspark_rattle.so`: `1075` `%ymm`/`%xmm` instructions; `2` `ud2` instructions total, both strictly inside cold `_overflow` and `_panic` symbols (0 in hot loops).
  - **Rattle planted-bug check:** changing `s63 = u64x4::splat(63u64)` to `62u64` in `opt/src/lib.rt` caused `bazel test //opt:spark_opt_test` to fail (`expected replicate 4 63, found replicate 4 62`). Restored and re-passed.
- **Direct Rust FFI parity (`harness/test_rattle_ffi.rs` vs `libspark_rattle.so`):**
  - Parity OK across 16 sizes (`0..=65536`) for `morton16`, `morton32`, `morton64` (`base`, `opt`, and BMI2).
  - Pinned CPU-0 (`taskset -c 0`, 65,536 elements, 30 rounds after 5 warmup):
    - `rattle morton16`: `80,361.0 ns` → `60,855.0 ns` (`1.32×`)
    - `rattle morton32`: `186,872.0 ns` → `144,111.0 ns` (`1.30×`)
    - `rattle morton64`: `3,239,107.0 ns` → `327,858.0 ns` (`9.88×`)

## Step 3: Native Backport (`perf/bmi2-morton`, commit `79e091b0dc7524985010b698ac3af11ba01b52ce`)
- Modified only `rust/spark-lib/src/ordering.rs` (`+211/-22`), zero changes to `chunk_tree.rs` or `tiny_lod.rs`.
- Runtime-dispatched x86-64 BMI2 `_pdep_u64` guarded by `#[cfg(target_arch = "x86_64")]` + `std::arch::is_x86_feature_detected!("bmi2")`, keeping the original shift-mask chain as portable fallback for non-BMI2 x86-64, WASM, and other targets.
- Preserves exact `expand3_24` behavior on all `u32` values (`0..=u32::MAX`) via full 21+11 bit split (`lo = x & 0x1f_ffff`, `hi = x >> 21`).
- **Verification:**
  - `cargo test --locked --manifest-path rust/Cargo.toml -p spark-lib` → `21 passed; 0 failed`
  - `cargo test --locked --manifest-path rust/Cargo.toml --workspace` → `spark-lib`: `21 passed`, `spark-rs`: `1 passed`, `build-lod`: `0 tests`
  - `cargo clippy --manifest-path rust/Cargo.toml -p spark-lib --all-targets -- -D warnings` → clean (only pre-existing `itertools` unused-dep warning in `Cargo.toml`)
  - `cargo check --locked --manifest-path rust/Cargo.toml -p spark-lib --target wasm32-unknown-unknown` → passed
  - **Native planted-bug checks:**
    1. `lo | (hi << 63)` → `lo | (hi << 62)`: **red** (`4 failed`)
    2. `(c2 >> 2) | (c3 << 61)` → `(c2 >> 1) | (c3 << 61)`: **red** (`2 failed`)
    3. `MORTON3_MASK_21` corrupted by 1 bit: **red** (`6 failed`)
    Restored, touched `ordering.rs`, re-verified `6/6` passing.
- **Interleaved pinned CPU-0 benchmark** (`AMD Ryzen 9 7900X3D`, x86-64 Linux, `rustc 1.101.0`, `-C opt-level=3 -C lto=fat -C codegen-units=1`, 65,536 random coords, 30 interleaved rounds after 5 warmup, `taskset -c 0`):
  - `morton16` batch: `217.9 µs` → `137.7 µs` (`1.58×`, min `209.2` / `134.8 µs`)
  - `morton24` batch: `448.6 µs` → `209.5 µs` (`2.14×`, min `435.3` / `190.0 µs`)
  - `morton32` batch: `399.2 µs` → `147.5 µs` (`2.71×`, min `392.9` / `141.2 µs`)
  - `morton64` batch: `869.9 µs` → `447.6 µs` (`1.94×`, min `828.0` / `425.1 µs`)
  - `morton16` `sort_by_key`: `10.25 ms` → `5.68 ms` (`1.80×`, min `9.41` / `4.63 ms`)
  - `morton24` `sort_by_key`: `32.95 ms` → `15.56 ms` (`2.12×`, min `31.17` / `14.02 ms`)
