#!/usr/bin/env bash
# ARM@child.sh for bench-c4-combined-trims-i9. A run is one fresh process that decodes one file once
# through decode_parallel (`mibz2-whole`) and reports ab's own spans.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
[[ $arm =~ ^(stock|trims)-(D|J)$ ]] || exit 2
cache="$root/target/c4-combined-trims-i9"
if [[ $1 == validate ]]; then
    python3 -B "$here/arms.py" "$arm" "$cache" >&2
    exec "$cache/$arm/ab" validate --arms mibz2-whole
fi
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
exec "$cache/$arm/ab" child mibz2-whole "$threads" "$file"
