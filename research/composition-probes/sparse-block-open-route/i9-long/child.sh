#!/usr/bin/env bash
# ARM@child.sh for bench-sparse-open-long-i9: ordinary BzReader::parallel through Read (ab arm mibz2).
# stock-pause-D and cand-pause-D ask for 1 MiB at a time and sleep 3 ms after each read.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
cache="$root/target/sparse-open-long-i9"
unset AB_PAUSE_MS AB_READ_BUF
case $arm in
    stock-D | cand-D | stock-J | cand-J) build=$arm ;;
    stock-pause-D | cand-pause-D) build=${arm/-pause/}; export AB_PAUSE_MS=3 AB_READ_BUF=1048576 ;;
    *) exit 2 ;;
esac
if [[ $1 == validate ]]; then
    mkdir -p "$cache"
    python3 -B "$here/arms.py" "$build" "$cache" >&2
    exec "$cache/$build/ab" validate --arms mibz2
fi
[[ $file == *.made ]] || exit 2
file="$cache/$(basename "$file" .made).bz2"
[[ -f $file ]] || exit 2
exec "$cache/$build/ab" child mibz2 "$threads" "$file"
