#!/usr/bin/env bash
# Compiled dry-run repair of the historical lent contract. No active recipe.
set -euo pipefail
mode="${1:-}"
case "$mode" in
    validate)
        [[ $# == 3 && $2 == --arms ]] || exit 2
        arm=$3
        ;;
    child)
        [[ $# -ge 4 && $3 == 10 ]] || exit 2
        arm=$2
        shift 2
        ;;
    *) exit 2 ;;
esac
case "$arm" in
    stock|e_wide|ber_wide|full_wide) ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
git -C "$root" diff --quiet "$pin" -- "$here"/{stage.py,commit.rs,tour_wide_settle.rs,child.sh}
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/flat-outq-wide-spell-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/flat-outq-wide-spell.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        for candidate in stock e_wide ber_wide full_wide; do
            python3 -B "$here/stage.py" "$candidate" "$work/$candidate" --ab
            (
                cd "$work/$candidate"
                cargo build --quiet --release --locked --example ab --target-dir "$work/build"
            )
            cp "$work/build/release/examples/ab" "$work/$candidate-child"
        done
        cd "$work"
        sha256sum stock-child e_wide-child ber_wide-child full_wide-child >manifest
        [[ "$(cut -d ' ' -f 1 manifest | sort -u | wc -l)" == 4 ]]
        echo "flat-outq-wide-spell $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
if [[ $mode == validate ]]; then
    exec "$cache/$arm-child" validate --arms mibz2-inmem-lent
fi
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $2" | sha256sum --check --quiet
exec "$cache/$arm-child" child mibz2-inmem-lent "$@"
