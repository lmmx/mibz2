#!/usr/bin/env bash
# ARM@child.sh for bench-release-0538-text-8t-i9 (README.md).
#
# candidate: the pin's ab, `mibz2`. base: ab at v0.5.37, built once into a cache keyed by
# both commits and the compiler. Both read the same files.
set -euo pipefail
BASE=726072171020517853f96e9714f7ac6af80faf56
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; name=$3 ;;
    child) [[ $# == 4 ]] || exit 2; name=$2; t=$3; file=$4 ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
ab="$root/target/release/examples/ab"
[[ -x $ab ]] || exit 2
stamp="$(printf '%s\n' "$pin" "$BASE" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/release-0538-text-${stamp%% *}"
if [[ ! -d $cache ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/release-0538-text.XXXXXXXX")"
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
        cd "$work"
        sha256sum base-ab > manifest
        echo "release-0538-text base $BASE pin $pin"; cat manifest
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
case $name in
    candidate) exe=$ab ;;
    base) exe="$cache/base-ab" ;;
    *) exit 2 ;;
esac
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms mibz2
fi
exec "$exe" child mibz2 "$t" "$file"
