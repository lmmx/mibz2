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
cat "$d/plans" "$d/schedules" >"$d/all"
cat "$p/replay.txt" "$p/permissions-replay.txt" >"$d/expected"
"$d/check" "$input" "$d/ref" "$d/all" >"$d/all-replay"
cmp "$d/all-replay" "$d/expected"
echo "Verified both accounts and all 28 byte and CRC replays"
