#!/usr/bin/env bash
# stage_tree.sh REV OUT [PATCH...]  (map/harness.md; an optional v2 kit beside the frozen
# harness/stage.py and harness/build.sh, which remain the campaign's timing harness)
#
# REV's decoder (src, examples, tests, benches, Cargo.toml, Cargo.lock, rust-toolchain.toml,
# README.md) in OUT/src, each PATCH applied in order (a git diff, or a PATCH.py run as
# `python3 PATCH.py OUT/src` like harness/stage.py's), the whole-call child fresh_call.rs added as
# an example, built --release --locked in the two layouts: OUT/target-default and OUT/target-jcc32
# (the frozen build.sh's JCC-32B flags; `-x86-branches-within-32B-boundaries` builds the same
# binary byte for byte under 1.99.1). Never touches the repository's own tree or target.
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
for p in "$@"; do
  case "$p" in
    *.py) python3 "$(realpath "$p")" "$out/src" ;;
    *) git -C "$out/src" apply "$(realpath "$p")" ;;
  esac
done
rm -rf "$out/src/.git"
cp "$here/fresh_call.rs" "$out/src/examples/fresh_call.rs"
ex=(--example fresh_call)
for e in ${EXAMPLES:-}; do ex+=(--example "$e"); done
JCC='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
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
