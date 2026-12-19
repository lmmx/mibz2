#!/usr/bin/env bash
# bench-v6-in-context-i9 (claim v6-in-context; owner direction 19 December 2026; rule frozen in
# research/explorations/v6-in-context/README.md before any data). Two parts, one attempt:
#  1. Diagnosis: #3718's stage counters (research/explorations/stage-counters-i9/harness) on
#     the base decoder and each `stage` arm, with induction split by stage_patch.py into
#     elim_construct (the elimination arena's construction) and elimination (the Narrow
#     elimination), 1 thread, Wikidata, default and jcc32 builds, passes from discover_pmu.py,
#     arms rotated per repetition; plus whole-process perf stat at 1T on every powered arm.
#  2. The powered paired A/B: base and the `powered` arms in one examples/ab.rs run per cell,
#     the arms' order rotated each round (ab's arm_order), Wikidata 1T pinned and 10T unpinned
#     (120 rounds), text 1T pinned and 10T unpinned (60 rounds), default and jcc32 builds.
# Arms are patches (research/explorations/v6-in-context/arms/arms.json), every touched file
# checked by its blob id. One new directory per attempt under target/v6-in-context-i9/, one
# tarball back.   just submit bench-v6-in-context-i9
# `run.sh --smoke` (2 rounds and 1 repetition, no toolchain or perf requirement) checks the
# plumbing on any machine and is never evidence.
set -euo pipefail

SMOKE=
if [ "${1:-}" = --smoke ]; then SMOKE=1; fi
if [ -z "$SMOKE" ]; then export RUSTUP_TOOLCHAIN=1.99.1; fi
WIKI_ROUNDS=120 TEXT_ROUNDS=60 STAGE_REPS=7 PERF_REPS=15
if [ -n "$SMOKE" ]; then WIKI_ROUNDS=2 TEXT_ROUNDS=2 STAGE_REPS=1 PERF_REPS=1; fi
FLAVOURS=(default jcc32)
ALIGN="-C llvm-args=-x86-branches-within-32B-boundaries"
EVENTS=(cycles instructions ld_blocks.store_forward branch-misses L1-dcache-load-misses)

ROOT=$PWD
HERE=$ROOT/research/explorations/v6-in-context
SC=$ROOT/research/explorations/stage-counters-i9
CORPUS=$ROOT/corpora/wikidata.bz2
CORPUS_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
WIKI_BYTES=209700196

W="$ROOT/target/v6-in-context-i9"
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
  bash "$ROOT/bench/bundle.sh" "$O" || rc=1
  exit "$rc"
}
trap finish EXIT

void() { echo "VOID: $*" | tee "$O/outcome.txt"; exit 1; }

PIN=$(git rev-parse HEAD)
echo "bench-v6-in-context-i9 at $PIN${SMOKE:+ (SMOKE: not evidence)}"
[ -z "$(git status --porcelain --untracked-files=no)" ] || void "the checkout has local changes"
git fetch -q origin master || true
BASE=$(git merge-base "$PIN" origin/master) || void "no merge base with origin/master"
# The decoder is the base's: this branch changes no built file (arms are patches applied below)
git diff --quiet "$BASE" "$PIN" -- src Cargo.toml Cargo.lock build.rs examples \
  || void "the pin changes built files against its merge base $BASE"
printf 'pin %s\nbase %s\n' "$PIN" "$BASE" | tee "$O/pins.txt"
cp "$HERE/arms/arms.json" "$O/arms.json"

if [ -z "$SMOKE" ]; then
  rustc -V | grep -q '^rustc 1\.99\.1 ' || void "rustc 1.99.1 is not installed"
fi
{ rustc -vV; cargo -vV; } > "$O/toolchain.txt"
lscpu > "$O/lscpu.txt" 2>&1 || true
cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor > "$O/governor.txt" 2>/dev/null || echo unknown > "$O/governor.txt"
cat /proc/sys/kernel/perf_event_paranoid > "$O/perf_event_paranoid.txt" 2>/dev/null || echo unknown > "$O/perf_event_paranoid.txt"
uptime > "$O/uptime-start.txt"

