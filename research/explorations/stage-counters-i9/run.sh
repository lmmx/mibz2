#!/usr/bin/env bash
# bench-stage-counters-i9 (claim stage-counters-i9, owner direction 18 December 2026):
# Per-stage hardware counters (instructions, cycles, branch misses, Top-Down L1 and L2 where
# offered by the PMU) on the shipped v0.5.33 decoder (3271d52f660922c0d5d08856b407fa67e069f665),
# Wikidata x4, at 1 thread (decode) and 10 threads (decode_parallel direct + StreamDecoder
# keeping scanner and workers apart), in default and 32-byte-aligned (jcc32) builds, 7 reps,
# plus whole-process unmodified `perf stat` accounting check.
# Research measurement only: zero changes to `src/`, not a candidate, decides nothing in production.
# One new directory per attempt under target/stage-counters-i9/, one tarball back (bench/bundle.sh).
set -euo pipefail

REPS=${REPS:-7}
BUILDS=(default jcc32)
MODES=(1t 10t_direct 10t_stream)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/explorations/stage-counters-i9
V0533=3271d52f660922c0d5d08856b407fa67e069f665
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
X4_OUT_BYTES=838800784
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

W="$ROOT/target/stage-counters-i9"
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
  for wt in "$B"/wt-*; do
    [ -d "$wt" ] && git -C "$ROOT" worktree remove --force "$wt" >/dev/null 2>&1 || true
  done
  git -C "$ROOT" worktree prune || true
  rm -rf "$B"
  exec 1>&3 2>&4
  wait "$logger" || rc=1
  bash bench/bundle.sh "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

echo "bench-stage-counters-i9 at $(git rev-parse HEAD): V0533=$V0533 REPS=$REPS"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
git rev-parse HEAD > "$O/commit.txt"

# Verify pinned v0.5.33 commit is present in the clone.
git cat-file -e "$V0533^{commit}" 2>/dev/null || git fetch -q origin tag v0.5.33 || true
git cat-file -e "$V0533^{commit}" || void "pinned commit $V0533 (v0.5.33) is not in this clone"
echo "$V0533" > "$O/decoder-pin.txt"

# Toolchain check.
rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"

# Build or verify Wikidata x1 and Wikidata x4.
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
} | tee "$O/corpus.sha256"

# Machine provenance (descriptive only; never used to select events or routes).
lscpu > "$O/lscpu.txt" 2>&1 || true
lscpu -e > "$O/lscpu-e.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
perf --version > "$O/perf_version.txt" 2>/dev/null || echo missing > "$O/perf_version.txt"
uptime > "$O/uptime-start.txt"

# Runtime PMU and Top-Down L1/L2 discovery (strictly from sysfs + perf list; never fails silently).
python3 "$HERE/discover_pmu.py" --json-out "$O/pmu_plan.json" --tsv-out "$B/pmu_plan.tsv"

# Build unmodified v0.5.33 (`stage_whole`) and stage-instrumented v0.5.33 (`stage_counters`)
# in separate throwaway worktrees, each in default and jcc32 builds.
git worktree add -q --detach "$B/wt-whole" "$V0533"
cp "$HERE/harness/stage_whole.rs" "$B/wt-whole/examples/stage_whole.rs"

git worktree add -q --detach "$B/wt-stage" "$V0533"
python3 "$HERE/harness/patch.py" "$B/wt-stage"

