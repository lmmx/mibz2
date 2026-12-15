#!/usr/bin/env bash
# Run from the repository root on one permitted CPU, e.g. taskset -c 4 bash .../run.sh /tmp/width-audit
set -euo pipefail
case ${2:-audit} in audit|measure) ;; *) exit 2 ;; esac
RD=$(dirname "$0")
LC="$RD/../copy-levels"
mkdir "${1:?new private directory}"
RT=$(cd "$1" && pwd)
LT="$RT/source"
GN="$LT/book"
bash "$LC/run.sh" "$LT" audit
set -eu
check() { printf '%s  %s\n' "$1" "$2" | sha256sum -c -; }
check d591555dc2c0aa25d777d07e2734491f78154a517a0aa57c81faff2b1a9e1b1d "$LC/orders.rs"
check 9cb37fe00466b2989c375d6e02e9de14c21b8114c0598df3486866e45788f891 "$LT/marked.txt"
check 7df180cc9731143e958e63408372db2eee9dc325d359a80e80256cb9cdc9fc43 "$GN/joined.bin"
check 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf "$GN/raw"
{ sed 's/^fn main() {/#[allow(dead_code)] fn previous_main() {/' "$LC/orders.rs";cat "$RD/dates.rs"; } > "$RT/test.rs"
CJ="$LT/deps" rustc --edition=2021 -D warnings -O -C target-cpu=skylake "$RT/test.rs" -o "$RT/check"
"$RT/check" "$GN/joined.bin" "$GN/raw" "$LT/marked.txt" "$RT/dates" 2> "$RT/dates.txt" || { tail -9 "$RT/dates.txt";exit 1; }
diff -u <(grep '^[DF] .*levels=' "$LC/bounds.txt") <(grep '^[DF] .*levels=' "$RT/dates.txt")
sha256sum "$RT/dates"
tail -10 "$RT/dates.txt"
cmp "$RT/dates.txt" "$RD/dates.txt"
check 7ec4510e16e25489ba089a86bf746b207ed230809fb8deeea27d258566b23f29 "$RT/dates"
grep -Fx 'writer R <= 0.90 D true' "$RT/dates.txt"
check 5563e3a2a76e15132cb5f3568d2119f086cd121eb4001f2c3afd19741ab4c0a4 "$GN/pivot.bz2"
git archive 992c9d0ea69aa4f45cd43d56c8f84fdd05ce77fe research/inverse-floor | tar -xf - -C "$RT"
wf="$RT/research/inverse-floor"
python3 -B "$RD/driver.py" "$wf"
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic "$wf/charge.cpp" -o "$RT/charge" >"$RT/cxx" 2>&1 || { head -20 "$RT/cxx";exit 1; }
"$RT/charge" "corpora/wikidata.bz2" "$GN/pivot.bz2" "$RT/defined" > "$RT/validate.out" 2>"$RT/validate.log" || { tail -15 "$RT/validate.log";exit 1; }
cmp "$RT/defined" "$RT/dates";tail -3 "$RT/validate.log";sha256sum "$RT/defined"
if [[ ${2:-audit} == measure ]]; then
    "$RT/charge" corpora/wikidata.bz2 "$GN/pivot.bz2" measure > "$RT/screen.tsv" 2> "$RT/screen.log"
    python3 -B "$RD/score.py" "$RT/screen.tsv"
fi
