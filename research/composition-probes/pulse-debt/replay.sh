#!/usr/bin/env bash
# Run from repository root in a fresh target directory with Git pins available.
set -euo pipefail
p=research/composition-probes/pulse-debt
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
git show origin/evidence:character-stage2/run-20261125T020224Z.tar.gz > "$w/run.gz"
echo "64162665416ce23ac69c16667e80a7bac749415d804c652d99436de9eeeb0973  $w/run.gz" | sha256sum -c -
tar -xzf "$w/run.gz" -C "$w"
d=$w/run-20261125T020224Z
python3 -B "$p/phase.py" "$w/run.gz" | cmp - "$p/paired.tsv"
python3 -B "$p/channels.py" "$d" | cmp - "$p/channels.tsv"
bash "$p/build.sh" "$w"
cmp "$p/program.csv" "$w/program.csv"
python3 -B "$p/storage.py" "$d" "$w/program.csv" | cmp - "$p/queue.tsv"
