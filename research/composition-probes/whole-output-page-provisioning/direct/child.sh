#!/usr/bin/env bash
# Controlled physical comparison wrapper for bench-direct-output-hugetlb-i9.
# Builds ONE staged release ab binary from the exact checked-out pin on the first
# discarded warmup, verifies its SHA-256 on every invocation, and execs the exact
# same binary and the same arm (mibz2-whole-traced: production decode_parallel plus
# its route) for both arms, varying only exec-time
# GLIBC_TUNABLES=glibc.malloc.hugetlb=1.
set -euo pipefail
[[ $# -ge 4 && $1 == child ]] || exit 2

arm_name="$2"
file="$4"
shift 2

case "$arm_name" in
  direct-plain) hugetlb=0 ;;
  direct-hugetlb) hugetlb=1 ;;
  *)
    echo "unknown arm: $arm_name" >&2
    exit 2
    ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/wodp-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/wodp.XXXXXXXX")"
  python3 "$here/stage.py" "$work/source" "$pin"
  (
    cd "$work/source"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --locked --quiet --release --example ab --target-dir "$work/build" >&2
    cd "$work"
    sha256sum build/release/examples/ab > manifest
    echo "direct-output-hugetlb: $pin $(cat manifest)" >&2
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

if [[ $hugetlb -eq 1 ]]; then
  export GLIBC_TUNABLES=glibc.malloc.hugetlb=1
else
  unset GLIBC_TUNABLES
fi

exec "$cache/build/release/examples/ab" child mibz2-whole-traced "$@"
