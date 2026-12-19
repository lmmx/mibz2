#!/usr/bin/env bash
# bench-par-fused-i9 (investigation decoder-composition--par-fused-10t, owner direction 19 Dec 2026):
# Paired i9 A/B against master (7d1b5da3) + per-stage hardware counters on Wikidata x4 (10T unpinned),
# comparing 10t_stream, 10t_direct, 10t_inmem (master) vs 10t_par_fused and 10t_par_fused_inmem
# (candidate --features par-fused) in default and 32-byte-aligned (jcc32) builds.
# Follows frontier/OPERATIONS.md: one new timestamped dir under target/par-fused-i9/, nothing in $HOME,
# console logger restored before wait and bench/bundle.sh.
set -euo pipefail

ROUNDS=${ROUNDS:-12}
REPS=${REPS:-7}
THREADS=${THREADS:-10}
BUILDS=(default jcc32)
AB_ARMS=(10t_stream 10t_direct 10t_inmem 10t_par_fused 10t_par_fused_inmem)
STAGE_MODES=(10t_stream 10t_direct 10t_par_fused)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/composition-probes/par-fused-10t
SC_DIR=$ROOT/research/explorations/stage-counters-i9
BASE_SHA=7d1b5da3a4ac40c2c67e3f6b7d0bd2705d2891ed
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
X4_OUT_BYTES=838800784
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

W="$ROOT/target/par-fused-i9"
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

HEAD_SHA=$(git rev-parse HEAD)
echo "bench-par-fused-i9 at $HEAD_SHA (base=$BASE_SHA ROUNDS=$ROUNDS REPS=$REPS THREADS=$THREADS)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
echo "$HEAD_SHA" > "$O/commit.txt"
echo "$BASE_SHA" > "$O/base-pin.txt"
cp "$HERE/prediction.json" "$O/prediction.json"

git cat-file -e "$BASE_SHA^{commit}" 2>/dev/null || git fetch -q origin master || true
git cat-file -e "$BASE_SHA^{commit}" || void "pinned base commit $BASE_SHA is not in this clone"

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

# Machine provenance (descriptive only; never used for routing or event selection).
lscpu > "$O/lscpu.txt" 2>&1 || true
lscpu -e > "$O/lscpu-e.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
perf --version > "$O/perf_version.txt" 2>/dev/null || echo missing > "$O/perf_version.txt"
uptime > "$O/uptime-start.txt"

# Runtime PMU discovery (reuses #3718 discover_pmu.py; degrades cleanly to wall if unavailable).
python3 "$SC_DIR/discover_pmu.py" --json-out "$O/pmu_plan.json" --tsv-out "$B/pmu_plan.tsv"

# Build unmodified master (`wt-base`), unmodified candidate (`wt-cand`), and stage-instrumented
# candidate (`wt-stage`) in separate throwaway worktrees, each in default and jcc32 builds.
git worktree add -q --detach "$B/wt-base" "$BASE_SHA"
cp "$HERE/harness/par_fused_bench.rs" "$B/wt-base/examples/par_fused_bench.rs"

git worktree add -q --detach "$B/wt-cand" "$HEAD_SHA"
cp "$HERE/harness/par_fused_bench.rs" "$B/wt-cand/examples/par_fused_bench.rs"

git worktree add -q --detach "$B/wt-stage" "$HEAD_SHA"
python3 "$HERE/harness/patch_stage.py" "$B/wt-stage"

build() { # DIR BUILD TARGET_DIR CARGO-ARGS...
  local dir=$1 b=$2 td=$3; shift 3
  if [ "$b" = jcc32 ]; then
    (cd "$dir" && CARGO_TARGET_DIR="$td" RUSTFLAGS="$ALIGN" cargo build -q --release "$@")
  else
    (cd "$dir" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" cargo build -q --release "$@")
  fi
}

declare -A BASE_BIN CAND_BIN STAGE_BIN
for b in "${BUILDS[@]}"; do
  build "$B/wt-base" "$b" "$B/cargo-base-$b" --example par_fused_bench
  BASE_BIN[$b]="$B/cargo-base-$b/release/examples/par_fused_bench"
  build "$B/wt-cand" "$b" "$B/cargo-cand-$b" --features par-fused --example par_fused_bench
  CAND_BIN[$b]="$B/cargo-cand-$b/release/examples/par_fused_bench"
  build "$B/wt-stage" "$b" "$B/cargo-stage-$b" --features par-fused,stage-counters --example stage_counters_pf
  STAGE_BIN[$b]="$B/cargo-stage-$b/release/examples/stage_counters_pf"
done
sha256sum "${BASE_BIN[@]}" "${CAND_BIN[@]}" "${STAGE_BIN[@]}" | sed "s#$B/##" | tee "$O/binaries.sha256"

# Exactness pre-check across all arms and builds before any timing.
ref_json=$("${BASE_BIN[default]}" --mode 10t_stream --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES")
echo "reference 10t_stream base: $ref_json"
REF_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_json")
[ "${#REF_SHA}" -eq 64 ] || void "reference SHA-256 extraction failed"
echo "$REF_SHA  decoded-wikidata-x4" > "$O/decoded-ref.sha256"

bin_for_arm() { # BUILD ARM
  local b=$1 arm=$2
  case "$arm" in
    10t_stream|10t_direct|10t_inmem) echo "${BASE_BIN[$b]}" ;;
    10t_par_fused|10t_par_fused_inmem) echo "${CAND_BIN[$b]}" ;;
    *) void "unknown arm $arm" ;;
  esac
}

