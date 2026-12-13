#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
bench=research/composition-probes/exchange-seat-b/sampled-quartet
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
corpus=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
pin=27dd6a2a03bdbeb97ff40bc5bd1b195854fe553a
for rev in "$corpus" "$pin"; do
    if ! git cat-file -e "$rev^{commit}" 2>/dev/null; then git fetch --no-tags origin "$rev"; fi
done
grammar=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
diagonal=research/synthesis/diagonal
prepare=docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
git archive "$corpus" windows/wikidata-20261019 | tar -xC "$tmp"
git archive "$pin" "$grammar/bzip_column.hpp" "$diagonal/projection.hpp" "$diagonal/test.hpp" "$diagonal/projection.csv" "$prepare" | tar -xC "$tmp"
python3 "$tmp/$prepare" "$tmp/windows/wikidata-20261019" "$tmp/blocks" >&2
mkdir "$tmp/observer"
python3 "$bench/birth_header.py" "$tmp/$grammar/bzip_column.hpp" "$tmp/observer/bzip_column.hpp"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$tmp/$diagonal" -I"$tmp/observer" "$bench/check.cpp" -o "$tmp/check"
"$tmp/check" "$tmp/blocks" > "$tmp/samples.csv"
python3 - "$tmp/$diagonal/projection.csv" "$tmp/samples.csv" <<'VERIFY'
import csv
import sys

with open(sys.argv[1]) as f:
    reference = list(csv.DictReader(f))
with open(sys.argv[2]) as f:
    sampled = list(csv.DictReader(f))
assert len(reference) == 431 and len(sampled) == 3 * len(reference)
for trial in sampled:
    original = reference[int(trial["block"])]
    assert all(original[k] == trial[k] for k in ("block", "n", "r", "primary", "crc"))
    assert trial["k"] == original["hits"] == original["edits"]
VERIFY
cat "$tmp/samples.csv"
