#!/usr/bin/env bash
# ten-worker-memory-traffic: registered paired i9 comparison of 0.5.38 (a60552acc) vs A2 (a2.patch)
# measuring wall time, rusage, core PMU, and uncore_imc DRAM traffic together.
# Research only; no production src/ change, no queue row appended here.
set -euo pipefail

mode=${1:-run}
here=$(cd "$(dirname "$0")" && pwd)
PIN=a60552acc7deef25c68515f50932acc87cb3634f
X1_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
PATCH_SHA=eddcc0c659273a05fa8bf698bc0cbc49e7b45604f8738ab1b9f225d6dd31a69f

[ "$(sha256sum "$here/a2.patch" | cut -c1-64)" = "$PATCH_SHA" ] || { echo "a2.patch sha256 mismatch"; exit 1; }
git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$PIN"

W=$PWD/target/ten-worker-memory-traffic
mkdir -p "$W"

stage_arm() {
  local name=$1 apply_patch=$2
  local dir="$W/src-$name-${PIN:0:12}"
  if [ ! -e "$dir/.staged" ]; then
    rm -rf "$dir"
    mkdir -p "$dir"
    git archive "$PIN" | tar -x -C "$dir"
    if [ "$apply_patch" = "1" ]; then
      (cd "$dir" && git init -q && git apply "$here/a2.patch")
    fi
    cp "$here/tm_probe.rs" "$dir/examples/tm_probe.rs"
    touch "$dir/.staged"
  fi
  if [ ! -x "$dir/target/release/examples/tm_probe" ]; then
    cargo build --locked --release --manifest-path "$dir/Cargo.toml" --example tm_probe > "$W/build-$name.log" 2>&1
  fi
  echo "$dir/target/release/examples/tm_probe"
}

BASE_BIN=$(stage_arm base 0)
CAND_BIN=$(stage_arm A2 1)

if [ "$mode" = "validate" ]; then
  python3 -B -I "$here/score.py" --selftest
  if [ -f corpora/wikidata.bz2 ]; then
    b=$("$BASE_BIN" corpora/wikidata.bz2 2 --verify --keep)
    c=$("$CAND_BIN" corpora/wikidata.bz2 2 --verify --keep)
    python3 -I -c '
import json, sys
b, c = json.loads(sys.argv[1]), json.loads(sys.argv[2])
assert b["fnv64"] == c["fnv64"] == "38e3c98a3b10adaa", (b, c)
assert b["output_bytes"] == c["output_bytes"] == 209700196, (b, c)
print("validate: exact x1 match", b["fnv64"])
' "$b" "$c"
  else
    echo "corpora/wikidata.bz2 absent: builds and scorer verified"
  fi
  echo "validate-ten-worker-memory-traffic: OK"
  exit 0
fi

avail_kb=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
[ "$avail_kb" -ge 6000000 ] || { echo "MemAvailable $avail_kb kB < 6 GB"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1

git rev-parse HEAD > "$O/commit.txt"
echo "$PIN" > "$O/pin.txt"
sha256sum "$here/a2.patch" "$BASE_BIN" "$CAND_BIN" | tee "$O/binaries.sha256"
{
  echo "kernel: $(uname -r)"
  grep -m1 'model name' /proc/cpuinfo
  echo "thp enabled: $(cat /sys/kernel/mm/transparent_hugepage/enabled 2>/dev/null)"
  grep -E 'MemTotal|MemAvailable|AnonHugePages' /proc/meminfo
  lscpu | grep -E 'Model name|Thread|Core|L1d|L2|L3|MHz'
} | tee "$O/machine.txt"

probe=$(python3 -B -I "$here/tm_run.py" probe)
echo "$probe" | tee "$O/probe.json"
python3 -I -c '
import json, sys
p = json.loads(sys.argv[1])
ok = p["imc"] and all(p["groups"].get(g) for g in ("priv", "rfo", "llc", "stall"))
sys.exit(0 if ok else 1)
' "$probe" || { echo "perf missing required core or uncore_imc events: refusing to spend attempt"; exit 1; }

[ -f corpora/wikidata.bz2 ] && [ "$(sha256sum corpora/wikidata.bz2 | cut -c1-64)" = "$X1_SHA" ] || { echo "missing/bad corpora/wikidata.bz2"; exit 1; }
X4=$W/wikidata-x4.bz2
[ -s "$X4" ] || cat corpora/wikidata.bz2 corpora/wikidata.bz2 corpora/wikidata.bz2 corpora/wikidata.bz2 > "$X4"
TEXT_ARG=""
[ -f research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 ] && TEXT_ARG="--text research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"

# shellcheck disable=SC2086
python3 -B -I "$here/tm_run.py" run \
  --out "$O/counts.jsonl" --base "$BASE_BIN" --cand "$CAND_BIN" \
  --x4 "$X4" --x1 corpora/wikidata.bz2 $TEXT_ARG
python3 -B -I "$here/score.py" "$O/counts.jsonl" | tee "$O/score.txt"