for b in "${BUILDS[@]}"; do
  for arm in "${AB_ARMS[@]}"; do
    bin=$(bin_for_arm "$b" "$arm")
    chk=$("$bin" --mode "$arm" --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_SHA")
    echo "exactness $b $arm: $chk"
  done
done

# Part A: Unmodified paired A/B (ROUNDS rotated rounds per build, fresh process per arm).
: > "$O/ab.jsonl"
n_arms=${#AB_ARMS[@]}
for b in "${BUILDS[@]}"; do
  echo "=== Part A: Paired A/B build=$b rounds=$ROUNDS ==="
  for (( rd=0; rd<ROUNDS; rd++ )); do
    for (( k=0; k<n_arms; k++ )); do
      if (( rd % 2 == 0 )); then
        idx=$(( (rd + k) % n_arms ))
      else
        idx=$(( (rd + n_arms - 1 - k) % n_arms ))
      fi
      arm=${AB_ARMS[$idx]}
      bin=$(bin_for_arm "$b" "$arm")
      raw=$("$bin" --mode "$arm" --threads "$THREADS" --file "$X4" --expect-bytes "$X4_OUT_BYTES")
      python3 -c 'import json,sys; d=json.loads(sys.argv[1]); d["build"]=sys.argv[2]; d["round"]=int(sys.argv[3]); d["order_pos"]=int(sys.argv[4]); print(json.dumps(d))' \
        "$raw" "$b" "$rd" "$k" >> "$O/ab.jsonl"
    done
  done
done

# Part B: Per-stage hardware counters + unmodified whole-process perf stat accounting check.
mkdir -p "$O/stage_counters" "$O/perf_stat"
mapfile -t PASSES < <(python3 -c '
import json, sys
plan = json.load(open(sys.argv[1]))
names = [p["name"] for p in plan.get("passes", [])]
print("\n".join(names) if names else "wall")
' "$O/pmu_plan.json")

for b in "${BUILDS[@]}"; do
  echo "=== Part B: Stage counters build=$b reps=$REPS passes=${PASSES[*]} ==="
  for pass in "${PASSES[@]}"; do
    for mode in "${STAGE_MODES[@]}"; do
      out_file="$O/stage_counters/${b}__${mode}__${pass}.jsonl"
      MIBZ2_STAGE_PLAN="$B/pmu_plan.tsv" MIBZ2_STAGE_PASS="$pass" \
        "${STAGE_BIN[$b]}" --mode "$mode" --threads "$THREADS" --file "$X4" --reps "$REPS" \
        --verify-first --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_SHA" > "$out_file"
    done
  done

  if command -v perf >/dev/null 2>&1; then
    for mode in read_only 10t_stream 10t_direct 10t_par_fused; do
      if [ "$mode" = 10t_par_fused ]; then
        bin="${CAND_BIN[$b]}"
      else
        bin="${BASE_BIN[$b]}"
      fi
      csv="$O/perf_stat/${b}__${mode}.csv"
      : > "$csv"
      for (( r=0; r<REPS; r++ )); do
        perf stat -x, -e cycles,instructions,branches,branch-misses \
          "$bin" --mode "$mode" --threads "$THREADS" --file "$X4" >/dev/null 2>> "$csv" || true
      done
    done
  fi
done

uptime > "$O/uptime-end.txt"

# Score against frozen prediction.json and re-predict V6b, P6/T5, pass1 zero-fill removal.
python3 "$HERE/readback_plan.py" "$O" --prediction "$HERE/prediction.json"
cat "$O/report.md"
