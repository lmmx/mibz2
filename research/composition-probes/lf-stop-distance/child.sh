#!/usr/bin/env bash
# Only the normal, unmodified ab child measures decode. This external arm
# selects a separately built decoder and checks the actual input digest.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; side=$3 ;;
    child) [[ $# == 4 ]] || exit 2; side=$2 ;;
    *) exit 2 ;;
esac
[[ $side == stock || $side == distance ]] || exit 2
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" "${CARGO_BUILD_TARGET:-}" | sha256sum)"
cache="$root/target/distance-reader-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/distance-build.XXXXXXXX")"
    for role in stock distance; do
        python3 -B "$here/transfer.py" "$work/$role" "$role"
        (
            cd "$work/$role"
            unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
            cargo build --quiet --release --locked --example ab --target-dir "$work/$role/target" >&2
        )
    done
    (
        cd "$work"
        sha256sum {stock,distance}/target/release/examples/ab > manifest
        printf 'reader pin %s\n' "$pin" >&2
        cat manifest >&2
    )
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
ab="$cache/$side/target/release/examples/ab"
if [[ $1 == validate ]]; then
    exec "$ab" validate --arms mibz2
fi
# The registry pins each .ab16 descriptor. The two executables read
# the same real bytes. No corpus identity is passed to the decoder.
if [[ ! -f "$cache/inputs/checked" ]]; then
    fresh="$(mktemp -d "$cache/inputs.XXXXXXXX")"
    "$root/target/release/examples/ab" gen "$fresh" 16 >&2
    python3 -B "$here/inputs.py" "$cache" "$fresh" >&2
    touch "$fresh/checked"
    mv -T "$fresh" "$cache/inputs"
fi
case $4 in
    */wikidata.bz2) file="$4"; expected=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 ;;
    */random.ab16|*/records.ab16|*/text.ab16)
        file="$cache/inputs/$(basename "$4" .ab16).bz2"
        read -r expected _ < "$4" ;;
    *) exit 2 ;;
esac
actual="$(sha256sum "$file")"
[[ ${actual%% *} == "$expected" ]] || exit 2
# Fork for fresh getrusage(self/children). An exec here would
# charge the shell's build and digest subprocesses to ab's CPU.
exe_sha="$(awk -v k="$side/target/release/examples/ab" '$2 == k {print $1}' "$cache/manifest")"
[[ $exe_sha =~ ^[0-9a-f]{64}$ ]] || exit 2
row="$("$ab" child mibz2 "$3" "$file")"
[[ ${row:0:1} == '{' && ${row: -1} == '}' ]] || exit 2
printf '{"reader_binary":"%s","reader_input":"%s","reader_pin":"%s",%s\n' \
    "$exe_sha" "$expected" "$pin" "${row:1}"
