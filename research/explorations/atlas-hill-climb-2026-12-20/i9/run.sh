#!/usr/bin/env bash
# bench-atlas-stack-i9 (investigation explore--atlas-hill-climb-2026-12-20, PR #3814):
# Paired physical i9 A/B + breadth guardrails + perf-stat measurement of atlas-stack
# (I1b + D1 + D9 + D5 + H2) on top of both #3772 (worker-kernel-stack) and #3801 (par_fused):
#   - pf_base:       --features par-fused
#   - pf_base_atlas: --features par-fused,atlas-stack
#   - pf_wk:         --features par-fused,worker-kernel-stack
#   - pf_wk_i1b:     --features par-fused,worker-kernel-stack,atlas-magic-avx2
#   - pf_wk_d1d9:    --features par-fused,worker-kernel-stack,atlas-elim-bm8,atlas-elim-v6c
#   - pf_wk_d5:      --features par-fused,worker-kernel-stack,atlas-fused-seal-wire
#   - pf_wk_h2:      --features par-fused,worker-kernel-stack,atlas-settle-v6
#   - pf_wk_atlas:   --features par-fused,worker-kernel-stack,atlas-stack
# Follows frontier/OPERATIONS.md: timestamped dir under target/atlas-stack-i9/, nothing in
# $HOME, console logger restored before wait and bench/bundle.sh, throwaway detached worktree
# built with --locked, reusing worker-kernel-stack's unmodified worker_stack_bench harness.
set -euo pipefail

ROUNDS=${ROUNDS:-12}
ROUNDS_BREADTH=${ROUNDS_BREADTH:-8}
ROUNDS_1T=${ROUNDS_1T:-8}
REPS=${REPS:-5}
THREADS=${THREADS:-10}
BUILDS=(default jcc32)
ARMS=(pf_base pf_base_atlas pf_wk pf_wk_i1b pf_wk_d1d9 pf_wk_d5 pf_wk_h2 pf_wk_atlas)
BREADTH_CORPORA=(text runs pattern records random)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/explorations/atlas-hill-climb-2026-12-20/i9
HARNESS=$ROOT/research/composition-probes/worker-kernel-stack/i9/harness/worker_stack_bench.rs
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
X1_OUT_BYTES=209700196
X4_OUT_BYTES=838800784
MALFORMED_DIR=$ROOT/research/composition-probes/fused-adaptive-open-stack/data/malformed
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

W="$ROOT/target/atlas-stack-i9"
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
echo "bench-atlas-stack-i9 at $HEAD_SHA (ROUNDS=$ROUNDS ROUNDS_BREADTH=$ROUNDS_BREADTH ROUNDS_1T=$ROUNDS_1T REPS=$REPS THREADS=$THREADS)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
echo "$HEAD_SHA" > "$O/commit.txt"
cp "$HERE/prediction.json" "$O/prediction.json"

rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"

