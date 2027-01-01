#!/usr/bin/env bash
# From repo root with the four build trees in the parent directory.
set -euo pipefail
p=research/composition-probes/span-admission
dest="$p/vm-b"
test -f corpora/wikidata-x4.bz2
for l in D J; do
    for arm in stock cand; do
        log="$p/vm/$arm-$l.txt"
        if [[ "$arm" == cand ]]; then
            log="$dest/$arm-$l.txt"
        fi
        tail -n1 "$log" | (cd "../$arm-$l" && sha256sum --check)
    done
done
python3 -B "$p/vm_b.py" .. "$dest/paired.jsonl" > "$dest/paired.txt" &
driver=$!
python3 -B "$p/sample.py" "$driver" "$dest/paired.jsonl" > "$dest/observed.jsonl" &
observer=$!
wait "$driver"
wait "$observer"
python3 -B "$p/hwm.py" vm-b > "$dest/hwm.txt"
