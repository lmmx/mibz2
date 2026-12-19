#!/usr/bin/env bash
# bench-par-fused-breadth-i9 (investigation decoder-composition--par-fused-10t,
# docs/team/PERFORMANCE-POLICY.md): paired i9 breadth comparison of par_fused_into and
# par_fused_inmem (--features par-fused) against shipped stream_default and inmem_default across
# text, runs, pattern, Wikidata x1, and Wikidata x4 at 1c_1t, 2c_2t, 4c_4t, all_4t, 6c_6t,
# all_8t, all_10t in default and jcc32 builds, with RSS, exact SHA-256, and malformed-input
# error parity.
# Follows frontier/OPERATIONS.md: one new timestamped dir under target/par-fused-breadth-i9/,
# nothing in $HOME, console logger restored before wait and bench/bundle.sh.
set -euo pipefail

ROUNDS=${ROUNDS:-12}
BUILDS=(default jcc32)
AB_ARMS=(stream_default inmem_default par_fused_into par_fused_inmem)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/composition-probes/par-fused-breadth
BASE_SHA=1bc7994bbf8d980a720881b25e911754998373e9
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"

CORPUS_DIR=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora
TEXT_FILE=$CORPUS_DIR/text.bz2
RUNS_FILE=$CORPUS_DIR/runs.bz2
PATTERN_FILE=$CORPUS_DIR/pattern.bz2
WIKI_FILE=$ROOT/corpora/wikidata.bz2

TEXT_SHA=ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed
RUNS_SHA=24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec
PATTERN_SHA=bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3
WIKI_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e

W="$ROOT/target/par-fused-breadth-i9"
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
echo "bench-par-fused-breadth-i9 at $HEAD_SHA (base=$BASE_SHA ROUNDS=$ROUNDS)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
echo "$HEAD_SHA" > "$O/commit.txt"
echo "$BASE_SHA" > "$O/base-pin.txt"

git cat-file -e "$BASE_SHA^{commit}" 2>/dev/null || git fetch -q origin master || true
git cat-file -e "$BASE_SHA^{commit}" || void "pinned base commit $BASE_SHA is not in this clone"

rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"

# Verify pinned small corpora.
check_sha() {
  local f=$1 exp=$2
  [ -f "$f" ] || void "missing corpus $f"
  local got
  got=$(sha256sum < "$f" | cut -d' ' -f1)
  [ "$got" = "$exp" ] || void "SHA-256 mismatch for $f: got $got want $exp"
}
check_sha "$TEXT_FILE" "$TEXT_SHA"
check_sha "$RUNS_FILE" "$RUNS_SHA"
check_sha "$PATTERN_FILE" "$PATTERN_SHA"

