#!/usr/bin/env bash
# Cooperative i9-10900K external child for `bench-interval-rle1-tilecrc-i9`.
#
# Builds four zero-dispatch isolated `examples/ab` binaries (`stock`, `w`, `e`, `ew`)
# sharing one Cargo `--target-dir` (compiling dependencies once), cached per exact
# `(HEAD, rustc -vV, RUSTFLAGS, CARGO_ENCODED_RUSTFLAGS)` with SHA-256 manifest verification.
# Both `validate --arms <arm>` and `child <arm> 10 <file>` execute the compiled binary itself.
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
    ;;
  *)
    exit 2
    ;;
esac

case "$arm" in
  stock_lent|stock_whole) bin=stock-child ;;
  w_lent|w_whole)         bin=w-child ;;
  e_lent|e_whole)         bin=e-child ;;
  ew_lent|ew_whole)       bin=ew-child ;;
  *) echo "unknown arm: $arm" >&2; exit 2 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
  "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/interval-rle1-tilecrc-i9-${stamp%% *}"

if [[ ! -d "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/interval-rle1-tilecrc-i9.XXXXXXXX")"
  trap 'rm -rf "$work"' EXIT
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    shared_target="$work/t_shared"
    for variant in stock w e ew; do
      python3 -B "$here/stage.py" "$work/src-$variant" "$variant"
      (
        cd "$work/src-$variant"
        cargo build --quiet --release --locked --example ab --target-dir "$shared_target"
      )
      cp "$shared_target/release/examples/ab" "$work/${variant}-child"
      (
        cd "$work/src-$variant"
        cargo clean --quiet --release -p mibz2 --target-dir "$shared_target"
      )
    done
    rm -rf "$shared_target" "$work/src-stock" "$work/src-w" "$work/src-e" "$work/src-ew"
    cd "$work"
    sha256sum stock-child w-child e-child ew-child >manifest
    unique="$(awk '{print $1}' manifest | sort -u | wc -l)"
    [[ "$unique" == 4 ]] || { echo "expected 4 distinct arm binaries, got $unique" >&2; exit 2; }
    echo "interval-rle1-tilecrc $pin $(tr '\n' ' ' <manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
  trap - EXIT
fi

(cd "$cache" && sha256sum --check --quiet manifest)

if [[ "$mode" == validate ]]; then
  exec "$cache/$bin" validate --arms "$arm"
fi

exec "$cache/$bin" "$@"
