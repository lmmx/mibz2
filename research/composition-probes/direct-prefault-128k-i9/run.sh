#!/usr/bin/env bash
# bench-direct-prefault-128k-i9: stock vs block-sized vs 128 KiB chunked MADV_POPULATE_WRITE
# on exact v0.5.35 decode_parallel direct route (default + jcc32 + RFO/L2 perf stat pass).
#
# Usage:
#   run.sh            full i9 benchmark run (12 rounds, 10 unpinned threads, both builds + counters)
#   run.sh validate   CI/VM dry run (test_score, ab validate, 1-round 4-worker forced smoke, counter probe)
set -euo pipefail

mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
PIN=de62367f42d7912b58bc93cbffe32e556aa2a11a # v0.5.35 (src/ identical to f90814c8)
THREADS=10
ROUNDS=12
STAT_REPS=4

# Never allow forced workers in a real workstation run.
[ "$mode" = validate ] || unset PROV128_FORCE_WORKERS

git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$PIN"

# CI validate runners lack lbzip2 and cannot use sudo under strace: unpack locally under target/.
if [ "$mode" = validate ] && ! command -v lbzip2 > /dev/null; then
  L=$PWD/target/direct-prefault-128k-i9/lbzip2
  mkdir -p "$L"
  (cd "$L" && apt-get download -qq lbzip2 && dpkg -x lbzip2_*.deb .)
  export PATH=$L/usr/bin:$PATH
fi
for t in lbzip2 python3 cargo; do
  command -v "$t" > /dev/null || { echo "$t is not installed: the build or corpus step needs it"; exit 1; }
done

W=$PWD/target/direct-prefault-128k-i9
stamp=$(cat "$here"/{stage.py,prov128.rs,checks.rs,build.sh} | sha256sum | cut -c1-12)
B=$W/build-${PIN:0:12}-$stamp
mkdir -p "$W"
if [ ! -e "$B/binaries.sha256" ]; then
  [ ! -e "$B" ] || mv "$B" "$B.partial-$(date -u +%s)"
  bash "$here/build.sh" "$B" "$PIN" 0 > "$W/build.log" 2>&1
  (cd "$B" && sha256sum {default,jcc32}/release/examples/ab > binaries.sha256)
fi
(cd "$B" && sha256sum --check --quiet binaries.sha256)
d_sha=$(sha256sum "$B/default/release/examples/ab" | awk '{print $1}')
j_sha=$(sha256sum "$B/jcc32/release/examples/ab" | awk '{print $1}')
[ "$d_sha" != "$j_sha" ] || { echo "default and jcc32 binaries have identical SHA-256 ($d_sha)"; exit 1; }

# Prepare corpora from origin/bench-data (works even after dated Wikimedia dumps expire).
C=$W/corpora
mkdir -p "$C"
if ! sha256sum --check --quiet "$here/inputs.sha256" 2>/dev/null; then
  cargo build -q --locked --release --target-dir "$PWD/target" --example windows --example cut
  dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
  if [ "$(find "$dir" -name '*.bin' 2>/dev/null | wc -l)" = 0 ] || [ "$(find "$ddir" -name 'c0*.bin' 2>/dev/null | wc -l)" -lt 4 ]; then
    git fetch -q --depth=1 origin bench-data:refs/remotes/origin/bench-data
    if [ "$(find "$dir" -name '*.bin' 2>/dev/null | wc -l)" = 0 ]; then
      git archive origin/bench-data "$dir" | tar -x
    fi
    if [ "$(find "$ddir" -name 'c0*.bin' 2>/dev/null | wc -l)" -lt 4 ]; then
      git archive origin/bench-data "$ddir" | tar -x
    fi
  fi
  python3 bench/wikidata.py fetch bench/wikidata.json "$dir" > /dev/null || true
  python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
  cat "$C"/wikidata.bz2{,} "$C"/wikidata.bz2{,} > "$C/wikidata-x4.bz2"
  python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir" > /dev/null || true
  cat "$ddir"/c0{0,1,2,3}.bin > "$C/head.bin"
  "$PWD/target/release/examples/cut" "$C/head.bin" "$C/wikidata-distinct-1200.bz2" 1200
  rm -f "$C/head.bin"
  sha256sum --check --quiet "$here/inputs.sha256"
