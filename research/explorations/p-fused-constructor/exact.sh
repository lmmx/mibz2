#!/usr/bin/env bash
# Run from repository root. G and candidates must agree with stock on both routes.
set -euo pipefail
w=$1
shift
guards=(research/composition-probes/a6b-aos6fp-ship-i9/corpora/{text,runs,pattern}.bz2 research/pooled-division/corpora/{records,random}.bz2 research/composition-probes/middle-workers-open/onebyte.bz2)
large=(corpora/wikidata.bz2 target/cfe-join/in/h06.bz2)
small=("$w"/cases/{empty,witness,handoff,turns-*,pads-*,plain-*,down-*,up-*,order-0?0,order-1?5,bad-0?2}.bz2)
for arm; do
    out=$w/results/$arm
    mkdir -p "$out"
    g=$w/bin/guard-$arm
    c=$w/bin/compare-$arm
    check() {
        local f=$1
        shift
        "$@" >"$out/$f.part"
        if [[ $arm != S ]]; then
            cmp "$w/results/S/$f" "$out/$f.part"
        fi
        mv "$out/$f.part" "$out/$f"
        wc -l "$out/$f"
    }
    for where in start end; do
        fill=1
        [[ $where == start ]] || fill=255
        check "$where.txt" "$g" "$where" "$fill" 2 7401 6 "${small[@]}"
        check "$where-large.txt" "$g" "$where" "$fill" 2 7401 1 "${large[@]}" "${guards[@]}"
    done
    check cases.txt "$c" whole 1 "$w"/cases/*.bz2
    check workers.txt "$c" whole 2,4,10 "${guards[@]}" "$w"/cases/multi-*.bz2
    # damage samples existing blocks. Empty streams are checked above.
    check damage.txt "$c" damage 7429 0 1500 "$w"/cases/{witness,handoff,plain-*,down-*,up-*}.bz2
done
