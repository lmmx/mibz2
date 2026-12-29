#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
arm=$1
corpus=${2:-train}
export DUMP=$W/$corpus.$arm.original FINAL=$W/$corpus.$arm.edited
test ! -e "$DUMP" && test ! -e "$FINAL" || exit 1
python3 "$D/stage.py" "$W" "$arm" export
"$W/$arm-export" "$W/$corpus.bz2" "$W/$corpus.ref" 1 > "$W/$corpus.$arm.export.csv"
sha256sum "$DUMP" "$FINAL"
if [[ "$arm" == f* ]]; then
    if test "$arm" != fr; then
        cmp "$W/$corpus.fr.original" "$DUMP"
        cmp "$W/$corpus.fr.edited" "$FINAL"
    fi
elif test "$arm" != stock; then
    cmp "$W/$corpus.stock.original" "$DUMP"
    cmp "$W/$corpus.stock.edited" "$FINAL"
fi
