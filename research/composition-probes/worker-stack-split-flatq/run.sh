#!/usr/bin/env bash
# bench-worker-stack-split-flatq-i9: Paired i9 A/B + L2 residency measurement comparing
# `par-fused,worker-kernel-stack` (stack) vs `par-fused,worker-kernel-stack,split-flatq` (stack_sf)
# on Wikidata x4 (10T par_fused + 10T inmem), Wikidata x1 (1T pinned), and PERFORMANCE-POLICY
# breadth corpora (text, runs, pattern, records, random at 10T and 1T pinned), default and jcc32.
# Follows frontier/OPERATIONS.md: timestamped dir under target/, nothing in $HOME,
# console logger restored before wait and bench/bundle.sh.
set -euo pipefail

ROUNDS_X4=${ROUNDS_X4:-12}
ROUNDS_1T=${ROUNDS_1T:-8}
ROUNDS_BREADTH_10T=${ROUNDS_BREADTH_10T:-8}
ROUNDS_BREADTH_1T=${ROUNDS_BREADTH_1T:-6}
THREADS=${THREADS:-10}
BUILDS=(default jcc32)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/composition-probes/worker-stack-split-flatq
RUNNER=$HERE/harness
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

TEXT=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
RUNS=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2
PATTERN=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2
RECORDS=$ROOT/research/pooled-division/corpora/records.bz2
RANDOM_C=$ROOT/research/pooled-division/corpora/random.bz2
ONEBYTE=$ROOT/research/composition-probes/middle-workers-open/onebyte.bz2
MALFORMED_DIR=$ROOT/research/composition-probes/fused-adaptive-open-stack/data/malformed

W="$ROOT/target/worker-stack-split-flatq-i9"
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
echo "bench-worker-stack-split-flatq-i9 at $HEAD_SHA (ROUNDS_X4=$ROUNDS_X4 THREADS=$THREADS)"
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
  cargo build -q --release --example windows && mkdir -p "$ROOT/corpora" \
    && python3 bench/wikidata.py build bench/wikidata.json "$wdir" target/release/examples/windows "$CORPUS" \
    > "$O/corpus-build.txt" 2>&1 || true
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"

X4="$B/wikidata-x4.bz2"
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$X4"
[ "$(sha256sum < "$X4" | cut -d' ' -f1)" = "$X4_SHA" ] || void "wikidata-x4.bz2 SHA-256 mismatch"
{
  printf '%s  corpora/wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  wikidata-x4.bz2\n' "$(sha256sum < "$X4" | cut -d' ' -f1)"
  for c in "$TEXT" "$RUNS" "$PATTERN" "$RECORDS" "$RANDOM_C" "$ONEBYTE"; do
    printf '%s  %s\n' "$(sha256sum < "$c" | cut -d' ' -f1)" "$(basename "$c")"
  done
} | tee "$O/corpus.sha256"

lscpu > "$O/lscpu.txt" 2>&1 || true
lscpu -e > "$O/lscpu-e.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
perf --version > "$O/perf_version.txt" 2>&1 || true
uptime > "$O/uptime-start.txt"

# Build 4 release binaries: (default, jcc32) x (stack, stack_sf)
: > "$O/binaries.sha256"
for build in "${BUILDS[@]}"; do
  for arm in stack stack_sf; do
    tdir="$B/target-${build}-${arm}"
    flags=""
    [ "$build" = "jcc32" ] && flags="$ALIGN"
    feat=()
    [ "$arm" = "stack_sf" ] && feat=(--features split-flatq)
    CARGO_TARGET_DIR="$tdir" RUSTFLAGS="$flags" \
      cargo build --quiet --release --manifest-path "$RUNNER/Cargo.toml" "${feat[@]}"
    cp "$tdir/release/worker-stack-split-flatq-bench" "$B/bin-${build}-${arm}"
    printf '%s  bin-%s-%s\n' "$(sha256sum < "$B/bin-${build}-${arm}" | cut -d' ' -f1)" "$build" "$arm" >> "$O/binaries.sha256"
  done
done

