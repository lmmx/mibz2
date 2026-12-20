#!/usr/bin/env bash
# bench-worker-kernel-stack-i9 (investigations decoder-composition--worker-kernel-stack and
# hot-loop-chain-spelling-production; owner direction + amendment 19 Dec 2026):
# Combined physical i9 A/B + perf-stat measurement of the worker-side kernel levers stacked onto
# 10t_par_fused (PR #3762, feature par-fused):
#   - pf_base:   --features par-fused
#   - pf_v6b:    --features par-fused,elim-v6b                      (Priority 1: V6b, KEEP #3764)
#   - pf_p6:     --features par-fused,spell-inline-long             (Priority 3: P6/PB6 in spell_settle; T5 dropped)
#   - pf_v6b_p6: --features par-fused,elim-v6b,spell-inline-long    (Priority 1 + 3 composite)
#   - pf_r7a:    --features par-fused,wire-branchless               (Rank 7a: wiring BadSpec fix)
#   - pf_r7b:    --features par-fused,chase-wide-const-bits         (Rank 7b: 12-lane const-BITS chase)
#   - pf_stack:  --features par-fused,worker-kernel-stack           (V6b + P6 + r7a + r7b combined)
# Measures 10t_par_fused (10T unpinned, Wikidata x4), 10t_par_fused_inmem (pf_base vs pf_stack),
# 1t_oneshot & 1t_fused (pinned, Wikidata x1), and text/1T guard (pinned, text.bz2), in both
# default and jcc32 builds, plus perf stat hardware counters and frozen plan.py comparison.
# Follows frontier/OPERATIONS.md: one timestamped dir under target/worker-kernel-stack-i9/,
# nothing in $HOME, console logger restored before wait and bench/bundle.sh.
set -euo pipefail

ROUNDS=${ROUNDS:-12}
ROUNDS_1T=${ROUNDS_1T:-12}
REPS=${REPS:-5}
THREADS=${THREADS:-10}
BUILDS=(default jcc32)
ARMS=(pf_base pf_v6b pf_p6 pf_v6b_p6 pf_r7a pf_r7b pf_stack)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/composition-probes/worker-kernel-stack/i9
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
X1_OUT_BYTES=209700196
X4_OUT_BYTES=838800784
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

W="$ROOT/target/worker-kernel-stack-i9"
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
echo "bench-worker-kernel-stack-i9 at $HEAD_SHA (ROUNDS=$ROUNDS ROUNDS_1T=$ROUNDS_1T REPS=$REPS THREADS=$THREADS)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
echo "$HEAD_SHA" > "$O/commit.txt"
cp "$HERE/prediction.json" "$O/prediction.json"

rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"

# Build or verify Wikidata x1, Wikidata x4, and text.bz2 guard.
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

TEXT_DIR="$B/gen"
mkdir -p "$TEXT_DIR"
cargo build -q --release --target-dir "$B/cargo-gen" --example ab
"$B/cargo-gen/release/examples/ab" gen "$TEXT_DIR" 16 >/dev/null
TEXT="$TEXT_DIR/text.bz2"
[ -s "$TEXT" ] || void "failed to generate text.bz2 guard corpus"

{
  printf '%s  corpora/wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  wikidata-x4.bz2\n' "$(sha256sum < "$X4" | cut -d' ' -f1)"
  printf '%s  text.bz2\n' "$(sha256sum < "$TEXT" | cut -d' ' -f1)"
} | tee "$O/corpus.sha256"

# Machine provenance (descriptive only; never used for routing).
lscpu > "$O/lscpu.txt" 2>&1 || true
lscpu -e > "$O/lscpu-e.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
perf --version > "$O/perf_version.txt" 2>/dev/null || echo missing > "$O/perf_version.txt"
uptime > "$O/uptime-start.txt"

# Build all 7 unmodified arms in throwaway worktree, default + jcc32.
git worktree add -q --detach "$B/wt-head" "$HEAD_SHA"
cp "$HERE/harness/worker_stack_bench.rs" "$B/wt-head/examples/worker_stack_bench.rs"

