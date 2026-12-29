#!/usr/bin/env bash
# ARM@child.sh for bench-wide-symbol-front-i9 (README.md). Every run is a fresh process that
# decodes once, through decode_parallel (`mibz2-whole`).
#
# wide-whole: the pin's own ab. base-whole: the ab of the plan's registered baseline, built once
# into a cache keyed by both commits, the compiler and the flags. Both read the same files:
# a .concat corpus is its members in order, a .made one is written by inputs.py, which refuses
# any bytes but the registered ones; each is made once a cache.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $name in
    wide-whole | base-whole) ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
plan="${WIDE_FRONT_PLAN:-$root/bench/cooperative/bench-wide-symbol-front-i9.json}"
BASE="$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["roles"]["baseline"])' "$plan")"
[[ $BASE =~ ^[0-9a-f]{40}$ ]] || exit 2
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/wide-front-${stamp%% *}"
if [[ ! -d $cache ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/wide-front.XXXXXXXX")"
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
        echo "wide-front base $BASE pin $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
case $name in
    wide-whole) exe=$ab ;;
    base-whole) exe="$cache/base-ab" ;;
esac
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms mibz2-whole
fi
input=$file
case $file in
    *.concat | *.made)
        stem="$(basename "${file%.*}")"
        flat="$cache/$stem.bz2"
        if [[ ! -f $flat ]]; then
            if [[ $file == *.made ]]; then
                python3 -I "$here/inputs.py" "$(cat "$root/$file")" "$flat" >&2
            else
                (cd "$root" && while IFS= read -r m; do [[ -n $m ]] && cat "$m"; done < "$file") > "$flat.part"
                mv "$flat.part" "$flat"
            fi
        fi
        input=$flat
        ;;
esac
exec "$exe" child mibz2-whole "$t" "$input"
