#!/usr/bin/env bash
# bench-factorial-sstar-guardrail-followup-i9: High-precision paired i9 follow-up for
# runs_10t (file_mult=8, inner_reps=32 -> ~64 ms/sample) and pattern_10t (file_mult=8,
# inner_reps=4 -> ~105 ms/sample) across 30 paired AB/BA rounds in default and jcc32 builds,
# with Standing Rule #3820 asm_check.py and unmultiplexed Comet Lake perf stat (instructions
# and branch-misses alignment check) on BOTH cells and BOTH builds.
#
# Separate from bench-factorial-sstar-confirm-i9 (whose frozen HOLD verdict remains untouched).
# Scratch-built with --locked; ~2-3 min total (expect=10m).
set -euo pipefail

ROUNDS=${ROUNDS:-30}
BUILDS=(default jcc32)
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/composition-probes/factorial-stack-composition/guardrail_followup
ASM_CHECK=$ROOT/research/composition-probes/factorial-stack-composition/asm_check.py
RUNNER_SRC=$HERE/runner.rs
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
BASE_FEATS="par-fused,worker-kernel-stack"
CAND_FEATS="par-fused,worker-kernel-stack,retained-ranks,atlas-elim-bm8,atlas-settle-v6,atlas-magic-avx2"

RUNS=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2
PATTERN=$ROOT/research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2
ONEBYTE=$ROOT/research/composition-probes/middle-workers-open/onebyte.bz2
MALFORMED_DIR=$ROOT/research/composition-probes/fused-adaptive-open-stack/data/malformed

# Two unmultiplexed groups for Comet Lake (4 programmable GP counters/thread; cycles & instructions are fixed).
PERF_GROUP_1="cycles,instructions,branch-misses,L1-dcache-load-misses,l2_rqsts.miss"
PERF_GROUP_2="cycles,instructions,l2_rqsts.references,LLC-load-misses"

W="$ROOT/target/factorial-sstar-guardrail-followup-i9"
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
echo "bench-factorial-sstar-guardrail-followup-i9 at $HEAD_SHA (ROUNDS=$ROUNDS)"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
echo "$HEAD_SHA" > "$O/commit.txt"
cp "$HERE/prediction.json" "$O/prediction.json"

rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"

for f in "$RUNS" "$PATTERN" "$ONEBYTE"; do
  [ -f "$f" ] || void "missing corpus $f"
done

lscpu > "$O/lscpu.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
uptime > "$O/uptime-start.txt"

# Stage clean source tree in scratch so Cargo.lock and checkout stay untouched.
TREE="$B/src"
mkdir -p "$TREE/src/bin"
git archive HEAD Cargo.toml Cargo.lock README.md rust-toolchain.toml src benches tests examples | tar -x -C "$TREE"
cp "$RUNNER_SRC" "$TREE/src/bin/guardrail_followup_e2e.rs"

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
        cargo build --quiet --release --locked --features "$feats" --bin guardrail_followup_e2e
    )
    bin_out="$B/bin-${build}-${arm}"
    cp "$tdir/release/guardrail_followup_e2e" "$bin_out"
    if ! python3 "$ASM_CHECK" "$bin_out" "$build" "$asm_flags" --require-h2 > "$O/asm-${build}-${arm}.json"; then
      echo "FAIL ${build}:${arm} flags=[${asm_flags}]" >> "$O/asm_check.txt"
      void "Standing Rule #3820 asm_check failed for ${build}-${arm}"
    fi
    echo "OK ${build}:${arm} flags=[${asm_flags}]" >> "$O/asm_check.txt"
  done
done

# Pre-timing exactness (runs x8, pattern x8, onebyte at 1T & 10T) and malformed parity
: > "$O/exactness.txt"
for build in "${BUILDS[@]}"; do
  for spec in "runs_x8:$RUNS:8" "pattern_x8:$PATTERN:8" "onebyte:$ONEBYTE:1"; do
    IFS=: read -r cname cfile fmult <<< "$spec"
    for t in 1 10; do
      out_b=$("$B/bin-${build}-base" --check "$t" "$cfile" "$fmult")
      out_c=$("$B/bin-${build}-cand" --check "$t" "$cfile" "$fmult")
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

# High-precision paired AB/BA timing (cell:threads:file:file_mult:inner_reps)
: > "$O/timings.jsonl"
CELLS=(
  "runs_10t:10:$RUNS:8:32"
  "pattern_10t:10:$PATTERN:8:4"
)

for build in "${BUILDS[@]}"; do
  for spec in "${CELLS[@]}"; do
    IFS=: read -r cell threads cfile fmult ireps <<< "$spec"
    for r in $(seq 1 "$ROUNDS"); do
      if (( r % 2 == 1 )); then
        jb=$("$B/bin-${build}-base" --bench "$threads" "$cfile" "$fmult" "$ireps")
        jc=$("$B/bin-${build}-cand" --bench "$threads" "$cfile" "$fmult" "$ireps")
      else
        jc=$("$B/bin-${build}-cand" --bench "$threads" "$cfile" "$fmult" "$ireps")
        jb=$("$B/bin-${build}-base" --bench "$threads" "$cfile" "$fmult" "$ireps")
      fi
      printf '{"build":"%s","cell":"%s","round":%d,"base":%s,"cand":%s}\n' \
        "$build" "$cell" "$r" "$jb" "$jc" >> "$O/timings.jsonl"
    done
  done
done

# Unmultiplexed Comet Lake perf stat on BOTH cells and BOTH builds (matching x8 streams)
python3 - "$B" "$O" "$RUNS" "$PATTERN" "$PERF_GROUP_1" "$PERF_GROUP_2" <<'PY'
import json, subprocess, sys
from pathlib import Path

B = Path(sys.argv[1])
O = Path(sys.argv[2])
runs_path = sys.argv[3]
pattern_path = sys.argv[4]
groups = [sys.argv[5], sys.argv[6]]

specs = [
    ("runs_10t", "10", runs_path, "8", "200"),
    ("pattern_10t", "10", pattern_path, "8", "40"),
]

def run_perf_group(exe: Path, events: str, threads: str, cpath: str, fmult: str, sreps: str) -> dict[str, tuple[float, float | None]]:
    cmd = ["perf", "stat", "-x,", "-e", events, "--", str(exe), "--stat", threads, cpath, fmult, sreps]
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

def run_perf(exe: Path, threads: str, cpath: str, fmult: str, sreps: str) -> dict[str, tuple[float, float | None]]:
    merged: dict[str, tuple[float, float | None]] = {}
    for g in groups:
        for k, v in run_perf_group(exe, g, threads, cpath, fmult, sreps).items():
            if k not in merged:
                merged[k] = v
    return merged

perf_all = {}
for build in ("default", "jcc32"):
    for cell, threads, cpath, fmult, sreps in specs:
        b_res = run_perf(B / f"bin-{build}-base", threads, cpath, fmult, sreps)
        c_res = run_perf(B / f"bin-{build}-cand", threads, cpath, fmult, sreps)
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
        perf_all[f"{build}:{cell}"] = merged

(O / "perf_stat.json").write_text(json.dumps(perf_all, indent=2) + "\n")
PY

uptime > "$O/uptime-end.txt"
python3 "$HERE/score.py" "$O" "$HERE/prediction.json" | tee "$O/score.txt"
verdict=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["verdict"])' "$O/score.json")
echo "$verdict" > "$O/outcome.txt"
