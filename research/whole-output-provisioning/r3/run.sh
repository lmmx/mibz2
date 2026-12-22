#!/usr/bin/env bash
# bench-output-reuse-i9 (README.md beside this file is the registration).
#   run.sh             the i9 run
#   run.sh validate    both builds, the pinned corpora, the scorer's tests, the growth checks and
#                      one untimed pass of every arm and cell with the route forced
# The library measured is PIN's, staged by stage.py; this checkout's src/ is never built.
set -euo pipefail
PIN=de62367f42d7912b58bc93cbffe32e556aa2a11a # v0.5.35
WORKERS=10
mode=${1:-run}
here=research/whole-output-provisioning/r3
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1
unset GLIBC_TUNABLES MALLOC_MMAP_MAX_ MALLOC_TRIM_THRESHOLD_ MALLOC_TOP_PAD_ RUSTFLAGS WOP_FORCE_WORKERS
# bench/wikidata.py checks its corpus with lbzip2 too. CI's machine has none, and sudo does not work
# under its strace: the dry run alone unpacks the distribution's package under target/.
if [ "$mode" = validate ] && ! command -v lbzip2 > /dev/null; then
  L=$PWD/target/output-reuse/lbzip2
  mkdir -p "$L"
  (cd "$L" && apt-get download -qq lbzip2 && dpkg -x lbzip2_*.deb .)
  export PATH=$L/usr/bin:$PATH
fi
for t in lbzip2 python3 cargo git; do
  command -v $t > /dev/null || { echo "$t is not installed"; exit 1; }
done
git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$PIN"
W=$PWD/target/output-reuse
stamp=$(cat "$here"/{stage.py,room.rs,kept.rs,probe.rs,checks.rs,pieces.rs,build.sh} | sha256sum | cut -c1-12)
B=$W/build-${PIN:0:12}-$stamp
C=$W/corpora
mkdir -p "$C"/{seq,small}
if [ ! -e "$B/binaries.sha256" ]; then
  [ ! -e "$B" ] || mv "$B" "$B.partial-$(date -u +%s)"
  bash "$here/build.sh" "$B" "$PIN"
  (cd "$B" && sha256sum {default,jcc32}/release/examples/probe > binaries.sha256)
fi
(cd "$B" && sha256sum --check --quiet binaries.sha256)

# corpora: the pinned windows x4; the first 1,200 distinct blocks; six pieces of different sizes and
# 32 small ones, cut bit for bit from the same pinned dump prefix; the tracked guards
if ! sha256sum --check --quiet "$here/inputs.sha256" 2>/dev/null; then
  cargo build -q --locked --release --target-dir "$PWD/target" --example windows
  dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  if [ "$(find "$dir" -name '*.bin' 2>/dev/null | wc -l)" = 0 ]; then
    git fetch -q --depth=1 origin bench-data:refs/remotes/origin/bench-data
    git archive origin/bench-data "$dir" | tar -x
  fi
  python3 bench/wikidata.py fetch bench/wikidata.json "$dir" > /dev/null
  python3 bench/wikidata.py build bench/wikidata.json "$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
  cat "$C"/wikidata.bz2{,} "$C"/wikidata.bz2{,} > "$C/wikidata-x4.bz2"
  ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
  python3 bench/wikidata_distinct.py fetch bench/wikidata-distinct.json "$ddir" > /dev/null
  cat "$ddir"/c0{0,1,2,3,4,5,6,7}.bin > "$C/head.bin"
  cut=$B/default/release/examples/pieces
  "$cut" "$C/head.bin" "$C" wikidata-distinct-1200:0:1200
  "$cut" "$C/head.bin" "$C/seq" a393:0:529 b250:529:331 c651:860:926 d286:1786:397 e567:2183:727 f523:2910:621
  mapfile -t small < <(for i in $(seq 0 31); do printf 's%02d:%d:4\n' "$i" $((i * 100)); done)
  "$cut" "$C/head.bin" "$C/small" "${small[@]}"
  rm "$C/head.bin"
  sha256sum --check --quiet "$here/inputs.sha256"
fi

if [ "$mode" = validate ]; then
  python3 -B "$here/test_score.py"
  "$B/default/release/examples/checks" 40 "$C"/small/s0{0,1}.bz2
  export WOP_FORCE_WORKERS=$WORKERS # the i9 count, so that the void checks meet its fault pattern
  for b in default jcc32; do
    S=$W/smoke-$b.jsonl
    rm -f "$S"
    python3 -B "$here/run.py" "$S" "$B" "$C" smoke $b "$WORKERS" 1 0
    python3 -B "$here/score.py" smoke "$S" "$here/expected.json"
  done
  echo "validate-bench-output-reuse-i9: builds, corpora, arms, bytes, growth and scorer valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
echo "bench-output-reuse-i9: decode_parallel's direct route at ${PIN:0:12} with the destination, scratch or threads kept, and different files in sequence; $WORKERS workers, recipe $(git rev-parse HEAD)"
git rev-parse HEAD > "$O/commit.txt"
echo "$PIN" > "$O/pin.txt"
cp "$B/binaries.sha256" "$here/inputs.sha256" "$O/"
{ uname -r; cat /sys/kernel/mm/transparent_hugepage/{enabled,defrag}; cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_{governor,driver}; free -m; } > "$O/machine.txt" || true
date -u +%FT%TZ > "$O/started.txt"
python3 -B "$here/run.py" "$O/default.jsonl" "$B" "$C" i9 default $WORKERS 12 0.5
python3 -B "$here/run.py" "$O/jcc32.jsonl" "$B" "$C" i9 jcc32 $WORKERS 8 0.5 \
  wikidata-x4 wikidata-distinct-1200 "smallest first" "largest first" mixed
date -u +%FT%TZ > "$O/finished.txt"
cat "$O"/{default,jcc32}.jsonl > "$O/rows.jsonl"
python3 -B "$here/score.py" judge "$O/rows.jsonl" "$here/expected.json" | tee "$O/verdict.txt" \
  || echo "VOID (verdict.txt says why); the bundle is kept"
bash bench/bundle.sh "$O"
