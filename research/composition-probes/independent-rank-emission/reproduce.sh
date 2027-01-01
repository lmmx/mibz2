#!/usr/bin/env bash
# Run from a clean checkout of the notebook commit. All writes go to fresh scratch.
set -euo pipefail
: "${S:?set S to a fresh absolute scratch directory outside the repo}"
[[ $S == /* && ! -e "$S/notebook" ]]
export S
P=research/composition-probes/independent-rank-emission
git cat-file -e '21f17ee6f953542e4b5af5fb3642739f47c90245^{commit}'
git cat-file -e '139e39d32f452fc86df4fcc0b93f2b9b2301da32^{commit}'
mkdir -p "$S"
git clone --no-checkout --shared --quiet . "$S/notebook"
git archive HEAD "$P" bench rust-toolchain.toml | tar xf - -C "$S/notebook"
cd "$S/notebook"
mv "$P/evidence" "$S/archive"
mkdir "$P/evidence"
if [[ -e "$P/SHA256SUMS" ]]; then mv "$P/SHA256SUMS" "$S/original.sha256"; fi
export PYTHONDONTWRITEBYTECODE=1
rustc -Vv
python3 -c 'import bz2, sys; assert sys.version_info >= (3,12)'
git show 21f17ee6f953542e4b5af5fb3642739f47c90245:prefix/wikidata-20261214/wikidata-distinct.json >/dev/null
if [[ ${1:-run} == prep ]]; then exit 0; fi
python3 "$P/inputs.py" "$S/data"
score(){
    local script=$1 name=$2
    shift 2
    python3 "$P/$script.py" "$@" | tee "$P/evidence/$name.txt"
}
for a in base E1; do
    for j in D J; do bash "$P/build.sh" "$a" "$j"; done
done
python3 "$P/audit.py" base E1
python3 "$P/screen.py" E1 base,E1 wiki:whole:4:12 h06:whole:4:8 x4:whole:4:1 \
  text:whole:4:1 records:whole:4:1 random:whole:4:1 pattern:whole:4:1 onebyte:whole:4:1 runs:whole:4:1 \
  wiki:native:4:1 wiki:one:1:1 wiki:stream:4:1 wiki:memory:4:1
python3 "$P/errors.py" E1
score score E1-score E1
bash "$P/observe.sh"
mkdir "$S/dump-h06"
DUMP="$S/dump-h06" taskset -c 0-3 "$S/observer/observer" "$S/data/h06.bz2" 4 whole "$S/data/h06.raw" 2>"$S/dump-h06.log"
score count E1-counts
driver(){
    for j in D J; do python3 "$P/component.py" "$1" "$j" "$2"; done
}
compile(){ rustc -O --edition=2021 "$P/$1.rs" -o "$S/$1"; }
post(){
    compile "$1"
    "$S/$1" "$S/dump" >"$P/evidence/$2-wiki$3.txt"
    "$S/$1" "$S/dump-h06" >"$P/evidence/$2-h06$3.txt"
}
compile bulk
"$S/bulk" "$S/dump" >"$P/evidence/E2.txt"
score bulk E2-score
driver E2 paid
bash "$P/paid.sh"
score paid_score E2-paid-score
driver E3 narrow
bash "$P/narrow.sh" E3
score narrow_score E3-score E3
driver E4 narrow
# The repaired audit prevents timing E4. A different compiler result requires review.
if bash "$P/narrow.sh" E4; then echo "E4 code has changed. Reinspect."; exit 1; fi
grep -qx 'full quantum vector gate False' "$P/evidence/E4-flush.txt"
post groups E5 -groups
score groups E5-geometry
driver E5 spell
python3 "$P/component_audit.py" E5 word_and_literals spell_inline_long_avx2 crc::clmul_update '::emit::'
python3 "$P/spell_audit.py" >"$P/evidence/E5-hot.txt"
bash "$P/spell.sh"
score spell_score E5-score
python3 "$P/tape_capture.py"
score specimens specimens
cmp "$P/evidence/specimens.txt" "$S/archive/specimens.txt"
for entry in tape:E6 slab:E6 content:E7 pivot:E8; do
    app=${entry%:*}
    arm=${entry#*:}
    suffix=
    if [[ $app == slab ]]; then suffix=-slab; fi
    compile "$app"
    for cell in wiki h06; do
        taskset -c 0-3 "$S/$app" "$S/tape-$cell" >"$P/evidence/$arm-$cell$suffix.txt"
    done
    score "${app}_score" "$arm$suffix-score"
    cmp "$P/evidence/$arm$suffix-score.txt" "$S/archive/$arm$suffix-score.txt"
done
for entry in hulls:E9:hull resolve:E10:resolve incoming:E11:incoming; do
    IFS=: read -r app arm check <<< "$entry"
    post "$app" "$arm" ""
    score "${check}_score" "$arm-score"
    cmp "$P/evidence/$arm-score.txt" "$S/archive/$arm-score.txt"
done
driver E12 recognize
bash "$P/recognize.sh"
score recognize_score E12-score
bash "$P/test_e1.sh" 2>&1 | tee "$P/evidence/E1-tests.log"
