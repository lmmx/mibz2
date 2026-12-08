#!/usr/bin/env bash
# bench-derived-wavefront: the frozen Stage 2 of registration.md on this machine.
# w5_wavefront_rle_u8 against v4d_endpoint_direct7 and ctrl_open_fwd_4lane on the 116 held-out
# Wikidata blocks: exact5 first (abort on failure), then bench5 pinned to one core, 7 repeats,
# WARM and EVICT64, baseline and -C target-cpu=native, each build run twice (run 2 is the
# registered retry), scored by score5.py. One directory per attempt, one bundle back.
set -euo pipefail
ROOT=$(git rev-parse --show-toplevel)
cd "$ROOT"
P=$ROOT/research/permutation-constructor-probes/derived-column-wavefront-constructor
W=$ROOT/target/derived-wavefront
mkdir -p "$W"
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
git rev-parse HEAD > "$O/commit.txt"
echo "bench-derived-wavefront at $(cat "$O/commit.txt") (registration $(sha256sum "$P/registration.md" | cut -c1-16))"
finish() {
  rc=$?
  [ -s "$O/outcome.txt" ] || echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  bash "$ROOT/bench/bundle.sh" "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

cargo build -q --release --example windows
dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
if [ "$(ls "$dir"/*.bin 2>/dev/null | wc -l)" = 0 ]; then
  git fetch -q origin bench-data:refs/remotes/origin/bench-data 2>/dev/null \
    && git archive origin/bench-data "$dir" | tar -x || true
fi
python3 bench/wikidata.py fetch bench/wikidata.json "$dir" >/dev/null
python3 bench/wikidata.py build bench/wikidata.json "$dir" "$ROOT/target/release/examples/windows" "$W/wikidata.bz2"
sha256sum "$W/wikidata.bz2" | tee "$O/corpus.sha256"
grep -q '^82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 ' "$O/corpus.sha256"

export RUSTUP_TOOLCHAIN=1.99.1
unset CARGO_BUILD_RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
(cd "$P" && env -u RUSTFLAGS cargo build -q --release --locked --target-dir "$W/target-baseline")
(cd "$P" && RUSTFLAGS="-C target-cpu=native" cargo build -q --release --locked --target-dir "$W/target-native")
B=$W/target-baseline/release/derived-column-wavefront-constructor
N=$W/target-native/release/derived-column-wavefront-constructor
sha256sum "$B" "$N" > "$O/binaries.sha256"
sha256sum "$P"/src/*.rs "$P"/registration.md "$P"/score5.py > "$O/sources.sha256"
{ lscpu; echo; rustc -vV; echo; uname -a; echo; cat /proc/loadavg; } > "$O/environment.txt" 2>&1

"$B" exact5 "$W/wikidata.bz2" "$O/census_heldout_baseline.tsv" > "$O/exact5_baseline.txt"
"$N" exact5 "$W/wikidata.bz2" "$O/census_heldout_native.tsv" > "$O/exact5_native.txt"
tail -1 "$O/exact5_baseline.txt"

for run in 1 2; do
  for build in baseline native; do
    bin=$B
    [ "$build" = native ] && bin=$N
    echo "run $run $build: $(cat /proc/loadavg)"
    taskset -c 2 "$bin" bench5 "$W/wikidata.bz2" --repeats 7 \
      --raw-tsv "$O/${build}_run${run}_repeats.tsv" > "$O/${build}_run${run}.txt"
    grep -E '^(ctrl|v4d|w5)|===|validity' "$O/${build}_run${run}.txt" | cut -c1-120
  done
done

python3 "$P/score5.py" "$O" > "$O/score.txt"
cat "$O/score.txt"
tail -1 "$O/score.txt" > "$O/outcome.txt"
