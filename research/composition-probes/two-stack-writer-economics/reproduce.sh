#!/usr/bin/env bash
set -euo pipefail
ROOT="$(git rev-parse --show-toplevel)"
DIR="$ROOT/research/composition-probes/two-stack-writer-economics"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# 1. Materialize pinned wikidata.bz2 and w00.bz2 from origin/bench-data
if ! git rev-parse --verify origin/bench-data >/dev/null 2>&1; then
  git fetch --no-tags origin refs/heads/bench-data:refs/remotes/origin/bench-data
fi
mkdir -p "$TMP/windows" "$TMP/w_out" "$TMP/corpora"
git archive origin/bench-data windows/wikidata-20261019 | tar -xC "$TMP/windows"
cargo build --release --example windows --manifest-path "$ROOT/Cargo.toml"
for i in $(seq -w 0 11); do
  "$ROOT/target/release/examples/windows" "$TMP/w_out" \
    "$TMP/windows/windows/wikidata-20261019/w${i}.bin" 2>/dev/null || true
done
cp "$TMP/w_out/w00.blocks.bz2" "$TMP/corpora/w00.bz2"
cat "$TMP/w_out"/w0{0..9}.blocks.bz2 "$TMP/w_out"/w1{0,1}.blocks.bz2 > "$TMP/corpora/wikidata.bz2"
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $TMP/corpora/wikidata.bz2" | sha256sum -c -
echo "010e1c5f1099537ae7b989fd2d73280fb21b2f6d443ea909dd699c6eda809b24  $TMP/corpora/w00.bz2" | sha256sum -c -
bzip2 -dc "$TMP/corpora/w00.bz2" > "$TMP/corpora/w00.plain"
bzip2 -dc "$TMP/corpora/wikidata.bz2" > "$TMP/corpora/wikidata.plain"

# 2. Extract entropy observations
mkdir -p "$TMP/obs/src"
cp "$ROOT/research/foundations/connection-halving/entropy.rs" "$TMP/obs/src/main.rs"
cat > "$TMP/obs/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = { path = "$ROOT" }
EOF
cargo run --release --manifest-path "$TMP/obs/Cargo.toml" -- "$TMP/corpora/w00.bz2" > "$TMP/corpora/w00.obs"
cargo run --release --manifest-path "$TMP/obs/Cargo.toml" -- "$TMP/corpora/wikidata.bz2" > "$TMP/corpora/wikidata.obs"

# 3. Build open_bench staticlib + matched Open stage benchmark
cargo build --release --manifest-path "$DIR/open_bench/Cargo.toml" --target-dir "$TMP/open_bench_target"
g++ -std=c++20 -O3 -Wall -Wextra -Wno-unused-parameter \
  "$DIR/economics.cpp" \
  "$TMP/open_bench_target/release/libmibz2_rle_crc.a" \
  -lpthread -ldl -lm -o "$TMP/economics"

# 4. Run benchmarks (1T CLOCK_THREAD_CPUTIME_ID)
"$TMP/open_bench_target/release/open_stage_bench" "$TMP/corpora/w00.bz2" "$TMP/corpora/w00.plain" 5 > "$DIR/w00_open.csv"
"$TMP/open_bench_target/release/open_stage_bench" "$TMP/corpora/wikidata.bz2" "$TMP/corpora/wikidata.plain" 5 > "$DIR/wikidata_431_open.csv"
"$TMP/economics" "$TMP/corpora/w00.obs" "$TMP/corpora/w00.plain" 5 "0,1,4,8,16" 1 > "$DIR/w00_economics.csv"
"$TMP/economics" "$TMP/corpora/wikidata.obs" "$TMP/corpora/wikidata.plain" 3 "0,1,4,8,16" 0 > "$DIR/wikidata_431_economics.csv"
