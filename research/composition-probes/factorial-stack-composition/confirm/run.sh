#!/usr/bin/env bash
# bench-factorial-sstar-confirm-i9: Frozen paired i9 A/B confirmation comparing
#   base (arm00_BASE) = par-fused,worker-kernel-stack
#   cand (arm15_RBSM) = par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2
# across Wikidata x4 10T, Wikidata x1 1T, and ALL 5 breadth guardrails (text, runs, pattern,
# records, random at 10T and 1T) in both default and jcc32 builds, WITH Standing Rule #3820
# asm_check.py parity and two unmultiplexed Comet Lake perf stat groups.
#
# Exact registered cells and repetitions (matching bench-retained-rank-stack-i9):
#   ROUNDS=12, STAT_REPS=10, no modified repetitions or added cells.
# Scratch-built with --locked (uses root Cargo.lock; zero dirty checkout).
set -euo pipefail

ROUNDS=${ROUNDS:-12}
STAT_REPS=${STAT_REPS:-10}
BUILDS=(default jcc32)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/composition-probes/factorial-stack-composition/confirm
ASM_CHECK=$ROOT/research/composition-probes/factorial-stack-composition/asm_check.py
RUNNER_SRC=$ROOT/research/retained-rank-stack/runner.rs
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
BASE_FEATS="par-fused,worker-kernel-stack"
CAND_FEATS="par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2"

TEXT=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
RUNS=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2
PATTERN=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2
RECORDS=$ROOT/research/pooled-division/corpora/records.bz2
RANDOM_C=$ROOT/research/pooled-division/corpora/random.bz2
ONEBYTE=$ROOT/research/composition-probes/middle-workers-open/onebyte.bz2
MALFORMED_DIR=$ROOT/research/composition-probes/fused-adaptive-open-stack/data/malformed

# Two unmultiplexed groups for Comet Lake (4 programmable GP counters/thread; cycles & instructions are fixed).
PERF_GROUP_1="cycles,instructions,branch-misses,L1-dcache-load-misses,l2_rqsts.miss"
PERF_GROUP_2="cycles,instructions,l2_rqsts.references,LLC-load-misses"