# Arms: base, then arms.json's, each a worktree at BASE with its patches, the files' blobs checked
mapfile -t ARMS < <(python3 -c 'import json,sys; [print(a["name"]) for a in json.load(open(sys.argv[1]))["arms"]]' "$O/arms.json")
mapfile -t POWERED < <(python3 -c 'import json,sys; [print(a["name"]) for a in json.load(open(sys.argv[1]))["arms"] if a["powered"]]' "$O/arms.json")
mapfile -t STAGED < <(python3 -c 'import json,sys; [print(a["name"]) for a in json.load(open(sys.argv[1]))["arms"] if a["stage"]]' "$O/arms.json")
patches() { python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); [print(p) for a in d["arms"] if a["name"]==sys.argv[2] for p in a["patches"]]' "$O/arms.json" "$1"; }
blobs() { # NAME: "FILE BLOB" per checked file, the arm's blob or the base's
  python3 -c '
import json, sys
d = json.load(open(sys.argv[1]))
arm = next((a for a in d["arms"] if a["name"] == sys.argv[2]), {"blobs": {}})
for f, b in d["files"].items():
    print(f, arm["blobs"].get(f, b))
' "$O/arms.json" "$1"
}
mkarm() { # NAME DIR: a worktree of BASE carrying arm NAME's patches, every checked file's blob verified
  local name=$1 dir=$2 p f b
  git worktree add -q --detach "$dir" "$BASE"
  if [ "$name" != base ]; then
    while read -r p; do
      git -C "$dir" apply "$HERE/arms/$p" || void "arm $name: $p does not apply at $BASE"
    done < <(patches "$name")
  fi
  while read -r f b; do
    [ "$(git -C "$dir" hash-object "$f")" = "$b" ] || void "arm $name: $f is not blob $b"
  done < <(blobs "$name")
}
build() { # DIR FLAVOUR TARGET_DIR CARGO-ARGS...
  local dir=$1 f=$2 td=$3; shift 3
  if [ "$f" = jcc32 ]; then
    (cd "$dir" && CARGO_TARGET_DIR="$td" RUSTFLAGS="$ALIGN" cargo build -q --release "$@")
  else
    (cd "$dir" && env -u RUSTFLAGS CARGO_TARGET_DIR="$td" cargo build -q --release "$@")
  fi
}
declare -A AB ST
for a in base "${POWERED[@]}"; do
  mkarm "$a" "$B/wt-ab-$a"
  for f in "${FLAVOURS[@]}"; do
    build "$B/wt-ab-$a" "$f" "$B/cargo-ab-$a-$f" --example ab --example windows
    AB[$a-$f]="$B/cargo-ab-$a-$f/release/examples/ab"
  done
done
for a in base "${STAGED[@]}"; do
  mkarm "$a" "$B/wt-st-$a"
  python3 "$SC/harness/patch.py" "$B/wt-st-$a"
  python3 "$HERE/i9/stage_patch.py" "$B/wt-st-$a"
  for f in "${FLAVOURS[@]}"; do
    build "$B/wt-st-$a" "$f" "$B/cargo-st-$a-$f" --features stage-counters --example stage_counters
    ST[$a-$f]="$B/cargo-st-$a-$f/release/examples/stage_counters"
  done
done
for k in "${!AB[@]}"; do printf '%s  ab-%s\n' "$(sha256sum < "${AB[$k]}" | cut -d' ' -f1)" "$k"; done | sort -k2 > "$O/binaries.sha256"
for k in "${!ST[@]}"; do printf '%s  stage-%s\n' "$(sha256sum < "${ST[$k]}" | cut -d' ' -f1)" "$k"; done | sort -k2 >> "$O/binaries.sha256"
cat "$O/binaries.sha256"
# Code placement of the hot functions (diagnosis: the VM showed T5's spelling gain depends on
# where its kernel lands, so an apparent interaction can be layout, not mechanism)
for k in $(printf '%s\n' "${!AB[@]}" | sort); do
  nm -S --demangle "${AB[$k]}" 2>/dev/null | sed "s|^|ab-$k |" || true
