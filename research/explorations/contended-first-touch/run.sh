#!/usr/bin/env bash
# bench-contended-first-touch-i9: registered matched measurement of fresh-output first touch at 1..10 workers
# (PREDICTIONS.md, frozen before this recipe ran). Research only; decides nothing in production.
#
#   run.sh            full run on the i9 (about 20 to 40 minutes; ten pinned workers, up to 1 GiB of fresh pages at a time)
#   run.sh validate   VM/CI check: scorer self-test, fake-perf protocol test, probe build and, when
#                     corpora/wikidata.bz2 is present, a capture and a tiny run of each arm
set -euo pipefail

mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
lvdir=$(dirname "$here")/long-visit-residual
PIN=de62367f42d7912b58bc93cbffe32e556aa2a11a # v0.5.35
X1_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 # corpora/wikidata.bz2
REPS_TIME=${FT_REPS_TIME:-7} # overrides are for VM dry runs only; the queued recipe sets none
REPS_COUNT=${FT_REPS_COUNT:-3}
REPS_PROFILE=${FT_REPS_PROFILE:-2}

git cat-file -e "$PIN^{commit}" 2> /dev/null || git fetch -q --no-tags --depth=1 origin "$PIN"
for t in python3 cargo tar; do
  command -v "$t" > /dev/null || { echo "$t is not installed"; exit 1; }
done

W=$PWD/target/contended-first-touch
stamp=$(cat "$here"/ft_probe.rs "$lvdir"/setup_worktree.py "$lvdir"/lv_capture.rs | sha256sum | cut -c1-12)
mkdir -p "$W"
# the measured probe is built from an unmodified archive of the pin: the decoder bytes are v0.5.35's own
S=$W/src-${PIN:0:12}-$stamp
if [ ! -e "$S/.staged" ]; then
  rm -rf "$S"
  mkdir -p "$S"
  git archive "$PIN" | tar -x -C "$S"
  cp "$here/ft_probe.rs" "$S/examples/ft_probe.rs"
  touch "$S/.staged"
fi
# only the block-length capture needs the research hook, in a second copy
C=$W/cap-${PIN:0:12}-$stamp
if [ ! -e "$C/.staged" ]; then
  rm -rf "$C"
  python3 -I "$lvdir/setup_worktree.py" "$C" "$PIN" --archive > /dev/null
  touch "$C/.staged"
fi
[ -x "$S/target/release/examples/ft_probe" ] ||
  cargo build --locked --release --manifest-path "$S/Cargo.toml" --example ft_probe > "$W/build-probe.log" 2>&1
[ -x "$C/target/release/examples/lv_capture" ] ||
  cargo build --locked --release --manifest-path "$C/Cargo.toml" --example lv_capture > "$W/build-capture.log" 2>&1
PROBE=$S/target/release/examples/ft_probe
CAPTURE=$C/target/release/examples/lv_capture
[ -x "$PROBE" ] && [ -x "$CAPTURE" ] || { echo "builds failed: see $W/build-*.log"; exit 1; }

if [ "$mode" = validate ]; then
  python3 -B -I "$here/score.py" --selftest
  if [ -f corpora/wikidata.bz2 ]; then
    mkdir -p "$W/validate"
    KERNEL_BENCH_PROG_DUMP="$W/validate/x1.dump" "$CAPTURE" corpora/wikidata.bz2 2> /dev/null
    FT_X=1 FT_BLOCKS=12 python3 -B -I "$here/test_fifo.py" "$PROBE" "$W/validate/x1.dump" corpora/wikidata.bz2
    for arm in "1 shared fresh 0" "2 separate populated 4500" "2 shared fresh 4500"; do
      # shellcheck disable=SC2086
      FT_X=1 FT_BLOCKS=12 FT_CPUS=0,1 "$PROBE" micro $arm "$W/validate/x1.dump" | python3 -I -c 'import json, sys; r = json.loads(sys.stdin.read()); assert r["anon_huge_kb"] == 0 and r["bytes"] > 0, r'
    done
  else
    echo "corpora/wikidata.bz2 absent: data steps skipped (builds and scorer checked)"
  fi
  echo "validate-bench-contended-first-touch-i9: probe builds, scorer verdicts, counter protocol valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
avail_kb=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
[ "$avail_kb" -ge 6000000 ] || { echo "MemAvailable $avail_kb kB: need 6 GB for the 838 MB output, populated copies and the in-situ decode"; exit 1; }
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

