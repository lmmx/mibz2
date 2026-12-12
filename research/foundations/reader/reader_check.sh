#!/usr/bin/env bash
# From this directory, optional argument -san. Scratch via WORK if needed.
set -euo pipefail
s=${1-}
work=${WORK:-../scratch}
out=${RESULTS:-results}
p=$(mktemp -d "$work/dualreader.XXXXXX")
trap 'rm -rf "$p"' EXIT
flags=(-O3)
if [[ "$s" == -san ]]; then
    flags=(-O1 -no-pie -g1 -fno-sanitize-recover=all -fsanitize=address,undefined)
fi
g++ -std=c++20 -Wall -Wextra "${flags[@]}" test_reader.cpp -o "$p/test"
for side in 0 -1 1;do
    "$p/test" "$work/dselections.tsv" "$p/a" "$p/b" "$side" <"$work/entropy" >"$out/reader${s}_$side.csv"
    printf '%s  %s\n' 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf "$p/a" cec04edc6833d029ff2b9f41420d74b60aa26897784be417dbd367450802dc33 "$p/b" | sha256sum -c -
done
