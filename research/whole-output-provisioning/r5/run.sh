#!/usr/bin/env bash
# bench-decode-into-r5-i9 (README.md beside this file is the registration).
#   run.sh             the i9 run
#   run.sh validate    the three builds, the pinned corpora, the scorer's tests, the fuzzer, and one
#                      untimed pass of every arm and cell with the dispatch chosen
# The prototype is this checkout's own src/; what it is measured against is BASE's.
set -euo pipefail
BASE=de62367f42d7912b58bc93cbffe32e556aa2a11a # v0.5.35
WORKERS=10
mode=${1:-run}
here=research/whole-output-provisioning/r5
r4=research/whole-output-provisioning/r4
r3=research/whole-output-provisioning/r3
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1
unset GLIBC_TUNABLES MALLOC_MMAP_MAX_ MALLOC_MMAP_THRESHOLD_ MALLOC_TRIM_THRESHOLD_ MALLOC_TOP_PAD_ MALLOC_ARENA_MAX
unset RUSTFLAGS WOP_ROUTE NO_JCC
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
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
git cat-file -e "$BASE^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$BASE"
PROTO=$(git rev-parse HEAD)
W=$PWD/target/decode-into-r5
C=$PWD/target/output-reuse/corpora # r3's, by the same pins
B=$W/build-${PROTO:0:12}
mkdir -p "$C"/{seq,small} "$W"
if [ ! -e "$B/binaries.sha256" ]; then
  [ ! -e "$B" ] || mv "$B" "$B.partial-$(date -u +%s)"
  bash "$here/build.sh" "$B" "$BASE" "$PROTO"
  (cd "$B" && sha256sum ./*-bin > binaries.sha256)
fi
(cd "$B" && sha256sum --check --quiet binaries.sha256)

if ! sha256sum --check --quiet "$r3/inputs.sha256" 2>/dev/null; then
  cargo build -q --locked --release --target-dir "$PWD/target" --example windows
  (cd "$B/proto" && cargo build -q --locked --release --target-dir "$W/pieces" --example pieces)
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
  "$cut" "$C/head.bin" "$C" wikidata-distinct-1200:0:1200
  "$cut" "$C/head.bin" "$C/seq" a393:0:529 b250:529:331 c651:860:926 d286:1786:397 e567:2183:727 f523:2910:621
  mapfile -t small < <(for i in $(seq 0 31); do printf 's%02d:%d:4\n' "$i" $((i * 100)); done)
  "$cut" "$C/head.bin" "$C/small" "${small[@]}"
  rm "$C/head.bin"
  sha256sum --check --quiet "$r3/inputs.sha256"
fi

if [ "$mode" = validate ]; then
  python3 -B "$here/test_score.py"
  python3 -B "$here/parity.py" "$B"/{base,proto,plain}-bin | grep -v "^    "
  (cd "$B/proto" && cargo build -q --locked --profile fuzz --target-dir "$W/fuzz" --example into_fuzz \
    && RUSTFLAGS="--cfg mibz2_plain_room" cargo build -q --locked --profile fuzz --target-dir "$W/fuzz-plain" --example into_fuzz)
  "$W/fuzz/fuzz/examples/into_fuzz" 15 21 &
  "$W/fuzz-plain/fuzz/examples/into_fuzz" 15 22 &
  wait -n
  wait -n
  S=$W/smoke.jsonl
  rm -f "$S"
  WOP_ROUTE=direct python3 -B "$here/run.py" "$S" "$B" "$C" smoke default $WORKERS 0:1 0
  python3 -B "$here/score.py" smoke "$S" "$r4/expected.json"
  echo "validate-bench-decode-into-r5-i9: builds, corpora, arms, bytes, fuzz and scorer valid"
  exit 0
fi

O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
echo "bench-decode-into-r5-i9: decode_parallel_into at ${PROTO:0:12} against v0.5.35's decode_parallel and in-memory reader; $WORKERS threads, and 4 for the general route"
echo "$PROTO" > "$O/commit.txt"
echo "$BASE" > "$O/base.txt"
cp "$B/binaries.sha256" "$r3/inputs.sha256" "$O/"
python3 -B "$here/parity.py" "$B"/{base,proto,plain}-bin > "$O/parity.txt"
{ uname -r; ldd --version | head -1; cat /sys/kernel/mm/transparent_hugepage/{enabled,defrag}; cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_{governor,driver}; free -m; } > "$O/machine.txt" || true
date -u +%FT%TZ > "$O/started.txt"
python3 -B "$here/run.py" "$O/default.jsonl" "$B" "$C" i9 default $WORKERS 0:12 0.4
python3 -B "$here/run.py" "$O/default.jsonl" "$B" "$C" i9 default $WORKERS 12:24 0.4 \
  wikidata-x4 wikidata-distinct-1200 "x4, 4 threads"
date -u +%FT%TZ > "$O/finished.txt"
python3 -B "$here/score.py" judge "$O/default.jsonl" "$r4/expected.json" | tee "$O/verdict.txt" \
  || echo "VOID (verdict.txt says why); the bundle is kept"
bash bench/bundle.sh "$O"
