#!/usr/bin/env bash
# Run at repository root with evidence and research/streaming-8gbs fetched.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
e=9aec343acfc5d98ebc4e1829916fa4d39432d6a5
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for id in 7cd5ba61c667 3f8d18710709; do
    case $id in
        7cd*) dir=i9; batch=0003; recipe=bench-streaming-8gbs-i9;;
        3f8*) dir=i9-v2; batch=0001; recipe=bench-streaming-8gbs-v2-i9;;
    esac
    pin=$(git rev-parse "$id")
    path=research/composition-probes/streaming-8gbs/$dir/score.py
    mkdir "$work/$id"
    git archive "$pin" bench/cooperative bench/coop_measure.py bench/cooperative.py "$path" |
        tar -xf - -C "$work/$id"
    item=$(git ls-tree -r --name-only "$e" "$recipe" | grep -- "-$id-batch-$batch.tar.gz$")
    digest=$(git show "$e:$item.sha256" | cut -d' ' -f1)
    git show "$e:$item" >"$work/batch.tar.gz"
    echo "$digest  $work/batch.tar.gz" | sha256sum -c - >&2
    tar xzf "$work/batch.tar.gz" -C "$work/$id"
    python3 "$work/$id/$path" "$work/$id/$(basename "$item" .tar.gz)" "$pin" >"$work/$id.json"
    sha256sum "$work/$id.json" | sed "s|$work/||"
    cmp "$work/$id.json" "$here/receipts/$id.json"
done
