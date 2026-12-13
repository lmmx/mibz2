#!/usr/bin/env bash
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
d="$root/research/synthesis/static-slices-local-cut-discovery"
inc="$root/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar"
w="${1:?scratch directory path (blocks will be prepared in \$1/blocks if absent)}"
mkdir -p "$w"

if [ ! -f "$w/blocks/430.coded" ]; then
    pin=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
    git cat-file -e "$pin^{commit}" || git fetch --no-tags origin "$pin"
    git archive "$pin" windows | tar -xC "$w"
    j="$root/docs/journal/2026-12-05-algebra-of-computational-structures"
    sed "/corpus.update(stream)/a\\        (output / (w['name'] + '.bz2')).write_bytes(stream)" \
        "$j/assembly-checks/assembly_open_prepare.py" >"$w/recover.py"
    python3 "$w/recover.py" "$w/windows/wikidata-20261019" "$w/blocks"
fi

g++ -O1 -g -std=c++17 -fsanitize=address,undefined -fno-omit-frame-pointer \
    -Wall -Wextra -Werror -I"$inc" "$d/test_and_bench.cpp" -o "$w/audit_bin"
"$w/audit_bin" --audit --ladder >"$w/audit_ladder.txt"
cat "$w/audit_ladder.txt"

g++ -O3 -std=c++17 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror \
    -I"$inc" "$d/test_and_bench.cpp" -o "$w/bench_bin"
"$w/bench_bin" --wikidata "$w/blocks" --count 431 --out "$w" >"$w/wikidata_all_arms.txt"
cat "$w/wikidata_all_arms.txt"

"$w/bench_bin" --paired --rounds 3 --wikidata "$w/blocks" --count 431 >"$w/paired_timing.txt"
cat "$w/paired_timing.txt"
