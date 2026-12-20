#!/usr/bin/env bash
# bench-retained-rank-stack-x4-default-i9: Targeted default-build Wikidata x4 10T rerun
# to tighten the confidence interval from bench-retained-rank-stack-i9
# (default:wikidata_x4_10t was gmean 1.00967, 95% CI [0.96313, 1.05845], median 102.63 -> 101.15 ms):
#   base = par-fused,worker-kernel-stack
#   cand = par-fused,worker-kernel-stack,retained-ranks
#
# Scratch-built with --locked (zero dirty checkout).
# Includes Standing Rule #4 machine-code parity check (asm_check.txt), exactness on wikidata_x4,
# 40 paired AB/BA rounds (~40 s timing), and two unmultiplexed Comet Lake perf stat groups.
# Sized realistically (~3 min on i9-10900K, expect=10m, well under batch_seconds=900).
set -euo pipefail

ROUNDS=${ROUNDS:-40}
STAT_REPS=${STAT_REPS:-10}
export RUSTUP_TOOLCHAIN=1.99.1

ROOT=$PWD
HERE=$ROOT/research/retained-rank-stack/i9
RUNNER_SRC=$ROOT/research/retained-rank-stack/runner.rs
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
X4_SHA=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e

# Two unmultiplexed groups for Comet Lake (4 programmable GP counters/thread; cycles & instructions are fixed).
PERF_GROUP_1="cycles,instructions,branch-misses,L1-dcache-load-misses,l2_rqsts.miss"
PERF_GROUP_2="cycles,instructions,l2_rqsts.references,LLC-load-misses"

W="$ROOT/target/retained-rank-stack-x4-default-i9"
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
echo "bench-retained-rank-stack-x4-default-i9 at $HEAD_SHA (ROUNDS=$ROUNDS STAT_REPS=$STAT_REPS)"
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
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"

X4="$B/wikidata-x4.bz2"
cat "$CORPUS" "$CORPUS" "$CORPUS" "$CORPUS" > "$X4"
[ "$(sha256sum < "$X4" | cut -d' ' -f1)" = "$X4_SHA" ] || void "wikidata-x4.bz2 SHA-256 mismatch"
{
  printf '%s  corpora/wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  wikidata-x4.bz2\n' "$(sha256sum < "$X4" | cut -d' ' -f1)"
} | tee "$O/corpus.sha256"

lscpu > "$O/lscpu.txt" 2>&1 || true
grep Cpus_allowed_list /proc/self/status > "$O/cpus-allowed.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
uptime > "$O/uptime-start.txt"

# Stage clean source tree in scratch so Cargo.lock and checkout stay untouched.
TREE="$B/src"
mkdir -p "$TREE/src/bin"
git archive HEAD Cargo.toml Cargo.lock README.md rust-toolchain.toml src benches tests examples | tar -x -C "$TREE"
cp "$RUNNER_SRC" "$TREE/src/bin/retained_stack_e2e.rs"

for arm in base cand; do
  tdir="$B/target-default"
  feats="par-fused,worker-kernel-stack"
  [ "$arm" = "cand" ] && feats="par-fused,worker-kernel-stack,retained-ranks"
  (
    cd "$TREE"
    env -u RUSTFLAGS CARGO_TARGET_DIR="$tdir" \
      cargo build --quiet --release --locked --features "$feats" --bin retained_stack_e2e
  )
  cp "$tdir/release/retained_stack_e2e" "$B/bin-default-${arm}"
done
sha256sum "$B"/bin-default-* | sed "s#$B/##" | tee "$O/binaries.sha256"

# Standing Rule #4: verify matching target features and intended hot loops from machine code.
# Note: fat-LTO inlines rank_nodes_from_edges directly into induced_out_scratch_flat_with, so we
# verify its presence via the retained.rs panic-location marker in the compiled binary alongside
# objdump -d -C verification of all shared AVX2/PCLMUL/wire hot loops.
python3 - "$B/bin-default-base" "$B/bin-default-cand" <<'PY' | tee "$O/asm_check.txt"
import re, subprocess, sys
from pathlib import Path

