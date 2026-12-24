#!/usr/bin/env bash
# ARM@child.sh for bench-heavy-tail-huff-i9 (README.md, i9 registration).
#
# wide: the pin's ab, `mibz2`. narrow: ab at the base commit, built once into a cache keyed by
# both commits and the compiler. Both read the same files. A .tool descriptor names a file of
# the pinned Rust toolchain, its SHA-256 and a repeat count: the file's bytes, repeated, are
# compressed once a cache with bzip2 -9.
set -euo pipefail
BASE=db20935fbd58a85f7134feb48366f389027abe8d
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $name in
    wide | narrow) ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/heavy-tail-${stamp%% *}"
if [[ ! -d $cache ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/heavy-tail.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        git -C "$root" cat-file -e "$BASE^{commit}" 2>/dev/null \
            || git -C "$root" fetch -q --no-tags --depth=1 origin "$BASE"
        mkdir "$work/src"
        git -C "$root" archive "$BASE" | tar -x -C "$work/src"
        cd "$work/src"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/base-ab"
        rm -rf "$work/build" "$work/src"
        sysroot="$(cd "$root" && rustc --print sysroot)"
        for d in "$here"/*.tool; do
            read -r path want times < "$d"
            echo "$want  $sysroot/$path" | sha256sum --check --quiet
            for ((i = 0; i < times; i++)); do cat "$sysroot/$path"; done \
                | bzip2 -9 > "$work/$(basename "${d%.tool}").bz2"
        done
        cd "$work"
        sha256sum base-ab ./*.bz2 > manifest
        echo "heavy-tail base $BASE pin $pin"; cat manifest
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
case $name in
    wide) exe=$ab ;;
    narrow) exe="$cache/base-ab" ;;
esac
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms mibz2
fi
input=$file
[[ $file == *.tool ]] && input="$cache/$(basename "${file%.tool}").bz2"
exec "$exe" child mibz2 "$t" "$input"