build() { # DIR BUILD TARGET_DIR CARGO-ARGS...
  local dir=$1 b=$2 td=$3; shift 3
  if [ "$b" = jcc32 ]; then
    (cd "$dir" && CARGO_TARGET_DIR="$td" RUSTFLAGS="$ALIGN" cargo build -q --release "$@")
  else
    (cd "$dir" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" cargo build -q --release "$@")
  fi
}

declare -A WHOLE STAGE
for b in "${BUILDS[@]}"; do
  build "$B/wt-whole" "$b" "$B/cargo-whole-$b" --example stage_whole
  WHOLE[$b]="$B/cargo-whole-$b/release/examples/stage_whole"
  build "$B/wt-stage" "$b" "$B/cargo-stage-$b" --features stage-counters --example stage_counters
  STAGE[$b]="$B/cargo-stage-$b/release/examples/stage_counters"
done
sha256sum "${WHOLE[@]}" "${STAGE[@]}" | sed "s#$B/##" | tee "$O/binaries.sha256"

# Exactness pre-check on unmodified default 1T decode to pin the decoded SHA-256 reference.
ref_json=$("${WHOLE[default]}" --mode 1t --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES")
echo "reference 1t unmodified: $ref_json"
REF_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_json")
[ "${#REF_SHA}" -eq 64 ] || void "reference SHA-256 extraction failed"
echo "$REF_SHA  decoded-wikidata-x4" > "$O/decoded-ref.sha256"

# Verify all unmodified modes & builds match exact bytes and SHA-256 before timing.
for b in "${BUILDS[@]}"; do
  for m in "${MODES[@]}"; do
    chk=$("${WHOLE[$b]}" --mode "$m" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_SHA")
    echo "exactness whole $b $m: $chk"
  done
done

# Extract discovered passes from pmu_plan.json; if none available, run one "wall" pass so
# unavailable counters are recorded and timing/core-type attribution still completes.
mapfile -t PASSES < <(python3 -c '
import json, sys
plan = json.load(open(sys.argv[1]))
names = [p["name"] for p in plan.get("passes", [])]
print("\n".join(names) if names else "wall")
' "$O/pmu_plan.json")

echo "passes to execute: ${PASSES[*]}"

mkdir -p "$O/stage_counters" "$O/perf_stat"

# 1. Stage-bracketed per-thread runs (7 reps each, unpinned so shipped dispatch runs naturally).
for b in "${BUILDS[@]}"; do
  for m in "${MODES[@]}"; do
    for p in "${PASSES[@]}"; do
      out_jsonl="$O/stage_counters/$b-$m-$p.jsonl"
      echo "stage_counters: build=$b mode=$m pass=$p reps=$REPS"
      MIBZ2_STAGE_PLAN="$B/pmu_plan.tsv" MIBZ2_STAGE_PASS="$p" \
        timeout 600 "${STAGE[$b]}" --mode "$m" --file "$X4" --reps "$REPS" \
        --verify-first --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_SHA" \
        > "$out_jsonl"
    done
  done
done

# 2. Whole-process unmodified `perf stat` accounting check (7 reps each for all probed HW passes).
if command -v perf >/dev/null && [ "${PASSES[0]}" != "wall" ]; then
  for p in "${PASSES[@]}"; do
    spec=$(python3 -c '
import json, sys
plan = json.load(open(sys.argv[1]))
pdef = next(x for x in plan["passes"] if x["name"] == sys.argv[2])
specs = []
for pmu, evs in pdef["per_pmu"].items():
    ev_list = [e["perf_event"] for e in evs]
    if ev_list and ev_list[0].endswith("/slots/"):
        specs.append("{" + ",".join(ev_list) + "}")
    else:
        specs.extend(ev_list)
print(",".join(specs))
' "$O/pmu_plan.json" "$p")
    for b in "${BUILDS[@]}"; do
      for m in read_only "${MODES[@]}"; do
        echo "perf_stat whole: build=$b mode=$m pass=$p reps=$REPS"
        for ((r = 0; r < REPS; r++)); do
          csv="$O/perf_stat/$b-$m-$p-r$r.csv"
          js="$O/perf_stat/$b-$m-$p-r$r.json"
          if [ "$m" = "read_only" ]; then
            timeout 300 perf stat -x, -e "$spec" -o "$csv" -- \
              "${WHOLE[$b]}" --mode read_only --file "$X4" > "$js" || echo "warn: perf stat nonzero ($b $m $p r$r)"
          else
            timeout 300 perf stat -x, -e "$spec" -o "$csv" -- \
              "${WHOLE[$b]}" --mode "$m" --file "$X4" --expect-bytes "$X4_OUT_BYTES" > "$js" || echo "warn: perf stat nonzero ($b $m $p r$r)"
          fi
          [ -s "$js" ] || void "whole-process stage_whole produced no output ($b $m $p r$r)"
        done
      done
    done
  done
else
  echo "whole-process perf stat skipped: no runnable hardware counter passes discovered (recorded in pmu_plan.json)"
fi

uptime > "$O/uptime-end.txt"

python3 "$HERE/score.py" "$O" | tee "$O/score.txt"
grep '^OUTCOME ' "$O/score.txt" | head -1 | sed 's/^OUTCOME //' > "$O/outcome.txt"
