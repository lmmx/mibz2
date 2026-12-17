#!/usr/bin/env bash
# ARM@child.sh for bench-contiguous-large-output-i9 (README.md, the frozen registration).
#
# fixed-whole: the pin's ab, `mibz2-whole` (decode_parallel, the direct contiguous route that
# reserves the whole estimate and grows between epochs). master-whole: the frozen 0.5.33
# candidate's own ab (c85b6d2c), built once into a cache keyed by both commits and the
# compiler: its route fills 1 GiB, discards it and decodes again past 1 GiB. Both read a
# materialised copy of a .concat corpus (the members' bytes in order), made once a cache.
set -euo pipefail
BASE=c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $name in
    fixed-whole | master-whole) ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/large-output-${stamp%% *}"
if [[ ! -d $cache ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/large-output.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        mkdir "$work/src"
        git -C "$root" archive "$BASE" | tar -x -C "$work/src"
        cd "$work/src"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/base-ab"
        rm -rf "$work/build" "$work/src"
        cd "$work"
        sha256sum base-ab > manifest
        echo "large-output base $BASE pin $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
case $name in
    fixed-whole) exe=$ab ;;
    master-whole) exe="$cache/base-ab" ;;
esac
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms mibz2-whole
fi
input=$file
if [[ $file == *.concat ]]; then
    flat="$cache/$(basename "${file%.concat}").bz2"
    if [[ ! -f $flat ]]; then
        (cd "$root" && while IFS= read -r m; do [[ -n $m ]] && cat "$m"; done < "$file") > "$flat.part"
        mv "$flat.part" "$flat"
    fi
    input=$flat
fi
exec "$exe" child mibz2-whole "$t" "$input"
