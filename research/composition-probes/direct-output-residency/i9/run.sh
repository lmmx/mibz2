#!/usr/bin/env bash
# bench-output-residency-i9 (README.md beside this file is the registration).
#   run.sh             the i9 run
#   run.sh validate    both builds, corpora, exactness, damaged inputs, scorer tests, a short smoke
# The library measured is PIN's src with ../overlay.py's switches; this checkout's src/ is not built.
set -euo pipefail
PIN=de62367f42d7912b58bc93cbffe32e556aa2a11a
WORKERS=10 ROUNDS=40 ARMS=0,10,110,210,310
mode=${1:-run}
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
D=research/composition-probes/direct-output-residency
export RUSTUP_TOOLCHAIN=1.99.1
unset GLIBC_TUNABLES MALLOC_MMAP_MAX_ MALLOC_TRIM_THRESHOLD_ MALLOC_TOP_PAD_ RUSTFLAGS CARGO_TARGET_DIR
W=$PWD/target/output-residency
stamp=$(cat $D/overlay.py $D/ab/Cargo.toml $D/ab/src/main.rs | sha256sum | cut -c1-12)
T=$W/tree-${PIN:0:12}-$stamp
mkdir -p "$W"
if [ ! -e "$T/binaries.sha256" ]; then
  [ ! -e "$T" ] || mv "$T" "$T.partial-$(date -u +%s)"
  git rev-parse -q --verify "$PIN^{commit}" > /dev/null || git fetch -q --no-tags origin tag v0.5.35
  mkdir "$T"
  git archive "$PIN" | tar -x -C "$T"
  python3 -B $D/overlay.py "$T"
  mkdir -p "$T/$D"
  cp -r $D/ab "$T/$D/"
  rm -rf "$T/$D/ab/target"
  b() { (cd "$T/$D/ab" && cargo build -q --release --target-dir "$T/$1"); }
  b default
  RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' b jcc32
  (cd "$T" && sha256sum {default,jcc32}/release/output-residency-ab > binaries.sha256)
fi
(cd "$T" && sha256sum --check --quiet binaries.sha256)
ab() { "$T/$1/release/output-residency-ab" "${@:2}"; }

C=$W/corpora
mkdir -p "$C"
if ! (cd "$C" && sha256sum --check --quiet "$OLDPWD/$D/i9/inputs.sha256") 2> /dev/null; then
  cargo build -q --locked --release --target-dir "$PWD/target" --example windows --example cut
  dir=$(python3 -c 'import json; print(json.load(open("bench/wikidata.json"))["windows_dir"])')
  ddir=$(python3 -c 'import json; print(json.load(open("bench/wikidata-distinct.json"))["chunks_dir"])')
  git fetch -q --depth=1 origin bench-data:refs/remotes/origin/bench-data
  mkdir -p "$W/data"
  git archive origin/bench-data "$dir" "$ddir"/c0{0,1,2}.bin | tar -x -C "$W/data"
  if ! command -v lbzip2 > /dev/null; then
    mkdir -p "$W/lbzip2"
    (cd "$W/lbzip2" && apt-get download -qq lbzip2 && dpkg -x lbzip2_*.deb .)
    export PATH=$W/lbzip2/usr/bin:$PATH
  fi
  python3 bench/wikidata.py build bench/wikidata.json "$W/data/$dir" "$PWD/target/release/examples/windows" "$C/wikidata.bz2"
  cat "$C"/wikidata.bz2{,,,} > "$C/wikidata-x4.bz2"
  cat "$W/data/$ddir"/c0{0,1,2}.bin > "$W/head.bin"
  "$PWD/target/release/examples/cut" "$W/head.bin" "$C/distinct-1200.bz2" 1200
  rm "$W/head.bin"
  cp research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 \
    research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 \
    research/pooled-division/corpora/random.bz2 "$C/"
  (cd "$C" && sha256sum --check --quiet "$OLDPWD/$D/i9/inputs.sha256")
fi
all=(wikidata-x4 distinct-1200 text-x8 text random)

python3 -B $D/i9/score.py selftest
if [ "$mode" = validate ]; then
  for b in default jcc32; do
    ab $b "$C/wikidata.bz2" check
    ab $b "$C/text.bz2" mutants 100
    : > "$W/smoke-$b.jsonl"
    for c in wikidata text; do ab $b "$C/$c.bz2" 4 1 $ARMS >> "$W/smoke-$b.jsonl"; done
    [ "$(wc -l < "$W/smoke-$b.jsonl")" = 10 ]
  done
  cmp <(ab default "$C/wikidata.bz2" dump) <(bzip2 -dc "$C/wikidata.bz2")
  echo "validate-bench-output-residency-i9: builds, corpora, exact arms, damaged inputs and scorer valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
git rev-parse HEAD > "$O/commit.txt"
echo "bench-output-residency-i9: v0.5.35 decode_parallel's direct route, arms $ARMS, $WORKERS workers, $ROUNDS rounds"
cp "$T/binaries.sha256" $D/i9/inputs.sha256 "$O/"
{ uname -r; lscpu; cat /sys/kernel/mm/transparent_hugepage/enabled; } > "$O/machine.txt"
for b in default jcc32; do
  ab $b "$C/wikidata.bz2" check | tee "$O/check-$b.txt"
  # the same instructions in both builds of every arm: one binary holds them all
  objdump -d --no-show-raw-insn "$T/$b/release/output-residency-ab" \
    | grep -cE 'ymm|clflushopt' > "$O/ymm-lines-$b.txt" || true
  for c in "${all[@]}"; do ab $b "$C/$c.bz2" $WORKERS $ROUNDS $ARMS >> "$O/$b.jsonl"; done
done
cmp <(ab default "$C/wikidata-x4.bz2" dump) <(bzip2 -dc "$C/wikidata-x4.bz2")
for r in 1 2 3; do for arm in ${ARMS//,/ }; do
  perf stat -x, -o "$O/perf-$arm-$r.csv" \
    -e cycles:u,instructions:u,LLC-load-misses,LLC-store-misses,offcore_requests.demand_rfo,l2_rqsts.miss \
    "$T/default/release/output-residency-ab" "$C/wikidata-x4.bz2" loop "$arm" $WORKERS 8 2>> "$O/rss.jsonl" \
    || echo "perf or an event is unavailable for arm $arm: counters are reported as missing"
done; done
python3 -B $D/i9/score.py judge "$O" | tee "$O/verdict.txt" || echo "VOID (verdict.txt says why); the bundle is kept"
bash bench/bundle.sh "$O"
