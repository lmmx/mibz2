#!/usr/bin/env bash
# placed.sh SOURCE DIR [SEED]: a copy of an arm whose functions the linker (LLD) puts in another order, by a seed. No instruction is
# compiled differently. Stock so placed is the arm SP: what differs between S and SP is the place of the code and nothing else, which stock
# built again in another directory (S2) does not show, as it comes out with every function at the same address.
set -euo pipefail
src=$(cd "$1" && pwd) dir=$2 seed=${3:-1}
[[ ! -e $src/build.rs ]] || { echo "the source has a build.rs already" >&2; exit 1; }
rm -rf "$dir"; mkdir -p "$dir"
(cd "$src" && tar --exclude=./target --exclude=./.git -cf - .) | tar -xf - -C "$dir"
printf 'fn main() {\n    println!("cargo::rustc-link-arg-examples=-Wl,--shuffle-sections=.text*=%s");\n}\n' "$seed" > "$dir/build.rs"
