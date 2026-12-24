#!/usr/bin/env bash
# bench-decode-parallel-low-thread-i9 (README.md beside this file is the registration).
#   run.sh             the i9 run
#   run.sh validate    the builds, the pinned inputs, the scorer's tests, the damaged inputs, and one
#                      untimed pass of a few placements with the dispatch chosen
# The candidate is this checkout's own src/; what it is measured against is BASE's.
set -euo pipefail
BASE=db4638be15ee5cee4122905204b29fad7bcfbc4f # master where the candidate branched
mode=${1:-run}
here=research/composition-probes/decode-parallel-low-thread
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1
unset GLIBC_TUNABLES MALLOC_MMAP_MAX_ MALLOC_MMAP_THRESHOLD_ MALLOC_TRIM_THRESHOLD_ MALLOC_TOP_PAD_ MALLOC_ARENA_MAX
unset RUSTFLAGS LT_SHARED
# bench/wikidata.py checks its corpus with lbzip2 too. CI's machine has none, and sudo does not work
# under its strace: the dry run alone unpacks the distribution's package under target/.
if [ "$mode" = validate ] && ! command -v lbzip2 > /dev/null; then
  L=$PWD/target/output-reuse/lbzip2
  mkdir -p "$L"
  (cd "$L" && apt-get download -qq lbzip2 && dpkg -x lbzip2_*.deb .)
  export PATH=$L/usr/bin:$PATH
fi
for t in lbzip2 python3 cargo git taskset lscpu; do
  command -v $t > /dev/null || { echo "$t is not installed"; exit 1; }
done
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
git cat-file -e "$BASE^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$BASE"
POOL=$(git rev-parse HEAD)
W=$PWD/target/decode-parallel-low-thread
C=$PWD/target/output-reuse/corpora # research/whole-output-provisioning/r3's, by the same pins
B=$W/build-${POOL:0:12}
mkdir -p "$C"/{seq,small} "$W"
if [ ! -e "$B/binaries.sha256" ]; then
  [ ! -e "$B" ] || mv "$B" "$B.partial-$(date -u +%s)"
  bash "$here/build.sh" "$B" "$BASE" "$POOL"
  (cd "$B" && sha256sum ./*-bin > binaries.sha256)
fi
(cd "$B" && sha256sum --check --quiet binaries.sha256)

if ! sha256sum --check --quiet "$here/inputs.sha256" 2>/dev/null; then
  cargo build -q --locked --release --target-dir "$PWD/target" --example windows
  cp research/whole-output-provisioning/r3/pieces.rs "$B/base/examples/pieces.rs"
  (cd "$B/base" && cargo build -q --locked --release --target-dir "$W/pieces" --example pieces)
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
  cut=$W/pieces/release/examples/pieces
  "$cut" "$C/head.bin" "$C/seq" b250:529:331
  mapfile -t small < <(for i in $(seq 0 31); do printf 's%02d:%d:4\n' "$i" $((i * 100)); done)
  "$cut" "$C/head.bin" "$C/small" "${small[@]}"
  rm "$C/head.bin"
  sha256sum --check --quiet "$here/inputs.sha256"
fi

if [ "$mode" = validate ]; then
  python3 -B "$here/test_score.py"
  S=$W/smoke
  rm -rf "$S"
  mkdir "$S"
  python3 -B "$here/run.py" "$S/errors.jsonl" "$B" "$C" vm-errors
  python3 -B "$here/run.py" "$S/rows.jsonl" "$B" "$C" smoke 0:1 0
  python3 -B "$here/score.py" smoke "$S/rows.jsonl" "$S/errors.jsonl" "$here/expected.json"
  echo "validate-bench-decode-parallel-low-thread-i9: builds, inputs, arms, bytes, errors and scorer valid"
  exit 0
fi

O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
echo "bench-decode-parallel-low-thread-i9: decode_parallel at ${POOL:0:12} against ${BASE:0:12}, 1 to 7 threads"
echo "$POOL" > "$O/commit.txt"
echo "$BASE" > "$O/base.txt"
cp "$B/binaries.sha256" "$here/inputs.sha256" "$O/"
{ uname -r; lscpu -e; cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_{governor,driver}; free -m; } > "$O/machine.txt" || true
date -u +%FT%TZ > "$O/started.txt"
python3 -B "$here/run.py" "$O/errors.jsonl" "$B" "$C" errors
python3 -B "$here/run.py" "$O/rows.jsonl" "$B" "$C" i9 0:12 0.2
python3 -B "$here/run.py" "$O/rows.jsonl" "$B" "$C" guards 0:24 0.4
python3 -B "$here/run.py" "$O/rows.jsonl" "$B" "$C" jcc32 0:12 0.2
date -u +%FT%TZ > "$O/finished.txt"
python3 -B "$here/score.py" judge "$O/rows.jsonl" "$O/errors.jsonl" "$here/expected.json" | tee "$O/verdict.txt" \
  || echo "VOID (verdict.txt says why); the bundle is kept"
bash bench/bundle.sh "$O"
