#!/usr/bin/env bash
# ARM@child.sh for bench-strip-constructor-lb64-i9 (README.md). A run is one fresh process that
# decodes one file once through decode_parallel (`mibz2-whole`) and reports ab's own spans.
#
# `ab run` validates every arm before its first round: that call builds the arm and writes the two
# .made inputs (arms.py), so a timed child only maps a name to a finished file and execs ab.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
[[ $arm =~ ^(stock|h81|b2v9|lb64)-(D|J)$ ]] || exit 2
cache="$root/target/strip-constructor-lb64-i9"
if [[ $1 == validate ]]; then
    python3 -B "$here/arms.py" "$arm" "$cache" >&2
    exec "$cache/$arm/ab" validate --arms mibz2-whole
fi
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
exec "$cache/$arm/ab" child mibz2-whole "$threads" "$file"
