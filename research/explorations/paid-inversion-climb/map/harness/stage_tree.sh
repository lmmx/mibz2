#!/usr/bin/env bash
# stage_tree.sh REV OUT [PATCH...]  (map/harness.md)
#
# REV's decoder (src, examples, tests, benches, Cargo.toml, Cargo.lock, rust-toolchain.toml,
# README.md) in OUT/src, each PATCH applied in order (git apply), the campaign's whole-call child
# (fresh_call.rs) added as an example, built --release --locked in the two layouts the campaign
# times: OUT/target-default and OUT/target-jcc32 (RUSTFLAGS = the house JCC-32B flag,
# bench/jcc_aligned.py ALIGN_FLAG). Never touches the repository's own tree or target.
# Extra examples: EXAMPLES="name1 name2" (files already placed in OUT/src/examples by a patch).
# OUT/STAGED.txt records the pin, the patches' and binaries' SHA-256 and the toolchain.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
rev=${1:?REV} out=${2:?OUT}
shift 2
[ ! -e "$out" ] || { echo "stage_tree.sh: $out exists" >&2; exit 1; }
top=$(git -C "$here" rev-parse --show-toplevel)
sha=$(git -C "$top" rev-parse --verify "$rev^{commit}")
mkdir -p "$out/src"
git -C "$top" archive "$sha" src examples tests benches Cargo.toml Cargo.lock rust-toolchain.toml README.md \
  | tar -x -C "$out/src"
# (a repository of its own, so that git apply never resolves paths against an enclosing one)
git init -q "$out/src"
for p in "$@"; do git -C "$out/src" apply "$(realpath "$p")"; done
rm -rf "$out/src/.git"
cp "$here/fresh_call.rs" "$out/src/examples/fresh_call.rs"
ex=(--example fresh_call)
for e in ${EXAMPLES:-}; do ex+=(--example "$e"); done
JCC='-C llvm-args=-x86-branches-within-32B-boundaries'
J=${JOBS:-4}
(cd "$out/src" && env -u RUSTFLAGS -u CARGO_TARGET_DIR nice -n 10 \
  cargo build -q --locked --release -j "$J" --target-dir "$out/target-default" "${ex[@]}")
(cd "$out/src" && env -u CARGO_TARGET_DIR RUSTFLAGS="$JCC" nice -n 10 \
  cargo build -q --locked --release -j "$J" --target-dir "$out/target-jcc32" "${ex[@]}")
{
  echo "rev $sha"
  for p in "$@"; do echo "patch $(sha256sum "$p")"; done
  # the pinned toolchain applies only inside the tree (rust-toolchain.toml); outside it the
  # default rustc answers, which is not the one that built the binaries
  (cd "$out/src" && rustc -V && cargo -V)
  echo "jcc32 RUSTFLAGS=$JCC"
  sha256sum "$out"/target-default/release/examples/fresh_call "$out"/target-jcc32/release/examples/fresh_call
  for e in ${EXAMPLES:-}; do
    sha256sum "$out"/target-default/release/examples/"$e" "$out"/target-jcc32/release/examples/"$e"
  done
} > "$out/STAGED.txt"
if cmp -s "$out"/target-default/release/examples/fresh_call "$out"/target-jcc32/release/examples/fresh_call; then
  echo "stage_tree.sh: the two layouts built the same binary; the JCC flag did not apply" >&2
  exit 1
fi
cat "$out/STAGED.txt"
