#!/usr/bin/env bash
# Held-out inputs: 18 MB prefixes of files the census and the screen did not read.
# usage: heldout.sh DIR
set -euo pipefail
d=$1; mkdir -p "$d"
mk() { local out=$1; shift; { cat -- "$@" 2>/dev/null || true; } | head -c 18000000 | bzip2 -9 > "$d/$out.bz2"; }
mapfile -t cc < <(find /usr/lib/gcc /usr/libexec/gcc -name 'cc1*' -o -name lto1 -type f 2>/dev/null | sort)
mapfile -t so < <(find /usr/lib/x86_64-linux-gnu -maxdepth 1 -name '*.so.*' -type f ! -name '*icu*' | sort)
mapfile -t ar < <(find /usr/lib/x86_64-linux-gnu -name '*.a' -type f | sort)
mapfile -t rlib < <(find "$(rustc --print sysroot)" -name '*.rlib' | sort)
mapfile -t rso < <(find "$(rustc --print sysroot)" -name 'librustc_driver*.so' | sort)
mapfile -t pl < <(find /usr/share/perl /usr/lib/x86_64-linux-gnu/perl* -type f | sort)
mapfile -t doc < <(find /usr/share/doc /usr/share/man -type f ! -name '*.gz' | sort)
node=$(readlink -f "$(command -v node)")
mk cc1 "${cc[@]}"; mk node "$node"; mk libs "${so[@]}"; mk archives "${ar[@]}"; mk rlibs "${rlib[@]}"
mk rustc_driver "${rso[@]}"; mk perl "${pl[@]}"; mk docs "${doc[@]}"