fi

wiki=("$C/wikidata-x4.bz2" "$C/wikidata-distinct-1200.bz2")
guards=(
  research/composition-probes/whole-pool-parallel-copy/text-x8.bz2
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
  research/pooled-division/corpora/random.bz2
)
arms=direct-plain,direct-mpw-block,direct-mpw-128k
place=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)

if [ "$mode" = validate ]; then
  python3 -B "$here/test_score.py"
  for b in default jcc32; do
    "$B/$b/release/examples/ab" validate --arms "$arms"
    S=$W/smoke-$b.jsonl
    rm -f "$S"
    PROV128_FORCE_WORKERS=4 "$B/$b/release/examples/ab" run "$S" --arms "$arms" --threads 4 \
      --rounds 1 --unpinned "${wiki[@]}" "${guards[@]}"
    python3 -B "$here/score.py" smoke "$S"
  done
  python3 -B "$here/counters_rfo.py" --validate --out "$W/counters-validate.jsonl"
  echo "validate-bench-direct-prefault-128k-i9: builds, corpora, arms, bytes, chunking, scorer, and counter probe valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"

# Save original stdout/stderr and restore before bundling (OPERATIONS.md logger rule).
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
cleanup_and_bundle() {
  rc=$?
  exec 1>&3 2>&4
  wait 2>/dev/null || true
  if [ -d "$O" ] && [ ! -e "$O.tar.gz" ]; then
    [ -f "$W/build.log" ] && [ ! -f "$O/build.log" ] && cp "$W/build.log" "$O/build.log" || true
    bash bench/bundle.sh "$O" || true
  fi
  exit "$rc"
}
trap cleanup_and_bundle EXIT

echo "bench-direct-prefault-128k-i9: v0.5.35 (${PIN:0:12}), stock vs block vs 128 KiB chunked MADV_POPULATE_WRITE; $ROUNDS rounds, $THREADS threads, recipe $(git rev-parse HEAD)"
git rev-parse HEAD > "$O/commit.txt"
echo "$PIN" > "$O/pin.txt"
cp "$B/binaries.sha256" "$here/inputs.sha256" "$O/"
[ -f "$W/build.log" ] && cp "$W/build.log" "$O/build.log" || true
"$B/default/release/examples/ab" env > "$O/env.json"
{ uname -r; cat /sys/kernel/mm/transparent_hugepage/{enabled,defrag}; } > "$O/kernel.txt"

date -u +%FT%TZ > "$O/started.txt"
"$B/default/release/examples/ab" run "$O/default.jsonl" --arms "$arms" --threads "$THREADS" --rounds "$ROUNDS" "${place[@]}" "${wiki[@]}" "${guards[@]}"
"$B/jcc32/release/examples/ab" run "$O/jcc32.jsonl" --arms "$arms" --threads "$THREADS" --rounds "$ROUNDS" "${place[@]}" "${wiki[@]}" "${guards[@]}"

# Separate unmultiplexed Comet Lake RFO/L2 counter pass (after all timing rounds).
python3 -B "$here/counters_rfo.py" run --ab "$B/default/release/examples/ab" --threads "$THREADS" --reps "$STAT_REPS" --files "${wiki[@]}" --out "$O/counters-default.jsonl" --build default
python3 -B "$here/counters_rfo.py" run --ab "$B/jcc32/release/examples/ab" --threads "$THREADS" --reps "$STAT_REPS" --files "${wiki[@]}" --out "$O/counters-jcc32.jsonl" --build jcc32
date -u +%FT%TZ > "$O/finished.txt"

python3 -B "$here/score.py" judge "$O/default.jsonl" "$O/jcc32.jsonl" "$O/counters-default.jsonl" "$O/counters-jcc32.jsonl" | tee "$O/verdict.txt" \
  || echo "VOID (verdict.txt says why); the bundle is kept"
