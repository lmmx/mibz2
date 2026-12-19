#!/usr/bin/env bash
# Controlled physical comparison wrapper for bench-direct-prefault-i9.
# Builds ONE staged release ab binary from the exact checked-out pin on the first
# discarded warmup, verifies its SHA-256 on every invocation, and execs:
#   - direct-plain      -> mibz2-whole-plain (unmodified shipped decode_parallel)
#   - direct-worker-mpw -> mibz2-whole-mpw   (worker-side MADV_POPULATE_WRITE inside
#                                             Work::Finish when shape.capacity >= 16 MiB)
# `ab` asks every external child `validate --arms ARM` before it runs (`RunArm::parse`,
# both `ab run` and `ab validate run`); that builds the same staged binary and replies
# for the matching internal arm.
set -euo pipefail
case ${1:-} in
  validate)
    [[ $# -eq 3 && $2 == --arms ]] || exit 2
    arm_name=$3
    file=
    ;;
  child)
    [[ $# -ge 4 ]] || exit 2
    arm_name=$2
    file=$4
    shift 2
    ;;
  *) exit 2 ;;
esac

case "$arm_name" in
  direct-plain) inner_arm=mibz2-whole-plain ;;
  direct-worker-mpw) inner_arm=mibz2-whole-mpw ;;
  *)
    echo "unknown arm: $arm_name" >&2
    exit 2
    ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/wop-mpw-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/wop-mpw.XXXXXXXX")"
  python3 "$here/stage.py" "$work/source" "$pin"
  (
    cd "$work/source"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --locked --quiet --release --example ab --target-dir "$work/build" >&2
    cd "$work"
    sha256sum build/release/examples/ab > manifest
    echo "direct-prefault: $pin $(cat manifest)" >&2
  )
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)

if [[ ${file##*/} == wikidata.bz2 ]]; then
  export WHOLE_REPEAT_4=1
else
  unset WHOLE_REPEAT_4
fi

unset GLIBC_TUNABLES

if [[ -z $file ]]; then
  exec "$cache/build/release/examples/ab" validate --arms "$inner_arm"
fi
exec "$cache/build/release/examples/ab" child "$inner_arm" "$@"
