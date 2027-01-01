#!/usr/bin/env bash
# ARM@child.sh for bench-safe-runs-i9: the streaming reader of 0.5.42 (stock) or the candidate (cand).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
cache="$root/target/safe-deferred-runs"
case $arm in
    stock-stream-D | cand-stream-D | stock-stream-J | cand-stream-J) ab_arm=mibz2 ;;
    *) exit 2 ;;
esac
build="${arm%%-*}-${arm##*-}"
if [[ $1 == validate ]]; then
    mkdir -p "$cache"
    python3 -B "$here/arms.py" "$build" "$cache" >&2
    exec "$cache/$build/ab" validate --arms "$ab_arm"
fi
[[ -f $file ]] || exit 2
exec "$cache/$build/ab" child "$ab_arm" "$threads" "$file"
