#!/usr/bin/env bash
# Both external binaries (`stock-child` from unpatched HEAD and `probe-child` from the
# staged candidate overlay) share one Cargo target-dir during the single cold build.
# Both `validate --arms <arm>` and `child <arm> ...` execute the compiled child binaries.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# -ge 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in
    stock) name=stock ;;
    direct|unfused|fused) name=probe ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/direct-spell-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/direct-spell.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        python3 -B "$here/stage.py" "$work/stock" stock
        python3 -B "$here/stage.py" "$work/probe" probe
        cd "$work/stock"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/stock-child"
        cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
        cd "$work/probe"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/probe-child"
        rm -rf "$work/build" "$work/stock" "$work/probe"
        cd "$work"
        [[ "$(sha256sum stock-child | awk '{print $1}')" != "$(sha256sum probe-child | awk '{print $1}')" ]] || exit 2
        sha256sum stock-child probe-child >manifest
        echo "direct-spell $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
# Before any timed samples, run the untimed x4 SHA-256 exactness gate once per cache on
# both compiled binaries. The compiler-only validator needs no external corpus.
if [[ "$1" == child && ! -f "$cache/x4-ok" ]]; then
    (
        cd "$root"
        echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum --check --quiet
        "$cache/stock-child" check-direct-spell-x4
        "$cache/probe-child" check-direct-spell-x4
    ) >&2
    touch "$cache/x4-ok"
fi
exec "$cache/$name-child" "$@"
