#!/usr/bin/env bash
set -euo pipefail
P=research/composition-probes/donor-retirement
out=target/donor-retirement
sed -e '/^struct Ink{/a\    struct Write { u dst,src,len,w; }; V<Write> writes;' \
    -e '/u owner=stack.empty()/a\        writes.push_back({x,src,len,owner==inf?1:p.at(owner).w});' \
    "$out/firstwrite.hpp" > "$out/record.hpp"
g++ "$@" -Wall -Wextra -std=c++17 -O2 -I "$out" "$P/retire.cpp" -o "$out/retire"
"$out/retire" "$out/runs" "$out/ref"
