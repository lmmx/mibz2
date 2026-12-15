#!/usr/bin/env bash
# The ab parent launches the same executable for both arms. Build it at the pin
# in the first discarded warmup. The child alone measures read, API and verify.
set -euo pipefail
[[ $# -ge 4 && $1 == child ]] || exit 2
case $2 in
  base) arm=mibz2-whole ;;
  cand)
    # Check the predeclared route AFTER running the candidate. The candidate
    # itself receives only the input bytes and the public thread argument.
    arm=wp-stream
    if [[ ${4##*/} == wikidata.bz2 && ( $3 == 10 || $3 == 20 ) ]]; then
      arm=wp-pool
    fi ;;
  *) exit 2 ;;
esac
shift 2
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/wp-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/wp.XXXXXXXX")"
  python3 "$here/stage.py" "$work/source"
  (
    cd "$work/source"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --locked --quiet --release --example ab --target-dir "$work/build" >&2
    cd "$work"
    sha256sum build/release/examples/ab > manifest
    echo "whole-pool: $pin $(cat manifest)" >&2
  )
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/build/release/examples/ab" child "$arm" "$@"
