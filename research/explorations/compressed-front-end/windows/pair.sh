#!/bin/sh
# usage: pair.sh [SIM ARGS]   the kernel on the two blocks that the stop rules name: cargo 11, then text 11, each after block 10
d=$(dirname "$0")
"$d/price.sh" "${K:-windows}" other/cargo 9 1 29446680 32731835 -- "$@" | grep -v "^moves"
"$d/price.sh" "${K:-windows}" other/text 9 1 13136657 14320484 -- "$@" | grep -v "^moves\|^region"
