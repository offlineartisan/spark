#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
export RATTLE_BAZEL_DISK_CACHE="${RATTLE_BAZEL_DISK_CACHE:-$HOME/.cache/rattle-bazel-disk-cache}"

bazel test --disk_cache="$RATTLE_BAZEL_DISK_CACHE" --jobs=2 --nocache_test_results //base/... //opt/...
bazel build --disk_cache="$RATTLE_BAZEL_DISK_CACHE" --jobs=2 //:spark_bridge //:libspark_rattle.so

mkdir -p build
cp -f bazel-bin/libspark_rattle.so build/
rustc -O -C opt-level=3 --edition=2024 harness/test_rattle_ffi.rs \
  -L build -l dylib=spark_rattle -C link-arg=-Wl,-rpath,"$PWD/build" \
  -o build/test_rattle_ffi
taskset -c 0 ./build/test_rattle_ffi
rm -rf build

if grep -rnE '\b(axiom|postulate|unproved|proved *= *False)\b' base opt src proofs; then
  echo "ERROR: found forbidden axiom/unproved token"
  exit 1
fi
echo "OK: 0 axioms, all proofs and FFI parity checks passed."
