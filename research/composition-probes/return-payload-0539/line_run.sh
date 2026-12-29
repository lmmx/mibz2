#!/usr/bin/env bash
# Unprivileged VM only. Do not use data from a partially recorded transfer.
set -euo pipefail
D=$(dirname "$0")
out=$1
shift
for arm in "$@"; do
    tag="lines-$arm"
    test ! -e "$out/$tag.txt" && test ! -e "$W/$tag.zst" || exit 2
    if [[ ! -x $W/$arm-cache ]]; then
        python3 "$D/stage.py" "$W" "$arm" cache
    fi
    (
        cd "$W"
        sha256sum "$arm-cache" lines train.bz2
    ) >"$out/$tag.sha256"
    valgrind --tool=lackey --log-fd=1 --trace-mem=yes --basic-counts=no --fair-sched=yes --scheduling-quantum=25000 "$W/$arm-cache" "$W/train.bz2" - 1 10 1 2>"$out/$tag.stderr" |
        "$W/lines" 2>"$out/$tag.txt" | zstd -q -1 -T1 -c >"$W/$tag.zst"
    grep -E '^ok 0 10 [0-9]+ 105300105 fe5074d5654dddc1$' "$out/$tag.txt"
    grep '^final ' "$out/$tag.txt"
    hash=$(zstd -dc "$W/$tag.zst" | sha256sum)
    echo "${hash%% *}  $tag.bin" >>"$out/$tag.sha256"
done
