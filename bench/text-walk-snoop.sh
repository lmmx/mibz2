#!/usr/bin/env bash
# Frozen i9 diagnostic (claim fallback-walk-footprint, question 3): where does text's added
# memory stall at k = 8 on 10 pinned cores, against 8, come from: cross-core line transfers
# (snoop hits) or contention for the shared L3 and ring (L2-miss latency at the same traffic)?
# `bench/counters.py --events snoop` (`walk`'s four groups and four of load sources, snoops and
# offcore occupancy) on the same eight workers (`mibz2-occ-8-32`) and on a six-worker control
# (`mibz2-occ-6-24`) at 8 and 10 pinned cores, one regime for every cell (the same settle, no
# spinner), REPS reps. The rule is frozen in
# docs/journal/2026-11-30-text-walk-snoop/registration.md. Decides nothing in production.
# One new directory per attempt under target/text-walk-snoop/, one tarball back (bench/bundle.sh).
set -euo pipefail

REPS=${REPS:-12}
SETTLE=${SETTLE:-1}
export RUSTUP_TOOLCHAIN=1.99.1

W="$PWD/target/text-walk-snoop"
mkdir -p "$W"
O="$W/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$O"

exec 3>&1 4>&2
exec > >(tee -a "$O/console.log") 2>&1
logger=$!

finish() {
  rc=$?
  if [[ ! -s "$O/outcome.txt" ]]; then
    echo "INCOMPLETE (exit $rc)" > "$O/outcome.txt"
  fi
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

echo "bench-text-walk-snoop: text, mibz2-occ-8-32 and mibz2-occ-6-24 at 8 and 10 pinned cores, $REPS reps, ${SETTLE} s settle, at $(git rev-parse HEAD)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
git rev-parse HEAD > "$O/commit.txt"

paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo unknown)
echo "kernel.perf_event_paranoid $paranoid" | tee "$O/perf_event_paranoid.txt"
command -v perf >/dev/null || void "perf is not installed"
[ "$paranoid" != unknown ] && [ "$paranoid" -le 1 ] \
  || void "perf cannot count here (kernel.perf_event_paranoid $paranoid; try: sudo sysctl kernel.perf_event_paranoid=1)"
perf --version | tee "$O/perf_version.txt"
# both cells pinned one CPU a physical core: refuse a machine with fewer than ten cores
python3 -c 'import sys; sys.path.insert(0, "bench"); import counters; c = counters.spread(10); print(c); sys.exit(c is None)' \
  > "$O/cpus-10.txt" || void "fewer than 10 physical cores are allowed here; the 10-core cell cannot be pinned"
python3 -c 'import sys; sys.path.insert(0, "bench"); import counters; print(counters.spread(8))' > "$O/cpus-8.txt"

rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed (rustup toolchain install 1.99.1)"
cargo build -q --release --example ab
AB="$PWD/target/release/examples/ab"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
sha256sum "$AB" | tee "$O/binaries.sha256"
G="$W/gen-$(git rev-parse --short=12 HEAD)"
[ -f "$G/text.bz2" ] || { mkdir -p "$G" && "$AB" gen "$G" 16 >/dev/null; }
sha256sum "$G/text.bz2" | tee "$O/inputs.sha256"
"$AB" env > "$O/env.json"
lscpu > "$O/lscpu.txt"
lscpu -e > "$O/lscpu-e.txt" || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt"
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || true

python3 bench/counters.py run --ab "$AB" --arm mibz2-occ-8-32 --arm mibz2-occ-6-24 --threads 8,10 \
  --reps "$REPS" --file "$G/text.bz2" --out "$O/counters.jsonl" --events snoop --settle "$SETTLE"
if python3 bench/counters.py cores "$O/counters.jsonl" --primary mibz2-occ-8-32 --control mibz2-occ-6-24 \
    --low 8 --high 10 --reps "$REPS" --events snoop > "$O/verdict.txt"; then
  cat "$O/verdict.txt"
  grep '^Verdict' "$O/verdict.txt" > "$O/outcome.txt"
else
  cat "$O/verdict.txt"
  head -1 "$O/verdict.txt" > "$O/outcome.txt"
  exit 1
fi
