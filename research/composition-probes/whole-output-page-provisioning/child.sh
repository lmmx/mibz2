#!/usr/bin/env bash
# Controlled physical comparison wrapper for bench-whole-output-hugetlb-i9.
# Builds ONE staged release ab binary from the exact checked-out pin on the first
# discarded warmup, verifies its SHA-256 on every invocation, and execs the exact
# same binary across all five arms, varying only the whole-output route and
# exec-time GLIBC_TUNABLES=glibc.malloc.hugetlb=1.
set -euo pipefail
[[ $# -ge 4 && $1 == child ]] || exit 2

arm_name="$2"
threads="$3"
file="$4"
shift 2

is_wikidata=0
if [[ ${file##*/} == wikidata.bz2 ]]; then
  is_wikidata=1
fi

hugetlb=0
case "$arm_name" in
  stock-plain)
    ab_arm=mibz2-whole
    ;;
  stock-hugetlb)
    ab_arm=mibz2-whole
    hugetlb=1
    ;;
  pool-plain)
    if [[ $is_wikidata -eq 1 && $threads -ge 10 ]]; then
      ab_arm=wo-pool-must
    else
      ab_arm=wo-stream-must
    fi
    ;;
  pool-hugetlb)
    hugetlb=1
    if [[ $is_wikidata -eq 1 && $threads -ge 10 ]]; then
      ab_arm=wo-pool-must
    else
      ab_arm=wo-stream-must
    fi
    ;;
  pool-econ-hugetlb)
    hugetlb=1
    if [[ $is_wikidata -eq 1 && $threads -ge 10 ]]; then
      ab_arm=wo-pool-econ-must
    else
      ab_arm=wo-stream-must
    fi
    ;;
  *)
    echo "unknown arm: $arm_name" >&2
    exit 2
    ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/wopp-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/wopp.XXXXXXXX")"
  python3 "$here/stage.py" "$work/source" "$pin"
  (
    cd "$work/source"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --locked --quiet --release --example ab --target-dir "$work/build" >&2
    cd "$work"
    sha256sum build/release/examples/ab > manifest
    echo "whole-output-page-provisioning: $pin $(cat manifest)" >&2
  )
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)

unset WHOLE_FORCE_WORKERS WHOLE_FORCE_COPIERS
if [[ $is_wikidata -eq 1 ]]; then
  export WHOLE_REPEAT_4=1
else
  unset WHOLE_REPEAT_4
fi

if [[ $hugetlb -eq 1 ]]; then
  export GLIBC_TUNABLES=glibc.malloc.hugetlb=1
else
  unset GLIBC_TUNABLES
fi

exec "$cache/build/release/examples/ab" child "$ab_arm" "$@"
