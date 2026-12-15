#!/usr/bin/env bash
set -eu
# Run from notebook root, argv 1 = path to the pinned repository, argv 2 = binary to create.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
pin=6fc36e598d4880237ea034b8c90ccd219718fa9b
git -C "$1" archive "$pin" src | tar -xf - -C "$tmp"
printf '\npub mod ribbon {\n' >> "$tmp/src/runs.rs"
cat src/ribbon.rs >> "$tmp/src/runs.rs"
printf '\n}\n' >> "$tmp/src/runs.rs"
printf '\nfn main(){runs::ribbon::entry()}\n' >> "$tmp/src/lib.rs"
rustc -V
rustc --edition 2021 -C opt-level=3 -C target-cpu=skylake --cfg 'feature="out-scratch-flat"' -C codegen-units=1 "$tmp/src/lib.rs" -o "$2"
