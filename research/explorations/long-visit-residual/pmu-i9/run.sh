#!/usr/bin/env bash
# bench-long-visit-pmu-i9: registered i9 PMU split of the LONG visit on the 0.5.35 spelling kernel
# (PREDICTIONS.md, frozen before this recipe ran). Research only; decides nothing in production.
#
#   run.sh            full run on the i9 (about 45 minutes; one pinned core, no worker threads)
#   run.sh validate   VM/CI check: scorer self-test, fake-perf protocol test, probe build and, when
#                     corpora/wikidata.bz2 is present, capture + exactness check of a few blocks
set -euo pipefail

mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
lvdir=$(dirname "$here")
PIN=de62367f42d7912b58bc93cbffe32e556aa2a11a # v0.5.35 (src/ identical to f90814c8)
REPEATS=${LVPMU_REPEATS:-3} # the overrides are for VM dry runs only; the queued recipe sets none
WARM_REPS=${LVPMU_WARM_REPS:-5}
FRESH_REPS=${LVPMU_FRESH_REPS:-3}
TIME_REPS=${LVPMU_TIME_REPS:-7}
X1_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 # corpora/wikidata.bz2

git cat-file -e "$PIN^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$PIN"
for t in python3 cargo tar; do
  command -v "$t" > /dev/null || { echo "$t is not installed"; exit 1; }
done

W=$PWD/target/long-visit-pmu-i9
stamp=$(cat "$here"/lv_pmu.rs "$lvdir"/setup_worktree.py "$lvdir"/lv_capture.rs | sha256sum | cut -c1-12)
S=$W/src-${PIN:0:12}-$stamp
mkdir -p "$W"
if [ ! -e "$S/.staged" ]; then
  rm -rf "$S"
  python3 -I "$lvdir/setup_worktree.py" "$S" "$PIN" --archive > /dev/null
  touch "$S/.staged"
fi
build() { # name, features/rustflags via env
  local name=$1
  shift
  [ -x "$W/t-$name-$stamp/release/examples/lv_pmu" ] ||
    env "$@" cargo build --locked --release --manifest-path "$S/Cargo.toml" --target-dir "$W/t-$name-$stamp" \
      --example lv_pmu --example lv_capture ${CARGO_FEATURES:+$CARGO_FEATURES} > "$W/build-$name.log" 2>&1
}
bin() { echo "$W/t-$1-$stamp/release/examples/$2"; }

if [ "$mode" = validate ]; then
  python3 -B -I "$here/score.py" --selftest
  build default
  bin=$(bin default lv_pmu)
  [ -x "$bin" ] || { echo "probe did not build"; exit 1; }
  if [ -f corpora/wikidata.bz2 ]; then
    mkdir -p "$W/validate"
    KERNEL_BENCH_PROG_DUMP="$W/validate/x1.dump" "$(bin default lv_capture)" corpora/wikidata.bz2 2> /dev/null
    LV_MAX=8 "$bin" "$W/validate/x1.dump" verify > "$W/validate/verify.txt"
    [ "$(wc -l < "$W/validate/verify.txt")" = 8 ] || { echo "verify: expected 8 blocks"; exit 1; }
    python3 -B -I "$here/test_fifo.py" probe "$W/validate/x1.dump" "$bin"
  else
    echo "corpora/wikidata.bz2 absent: data steps skipped (build, scorer and perf-unavailable path checked)"
    python3 -B -I "$here/pmu_run.py" probe || true
  fi
  echo "validate-bench-long-visit-pmu-i9: probe builds, scorer verdicts, counter protocol valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
cleanup_and_bundle() {
  rc=$?
  exec 1>&3 2>&4
  wait 2> /dev/null || true
  if [ -d "$O" ] && [ ! -e "$O.tar.gz" ]; then
    cp "$W"/build-*.log "$O/" 2> /dev/null || true
    bash bench/bundle.sh "$O" || true
  fi
  exit "$rc"
}
trap cleanup_and_bundle EXIT

echo "bench-long-visit-pmu-i9: v0.5.35 (${PIN:0:12}) spelling kernel, recipe $(git rev-parse HEAD)"
git rev-parse HEAD > "$O/commit.txt"
echo "$PIN" > "$O/pin.txt"
{
  echo "kernel: $(uname -r)"
  grep -m1 'model name' /proc/cpuinfo
  echo "perf_event_paranoid: $(cat /proc/sys/kernel/perf_event_paranoid)"
  echo "thp: $(cat /sys/kernel/mm/transparent_hugepage/enabled 2> /dev/null)"
  echo "governor: $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2> /dev/null)"
  echo "no_turbo: $(cat /sys/devices/system/cpu/intel_pstate/no_turbo 2> /dev/null)"
  perf --version 2>&1 || true
  lscpu | grep -E 'Model name|L1d|L2|L3|MHz'
} | tee "$O/machine.txt"

# the single attempt must not be spent without counters: every registered group has to count here
probe=$(python3 -B -I "$here/pmu_run.py" probe)
echo "$probe" | tee "$O/probe.json"
echo "$probe" | python3 -I -c 'import json, sys; g = json.load(sys.stdin)["groups"]; sys.exit(0 if g and all(g.values()) else 1)' ||
  { echo "perf cannot count every registered group on this host: refusing to spend the attempt"; exit 1; }

