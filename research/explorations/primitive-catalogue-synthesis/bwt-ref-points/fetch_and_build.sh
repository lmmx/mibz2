#!/usr/bin/env bash
# Fetch and build pinned external inverse-BWT reference libraries strictly into target/
# (research-only; never vendored into git or added as a root library dependency).
#
#   bash research/explorations/primitive-catalogue-synthesis/bwt-ref-points/fetch_and_build.sh [OUT_DIR]
#
# Pins:
#   - libsais v2.12.3: IlyaGrebnov/libsais @ 9dfb327003f4fd62a649ff31e5538e7f7b734cba (Apache-2.0 WITH LLVM-exception)
#   - libbsc v3.4.1's bundled libsais v2.12.2: IlyaGrebnov/libbsc @ 6542faafd0c235975e77e219c77f8227f770fe91 (Apache-2.0)
#     (libbsc/bwt/bwt.cpp delegates CPU inverse BWT directly to bundled libsais v2.12.2.)
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-target/bwt-ref-points/refs}"
mkdir -p "$OUT"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/mibz2/ref-sources"
CFLAGS="${REF_CFLAGS:--O3 -march=native}"

SAIS_COMMIT="9dfb327003f4fd62a649ff31e5538e7f7b734cba"
SAIS_C_SHA="cdde9f0c3af4e17d34ca1ed4f0e45d40a6f00f2a9c35bd4d73b637465adc6c63"
SAIS_H_SHA="93bca1ef1315724e967653021d6246bf3b2bfded20bea19303dfe4ee6f182e6a"

BSC_COMMIT="6542faafd0c235975e77e219c77f8227f770fe91"
BSC_C_SHA="aea66b25a4548c273649a8507b0b90258755e52387b3dda7bbdf9079011af046"
BSC_H_SHA="45ca126e92a323e56bd63893a8a3826e93107883c4b9fefc14eef97928a17f01"

fetch_one() {
    local dst="$1" url="$2" want_sha="$3" cache_name="$4"
    if [ -f "$dst" ] && [ "$(sha256sum < "$dst" | cut -d' ' -f1)" = "$want_sha" ]; then
        return 0
    fi
    if [ -f "$CACHE/$cache_name" ] && [ "$(sha256sum < "$CACHE/$cache_name" | cut -d' ' -f1)" = "$want_sha" ]; then
        cp "$CACHE/$cache_name" "$dst"
        return 0
    fi
    curl -sSfL -o "$dst" "$url"
    local got
    got="$(sha256sum < "$dst" | cut -d' ' -f1)"
    if [ "$got" != "$want_sha" ]; then
        echo "SHA-256 mismatch for $dst: got $got, want $want_sha" >&2
        exit 1
    fi
}

fetch_one "$OUT/libsais_2123.c" \
    "https://raw.githubusercontent.com/IlyaGrebnov/libsais/$SAIS_COMMIT/src/libsais.c" \
    "$SAIS_C_SHA" "libsais_2123.c"
fetch_one "$OUT/libsais_2123.h" \
    "https://raw.githubusercontent.com/IlyaGrebnov/libsais/$SAIS_COMMIT/include/libsais.h" \
    "$SAIS_H_SHA" "libsais_2123.h"

fetch_one "$OUT/bsc_libsais_2122.c" \
    "https://raw.githubusercontent.com/IlyaGrebnov/libbsc/$BSC_COMMIT/libbsc/bwt/libsais/libsais.c" \
    "$BSC_C_SHA" "bsc_libsais_2122.c"
fetch_one "$OUT/bsc_libsais_2122.h" \
    "https://raw.githubusercontent.com/IlyaGrebnov/libbsc/$BSC_COMMIT/libbsc/bwt/libsais/libsais.h" \
    "$BSC_H_SHA" "bsc_libsais_2122.h"

# Copy headers under canonical include name for each isolated build subdir
mkdir -p "$OUT/sais2123" "$OUT/sais2123_timed" "$OUT/bsc2122"
cp "$OUT/libsais_2123.h" "$OUT/sais2123/libsais.h"
cp "$OUT/libsais_2123.c" "$OUT/sais2123/libsais.c"

cp "$OUT/libsais_2123.h" "$OUT/sais2123_timed/libsais.h"
python3 "$HERE/patch_timed.py" "$OUT/libsais_2123.c" "$OUT/sais2123_timed/libsais.c"

cp "$OUT/bsc_libsais_2122.h" "$OUT/bsc2122/libsais.h"
cp "$OUT/bsc_libsais_2122.c" "$OUT/bsc2122/libsais.c"

# Rename all defined global symbols on the timed and bsc copies so all three archives coexist cleanly.
redefine_all() {
    local obj="$1" prefix="$2" map="$3"
    nm -g --defined-only -P "$obj" | awk -v p="$prefix" '{
        sym = $1
        if (sym != "" && substr(sym, 1, length(p)) != p) {
            print sym " " p sym
        }
    }' > "$map"
    if [ -s "$map" ]; then
        objcopy --redefine-syms="$map" "$obj"
    fi
}

gcc $CFLAGS -I"$OUT/sais2123" -c "$OUT/sais2123/libsais.c" -o "$OUT/sais2123/libsais.o"
ar rcs "$OUT/liblibsais_2123.a" "$OUT/sais2123/libsais.o"

gcc $CFLAGS -I"$OUT/sais2123_timed" -c "$OUT/sais2123_timed/libsais.c" -o "$OUT/sais2123_timed/libsais.o"
redefine_all "$OUT/sais2123_timed/libsais.o" "timed_" "$OUT/sais2123_timed/redef.map"
rm -f "$OUT/liblibsais_2123_timed.a"
ar rcs "$OUT/liblibsais_2123_timed.a" "$OUT/sais2123_timed/libsais.o"

mkdir -p "$OUT/../platform"
cat > "$OUT/../platform/platform.h" <<'EOF'
#ifndef _LIBBSC_PLATFORM_SHIM_H
#define _LIBBSC_PLATFORM_SHIM_H
#include <stdlib.h>
static inline void * bsc_malloc(size_t size) { return malloc(size); }
static inline void bsc_free(void * ptr) { free(ptr); }
#endif
EOF
gcc $CFLAGS -I"$OUT/bsc2122" -c "$OUT/bsc2122/libsais.c" -o "$OUT/bsc2122/libsais.o"
redefine_all "$OUT/bsc2122/libsais.o" "bsc_" "$OUT/bsc2122/redef.map"
rm -f "$OUT/libbsc_libsais_2122.a"
ar rcs "$OUT/libbsc_libsais_2122.a" "$OUT/bsc2122/libsais.o"

DUP_SYMS="$(nm -g --defined-only -P "$OUT/liblibsais_2123.a" "$OUT/liblibsais_2123_timed.a" "$OUT/libbsc_libsais_2122.a" | awk 'NF>=2{print $1}' | sort | uniq -d)"
if [ -n "$DUP_SYMS" ]; then
    echo "ERROR: duplicate global symbols across archives:" >&2
    echo "$DUP_SYMS" >&2
    exit 1
fi

echo "Built reference archives in $OUT (CFLAGS=$CFLAGS, zero duplicate global symbols)"
