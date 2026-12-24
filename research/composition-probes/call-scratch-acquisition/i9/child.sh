#!/usr/bin/env bash
# ARM@child.sh for bench-call-scratch-i9 (README.md, the frozen registration).
# cand-whole: the pin's own ab. stock-whole: the baseline's ab, built once into a cache keyed by
# both commits, the compiler and the flags. Both run `mibz2-whole` (the public decode_parallel).
# A .stream descriptor names one member of a multi-stream corpus (file, offset, length, SHA-256),
# a .concat one file a line; each is made once in the cache and checked, the same file for both arms.
set -euo pipefail
BASE=8cc3954e253cae5d514de5836eddbbcaa769ce29
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $name in cand-whole | stock-whole) ;; *) exit 2 ;; esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/call-scratch-${stamp%% *}"
if [[ ! -d $cache ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/call-scratch.XXXXXXXX")"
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
        echo "call-scratch base $BASE pin $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
case $name in
    cand-whole) exe=$ab ;;
    stock-whole) exe="$cache/base-ab" ;;
esac
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms mibz2-whole
fi
input=$file
case $file in
    *.stream)
        input="$cache/$(basename "${file%.stream}").bz2"
        if [[ ! -f $input ]]; then
            read -r member offset length want < "$file"
            tail -c "+$((offset + 1))" "$root/$member" | head -c "$length" > "$input.part" || true
            [[ "$(sha256sum < "$input.part")" == "$want  -" ]] || exit 2
            mv "$input.part" "$input"
        fi
        ;;
    *.concat)
        input="$cache/$(basename "${file%.concat}").bz2"
        if [[ ! -f $input ]]; then
            (cd "$root" && while IFS= read -r m; do [[ -n $m ]] && cat "$m"; done < "$file") > "$input.part"
            mv "$input.part" "$input"
        fi
        ;;
esac
exec "$exe" child mibz2-whole "$t" "$input"