def scan(bin_path: Path) -> dict[str, list[str]]:
    out = subprocess.check_output(["objdump", "-d", "-C", str(bin_path)], text=True, stderr=subprocess.DEVNULL)
    checks = {
        "front": re.compile(r"<.*front_avx2_u8.*>:"),
        "clmul": re.compile(r"<.*clmul_update_clean_rle1_avx2.*>:"),
        "wire": re.compile(r"<.*wire_fwd_edges_plain_avx2.*>:"),
        "ind_flat": re.compile(r"<.*induced_out_scratch_flat>:"),
        "ind_with_narrow": re.compile(r"<.*induced_out_scratch_flat_with::<.*Narrow>.*>:"),
    }
    found: dict[str, list[str]] = {}
    cur: str | None = None
    for ln in out.splitlines():
        if not ln:
            cur = None
            continue
        if ln[0] != " " and ln.endswith(">:"):
            cur = next((k for k, rx in checks.items() if rx.search(ln)), None)
            if cur is not None:
                found.setdefault(cur, [])
        elif cur is not None:
            found[cur].append(ln)
    return found

ok = True
for arm, path_s in (("base", sys.argv[1]), ("cand", sys.argv[2])):
    bp = Path(path_s)
    f = scan(bp)
    for k, pat in (("front", r"%ymm"), ("clmul", r"vpclmul"), ("wire", r"vpmaskmovd")):
        lines = f.get(k)
        if not lines or not any(re.search(pat, l) for l in lines):
            print(f"FAIL default:{arm} missing {k} matching {pat}")
            ok = False
        else:
            print(f"OK default:{arm} {k} matches {pat}")
    if not f.get("ind_flat"):
        print(f"FAIL default:{arm} missing induced_out_scratch_flat")
        ok = False
    else:
        print(f"OK default:{arm} induced_out_scratch_flat present ({len(f['ind_flat'])} lines)")
    has_with = bool(f.get("ind_with_narrow"))
    has_ret = b"src/open/endpoint/out_scratch_flat/retained.rs" in bp.read_bytes()
    if arm == "cand":
        if not has_with or not has_ret:
            print(f"FAIL default:cand ind_with_narrow={has_with} retained.rs={has_ret}")
            ok = False
        else:
            print(f"OK default:cand induced_out_scratch_flat_with::<Narrow> present ({len(f['ind_with_narrow'])} lines) retained.rs=present")
    else:
        if has_with or has_ret:
            print(f"FAIL default:base unexpectedly has ind_with_narrow={has_with} retained.rs={has_ret}")
            ok = False
        else:
            print("OK default:base ind_with_narrow=absent retained.rs=absent")
if not ok:
    raise SystemExit(1)
PY

# Pre-timing exactness on wikidata_x4 at 10T.
: > "$O/exactness.txt"
out_b=$("$B/bin-default-base" --check 10 "$X4")
out_c=$("$B/bin-default-cand" --check 10 "$X4")
if [ "$out_b" != "$out_c" ]; then
  echo "MISMATCH default:wikidata_x4_10t base=[$out_b] cand=[$out_c]" | tee -a "$O/exactness.txt"
  void "exactness mismatch on default:wikidata_x4_10t"
fi
echo "OK default:wikidata_x4_10t $out_c" >> "$O/exactness.txt"

# Paired AB/BA timing on default wikidata_x4_10t.
: > "$O/timings.jsonl"
for r in $(seq 1 "$ROUNDS"); do
  if (( r % 2 == 1 )); then
    jb=$("$B/bin-default-base" --bench 10 "$X4" 1)
    jc=$("$B/bin-default-cand" --bench 10 "$X4" 1)
  else
    jc=$("$B/bin-default-cand" --bench 10 "$X4" 1)
    jb=$("$B/bin-default-base" --bench 10 "$X4" 1)
  fi
  printf '{"build":"default","cell":"wikidata_x4_10t","round":%d,"base":%s,"cand":%s}\n' \
    "$r" "$jb" "$jc" >> "$O/timings.jsonl"
done

# perf stat counter collection on wikidata_x4 (10T) across two unmultiplexed Comet Lake groups.
python3 - "$B" "$O" "$X4" "$PERF_GROUP_1" "$PERF_GROUP_2" "$STAT_REPS" <<'PY'
import json, subprocess, sys
from pathlib import Path

B, O, X4 = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
groups, reps = [sys.argv[4], sys.argv[5]], sys.argv[6]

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
            if k not in merged:
                merged[k] = v
    return merged

b_res = run_perf(B / "bin-default-base")
c_res = run_perf(B / "bin-default-cand")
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

(O / "perf_stat.json").write_text(json.dumps({"default:wikidata_x4_10t": merged}, indent=2) + "\n")
PY

uptime > "$O/uptime-end.txt"
python3 "$HERE/score_x4_default.py" "$O" "$HERE/prediction.json" | tee "$O/score.txt"
verdict=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["verdict"])' "$O/score.json")
echo "$verdict" > "$O/outcome.txt"