# Build or verify Wikidata x1, Wikidata x4, and the 5 breadth corpora.
if [ ! -f "$CORPUS" ] || [ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" != "$CORPUS_SHA" ]; then
  wdir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if ! ls "$wdir"/*.bin >/dev/null 2>&1; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$wdir" | tar -x || true
  fi
  cargo build -q --release --locked --example windows && mkdir -p "$ROOT/corpora" \
    && python3 bench/wikidata.py build bench/wikidata.json "$wdir" target/release/examples/windows "$CORPUS" \
    > "$O/corpus-build.txt" 2>&1 || true
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"

X4="$B/wikidata-x4.bz2"
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$X4"
[ "$(sha256sum < "$X4" | cut -d' ' -f1)" = "$X4_SHA" ] || void "wikidata-x4.bz2 SHA-256 mismatch"

GEN_DIR="$B/gen"
mkdir -p "$GEN_DIR"
cargo build -q --release --locked --target-dir "$B/cargo-gen" --example ab
"$B/cargo-gen/release/examples/ab" gen "$GEN_DIR" 16 >/dev/null
for c in "${BREADTH_CORPORA[@]}"; do
  [ -s "$GEN_DIR/${c}.bz2" ] || void "failed to generate ${c}.bz2 breadth corpus"
done

{
  printf '%s  corpora/wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  wikidata-x4.bz2\n' "$(sha256sum < "$X4" | cut -d' ' -f1)"
  for c in "${BREADTH_CORPORA[@]}"; do
    printf '%s  %s.bz2\n' "$(sha256sum < "$GEN_DIR/${c}.bz2" | cut -d' ' -f1)" "$c"
  done
} | tee "$O/corpus.sha256"

# Machine provenance (descriptive only; never used for routing).
lscpu > "$O/lscpu.txt" 2>&1 || true
lscpu -e > "$O/lscpu-e.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
perf --version > "$O/perf_version.txt" 2>/dev/null || echo missing > "$O/perf_version.txt"
uptime > "$O/uptime-start.txt"

# Build all 8 unmodified arms in a throwaway detached worktree, default + jcc32, with --locked.
git worktree add -q --detach "$B/wt-head" "$HEAD_SHA"
cp "$HARNESS" "$B/wt-head/examples/worker_stack_bench.rs"

features_for_arm() {
  case "$1" in
    pf_base)       echo "par-fused" ;;
    pf_base_atlas) echo "par-fused,atlas-stack" ;;
    pf_wk)         echo "par-fused,worker-kernel-stack" ;;
    pf_wk_i1b)     echo "par-fused,worker-kernel-stack,atlas-magic-avx2" ;;
    pf_wk_d1d9)    echo "par-fused,worker-kernel-stack,atlas-elim-bm8,atlas-elim-v6c" ;;
    pf_wk_d5)      echo "par-fused,worker-kernel-stack,atlas-fused-seal-wire" ;;
    pf_wk_h2)      echo "par-fused,worker-kernel-stack,atlas-settle-v6" ;;
    pf_wk_atlas)   echo "par-fused,worker-kernel-stack,atlas-stack" ;;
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
        cargo build -q --release --locked --features "$feats" --example worker_stack_bench)
    else
      (cd "$B/wt-head" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" \
        cargo build -q --release --locked --features "$feats" --example worker_stack_bench)
    fi
    cp "$td/release/examples/worker_stack_bench" "$B/bins/asb-${b}-${arm}"
  done
done
sha256sum "$B"/bins/asb-* | sed "s#$B/##" | tee "$O/binaries.sha256"

# Standing Rule #4: verify target-feature parity and intended hot loops from machine code.
: > "$O/asm_check.txt"
for b in "${BUILDS[@]}"; do
  python3 "$HERE/asm_check.py" --dir "$B/bins" "$b" "${ARMS[@]}" | tee -a "$O/asm_check.txt" \
    || void "machine-code parity check failed for build=$b (see asm_check.txt)"
done

# Exactness pre-check across wikidata-x4, wikidata-x1, and all 5 breadth corpora.
: > "$O/exactness.txt"
ref_x4=$("$B/bins/asb-default-pf_base" --mode 10t_par_fused --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES")
REF_X4_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_x4")
ref_x1=$("$B/bins/asb-default-pf_base" --mode 1t_oneshot --threads 1 --file "$CORPUS" --verify-sha --expect-bytes "$X1_OUT_BYTES")
REF_X1_SHA=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_x1")
declare -A REF_B_SHA REF_B_BYTES
# BEGIN_REF_BUILD
{
  printf '%s  decoded-wikidata-x4\n' "$REF_X4_SHA"
  printf '%s  decoded-wikidata-x1\n' "$REF_X1_SHA"
  for c in "${BREADTH_CORPORA[@]}"; do
    rj=$("$B/bins/asb-default-pf_base" --mode 10t_par_fused --threads "$THREADS" --file "$GEN_DIR/${c}.bz2" --verify-sha)
    REF_B_SHA[$c]=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$rj")
    REF_B_BYTES[$c]=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["out_bytes"])' "$rj")
    printf '%s  decoded-%s\n' "${REF_B_SHA[$c]}" "$c"
  done
} > "$O/decoded-ref.sha256"
cat "$O/decoded-ref.sha256"
# END_REF_BUILD

for b in "${BUILDS[@]}"; do
  for arm in "${ARMS[@]}"; do
    bin="$B/bins/asb-${b}-${arm}"
    "$bin" --mode 10t_par_fused --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_X4_SHA" >/dev/null
    echo "OK ${b}:${arm}:10t_par_fused:wikidata_x4 $REF_X4_SHA" >> "$O/exactness.txt"
    "$bin" --mode 10t_par_fused_inmem --threads "$THREADS" --file "$X4" --verify-sha --expect-bytes "$X4_OUT_BYTES" --expect-sha "$REF_X4_SHA" >/dev/null
    echo "OK ${b}:${arm}:10t_par_fused_inmem:wikidata_x4 $REF_X4_SHA" >> "$O/exactness.txt"
    "$bin" --mode 1t_oneshot --threads 1 --file "$CORPUS" --verify-sha --expect-bytes "$X1_OUT_BYTES" --expect-sha "$REF_X1_SHA" >/dev/null
    echo "OK ${b}:${arm}:1t_oneshot:wikidata_x1 $REF_X1_SHA" >> "$O/exactness.txt"
    for c in "${BREADTH_CORPORA[@]}"; do
      "$bin" --mode 10t_par_fused --threads "$THREADS" --file "$GEN_DIR/${c}.bz2" --verify-sha --expect-bytes "${REF_B_BYTES[$c]}" --expect-sha "${REF_B_SHA[$c]}" >/dev/null
      echo "OK ${b}:${arm}:10t_par_fused:${c} ${REF_B_SHA[$c]}" >> "$O/exactness.txt"
    done
  done
  "$B/bins/asb-${b}-pf_wk_atlas" --mode 1t_oneshot --threads 1 --file "$GEN_DIR/text.bz2" --verify-sha --expect-bytes "${REF_B_BYTES[text]}" --expect-sha "${REF_B_SHA[text]}" >/dev/null
  echo "OK ${b}:pf_wk_atlas:1t_oneshot:text ${REF_B_SHA[text]}" >> "$O/exactness.txt"
done

# Malformed-input parity check (base vs atlas at 1T and 10T).
mal_count=0
malformed_sig() {
  python3 -c 'import json, sys
rc, out = int(sys.argv[1]), sys.argv[2]
if rc == 0:
    d = json.loads(out.splitlines()[-1])
    print("OK:%s:%s" % (d.get("out_bytes"), d.get("sha256")))
else:
    for ln in out.splitlines():
        if "failed:" in ln:
            print(ln.strip())
            break
    else:
        print("ERR_RC:%d" % rc)' "$1" "$2"
}
for mf in "$MALFORMED_DIR"/*.bz2; do
  [ -e "$mf" ] || continue
  mal_count=$((mal_count + 1))
  mname=$(basename "$mf")
  for b in "${BUILDS[@]}"; do
    for pair in "pf_base:pf_base_atlas" "pf_wk:pf_wk_atlas"; do
      ref_a="${pair%%:*}"
      cand_a="${pair#*:}"
      for spec in "10t_par_fused:$THREADS" "1t_oneshot:1"; do
        mode="${spec%%:*}"
        thr="${spec#*:}"
        set +e
        r_out=$("$B/bins/asb-${b}-${ref_a}" --mode "$mode" --threads "$thr" --file "$mf" --verify-sha 2>&1)
        r_rc=$?
        c_out=$("$B/bins/asb-${b}-${cand_a}" --mode "$mode" --threads "$thr" --file "$mf" --verify-sha 2>&1)
        c_rc=$?
        set -e
        r_sig=$(malformed_sig "$r_rc" "$r_out")
        c_sig=$(malformed_sig "$c_rc" "$c_out")
        if [ "$r_rc" != "$c_rc" ] || [ "$r_sig" != "$c_sig" ]; then
          echo "MISMATCH malformed:${b}:${cand_a}_vs_${ref_a}:${mode}:${mname} ref=(rc=$r_rc $r_sig) cand=(rc=$c_rc $c_sig)" | tee -a "$O/exactness.txt"
          void "malformed mismatch on ${b}:${cand_a}_vs_${ref_a}:${mode}:${mname}"
        fi
        echo "OK malformed:${b}:${cand_a}_vs_${ref_a}:${mode}:${mname} rc=$c_rc sig=$c_sig" >> "$O/exactness.txt"
      done
    done
  done
done
[ "$mal_count" -gt 0 ] || void "no malformed corpus files in $MALFORMED_DIR"
echo "exactness & malformed parity: ALL PASS ($mal_count malformed files)"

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
      local bin="$B/bins/asb-${b}-${arm}"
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

# Part A: Wikidata x4 at 10T unpinned (par_fused + lent in-memory reader).
: > "$O/ab_par_fused.jsonl"
for b in "${BUILDS[@]}"; do
  run_rotated_cell "$b" "wikidata-x4" "$X4" "10t_par_fused" "10t_par_fused" "$THREADS" "none" "$ROUNDS" "$O/ab_par_fused.jsonl" "${ARMS[@]}"
  run_rotated_cell "$b" "wikidata-x4" "$X4" "10t_par_fused_inmem" "10t_par_fused_inmem" "$THREADS" "none" "$ROUNDS" "$O/ab_par_fused.jsonl" pf_base pf_base_atlas pf_wk pf_wk_atlas
done

# Part B: 5-corpus breadth guardrails at 10t_par_fused + 1T guards.
: > "$O/ab_breadth.jsonl"
for b in "${BUILDS[@]}"; do
  for c in "${BREADTH_CORPORA[@]}"; do
    run_rotated_cell "$b" "$c" "$GEN_DIR/${c}.bz2" "breadth_${c}" "10t_par_fused" "$THREADS" "none" "$ROUNDS_BREADTH" "$O/ab_breadth.jsonl" pf_wk pf_wk_atlas
  done
done

: > "$O/ab_1t.jsonl"
for b in "${BUILDS[@]}"; do
  run_rotated_cell "$b" "wikidata-x1" "$CORPUS" "1t_oneshot" "1t_oneshot" 1 "0" "$ROUNDS_1T" "$O/ab_1t.jsonl" pf_wk pf_wk_atlas
  run_rotated_cell "$b" "text" "$GEN_DIR/text.bz2" "text_1t" "1t_oneshot" 1 "0" "$ROUNDS_1T" "$O/ab_1t.jsonl" pf_wk pf_wk_atlas
done

# Part C: Whole-process perf stat counters (10t_par_fused on wikidata-x4 + read_only control).
# 2 fixed (cycles, instructions) + 3 programmable (branches, branch-misses, LLC-load-misses)
# = unmultiplexed on Comet Lake (4 GP counters/thread).
mkdir -p "$O/perf_stat"
if command -v perf >/dev/null 2>&1; then
  for b in "${BUILDS[@]}"; do
    for arm in "${ARMS[@]}"; do
      bin="$B/bins/asb-${b}-${arm}"
      csv10="$O/perf_stat/${b}__10t_par_fused__${arm}.csv"
      : > "$csv10"
      for (( r=0; r<REPS; r++ )); do
        perf stat -x, -e cycles,instructions,branches,branch-misses,LLC-load-misses \
          -- "$bin" --mode 10t_par_fused --threads "$THREADS" --file "$X4" >/dev/null 2>> "$csv10" \
          || echo "perf stat failed for ${b}:${arm} rep=$r (rc=$?)" >> "$O/perf_errors.txt"
      done
    done
    csv_ro="$O/perf_stat/${b}__read_only.csv"
    : > "$csv_ro"
    for (( r=0; r<REPS; r++ )); do
      perf stat -x, -e cycles,instructions,branches,branch-misses,LLC-load-misses \
        -- "$B/bins/asb-${b}-pf_base" --mode read_only --threads 1 --file "$X4" >/dev/null 2>> "$csv_ro" \
        || echo "perf stat failed for ${b}:read_only rep=$r (rc=$?)" >> "$O/perf_errors.txt"
    done
  done
else
  echo "perf not available" > "$O/perf_errors.txt"
fi

uptime > "$O/uptime-end.txt"

python3 "$HERE/score.py" "$O" --prediction "$HERE/prediction.json"
cat "$O/report.md"