echo "bench-contended-first-touch-i9: v0.5.35 (${PIN:0:12}) first-touch measurement, recipe $(git rev-parse HEAD)"
git rev-parse HEAD > "$O/commit.txt"
echo "$PIN" > "$O/pin.txt"
{
  echo "kernel: $(uname -r)"
  grep -m1 'model name' /proc/cpuinfo
  echo "perf_event_paranoid: $(cat /proc/sys/kernel/perf_event_paranoid)"
  echo "kptr_restrict: $(cat /proc/sys/kernel/kptr_restrict)"
  echo "governor: $(cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor 2> /dev/null)"
  echo "no_turbo: $(cat /sys/devices/system/cpu/intel_pstate/no_turbo 2> /dev/null)"
  echo "thp enabled: $(cat /sys/kernel/mm/transparent_hugepage/enabled 2> /dev/null)"
  echo "thp defrag: $(cat /sys/kernel/mm/transparent_hugepage/defrag 2> /dev/null)"
  for f in /sys/kernel/mm/transparent_hugepage/hugepages-*/enabled; do [ -e "$f" ] && echo "$(basename "$(dirname "$f")"): $(cat "$f")"; done
  echo "numa_balancing: $(cat /proc/sys/kernel/numa_balancing 2> /dev/null)"
  echo "perf_event_max_sample_rate: $(cat /proc/sys/kernel/perf_event_max_sample_rate 2> /dev/null)"
  echo "perf_cpu_time_max_percent: $(cat /proc/sys/kernel/perf_cpu_time_max_percent 2> /dev/null)"
  grep -E 'MemTotal|MemAvailable|AnonHugePages' /proc/meminfo
  echo "loadavg: $(cat /proc/loadavg)"
  perf --version 2>&1 || true
  lscpu | grep -E 'Model name|Thread|Core|L1d|L2|L3|MHz'
} | tee "$O/machine.txt"

# the single attempt must not be spent without the instruments that decide
probe=$(python3 -B -I "$here/ft_run.py" probe)
echo "$probe" | tee "$O/probe.json"
echo "$probe" | python3 -I -c '
import json, sys
h = json.load(sys.stdin)
need = ["priv", "rfo", "llc", "tlb", "stall"]
ok = all(h["groups"].get(g) for g in need) and len(h["cpus"]) >= 10
print("kernel symbols resolve:", h["symbols"], "(optional: without them the profile phase is skipped and the classes that need lock shares read UNMEASURED)")
print("workers on", h["cpus"][:10], "main on", h["main"], "imc", h["imc"])
sys.exit(0 if ok else 1)' ||
  { echo "perf cannot count every registered group, or fewer than 10 physical cores: refusing to spend the attempt"; exit 1; }
sha256sum "$PROBE" | tee "$O/binaries.sha256"

if [ ! -f corpora/wikidata.bz2 ] || [ "$(sha256sum corpora/wikidata.bz2 | cut -c1-64)" != "$X1_SHA" ]; then
  echo "corpora/wikidata.bz2 missing or not $X1_SHA"
  exit 1
fi
sha256sum corpora/wikidata.bz2 | tee "$O/inputs.sha256"
X4=$W/wikidata-x4.bz2
if [ ! -s "$X4" ]; then
  cat corpora/wikidata.bz2 corpora/wikidata.bz2 corpora/wikidata.bz2 corpora/wikidata.bz2 > "$X4.tmp" && mv "$X4.tmp" "$X4"
fi
D=$W/x1-$stamp.dump
if [ ! -s "$D" ]; then
  KERNEL_BENCH_PROG_DUMP="$D.tmp" "$CAPTURE" corpora/wikidata.bz2 2>&1 | tail -1 && mv "$D.tmp" "$D"
fi
[ -s "$D" ] || { echo "capture produced no dump"; exit 1; }

python3 -B -I "$here/ft_run.py" run --out "$O/counts.jsonl" --bin "$PROBE" --dump "$D" --input "$X4" \
  --reps-time "$REPS_TIME" --reps-count "$REPS_COUNT" --reps-profile "$REPS_PROFILE"
python3 -B -I "$here/score.py" "$O/counts.jsonl" | tee "$O/score.txt" || echo "score.py failed: read $O/counts.jsonl offline"
