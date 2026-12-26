#!/usr/bin/env bash
# ab validates every external child before warmup and each measured batch.
# exec keeps the parent's thread census on the process that decodes.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in base | s | meter | meter-s | base32 | s32) ;; *) exit 2 ;; esac
here=research/composition-probes/direct-handoff-volume/i9
pin=$(git rev-parse HEAD)
cache="target/handoff-$pin"
if [[ $1 == validate ]]; then
    python3 -B "$here/prepare.py" "$pin" >&2
    if [[ -d "$cache/inputs" ]]; then
        python3 -B "$here/materialize.py" "$pin" >&2
    fi
    exec "$cache/$arm" validate --arms mibz2-whole
fi
case $3 in 1 | 8 | 10 | 20) ;; *) exit 2 ;; esac
file=${4##*/}
name=${file%.json}
[[ $4 == "$here/$name.json" ]] || exit 2
case $name in wikidata | wikidata-x4 | wikidata-distinct | text) ;; *) exit 2 ;; esac
[[ -f "$cache/sealed.json" ]] || exit 2
if [[ ! -d "$cache/inputs" ]]; then
    python3 -B "$here/materialize.py" "$pin" >&2
fi
unset AB_SHA256 AB_WALK_STATS
IFS= read -r HANDOFF_BINARY < "$cache/$arm.json"
export HANDOFF_BINARY
exec "$cache/$arm" child mibz2-whole "$3" "$cache/inputs/$name.bz2"
