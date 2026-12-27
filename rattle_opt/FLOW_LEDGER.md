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
