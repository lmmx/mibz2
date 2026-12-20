#!/usr/bin/env bash
# bench-split-flatq-i9: Paired i9 A/B comparing `par-fused` (baseline) vs `par-fused,split-flatq`
# (co-designed SplitMtf + Branchless FlatQ-u16 + AVX2 FlatWire) on Wikidata x4 (10T unpinned + 1T)
# and guard corpora (text, runs, pattern) in default and jcc32 builds.
# Follows frontier/OPERATIONS.md: one timestamped dir under target/split-flatq-i9/, nothing in $HOME,
# console logger restored before wait and bench/bundle.sh.
set -euo pipefail

ROUNDS=${ROUNDS:-12}
THREADS=${THREADS:-10}
BUILDS=(default jcc32)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/whole-span/i9
RUNNER=$ROOT/research/whole-span/e2e-runner
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
X4_OUT_BYTES=838800784
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

TEXT=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
RUNS=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2
PATTERN=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2
MALFORMED_DIR=$ROOT/research/composition-probes/fused-adaptive-open-stack/data/malformed

W="$ROOT/target/split-flatq-i9"
mkdir -p "$W"
O="$W/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$O"
B="$W/build-$(basename "$O")"
mkdir "$B"

exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!

finish() {
  rc=$?
  if [[ ! -s "$O/outcome.txt" ]]; then
    echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  fi
  rm -rf "$B"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

HEAD_SHA=$(git rev-parse HEAD)
echo "bench-split-flatq-i9 at $HEAD_SHA (ROUNDS=$ROUNDS THREADS=$THREADS)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
echo "$HEAD_SHA" > "$O/commit.txt"
cp "$HERE/prediction.json" "$O/prediction.json"

rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"

if [ ! -f "$CORPUS" ] || [ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" != "$CORPUS_SHA" ]; then
  wdir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if ! ls "$wdir"/*.bin >/dev/null 2>&1; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$wdir" | tar -x || true
  fi
  CARGO_TARGET_DIR="$B/windows-target" cargo build -q --release --locked --example windows && mkdir -p "$ROOT/corpora" \
    && python3 bench/wikidata.py build bench/wikidata.json "$wdir" "$B/windows-target/release/examples/windows" "$CORPUS" \
    > "$O/corpus-build.txt" 2>&1 || true
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"

X4="$B/wikidata-x4.bz2"
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$X4"
[ "$(sha256sum < "$X4" | cut -d' ' -f1)" = "$X4_SHA" ] || void "wikidata-x4.bz2 SHA-256 mismatch"
{
  printf '%s  corpora/wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  wikidata-x4.bz2\n' "$(sha256sum < "$X4" | cut -d' ' -f1)"
} | tee "$O/corpus.sha256"

lscpu > "$O/lscpu.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
uptime > "$O/uptime-start.txt"

# Stage e2e-runner in scratch so cargo never rewrites the tracked research/whole-span/e2e-runner/Cargo.lock.
SCRATCH_RUNNER="$B/e2e-runner"
cp -R "$RUNNER" "$SCRATCH_RUNNER"
python3 - "$SCRATCH_RUNNER/Cargo.toml" "$ROOT" <<'PY'
import pathlib, sys
toml = pathlib.Path(sys.argv[1])
root = sys.argv[2]
text = toml.read_text()
old = 'path = "../../.."'
assert old in text, f"expected {old!r} in {toml}"
toml.write_text(text.replace(old, f'path = "{root}"', 1))
PY

# Build 4 release binaries: (default, jcc32) x (base=par-fused, cand=par-fused,split-flatq)
for build in "${BUILDS[@]}"; do
  for arm in base cand; do
    tdir="$B/target-${build}-${arm}"
    flags=""
    [ "$build" = "jcc32" ] && flags="$ALIGN"
    feat=()
    [ "$arm" = "cand" ] && feat=(--features split-flatq)
    CARGO_TARGET_DIR="$tdir" RUSTFLAGS="$flags" \
      cargo build --quiet --release --locked --manifest-path "$SCRATCH_RUNNER/Cargo.toml" "${feat[@]}"
    cp "$tdir/release/split-flatq-e2e" "$B/bin-${build}-${arm}"
  done
done

# Pre-timing exactness & malformed parity verification
: > "$O/exactness.txt"
for build in "${BUILDS[@]}"; do
  for arm in base cand; do
    exe="$B/bin-${build}-${arm}"
    for pair in "wikidata_x4:$X4" "text:$TEXT" "runs:$RUNS" "pattern:$PATTERN"; do
      cname="${pair%%:*}"
      cpath="${pair#*:}"
      out=$("$exe" verify "$cpath" "$THREADS")
      echo "[$build/$arm] $cname: $out" | tee -a "$O/exactness.txt"
    done
  done
  for mf in "$MALFORMED_DIR"/*.bz2; do
    out=$("$B/bin-${build}-cand" malformed "$mf" "$THREADS")
    echo "[$build/cand] $out" | tee -a "$O/exactness.txt"
  done
done

# Interleaved paired A/B timing with RSS & CPU via /usr/bin/time -v
printf 'build\tcell\tround\tarm\twall_ms\tmin_ms\tbytes\trss_kb\tuser_s\tsys_s\n' > "$O/timings.tsv"

run_one() {
  local build=$1 cell=$2 round=$3 arm=$4 cpath=$5 thr=$6 reps=$7
  local exe="$B/bin-${build}-${arm}"
  local tlog="$B/time.log"
  local line
  line=$(/usr/bin/time -v -o "$tlog" "$exe" bench "$cpath" "$thr" "$reps")
  local med min nbytes rss user sys
  med=$(printf '%s' "$line" | cut -f1)
  min=$(printf '%s' "$line" | cut -f2)
  nbytes=$(printf '%s' "$line" | cut -f3)
  rss=$(awk -F': ' '/Maximum resident set size/ {print $2}' "$tlog" | tr -d ' ')
  user=$(awk -F': ' '/User time/ {print $2}' "$tlog" | tr -d ' ')
  sys=$(awk -F': ' '/System time/ {print $2}' "$tlog" | tr -d ' ')
  printf '%s\t%s\t%d\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$build" "$cell" "$round" "$arm" "$med" "$min" "$nbytes" "${rss:-0}" "${user:-0}" "${sys:-0}" \
    >> "$O/timings.tsv"
}

for build in "${BUILDS[@]}"; do
  for r in $(seq 1 "$ROUNDS"); do
    if (( r % 2 == 1 )); then
      order=(base cand)
    else
      order=(cand base)
    fi
    for arm in "${order[@]}"; do
      run_one "$build" "wikidata_x4_${THREADS}t" "$r" "$arm" "$X4" "$THREADS" 1
    done
  done
  for r in $(seq 1 6); do
    if (( r % 2 == 1 )); then order=(base cand); else order=(cand base); fi
    for arm in "${order[@]}"; do
      run_one "$build" "wikidata_x1_1t" "$r" "$arm" "$CORPUS" 1 1
    done
  done
  for pair in "text_${THREADS}t:$TEXT" "runs_${THREADS}t:$RUNS" "pattern_${THREADS}t:$PATTERN"; do
    cell="${pair%%:*}"
    cpath="${pair#*:}"
    for r in $(seq 1 8); do
      if (( r % 2 == 1 )); then order=(base cand); else order=(cand base); fi
      for arm in "${order[@]}"; do
        run_one "$build" "$cell" "$r" "$arm" "$cpath" "$THREADS" 3
      done
    done
  done
done

uptime > "$O/uptime-end.txt"
python3 "$HERE/score.py" "$O" | tee "$O/report.md"