# Build or verify Wikidata x1 and Wikidata x4 (joined once outside timing).
if [ ! -f "$WIKI_FILE" ] || [ "$(sha256sum < "$WIKI_FILE" | cut -d' ' -f1)" != "$WIKI_SHA" ]; then
  wdir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if ! ls "$wdir"/*.bin >/dev/null 2>&1; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$wdir" | tar -x || true
  fi
  cargo build -q --release --example windows && mkdir -p "$ROOT/corpora" \
    && python3 bench/wikidata.py build bench/wikidata.json "$wdir" target/release/examples/windows "$WIKI_FILE" \
    > "$O/corpus-build.txt" 2>&1 || true
fi
check_sha "$WIKI_FILE" "$WIKI_SHA"

X4_FILE="$B/wikidata-x4.bz2"
cat "$WIKI_FILE" "$WIKI_FILE" "$WIKI_FILE" "$WIKI_FILE" > "$X4_FILE"
check_sha "$X4_FILE" "$X4_SHA"

{
  printf '%s  text.bz2\n' "$TEXT_SHA"
  printf '%s  runs.bz2\n' "$RUNS_SHA"
  printf '%s  pattern.bz2\n' "$PATTERN_SHA"
  printf '%s  corpora/wikidata.bz2\n' "$WIKI_SHA"
  printf '%s  wikidata-x4.bz2\n' "$X4_SHA"
} | tee "$O/corpus.sha256"

# Machine provenance (descriptive only).
lscpu > "$O/lscpu.txt" 2>&1 || true
lscpu -e > "$O/lscpu-e.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
uptime > "$O/uptime-start.txt"

# Discover one logical CPU per distinct physical core dynamically from lscpu -e (zero CPU-model checks).
mapfile -t PHYS_CPUS < <(python3 - <<'EOF'
import subprocess
out = subprocess.check_output(["lscpu", "-p=CPU,CORE"], text=True)
seen = set()
cpus = []
for line in out.splitlines():
    if not line or line.startswith("#"):
        continue
    cpu, core = line.split(",")[:2]
    if core not in seen:
        seen.add(core)
        cpus.append(cpu)
for c in cpus:
    print(c)
EOF
)
echo "Physical core first-CPUs (${#PHYS_CPUS[@]}): ${PHYS_CPUS[*]}" | tee "$O/physical-cores.txt"
[ "${#PHYS_CPUS[@]}" -ge 6 ] || void "expected at least 6 physical cores for 4c/6c breadth grid, found ${#PHYS_CPUS[@]}"

mask_for_cores() {
  local n=$1
  local IFS=,
  echo "${PHYS_CPUS[*]:0:$n}"
}

# Placements: label|threads|taskset_mask (empty mask = unpinned)
ALL_PLACEMENTS=(
  "1c_1t|1|$(mask_for_cores 1)"
  "2c_2t|2|$(mask_for_cores 2)"
  "4c_4t|4|$(mask_for_cores 4)"
  "all_4t|4|"
  "6c_6t|6|$(mask_for_cores 6)"
  "all_8t|8|"
  "all_10t|10|"
)
X4_PLACEMENTS=(
  "4c_4t|4|$(mask_for_cores 4)"
  "all_4t|4|"
  "6c_6t|6|$(mask_for_cores 6)"
  "all_8t|8|"
  "all_10t|10|"
)

# Build unmodified master (`wt-base`, default features) and candidate (`wt-cand`, --features par-fused)
# in both default and jcc32 builds.
git worktree add -q --detach "$B/wt-base" "$BASE_SHA"
cp "$HERE/harness/par_fused_breadth_bench.rs" "$B/wt-base/examples/par_fused_breadth_bench.rs"

git worktree add -q --detach "$B/wt-cand" "$HEAD_SHA"
cp "$HERE/harness/par_fused_breadth_bench.rs" "$B/wt-cand/examples/par_fused_breadth_bench.rs"

build() { # DIR BUILD TARGET_DIR CARGO-ARGS...
  local dir=$1 b=$2 td=$3; shift 3
  if [ "$b" = jcc32 ]; then
    (cd "$dir" && CARGO_TARGET_DIR="$td" RUSTFLAGS="$ALIGN" cargo build -q --release "$@")
  else
    (cd "$dir" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" cargo build -q --release "$@")
  fi
}

declare -A BASE_BIN CAND_BIN
for b in "${BUILDS[@]}"; do
  build "$B/wt-base" "$b" "$B/cargo-base-$b" --example par_fused_breadth_bench
  BASE_BIN[$b]="$B/cargo-base-$b/release/examples/par_fused_breadth_bench"
  build "$B/wt-cand" "$b" "$B/cargo-cand-$b" --features par-fused --example par_fused_breadth_bench
  CAND_BIN[$b]="$B/cargo-cand-$b/release/examples/par_fused_breadth_bench"
done
sha256sum "${BASE_BIN[@]}" "${CAND_BIN[@]}" | sed "s#$B/##" | tee "$O/binaries.sha256"

# Part 0: Malformed-input error parity suite on both default and jcc32 candidate binaries
# across text, runs, pattern, and wikidata at threads 1, 2, 4, 6, 8, 10.
: > "$O/malformed_parity.jsonl"
MAL_FILES="$TEXT_FILE,$RUNS_FILE,$PATTERN_FILE,$WIKI_FILE"
for b in "${BUILDS[@]}"; do
  echo "=== Part 0: Malformed-input parity suite build=$b ==="
  mraw=$("${CAND_BIN[$b]}" --malformed-suite --files "$MAL_FILES" --threads 1,2,4,6,8,10)
  python3 -c 'import json,sys; d=json.loads(sys.argv[1]); d["build"]=sys.argv[2]; print(json.dumps(d))' \
    "$mraw" "$b" | tee -a "$O/malformed_parity.jsonl"
done

bin_for_arm() { # BUILD ARM
  local b=$1 arm=$2
  case "$arm" in
    stream_default|inmem_default) echo "${BASE_BIN[$b]}" ;;
    par_fused_into|par_fused_inmem) echo "${CAND_BIN[$b]}" ;;
    *) void "unknown arm $arm" ;;
  esac
}

run_pinned() { # MASK CMD...
  local mask=$1; shift
  if [ -n "$mask" ]; then
    taskset -c "$mask" "$@"
  else
    "$@"
  fi
}

declare -A CORPUS_PATH CORPUS_BYTES CORPUS_REF_SHA
CORPUS_PATH[text]=$TEXT_FILE
CORPUS_PATH[runs]=$RUNS_FILE
CORPUS_PATH[pattern]=$PATTERN_FILE
CORPUS_PATH[wikidata]=$WIKI_FILE
CORPUS_PATH[wikidata_x4]=$X4_FILE
CORPORA=(text runs pattern wikidata wikidata_x4)

# Part 1: Exact output SHA-256 pre-check across every corpus, build, placement, and arm.
: > "$O/decoded-ref.sha256"
for c in "${CORPORA[@]}"; do
  f=${CORPUS_PATH[$c]}
  ref_json=$("${BASE_BIN[default]}" --mode stream_default --threads 4 --file "$f" --verify-sha)
  ref_sha=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["sha256"])' "$ref_json")
  ref_bytes=$(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["out_bytes"])' "$ref_json")
  CORPUS_REF_SHA[$c]=$ref_sha
  CORPUS_BYTES[$c]=$ref_bytes
  printf '%s  %s (%s bytes)\n' "$ref_sha" "$c" "$ref_bytes" | tee -a "$O/decoded-ref.sha256"
done

echo "=== Part 1: Exactness check across all builds, corpora, placements, and arms ==="
for b in "${BUILDS[@]}"; do
  for c in "${CORPORA[@]}"; do
    f=${CORPUS_PATH[$c]}
    exp_b=${CORPUS_BYTES[$c]}
    exp_s=${CORPUS_REF_SHA[$c]}
    if [ "$c" = wikidata_x4 ]; then
      pls=("${X4_PLACEMENTS[@]}")
    else
      pls=("${ALL_PLACEMENTS[@]}")
    fi
    for spec in "${pls[@]}"; do
      IFS='|' read -r pl threads mask <<< "$spec"
      for arm in "${AB_ARMS[@]}"; do
        bin=$(bin_for_arm "$b" "$arm")
        run_pinned "$mask" "$bin" --mode "$arm" --threads "$threads" --file "$f" \
          --verify-sha --expect-bytes "$exp_b" --expect-sha "$exp_s" >/dev/null
      done
    done
  done
  echo "exactness build=$b: ALL PASS"
done

# Part 2: Paired interleaved Williams-rotated A/B across all cells (1 warmup + ROUNDS measured).
: > "$O/ab.jsonl"
n_arms=${#AB_ARMS[@]}
for b in "${BUILDS[@]}"; do
  echo "=== Part 2: Paired breadth A/B build=$b rounds=$ROUNDS ==="
  for c in "${CORPORA[@]}"; do
    f=${CORPUS_PATH[$c]}
    exp_b=${CORPUS_BYTES[$c]}
    if [ "$c" = wikidata_x4 ]; then
      pls=("${X4_PLACEMENTS[@]}")
    else
      pls=("${ALL_PLACEMENTS[@]}")
    fi
    for spec in "${pls[@]}"; do
      IFS='|' read -r pl threads mask <<< "$spec"
      # 1 untimed warmup round
      for arm in "${AB_ARMS[@]}"; do
        bin=$(bin_for_arm "$b" "$arm")
        run_pinned "$mask" "$bin" --mode "$arm" --threads "$threads" --file "$f" \
          --expect-bytes "$exp_b" >/dev/null
      done
      # ROUNDS paired interleaved rounds
      for (( rd=0; rd<ROUNDS; rd++ )); do
        for (( k=0; k<n_arms; k++ )); do
          if (( rd % 2 == 0 )); then
            idx=$(( (rd + k) % n_arms ))
          else
            idx=$(( (rd + n_arms - 1 - k) % n_arms ))
          fi
          arm=${AB_ARMS[$idx]}
          bin=$(bin_for_arm "$b" "$arm")
          raw=$(run_pinned "$mask" "$bin" --mode "$arm" --threads "$threads" --file "$f" \
            --expect-bytes "$exp_b")
          python3 -c 'import json,sys; d=json.loads(sys.argv[1]); d["build"]=sys.argv[2]; d["corpus"]=sys.argv[3]; d["placement"]=sys.argv[4]; d["round"]=int(sys.argv[5]); d["order_pos"]=int(sys.argv[6]); print(json.dumps(d))' \
            "$raw" "$b" "$c" "$pl" "$rd" "$k" >> "$O/ab.jsonl"
        done
      done
    done
  done
done

uptime > "$O/uptime-end.txt"

# Part 3: Score under frozen PERFORMANCE-POLICY.md rules.
python3 "$HERE/score_breadth.py" "$O"
cat "$O/report.md"
