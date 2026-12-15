#!/usr/bin/env bash
# Cold build of four separate zero-dispatch ab binaries in the first discarded warmup,
# manifest-checked before every measured child. No grants, no mode switches, no runtime dispatch.
set -euo pipefail
[[ $# -ge 4 && $1 == child && $3 == 10 ]] || exit 2
case $2 in
  stock|e_wide|ber_wide|full_wide) arm=$2 ;;
  *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/flat-outq-wide-spell-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/flat-outq-wide-spell.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $root/corpora/wikidata.bz2" | sha256sum --check --quiet
    for a in stock e_wide ber_wide full_wide; do
      python3 "$here/stage.py" "$a" "$work/$a" --ab
      (cd "$work/$a" && cargo build --quiet --release --locked --example ab --target-dir "$work/t-$a")
      cp "$work/t-$a/release/examples/ab" "$work/$a-child"
    done
    cd "$work"
    sha256sum stock-child e_wide-child ber_wide-child full_wide-child >manifest
    echo "flat-outq-wide-spell $pin $(cat manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
shift 2
exec "$cache/$arm-child" child mibz2-inmem-lent "$@"