features_for_arm() {
  case "$1" in
    pf_base)   echo "par-fused" ;;
    pf_v6b)    echo "par-fused,elim-v6b" ;;
    pf_p6)     echo "par-fused,spell-inline-long" ;;
    pf_v6b_p6) echo "par-fused,elim-v6b,spell-inline-long" ;;
    pf_r7a)    echo "par-fused,wire-branchless" ;;
    pf_r7b)    echo "par-fused,chase-wide-const-bits" ;;
    pf_stack)  echo "par-fused,worker-kernel-stack" ;;
    *) void "unknown arm $1" ;;
  esac
}

mkdir -p "$B/bins"
for b in "${BUILDS[@]}"; do
  for arm in "${ARMS[@]}"; do
    feats=$(features_for_arm "$arm")
    td="$B/cargo-$b"
    if [ "$b" = jcc32 ]; then
      (cd "$B/wt-head" && CARGO_TARGET_DIR="$td" RUSTFLAGS="$ALIGN" \
        cargo build -q --release --features "$feats" --example worker_stack_bench)
    else
      (cd "$B/wt-head" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" \
        cargo build -q --release --features "$feats" --example worker_stack_bench)
    fi
    cp "$td/release/examples/worker_stack_bench" "$B/bins/wsb-${b}-${arm}"
  done
done
sha256sum "$B"/bins/wsb-* | sed "s#$B/##" | tee "$O/binaries.sha256"

# Exactness pre-check on Wikidata x4, Wikidata x1, and text before any timing.
ref_x4=$("$B/bins/wsb-default-pf_base" --mode 10t_par_fused --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES")
REF_X4_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_x4")
ref_x1=$("$B/bins/wsb-default-pf_base" --mode 1t_oneshot --threads 1 --file "$CORPUS" --verify-sha --expect-bytes "$X1_OUT_BYTES")
REF_X1_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_x1")
ref_txt=$("$B/bins/wsb-default-pf_base" --mode 1t_oneshot --threads 1 --file "$TEXT" --verify-sha)
REF_TXT_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_txt")
REF_TXT_BYTES=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["out_bytes"])' "$ref_txt")
{
  printf '%s  decoded-wikidata-x4\n' "$REF_X4_SHA"
  printf '%s  decoded-wikidata-x1\n' "$REF_X1_SHA"
  printf '%s  decoded-text\n' "$REF_TXT_SHA"
} | tee "$O/decoded-ref.sha256"

for b in "${BUILDS[@]}"; do
  for arm in "${ARMS[@]}"; do
    bin="$B/bins/wsb-${b}-${arm}"
    "$bin" --mode 10t_par_fused --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_X4_SHA" >/dev/null
    "$bin" --mode 1t_oneshot --threads 1 --file "$CORPUS" --verify-sha --expect-bytes "$X1_OUT_BYTES" --expect-sha "$REF_X1_SHA" >/dev/null
    "$bin" --mode 1t_fused --threads 1 --file "$CORPUS" --verify-sha --expect-bytes "$X1_OUT_BYTES" --expect-sha "$REF_X1_SHA" >/dev/null
    "$bin" --mode 1t_oneshot --threads 1 --file "$TEXT" --verify-sha --expect-bytes "$REF_TXT_BYTES" --expect-sha "$REF_TXT_SHA" >/dev/null
  done
  "$B/bins/wsb-${b}-pf_base" --mode 10t_par_fused_inmem --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_X4_SHA" >/dev/null
  "$B/bins/wsb-${b}-pf_stack" --mode 10t_par_fused_inmem --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_X4_SHA" >/dev/null
done
echo "exactness: ALL PASS"

append_rec() { # JSON BUILD CORPUS CELL ARM ROUND POS OUTFILE
  python3 -c 'import json,sys
d=json.loads(sys.argv[1])
d["build"]=sys.argv[2]; d["corpus"]=sys.argv[3]; d["cell"]=sys.argv[4]
d["arm"]=sys.argv[5]; d["round"]=int(sys.argv[6]); d["order_pos"]=int(sys.argv[7])
print(json.dumps(d))' "$1" "$2" "$3" "$4" "$5" "$6" "$7" >> "$8"
}

run_rotated_cell() { # BUILD CORPUS_NAME CORPUS_PATH CELL MODE THREADS PIN_CPUS N_ROUNDS OUTFILE ARMS...
  local b=$1 cname=$2 cpath=$3 cell=$4 mode=$5 thr=$6 pin=$7 n_rounds=$8 outf=$9
  shift 9
  local cell_arms=("$@")
  local na=${#cell_arms[@]}
  echo "=== cell=$cell build=$b corpus=$cname mode=$mode T=$thr rounds=$n_rounds ==="
  for (( rd=0; rd<n_rounds; rd++ )); do
    for (( k=0; k<na; k++ )); do
      if (( rd % 2 == 0 )); then
        idx=$(( (rd + k) % na ))
      else
        idx=$(( (rd + na - 1 - k) % na ))
      fi
      local arm=${cell_arms[$idx]}
      local bin="$B/bins/wsb-${b}-${arm}"
      local raw
      if [ "$pin" != "none" ] && command -v taskset >/dev/null 2>&1; then
        raw=$(taskset -c "$pin" "$bin" --mode "$mode" --threads "$thr" --file "$cpath")
      else
        raw=$("$bin" --mode "$mode" --threads "$thr" --file "$cpath")
      fi
      append_rec "$raw" "$b" "$cname" "$cell" "$arm" "$rd" "$k" "$outf"
    done
  done
}

# Part A: 10t_par_fused (Wikidata x4, 10T unpinned) + 10t_par_fused_inmem (pf_base vs pf_stack).
: > "$O/ab_par_fused.jsonl"
for b in "${BUILDS[@]}"; do
  run_rotated_cell "$b" "wikidata-x4" "$X4" "10t_par_fused" "10t_par_fused" "$THREADS" "none" "$ROUNDS" "$O/ab_par_fused.jsonl" "${ARMS[@]}"
  run_rotated_cell "$b" "wikidata-x4" "$X4" "10t_par_fused_inmem" "10t_par_fused_inmem" "$THREADS" "none" "$ROUNDS" "$O/ab_par_fused.jsonl" pf_base pf_stack
done

# Part B: 1T + 1-worker fused (Wikidata x1, pinned) and text/1T guard (pinned).
: > "$O/ab_1t.jsonl"
for b in "${BUILDS[@]}"; do
  run_rotated_cell "$b" "wikidata-x1" "$CORPUS" "1t_fused" "1t_fused" 1 "0,1" "$ROUNDS_1T" "$O/ab_1t.jsonl" "${ARMS[@]}"
  run_rotated_cell "$b" "wikidata-x1" "$CORPUS" "1t_oneshot" "1t_oneshot" 1 "0" "$ROUNDS_1T" "$O/ab_1t.jsonl" "${ARMS[@]}"
  run_rotated_cell "$b" "text" "$TEXT" "text_1t" "1t_oneshot" 1 "0" "$ROUNDS_1T" "$O/ab_1t.jsonl" "${ARMS[@]}"
done

# Part C: Whole-process perf stat counters (10t_par_fused on x4 + 1t_fused on x1).
mkdir -p "$O/perf_stat"
if command -v perf >/dev/null 2>&1; then
  for b in "${BUILDS[@]}"; do
    for arm in "${ARMS[@]}"; do
      bin="$B/bins/wsb-${b}-${arm}"
      csv10="$O/perf_stat/${b}__10t_par_fused__${arm}.csv"
      : > "$csv10"
      for (( r=0; r<REPS; r++ )); do
        perf stat -x, -e cycles,instructions,branches,branch-misses,LLC-load-misses \
          "$bin" --mode 10t_par_fused --threads "$THREADS" --file "$X4" >/dev/null 2>> "$csv10" || true
      done
      csv1="$O/perf_stat/${b}__1t_fused__${arm}.csv"
      : > "$csv1"
      for (( r=0; r<REPS; r++ )); do
        taskset -c 0,1 perf stat -x, -e cycles,instructions,branches,branch-misses,LLC-load-misses \
          "$bin" --mode 1t_fused --threads 1 --file "$CORPUS" >/dev/null 2>> "$csv1" || true
      done
    done
    csv_ro="$O/perf_stat/${b}__read_only.csv"
    : > "$csv_ro"
    for (( r=0; r<REPS; r++ )); do
      perf stat -x, -e cycles,instructions,branches,branch-misses,LLC-load-misses \
        "$B/bins/wsb-${b}-pf_base" --mode read_only --threads 1 --file "$X4" >/dev/null 2>> "$csv_ro" || true
    done
  done
fi

uptime > "$O/uptime-end.txt"

python3 "$HERE/score.py" "$O" --prediction "$HERE/prediction.json"
cat "$O/report.md"