done | python3 -c '
import re, sys
print("binary\tfunction\taddress\tmod64\tsize")
hot = re.compile(r"spell_inline_long_avx2|spell_direct_settle|spell_direct_no_settle|spell_evac_u16|eliminate_narrow|induced_out_scratch_flat_with")
for line in sys.stdin:
    f = line.split(None, 4)
    if len(f) == 5 and hot.search(f[4]):
        print("\t".join([f[0], f[4].strip(), f[1], str(int(f[1], 16) % 64), f[2]]))
' > "$O/layout.tsv" || echo "warn: no layout record"
for f in "${FLAVOURS[@]}"; do
  for a in "${POWERED[@]}"; do
    cmp -s "${AB[base-$f]}" "${AB[$a-$f]}" && void "base and $a $f binaries are identical"
  done
done

# Corpora: the pinned Wikidata corpus (built from the bench-data windows if absent) and text
if [ ! -f "$CORPUS" ] || [ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" != "$CORPUS_SHA" ]; then
  wdir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if ! ls "$wdir"/*.bin >/dev/null 2>&1; then
    git fetch -q origin bench-data:refs/remotes/origin/bench-data && git archive origin/bench-data "$wdir" | tar -x || true
  fi
  mkdir -p "$ROOT/corpora"
  python3 bench/wikidata.py build bench/wikidata.json "$ROOT/$wdir" "$B/cargo-ab-base-default/release/examples/windows" "$CORPUS" \
    > "$O/corpus-build.txt" 2>&1 || true
fi
[ "$(sha256sum < "$CORPUS" | cut -d' ' -f1)" = "$CORPUS_SHA" ] || void "corpora/wikidata.bz2 is missing or not the pinned corpus"
"${AB[base-default]}" gen "$B/gen" 16 > "$O/gen.txt"
TEXT="$B/gen/text.bz2"
[ -f "$TEXT" ] || void "ab gen made no text.bz2"
{
  printf '%s  wikidata.bz2\n' "$(sha256sum < "$CORPUS" | cut -d' ' -f1)"
  printf '%s  text.bz2\n' "$(sha256sum < "$TEXT" | cut -d' ' -f1)"
} | tee "$O/corpus.sha256"

# Exactness before any timing: every powered binary, both corpora, 1 and 10 threads, SHA-256
# of the output against libbzip2's (Python's bz2)
: > "$O/exactness.jsonl"
for name in wikidata text; do
  file=$CORPUS; [ "$name" = text ] && file=$TEXT
  ref=$(python3 -c 'import bz2,hashlib,sys; print(hashlib.sha256(bz2.decompress(open(sys.argv[1],"rb").read())).hexdigest())' "$file")
  [ "$name" = wikidata ] && WIKI_REF=$ref
  for f in "${FLAVOURS[@]}"; do
    for a in base "${POWERED[@]}"; do
      for t in 1 10; do
        rec=$(AB_SHA256=1 "${AB[$a-$f]}" child mibz2 "$t" "$file")
        python3 - "$rec" "$ref" "$name" "$a" "$f" "$t" >> "$O/exactness.jsonl" <<'PY' || void "exactness: $name $a $f ${t}T"
import json, sys
rec, ref, name, arm, f, t = sys.argv[1:]
r = json.loads(rec)
ok = r.get("err") == "" and r.get("sha256") == ref
print(json.dumps({"corpus": name, "arm": arm, "build": f, "threads": int(t), "sha256": r.get("sha256"), "ref": ref, "ok": ok}))
sys.exit(0 if ok else 1)
PY
      done
    done
  done
done
echo "exactness: $(wc -l < "$O/exactness.jsonl") decodes byte-exact against libbzip2"

# 1a. Stage counters at 1T: passes from the PMU (a `wall` pass where none is offered), arms
# rotated each repetition, one process per (arm, repetition), the output verified each time
python3 "$SC/discover_pmu.py" --json-out "$O/pmu_plan.json" --tsv-out "$B/pmu_plan.tsv"
mapfile -t PASSES < <(python3 -c '
import json, sys
plan = json.load(open(sys.argv[1]))
names = [p["name"] for p in plan.get("passes", [])]
print("\n".join(names) if names else "wall")
' "$O/pmu_plan.json")
echo "stage passes: ${PASSES[*]}"
SARMS=(base "${STAGED[@]}")
for a in "${SARMS[@]}"; do mkdir -p "$O/stage/$a/stage_counters"; cp "$O/pmu_plan.json" "$O/stage/$a/"; done
for f in "${FLAVOURS[@]}"; do
  for p in "${PASSES[@]}"; do
    for ((r = 0; r < STAGE_REPS; r++)); do
      n=${#SARMS[@]}
      for ((j = 0; j < n; j++)); do
        a=${SARMS[$(((j + r) % n))]}
        MIBZ2_STAGE_PLAN="$B/pmu_plan.tsv" MIBZ2_STAGE_PASS="$p" \
          timeout 300 taskset -c 2 "${ST[$a-$f]}" --mode 1t --file "$CORPUS" --reps 1 \
          --verify-first --expect-bytes "$WIKI_BYTES" --expect-sha "$WIKI_REF" \
          >> "$O/stage/$a/stage_counters/$f-1t-$p.jsonl" || void "stage counters: $a $f $p rep $r"
      done
    done
  done
done

# 1b. Whole-process perf stat at 1T on one CPU, the powered arms and base rotated each repetition
PARMS=(base "${POWERED[@]}")
if command -v perf >/dev/null 2>&1; then
  spec=""
  for e in "${EVENTS[@]}"; do
    if perf stat -x, -e "$e" -o /dev/null -- true >/dev/null 2>&1; then
      spec="${spec:+$spec,}$e"
    else
      echo "perf: event $e not available" | tee -a "$O/perf-missing.txt"
    fi
  done
  mkdir "$O/perf"
  for f in "${FLAVOURS[@]}"; do
    for ((r = 0; r < PERF_REPS; r++)); do
      n=${#PARMS[@]}
      for ((j = 0; j < n; j++)); do
        a=${PARMS[$(((j + r) % n))]}
        taskset -c 2 perf stat -x, -e "$spec" -o "$O/perf/$f-$a-$r.csv" -- \
          "${AB[$a-$f]}" child mibz2 1 "$CORPUS" > "$O/perf/$f-$a-$r.json" \
          || echo "warn: perf stat nonzero ($f $a r$r)"
      done
    done
  done
else
  echo "perf: not installed" | tee "$O/perf-missing.txt"
fi

# 2. The powered paired A/B: base's ab drives the other arms as ARM@EXE, the arms' order
# rotated each round and reversed every other cycle (ab's arm_order)
hold=(--hold-cpu auto --hold-max-threads 10)
for f in "${FLAVOURS[@]}"; do
  DRIVER=${AB[base-$f]}
  "$DRIVER" env > "$O/env-$f.json"
  arms="mibz2"
  for a in "${POWERED[@]}"; do arms="$arms,mibz2@${AB[$a-$f]}"; done
  cell() { # NAME FILE THREADS ROUNDS FAMILY
    local name=$1 file=$2 t=$3 rounds=$4 family=$5 placement settle
    mapfile -t settle < <(python3 bench/settle_policy.py args --driver "$DRIVER" --family "$family" --threads "$t")
    python3 bench/settle_policy.py describe --driver "$DRIVER" --family "$family" --threads "$t"
    if [ "$family" = pinned ]; then
      placement=(--spread "${hold[@]}" "${settle[@]}")
    else
      placement=(--unpinned --prespin-ms 100 "${settle[@]}")
    fi
    echo "== $f $name ${t}T ($family, $rounds rounds)"
    "$DRIVER" run "$O/runs-$f-$name-${t}t.jsonl" --arms "$arms" --threads "$t" --rounds "$rounds" \
      "${placement[@]}" "$file"
  }
  cell wikidata "$CORPUS" 1 "$WIKI_ROUNDS" pinned
  cell wikidata "$CORPUS" 10 "$WIKI_ROUNDS" unpinned
  cell text "$TEXT" 1 "$TEXT_ROUNDS" pinned
  cell text "$TEXT" 10 "$TEXT_ROUNDS" unpinned
done

uptime > "$O/uptime-end.txt"
python3 "$HERE/i9/stage_score.py" "$O" > "$O/stages.md" || echo "warn: stage scoring failed (diagnosis only)"
python3 "$HERE/i9/score.py" "$O" ${SMOKE:+--smoke} | tee "$O/verdict.txt"
tail -1 "$O/verdict.txt" > "$O/outcome.txt"
