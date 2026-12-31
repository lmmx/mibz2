#!/usr/bin/env bash
# ARM@child.sh for bench-streaming-8gbs-i9. A run is one fresh process that decodes one file
# once through the ordinary public streaming reader (`BzReader::parallel` via `std::io::Read`,
# ab arm `mibz2`) and reports ab's wall, last_byte_s, cpu, rss_kb, and output hash.
#
# `ab run` validates every arm before its first round: that call builds the arm and writes the
# two .made inputs (arms.py), so a timed child only maps a name to a finished file and execs ab.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
[[ $arm =~ ^(stock|cand)-(D|J)$ ]] || exit 2
cache="$root/target/streaming-8gbs-i9"
if [[ $1 == validate ]]; then
    python3 -B "$here/arms.py" "$arm" "$cache" >&2
    exec "$cache/$arm/ab" validate --arms mibz2
fi
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
exec "$cache/$arm/ab" child mibz2 "$threads" "$file"
