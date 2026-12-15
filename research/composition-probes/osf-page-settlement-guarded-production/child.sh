#!/usr/bin/env bash
# Cooperative i9 child launcher for bench-osf-settled-guarded-i9.
# One cold build in the first discarded warmup; SHA-256 verified before every measured exec.
set -euo pipefail
[[ $# -ge 4 && $1 == child ]] || exit 2
case $3 in
  5|10) ;;
  *) exit 2 ;;
esac
case $2 in
  stock-lent|stock-whole) bin=stock-child ;;
  settle-lent|settle-whole) bin=settle-child ;;
  composed-lent|composed-whole) bin=composed-child ;;
  *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/osf-settled-guarded-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/osf-settled-guarded.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    for arm in stock settle composed; do
      python3 "$here/stage.py" "$work/$arm" "$arm" --i9-driver
      (
        cd "$work/$arm"
        cargo build --quiet --release --locked --example ab --target-dir "$work/t"
      )
      cp "$work/t/release/examples/ab" "$work/$arm-child"
    done
    cd "$work"
    sha256sum stock-child settle-child composed-child >manifest
    echo "osf-settled-guarded $pin $(cat manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/$bin" "$@"
