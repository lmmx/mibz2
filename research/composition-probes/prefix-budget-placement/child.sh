#!/usr/bin/env bash
# Both external arms, including validation, execute one staged ab.
# Only that executable times read, API, verify and process CPU.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# -ge 4 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
[[ $arm == mibz2-whole || $arm == budget ]] || exit 2
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/placement-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/placement.XXXXXXXX")"
    python3 -B "$here/transfer.py" "$work/source"
    (
        cd "$work/source"
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        cargo build --quiet --release --locked --features pooled-division --example ab \
            --target-dir "$work/build" >&2
        cd "$work"
        sha256sum build/release/examples/ab > manifest
        echo "placement: $pin $(cat manifest)" >&2
    )
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/build/release/examples/ab" "$@"
