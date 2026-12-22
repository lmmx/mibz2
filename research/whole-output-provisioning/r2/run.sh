#!/usr/bin/env bash
# bench-direct-prefault-r2-i9 (README.md beside this file is the registration).
#   run.sh             the i9 run
#   run.sh validate    every step but the timing: both builds, the pinned corpora, the plan,
#                      the scorer's tests, then one untimed smoke with its route forced
# The library measured is PIN's, staged by stage.py; this checkout's src/ is never built.
set -euo pipefail
PIN=f90814c81981a79478f63ddde203ea283016a7bf
ROUNDS=16 THREADS=10
mode=${1:-run}
here=research/whole-output-provisioning/r2
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
export RUSTUP_TOOLCHAIN=1.99.1
unset GLIBC_TUNABLES MALLOC_MMAP_MAX_ MALLOC_TRIM_THRESHOLD_ MALLOC_TOP_PAD_ RUSTFLAGS
[ "$mode" = validate ] || unset WOP_FORCE_WORKERS
git cat-file -e "$PIN^{commit}" 2>/dev/null || git fetch -q --no-tags --depth=1 origin "$PIN"
# CI's machine has no lbzip2, and sudo does not work under its strace: the dry run alone unpacks
# the distribution's package under target/. The i9 run needs it installed.
if [ "$mode" = validate ] && ! command -v lbzip2 > /dev/null; then
  L=$PWD/target/direct-prefault-r2/lbzip2
  mkdir -p "$L"
  (cd "$L" && apt-get download -qq lbzip2 && dpkg -x lbzip2_*.deb .)
  export PATH=$L/usr/bin:$PATH
fi
for t in lbzip2 python3 cargo; do
  command -v $t > /dev/null || { echo "$t is not installed: the build or corpus step needs it"; exit 1; }
done
W=$PWD/target/direct-prefault-r2
stamp=$(cat "$here"/{stage.py,wop.rs,kept.rs,reuse_probe.rs,checks.rs,sequence_probe.rs,build.sh} | sha256sum | cut -c1-12)
B=$W/build-${PIN:0:12}-$stamp
mkdir -p "$W"
if [ ! -e "$B/binaries.sha256" ]; then
  [ ! -e "$B" ] || mv "$B" "$B.partial-$(date -u +%s)"
  bash "$here/build.sh" "$B" "$PIN" > "$W/build.log"
  (cd "$B" && sha256sum {default,jcc32}/release/examples/ab > binaries.sha256)
fi
(cd "$B" && sha256sum --check --quiet binaries.sha256)

# corpora: the pinned windows x4, the first 1,200 distinct blocks, and the tracked guards
C=$W/corpora
mkdir -p "$C"
if ! sha256sum --check --quiet "$here/inputs.sha256" 2>/dev/null; then
  cargo build -q --locked --release --target-dir "$PWD/target" --example windows --example cut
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
  cat "$ddir"/c0{0,1,2,3}.bin > "$C/head.bin"
  "$PWD/target/release/examples/cut" "$C/head.bin" "$C/wikidata-distinct-1200.bz2" 1200
  rm "$C/head.bin"
  sha256sum --check --quiet "$here/inputs.sha256"
fi
wiki=("$C/wikidata-x4.bz2" "$C/wikidata-distinct-1200.bz2")
guards=(research/composition-probes/whole-pool-parallel-copy/text-x8.bz2
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
  research/pooled-division/corpora/random.bz2)
arms=direct-plain,direct-provision
place=(--settle 2 --unpinned --prespin-ms 100 --sysfs-state)

if [ "$mode" = validate ]; then
  python3 -B "$here/test_score.py"
  for b in default jcc32; do
    "$B/$b/release/examples/ab" validate --arms "$arms"
    S=$W/smoke-$b.jsonl
    rm -f "$S"
    WOP_FORCE_WORKERS=4 "$B/$b/release/examples/ab" run "$S" --arms "$arms" --threads 4 \
      --rounds 1 --unpinned "${wiki[@]}" "${guards[@]}"
    python3 -B "$here/score.py" smoke "$S"
  done
  echo "validate-bench-direct-prefault-r2-i9: builds, corpora, arms, bytes, route and scorer valid"
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "the checkout has local changes"; exit 1; }
O=$W/run-$(date -u +%Y%m%dT%H%M%SZ)
mkdir "$O"
exec > >(tee -a "$O/console.log") 2>&1
echo "bench-direct-prefault-r2-i9: decode_parallel at ${PIN:0:12}, pages by first touch against pages requested a block at a time; $ROUNDS rounds, $THREADS threads, recipe $(git rev-parse HEAD)"
git rev-parse HEAD > "$O/commit.txt"
echo "$PIN" > "$O/pin.txt"
cp "$B/binaries.sha256" "$here/inputs.sha256" "$O/"
"$B/default/release/examples/ab" env > "$O/env.json"
{ uname -r; cat /sys/kernel/mm/transparent_hugepage/{enabled,defrag}; } > "$O/kernel.txt"
date -u +%FT%TZ > "$O/started.txt"
"$B/default/release/examples/ab" run "$O/default.jsonl" --arms "$arms" --threads $THREADS --rounds $ROUNDS "${place[@]}" "${wiki[@]}" "${guards[@]}"
"$B/jcc32/release/examples/ab" run "$O/jcc32.jsonl" --arms "$arms" --threads $THREADS --rounds $ROUNDS "${place[@]}" "${wiki[@]}"
date -u +%FT%TZ > "$O/finished.txt"
python3 -B "$here/score.py" judge "$O/default.jsonl" "$O/jcc32.jsonl" | tee "$O/verdict.txt" \
  || echo "VOID (verdict.txt says why); the bundle is kept"
bash bench/bundle.sh "$O"
