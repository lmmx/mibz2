#!/usr/bin/env bash
# ARM@child.sh for bench-inmem-high-concurrency-i9: BzReader::parallel_in_memory read through
# BufRead::fill_buf (lent) or Read::read (read), of master before the change (stock) or the candidate (cand).
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
cache="$root/target/inmem-high-concurrency-i9"
case $arm in
    stock-lent-D | cand-lent-D | stock-lent-J | cand-lent-J) ab_arm=mibz2-inmem-lent ;;
    stock-read-D | cand-read-D) ab_arm=mibz2-inmem ;;
    *) exit 2 ;;
esac
build="${arm%%-*}-${arm##*-}"
if [[ $1 == validate ]]; then
    mkdir -p "$cache"
    python3 -B "$here/arms.py" "$build" "$cache" >&2
    exec "$cache/$build/ab" validate --arms "$ab_arm"
fi
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
# 13 and 14 are three and four threads pinned one a core (CPUs 0 to 9 are ten cores on the i9)
pin=()
case $threads in
    13 | 14) threads=$((threads - 10)) pin=(taskset -c "0-$((threads - 1))") ;;
esac
exec "${pin[@]}" "$cache/$build/ab" child "$ab_arm" "$threads" "$file"
