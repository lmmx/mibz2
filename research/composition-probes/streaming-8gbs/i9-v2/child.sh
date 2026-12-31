#!/usr/bin/env bash
# ARM@child.sh for bench-streaming-8gbs-v2-i9. A run is one fresh process that decodes one file
# once and reports ab's wall, last_byte_s, read_s (for in-memory arms), cpu, rss_kb, and hash.
#
# Arms:
#   stock-D, stock-J  -> v0.5.42 BzReader::parallel via Read (ab arm mibz2)
#   cand-D,  cand-J   -> StreamPool v2 BzReader::parallel via Read (ab arm mibz2)
#   cand-lent-D       -> StreamPool v2 BzReader::parallel via BufRead::fill_buf (mibz2-mem-lent)
#   inmem-D           -> v0.5.42 BzReader::parallel_in_memory via Read (mibz2-inmem)
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2; threads=$3; file=$4 ;;
    *) exit 2 ;;
esac
case $arm in
    stock-D|stock-J|cand-D|cand-J)
        bin_arm="$arm"
        ab_arm="mibz2"
        ;;
    cand-lent-D)
        bin_arm="cand-D"
        ab_arm="mibz2-mem-lent"
        ;;
    inmem-D)
        bin_arm="stock-D"
        ab_arm="mibz2-inmem"
        ;;
    *) exit 2 ;;
esac
cache="$root/target/streaming-8gbs-v2-i9"
if [[ $1 == validate ]]; then
    python3 -B "$here/arms.py" "$bin_arm" "$cache" >&2
    exec "$cache/$bin_arm/ab" validate --arms "$ab_arm"
fi
case $file in
    *.made) file="$cache/$(basename "$file" .made).bz2" ;;
esac
[[ -f $file ]] || exit 2
exec "$cache/$bin_arm/ab" child "$ab_arm" "$threads" "$file"
