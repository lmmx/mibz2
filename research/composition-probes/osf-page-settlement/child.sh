#!/usr/bin/env bash
# One cold build in the first discarded warmup. No granted information
# enters stock, base or earn. All measured processes receive the same path.
set -euo pipefail
[[ $# -ge 4 && $1 == child && $3 == 10 ]] || exit 2
case $2 in
  stock) name=stock ;;
  base|whole|local|earn) name=probe ;;
  *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/osf-pages-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/osf-pages.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    python3 "$here/stage.py" "$work/stock" stock
    python3 "$here/stage.py" "$work/probe" probe
    cd "$work/stock"
    cargo build --quiet --release --locked --example ab --target-dir "$work/s"
    cd "$work/probe"
    cargo build --quiet --release --locked --example ab --example grant --target-dir "$work/p"
    cd "$work"
    echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $root/corpora/wikidata.bz2" | sha256sum --check --quiet
    p/release/examples/grant "$root/corpora/wikidata.bz2" starts
    echo "c2b9a0ea6ae4e69eaae406a9f8d622d4143c5b9fec1327f6d9c8407aa130c5ad  starts" | sha256sum --check --quiet
    cp s/release/examples/ab stock-child
    cp p/release/examples/ab probe-child
    sha256sum stock-child probe-child starts >manifest
    echo "osf pages $pin $(cat manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
export CHECKPOINT_HINTS="$cache/starts"
exec "$cache/$name-child" "$@"