# Pre-timing SHA-256 exactness & malformed parity verification
: > "$O/exactness.txt"
for build in "${BUILDS[@]}"; do
  for arm in stack stack_sf; do
    exe="$B/bin-${build}-${arm}"
    for pair in \
      "wikidata_x4:$X4" \
      "text:$TEXT" \
      "runs:$RUNS" \
      "pattern:$PATTERN" \
      "records:$RECORDS" \
      "random:$RANDOM_C" \
      "onebyte:$ONEBYTE"
    do
      cname="${pair%%:*}"
      cpath="${pair#*:}"
      out=$("$exe" verify "$cpath" "$THREADS")
      echo "[$build/$arm] $cname: $out" | tee -a "$O/exactness.txt"
    done
  done
  for mf in "$MALFORMED_DIR"/*.bz2; do
    out=$("$B/bin-${build}-stack_sf" malformed "$mf" "$THREADS")
    echo "[$build/stack_sf] $out" | tee -a "$O/exactness.txt"
  done
done

# Queue L2 residency census (per-block exact FlatQ16 vs OutQ16 footprint)
echo "=== Queue L2 residency census ==="
{
  printf '{\n'
  first=1
  for pair in \
    "wikidata:$CORPUS" \
    "text:$TEXT" \
    "runs:$RUNS" \
    "pattern:$PATTERN" \
    "records:$RECORDS" \
    "random:$RANDOM_C"
  do
    cname="${pair%%:*}"
    cpath="${pair#*:}"
    tsv_arg=()
    [ "$cname" = "wikidata" ] && tsv_arg=("$O/l2_residency_wikidata.tsv")
    j=$("$B/bin-default-stack_sf" l2-residency "$cpath" "${tsv_arg[@]}")
    echo "L2 census [$cname]: $j" >&2
    if [ "$first" -eq 0 ]; then printf ',\n'; fi
    first=0
    printf '  "%s": %s' "$cname" "$j"
  done
  printf '\n}\n'
} > "$O/l2_residency_summary.json"

# Interleaved paired A/B timing with RSS & CPU via /usr/bin/time -v
printf 'build\tcell\tround\tarm\twall_ms\tmin_ms\tbytes\trss_kb\tuser_s\tsys_s\n' > "$O/timings.tsv"

run_one() {
  local build=$1 cell=$2 round=$3 arm=$4 mode=$5 cpath=$6 thr=$7 reps=$8 pin=$9
  local exe="$B/bin-${build}-${arm}"
  local tlog="$B/time.log"
  local line
  if [ "$pin" = "pin0" ]; then
    line=$(/usr/bin/time -v -o "$tlog" taskset -c 0 "$exe" bench "$mode" "$cpath" "$thr" "$reps")
  else
    line=$(/usr/bin/time -v -o "$tlog" "$exe" bench "$mode" "$cpath" "$thr" "$reps")
  fi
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
  for r in $(seq 1 "$ROUNDS_X4"); do
    if (( r % 2 == 1 )); then order=(stack stack_sf); else order=(stack_sf stack); fi
    for arm in "${order[@]}"; do
      run_one "$build" "wikidata_x4_10t_par_fused" "$r" "$arm" par_fused "$X4" "$THREADS" 1 unpinned
    done
  done
  for r in $(seq 1 "$ROUNDS_X4"); do
    if (( r % 2 == 1 )); then order=(stack stack_sf); else order=(stack_sf stack); fi
    for arm in "${order[@]}"; do
      run_one "$build" "wikidata_x4_10t_inmem" "$r" "$arm" par_fused_inmem "$X4" "$THREADS" 1 unpinned
    done
  done
  for r in $(seq 1 "$ROUNDS_1T"); do
    if (( r % 2 == 1 )); then order=(stack stack_sf); else order=(stack_sf stack); fi
    for arm in "${order[@]}"; do
      run_one "$build" "wikidata_x1_1t_par_fused" "$r" "$arm" par_fused "$CORPUS" 1 1 pin0
    done
  done
  for pair in "text:$TEXT" "runs:$RUNS" "pattern:$PATTERN" "records:$RECORDS" "random:$RANDOM_C"; do
    cname="${pair%%:*}"
    cpath="${pair#*:}"
    for r in $(seq 1 "$ROUNDS_BREADTH_10T"); do
      if (( r % 2 == 1 )); then order=(stack stack_sf); else order=(stack_sf stack); fi
      for arm in "${order[@]}"; do
        run_one "$build" "${cname}_10t" "$r" "$arm" par_fused "$cpath" "$THREADS" 3 unpinned
      done
    done
    for r in $(seq 1 "$ROUNDS_BREADTH_1T"); do
      if (( r % 2 == 1 )); then order=(stack stack_sf); else order=(stack_sf stack); fi
      for arm in "${order[@]}"; do
        run_one "$build" "${cname}_1t" "$r" "$arm" par_fused "$cpath" 1 3 pin0
      done
    done
  done
done

# Non-multiplexed hardware perf stat (Group A: core/branches; Group B: L2 residency & cache hierarchy)
mkdir -p "$O/perf_stat"
if command -v perf >/dev/null 2>&1; then
  for build in "${BUILDS[@]}"; do
    for arm in stack stack_sf; do
      exe="$B/bin-${build}-${arm}"
      perf stat -x, -r 3 -e cycles,instructions,branches,branch-misses \
        -o "$O/perf_stat/${build}__10t_x4__${arm}__core.csv" \
        "$exe" perf-run par_fused "$X4" "$THREADS" 1 >/dev/null 2>&1 || true
      perf stat -x, -r 3 -e l2_rqsts.references,l2_rqsts.miss,L1-dcache-load-misses,LLC-load-misses \
        -o "$O/perf_stat/${build}__10t_x4__${arm}__l2.csv" \
        "$exe" perf-run par_fused "$X4" "$THREADS" 1 >/dev/null 2>&1 || true
      perf stat -x, -r 3 -e cycles,instructions,branches,branch-misses \
        -o "$O/perf_stat/${build}__1t_x1__${arm}__core.csv" \
        taskset -c 0 "$exe" perf-run par_fused "$CORPUS" 1 1 >/dev/null 2>&1 || true
      perf stat -x, -r 3 -e l2_rqsts.references,l2_rqsts.miss,L1-dcache-load-misses,LLC-load-misses \
        -o "$O/perf_stat/${build}__1t_x1__${arm}__l2.csv" \
        taskset -c 0 "$exe" perf-run par_fused "$CORPUS" 1 1 >/dev/null 2>&1 || true
    done
  done
fi

uptime > "$O/uptime-end.txt"
python3 "$HERE/score.py" "$O" | tee "$O/report.md"
