#!/usr/bin/env bash
# Cold-builds four zero-dispatch isolated `examples/ab` children once in the
# discarded warmup (`stock`, `w`, `e`, `ew`), checks their SHA-256 manifest on
# every measured invocation, and executes the requested arm.
set -euo pipefail
[[ $# -ge 4 && $1 == child && $3 == 10 ]] || exit 2
case $2 in
  stock_lent|stock_whole) bin=stock-child ;;
  w_lent)                 bin=w-child ;;
  e_lent)                 bin=e-child ;;
  ew_lent|ew_whole)       bin=ew-child ;;
  *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/interval-rle1-tilecrc-i9-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/interval-rle1-tilecrc-i9.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    python3 "$here/stage.py" "$work/stock" stock
    python3 "$here/stage.py" "$work/overlay" overlay
    (cd "$work/stock"   && RUSTFLAGS="--cap-lints=allow"                   cargo build --quiet --release --locked --example ab --target-dir "$work/t_s")
    (cd "$work/overlay" && RUSTFLAGS="--cap-lints=allow --cfg arm_w_only"  cargo build --quiet --release --locked --example ab --target-dir "$work/t_w")
    (cd "$work/overlay" && RUSTFLAGS="--cap-lints=allow --cfg arm_e_only"  cargo build --quiet --release --locked --example ab --target-dir "$work/t_e")
    (cd "$work/overlay" && RUSTFLAGS="--cap-lints=allow --cfg arm_ew_prod" cargo build --quiet --release --locked --example ab --target-dir "$work/t_ew")
    cd "$work"
    cp t_s/release/examples/ab  stock-child
    cp t_w/release/examples/ab  w-child
    cp t_e/release/examples/ab  e-child
    cp t_ew/release/examples/ab ew-child
    sha256sum stock-child w-child e-child ew-child >manifest
    echo "interval-rle1-tilecrc $pin $(cat manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/$bin" "$@"
