#!/usr/bin/env bash
# ARM@child.sh for bench-sparse-open-stream-i9.
# Arms: stock-D, cand-D, stock-J, cand-J (ordinary BzReader::parallel Read = ab arm mibz2),
# cand-lent-D (BufRead::fill_buf diagnostic = mibz2-mem-lent), stock-inmem-D (mibz2-inmem control).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
cache="$root/target/sparse-open-stream-i9"
case $arm in
    stock-D) build=stock-D; ab_arm=mibz2 ;;
    cand-D) build=cand-D; ab_arm=mibz2 ;;
    stock-J) build=stock-J; ab_arm=mibz2 ;;
    cand-J) build=cand-J; ab_arm=mibz2 ;;
    cand-lent-D) build=cand-D; ab_arm=mibz2-mem-lent ;;
    stock-inmem-D) build=stock-D; ab_arm=mibz2-inmem ;;
    *) exit 2 ;;
esac
if [[ $1 == validate ]]; then
    mkdir -p "$cache"
    python3 -B "$here/arms.py" "$build" "$cache" >&2
    exec "$cache/$build/ab" validate --arms "$ab_arm"
fi
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
exec "$cache/$build/ab" child "$ab_arm" "$threads" "$file"
