#!/usr/bin/env bash
# api.sh WORK STOCK TREE HURT SEED FILE..: every public way to decode (tests/api) in both trees, on the files and on HURT damaged copies of each
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); mkdir -p "$1"; work=$(cd "$1" && pwd); stock=$2; tree=$3; hurt=$4; seed=$5; shift 5
for x in "stock=$stock" "tree=$tree"; do
    n=${x%%=*}; [ -e "$work/api-$n" ] && continue
    mkdir -p "$work/$n"; cp -r "$here/api/." "$work/$n/"; sed -i "s#TREE#$(cd "${x#*=}" && pwd)#" "$work/$n/Cargo.toml"
    (cd "$work/$n" && CARGO_TARGET_DIR="$work/target-$n" nice cargo build --release -q --offline -j 2); cp "$work/target-$n/release/api" "$work/api-$n"; rm -rf "$work/target-$n"
done
for h in 0 "$hurt"; do
    for n in stock tree; do nice "$work/api-$n" "$h" "$seed" "$@" > "$work/$n-$h.txt"; done
    if cmp "$work/stock-$h.txt" "$work/tree-$h.txt"; then echo "$h damaged copies of each of $# files: $(wc -l < "$work/tree-$h.txt") answers the same, $(grep -vc "sound$\|blocks$" "$work/tree-$h.txt") of them errors"; else echo "DIFFERENT"; exit 1; fi
done
