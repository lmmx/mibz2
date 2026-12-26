#!/usr/bin/env bash
# Builds the matched AOT arms from immutable master a60552ac + verified patches.
# The timed child is unmodified examples/ab mibz2-whole 10.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# == 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in stock-aot-D|stock-aot-J|h81-aot-D|h81-aot-J|comb-aot-D|comb-aot-J) ;; *) exit 2 ;; esac
key=$(sha256sum "$here/child.sh" "$here/inputs.py" \
      "$here/../patches/safe-arch-lock.patch" \
      "$here/../patches/h81-4027-aot.patch" \
      "$here/../patches/combined-h81-lb64.patch" | sha256sum | cut -d' ' -f1)
cache=$root/target/combined-h81-lb64-i9/$key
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
test -x "$exe"
if [[ ! -f $x4 ]]; then
    tmp=$(mktemp "$cache/x4.XXXXXXXX")
    cat -- "$4" "$4" "$4" "$4" > "$tmp"
    [[ $(sha256sum "$tmp" | cut -d' ' -f1) == "$want" ]] || exit 2
    mv -- "$tmp" "$x4"
fi
exec "$exe" child mibz2-whole 10 "$x4"
