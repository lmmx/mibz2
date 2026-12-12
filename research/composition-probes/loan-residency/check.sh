#!/usr/bin/env bash
# Reproduce from the root of the pinned repository. Never submit a job.
set -euo pipefail
p=research/composition-probes/loan-residency
d=target/loan-residency
input=corpora/wikidata.bz2
mkdir -p "$d"
python3 -B "$p/build.py"
python3 -B "$p/test_cuts.py"
python3 -B "$p/test_permissions.py"
"$d/check" "$input" "$d/ref" >"$d/blocks.tsv"
cmp "$d/blocks.tsv" "$p/blocks.tsv"
python3 -B "$p/cuts.py" "$d/blocks.tsv" "$d/plans" >"$d/counts"
cmp "$d/counts" "$p/results.txt"
python3 -B "$p/permissions.py" "$d/blocks.tsv" "$d/schedules" >"$d/permissions"
cmp "$d/permissions" "$p/permissions.txt"
flags=(--edition 2021 -O --extern mibz2=target/release/libmibz2.rlib)
rustc "${flags[@]}" --test "$p/extent.rs" -o "$d/tiny-extent"
"$d/tiny-extent" --nocapture
rustc "${flags[@]}" "$p/extent.rs" -o "$d/extent"
"$d/extent" "$input" >"$d/extent.tsv"
cmp "$d/extent.tsv" "$p/extent.tsv"
python3 -B "$p/reserve.py" "$d/blocks.tsv" "$d/extent.tsv" "$d/extra" >"$d/reservations"
cmp "$d/reservations" "$p/reservations.txt"
cat "$d/plans" "$d/schedules" "$d/extra" >"$d/all"
cat "$p/replay.txt" "$p/permissions-replay.txt" "$p/reserve-replay.txt" >"$d/expected"
"$d/check" "$input" "$d/ref" "$d/all" >"$d/all-replay"
cmp "$d/all-replay" "$d/expected"
echo "Verified three accounts and all 37 byte and CRC replays"
