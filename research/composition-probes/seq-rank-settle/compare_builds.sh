#!/usr/bin/env bash
# Compare actual .text before removing debug and other build metadata.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
digest() { sha256sum "$1" | cut -d' ' -f1; }
echo 'layout variant original rebuilt text stripped'
for layout in default jcc; do
    for variant in base lazy upstream; do
        rel="$variant-$layout/release/examples/seqprobe"
        diff -qr "$1/$variant/src" "$2/$variant/src"
        for i in 1 2; do
            exe="${!i}/$rel"
            objcopy -O binary --only-section=.text "$exe" "$tmp/$i.text"
            objcopy --strip-all --remove-section .note.gnu.build-id "$exe" "$tmp/$i.stripped"
        done
        test -s "$tmp/1.text"
        cmp "$tmp/1.text" "$tmp/2.text"
        cmp "$tmp/1.stripped" "$tmp/2.stripped"
        echo "$layout $variant $(digest "$1/$rel") $(digest "$2/$rel") $(digest "$tmp/1.text") $(digest "$tmp/1.stripped")"
    done
done
