#!/usr/bin/env bash
# One of four separately linked ab builds. The driver has checked every digest.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 && $3 == 1 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in
    base) variant=base-default ;;
    base32) variant=base-jcc ;;
    direct) variant=lazy-default ;;
    direct32) variant=lazy-jcc ;;
    *) exit 2 ;;
esac
ab="$SEQ_BUILD/$variant/release/examples/ab"
if [[ $1 == validate ]]; then exec "$ab" validate --arms mibz2; fi
case $4 in
    *corpora/wikidata.bz2) input=$4 ;;
    */inputs/*.sha256)
        name=${4##*/}
        input="$SEQ_BUILD/in/${name%.sha256}.bz2" ;;
    *) exit 2 ;;
esac
exec "$ab" child mibz2 1 "$input"
