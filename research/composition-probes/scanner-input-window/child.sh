#!/usr/bin/env bash
# ARM@child.sh for bench-scanner-input-window-i9 (README.md, i9 registration).
#
# window: the pin's ab, `mibz2`. copied: ab at the base commit, built once into a cache keyed by
# both commits and the compiler. Both read the same files.
set -euo pipefail
BASE=371555799c7d587f57388020af37941104d6e313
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
cache="$root/target/input-window-${stamp%% *}"
if [[ ! -d $cache ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/input-window.XXXXXXXX")"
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
        echo "input-window base $BASE pin $pin"; cat manifest
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
case $name in
    window) exe=$ab ;;
    copied) exe="$cache/base-ab" ;;
    *) exit 2 ;;
esac
if [[ $1 == validate ]]; then
    exec "$exe" validate --arms mibz2
fi
exec "$exe" child mibz2 "$t" "$file"