# builds: default (0.5.35 Cargo default), jcc32 (as every i9 kernel comparison), b034 (0.5.34 Program::spell)
build default
build jcc32 RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'
CARGO_FEATURES="--no-default-features --features out-scratch-flat,par-fused" build b034
for b in default jcc32 b034; do
  [ -x "$(bin $b lv_pmu)" ] || { echo "build $b failed: see $W/build-$b.log"; exit 1; }
done
sha256sum "$(bin default lv_pmu)" "$(bin jcc32 lv_pmu)" "$(bin b034 lv_pmu)" | tee "$O/binaries.sha256"
[ "$(sha256sum "$(bin default lv_pmu)" | cut -c1-64)" != "$(sha256sum "$(bin jcc32 lv_pmu)" | cut -c1-64)" ] ||
  { echo "default and jcc32 binaries are identical"; exit 1; }

# corpora: x1 and the distinct chunks c00 and c07 (inputs as direct-prefault-128k-i9)
if [ ! -f corpora/wikidata.bz2 ] || [ "$(sha256sum corpora/wikidata.bz2 | cut -c1-64)" != "$X1_SHA" ]; then
  echo "corpora/wikidata.bz2 missing or not $X1_SHA"
  exit 1
fi
ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
if [ ! -f "$ddir/c00.bin" ] || [ ! -f "$ddir/c07.bin" ]; then
  git fetch -q --depth=1 origin bench-data:refs/remotes/origin/bench-data
  git archive origin/bench-data "$ddir" | tar -x
  python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir" > /dev/null || true
fi
sha256sum corpora/wikidata.bz2 "$ddir/c00.bin" "$ddir/c07.bin" | tee "$O/inputs.sha256"
D=$W/dumps-$stamp
mkdir -p "$D"
# The last chunk's final block is cut by the 32 MiB boundary, so the contiguous route panics after the
# complete blocks have been dumped: tolerate that, and refuse an empty dump (verify reads every record).
cap() {
  [ -s "$D/$1.dump" ] ||
    { KERNEL_BENCH_PROG_DUMP="$D/$1.dump" "$(bin default lv_capture)" "$2" 2>&1 | tail -2 || true; }
  [ -s "$D/$1.dump" ] || { echo "capture of $1 produced no dump"; exit 1; }
}
cap x1 corpora/wikidata.bz2
cap c00 "$ddir/c00.bin"
cap c07 "$ddir/c07.bin"
ls -l "$D" | tee "$O/dumps.txt"

# exactness first: every block's flat tape reproduces the production bytes and CRC, and the
# default, jcc32 and 0.5.34 builds agree on every CRC (nothing is timed on a wrong kernel)
for c in x1 c00 c07; do
  for b in default jcc32 b034; do "$(bin $b lv_pmu)" "$D/$c.dump" verify > "$O/verify-$b-$c.tsv"; done
  cmp "$O/verify-default-$c.tsv" "$O/verify-jcc32-$c.tsv"
  cmp "$O/verify-default-$c.tsv" "$O/verify-b034-$c.tsv"
  echo "verify $c: $(wc -l < "$O/verify-default-$c.tsv") Open blocks exact in all three builds"
done
nx=$(wc -l < "$O/verify-default-x1.tsv")
echo "x1: $nx Open blocks, $(awk -F'\t' '{s += $5} END {print s}' "$O/verify-default-x1.tsv") LONG visits (earlier captures: 233 and 1,708,051; the scorer uses the measured visits)"

# counted runs (warm and fresh), then interleaved per-block times (warm and fresh minima)
python3 -B -I "$here/pmu_run.py" run --out "$O/counts.jsonl" \
  --corpus "x1=$D/x1.dump:$nx" --corpus "c00=$D/c00.dump:150" --corpus "c07=$D/c07.dump:150" \
  --build "default=$(bin default lv_pmu)" --build "jcc32=$(bin jcc32 lv_pmu)" --build "b034=$(bin b034 lv_pmu)" \
  --repeats "$REPEATS" --warm-reps "$WARM_REPS" --fresh-reps "$FRESH_REPS"
pin=()
command -v taskset > /dev/null && pin=(taskset -c "$(python3 -c 'import os; print(sorted(os.sched_getaffinity(0))[0])')")
tf=()
for b in default jcc32; do
  for c in x1:"$nx" c00:150 c07:150; do
    LV_MAX=${c#*:} "${pin[@]}" "$(bin $b lv_pmu)" "$D/${c%%:*}.dump" time - "$TIME_REPS" > "$O/time_${b}_${c%%:*}.tsv"
    tf+=(--time "$O/time_${b}_${c%%:*}.tsv")
  done
done
python3 -B -I "$here/score.py" "$O/counts.jsonl" "${tf[@]}" | tee "$O/score.txt"
echo "bench-long-visit-pmu-i9: done; verdict $(grep '^VERDICT' "$O/score.txt")"
