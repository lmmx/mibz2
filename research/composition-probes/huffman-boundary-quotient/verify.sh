#!/usr/bin/env bash
set -euo pipefail
d=$(realpath "$1")
shift
for a in "$@"; do
    echo "$a"
    "$d/$a/probe" "$d/../wiki" prove
    sum=$("$d/$a/probe" "$d/../wiki" damage | sha256sum)
    echo "$sum"
    test "${sum%% *}" = 8eb3bc35217aff61ddb7fcc26b71cf1cd7d44259aa87514df85e300d3eb8b0bc
    "$d/$a/probe" "$d/../wiki" decode | cmp - "$d/../ref"
done
