#!/usr/bin/env bash
# Cooperative i9 child launcher for bench-osf-settled-guarded-i9.
# Builds all four staged fat-LTO `ab` binaries once (sharing one Cargo target dir during
# `validate` or warmup 0) and SHA-256 verifies the manifest before every exec.
set -euo pipefail
case ${1:-} in
  validate)
    [[ $# -eq 3 && $2 == --arms ]] || exit 2
    arm=$3
    ;;
  child)
    [[ $# -ge 4 ]] || exit 2
    arm=$2
    case $3 in
      10) ;;
      *) exit 2 ;;
    esac
    ;;
  *) exit 2 ;;
esac
case $arm in
  stock-lent|stock-whole) bin=stock-child ;;
  settle-lent|settle-whole) bin=settle-child ;;
  selfdesc-lent|selfdesc-whole) bin=selfdesc-child ;;
  composed-lent|composed-whole) bin=composed-child ;;
  *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
  "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/osf-settled-guarded-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/osf-settled-guarded.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    for a in stock settle selfdesc composed; do
      python3 -B "$here/stage.py" "$work/$a" "$a" --i9-driver
      (
        cd "$work/$a"
        cargo build --quiet --release --locked --example ab --target-dir "$work/t"
      )
      cp "$work/t/release/examples/ab" "$work/$a-child"
    done
    cd "$work"
    rm -rf "$work/t" "$work/stock" "$work/settle" "$work/selfdesc" "$work/composed"
    sha256sum stock-child settle-child selfdesc-child composed-child >manifest
    [[ "$(awk '{print $1}' manifest | sort -u | wc -l)" -eq 4 ]] || {
      echo "osf-settled-guarded: expected 4 distinct child binaries"
      cat manifest
      exit 2
    }
    echo "osf-settled-guarded $pin $(cat manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/$bin" "$@"