W="$ROOT/target/factorial-sstar-confirm-i9"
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
echo "bench-factorial-sstar-confirm-i9 at $HEAD_SHA (ROUNDS=$ROUNDS STAT_REPS=$STAT_REPS)"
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
c_sha=$(sha256sum < "$CORPUS" | cut -d' ' -f1)
[ "$c_sha" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"

X4="$B/wikidata-x4.bz2"
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$X4"
x4_sha=$(sha256sum < "$X4" | cut -d' ' -f1)
[ "$x4_sha" = "$X4_SHA" ] || void "wikidata-x4.bz2 SHA-256 mismatch"
{
  printf '%s  corpora/wikidata.bz2\n' "$c_sha"
  printf '%s  wikidata-x4.bz2\n' "$x4_sha"
} > "$O/corpus.sha256"
cat "$O/corpus.sha256"

lscpu > "$O/lscpu.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
uptime > "$O/uptime-start.txt"

# Stage clean source tree in scratch so Cargo.lock and checkout stay untouched.
TREE="$B/src"
mkdir -p "$TREE/src/bin"
git archive HEAD Cargo.toml Cargo.lock README.md rust-toolchain.toml src benches tests examples | tar -x -C "$TREE"
cp "$RUNNER_SRC" "$TREE/src/bin/sstar_confirm_e2e.rs"

: > "$O/asm_check.txt"
for build in "${BUILDS[@]}"; do
  for arm in base cand; do
    tdir="$B/target-${build}"
    flags=""
    [ "$build" = "jcc32" ] && flags="$ALIGN"
    feats="$BASE_FEATS"
    asm_flags=""
    if [ "$arm" = "cand" ]; then
      feats="$CAND_FEATS"
      asm_flags="R,B,S,M"
    fi
    (
      cd "$TREE"
      CARGO_TARGET_DIR="$tdir" RUSTFLAGS="$flags" \
        cargo build --quiet --release --locked --features "$feats" --bin sstar_confirm_e2e
    )
    bin_out="$B/bin-${build}-${arm}"
    cp "$tdir/release/sstar_confirm_e2e" "$bin_out"
    if ! python3 "$ASM_CHECK" "$bin_out" "$build" "$asm_flags" --require-h2 > "$O/asm-${build}-${arm}.json"; then
      echo "FAIL ${build}:${arm} flags=[${asm_flags}]" >> "$O/asm_check.txt"
      void "Standing Rule #3820 asm_check failed for ${build}-${arm}"
    fi
    echo "OK ${build}:${arm} flags=[${asm_flags}]" >> "$O/asm_check.txt"
  done
done

# Pre-timing exactness (all 6 corpora + onebyte at 1T and 10T) and malformed parity
: > "$O/exactness.txt"
for build in "${BUILDS[@]}"; do
  for pair in "wikidata_x4:$X4" "text:$TEXT" "runs:$RUNS" "pattern:$PATTERN" "records:$RECORDS" "random:$RANDOM_C" "onebyte:$ONEBYTE"; do
    cname="${pair%%:*}"
    cfile="${pair#*:}"
    for t in 1 10; do
      out_b=$("$B/bin-${build}-base" --check "$t" "$cfile")
      out_c=$("$B/bin-${build}-cand" --check "$t" "$cfile")
      if [ "$out_b" != "$out_c" ]; then
        echo "MISMATCH ${build}:${cname}_${t}t base=[$out_b] cand=[$out_c]" | tee -a "$O/exactness.txt"
        void "exactness mismatch on ${build}:${cname}_${t}t"
      fi
      echo "OK ${build}:${cname}_${t}t $out_c" >> "$O/exactness.txt"
    done
  done
  mal_count=0
  for mf in "$MALFORMED_DIR"/*.bz2; do
    [ -e "$mf" ] || continue
    mal_count=$((mal_count + 1))
    mname=$(basename "$mf")
    for t in 1 10; do
      mb=$("$B/bin-${build}-base" --malformed "$t" "$mf")
      mc=$("$B/bin-${build}-cand" --malformed "$t" "$mf")
      if [ "$mb" != "$mc" ]; then
        echo "MISMATCH malformed:${build}:${mname}_${t}t base=[$mb] cand=[$mc]" | tee -a "$O/exactness.txt"
        void "malformed mismatch on ${build}:${mname}_${t}t"
      fi
      echo "OK malformed:${build}:${mname}_${t}t $mc" >> "$O/exactness.txt"
    done
  done
  [ "$mal_count" -gt 0 ] || void "no malformed corpus files in $MALFORMED_DIR"
done

# Paired AB/BA timing across Wikidata + all 5 breadth guardrails (1T and 10T)
: > "$O/timings.jsonl"
CELLS=(
  "wikidata_x4_10t:10:$X4:1"
  "wikidata_x1_1t:1:$CORPUS:1"
  "text_10t:10:$TEXT:8"
  "text_1t:1:$TEXT:8"
  "runs_10t:10:$RUNS:8"
  "runs_1t:1:$RUNS:8"
  "pattern_10t:10:$PATTERN:8"
  "pattern_1t:1:$PATTERN:8"
  "records_10t:10:$RECORDS:4"
  "records_1t:1:$RECORDS:4"
  "random_10t:10:$RANDOM_C:4"
  "random_1t:1:$RANDOM_C:4"
)

for build in "${BUILDS[@]}"; do
  for spec in "${CELLS[@]}"; do
    IFS=: read -r cell threads cfile reps <<< "$spec"
    for r in $(seq 1 "$ROUNDS"); do
      if (( r % 2 == 1 )); then
        jb=$("$B/bin-${build}-base" --bench "$threads" "$cfile" "$reps")
        jc=$("$B/bin-${build}-cand" --bench "$threads" "$cfile" "$reps")
      else
        jc=$("$B/bin-${build}-cand" --bench "$threads" "$cfile" "$reps")
        jb=$("$B/bin-${build}-base" --bench "$threads" "$cfile" "$reps")
      fi
      printf '{"build":"%s","cell":"%s","round":%d,"base":%s,"cand":%s}\n' \
        "$build" "$cell" "$r" "$jb" "$jc" >> "$O/timings.jsonl"
    done
  done
done

# perf stat counter collection on wikidata_x4 (10T) for both builds (two unmultiplexed groups)
python3 - "$B" "$O" "$X4" "$PERF_GROUP_1" "$PERF_GROUP_2" "$STAT_REPS" <<'PY'
import json, subprocess, sys
from pathlib import Path

B = Path(sys.argv[1])
O = Path(sys.argv[2])
X4 = sys.argv[3]
groups = [sys.argv[4], sys.argv[5]]
reps = sys.argv[6]

def run_perf_group(exe: Path, events: str) -> dict[str, tuple[float, float | None]]:
    cmd = ["perf", "stat", "-x,", "-e", events, "--", str(exe), "--stat", "10", X4, reps]
    p = subprocess.run(cmd, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if p.returncode != 0:
        return {}
    out: dict[str, tuple[float, float | None]] = {}
    for ln in p.stderr.splitlines():
        parts = ln.split(",")
        if len(parts) < 3:
            continue
        val, _unit, name = parts[0].strip(), parts[1].strip(), parts[2].strip()
        if not val or val.startswith("<") or not name:
            continue
        pct: float | None = None
        if len(parts) >= 5 and parts[4].strip():
            try:
                pct = float(parts[4].strip())
            except ValueError:
                pct = 0.0
        try:
            out[name] = (float(val), pct)
        except ValueError:
            pass
    return out

def run_perf(exe: Path) -> dict[str, tuple[float, float | None]]:
    merged: dict[str, tuple[float, float | None]] = {}
    for g in groups:
        for k, v in run_perf_group(exe, g).items():
            # Keep group 1's cycles/instructions so fixed counters share the primary event window.
            if k not in merged:
                merged[k] = v
    return merged

perf_all = {}
for build in ("default", "jcc32"):
    b_res = run_perf(B / f"bin-{build}-base")
    c_res = run_perf(B / f"bin-{build}-cand")
    merged = {}
    for k in sorted(set(b_res) & set(c_res)):
        bv, bp = b_res[k]
        cv, cp = c_res[k]
        entry: dict[str, float | None] = {"base": bv, "cand": cv}
        if bp is not None:
            entry["base_pct_enabled"] = bp
        if cp is not None:
            entry["cand_pct_enabled"] = cp
        merged[k] = entry
    perf_all[f"{build}:wikidata_x4_10t"] = merged

(O / "perf_stat.json").write_text(json.dumps(perf_all, indent=2) + "\n")
PY

uptime > "$O/uptime-end.txt"
python3 "$HERE/score.py" "$O" "$HERE/prediction.json" | tee "$O/score.txt"
verdict=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["verdict"])' "$O/score.json")
echo "$verdict" > "$O/outcome.txt"
