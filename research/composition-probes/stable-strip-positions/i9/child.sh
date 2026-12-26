#!/usr/bin/env bash
# Validation builds the source-checked arms. The registered child is ab itself.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in base|ordered|base32|ordered32) ;; *) exit 2 ;; esac
key=$(sha256sum "$here/child.sh" "$here/inputs.py" "$here/../w1.py" "$here/../w1.rs" |
      sha256sum | cut -d' ' -f1)
cache=$root/target/ordered-rank-j3/$key
work=$cache/$arm
exe=$work/build/release/examples/ab
want=0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e
x4=$cache/$want.bz2
if [[ $1 == validate ]]; then
    if [[ -f $x4 ]]; then
        [[ $(sha256sum "$x4" | cut -d' ' -f1) == "$want" ]] || exit 2
    fi
    python3 -B "$here/inputs.py" "$arm" "$work"
    exec "$exe" validate --arms mibz2-whole
fi
# The parent verifies the x1 digest each batch. Publish only the exact four
# concatenated, compressed streams. No decoded bytes or index are cached.
test -x "$exe"
if [[ ! -f $x4 ]]; then
    tmp=$(mktemp "$cache/x4.XXXXXXXX")
    cat -- "$4" "$4" "$4" "$4" > "$tmp"
    [[ $(sha256sum "$tmp" | cut -d' ' -f1) == "$want" ]] || exit 2
    mv -- "$tmp" "$x4"
fi
exec "$exe" child mibz2-whole 10 "$x4"
