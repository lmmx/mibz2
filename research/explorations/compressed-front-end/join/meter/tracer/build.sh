#!/usr/bin/env bash
# build.sh DIRECTORY: the tool `steps` and a directory Valgrind finds it in (VALGRIND_LIB).
# Needs what Debian's valgrind package holds: headers, libcoregrind and libvex.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1 lib=${VALGRIND_TOOLS:-/usr/libexec/valgrind} a=${VALGRIND_ARCHIVES:-/usr/lib/x86_64-linux-gnu/valgrind}
mkdir -p "$out"
for f in "$lib"/*; do ln -sf "$f" "$out/"; done
gcc -m64 -O2 -std=gnu99 -Wall -fno-stack-protector -fno-strict-aliasing -fno-builtin -fno-pie -fomit-frame-pointer -mno-red-zone \
    -DVGA_amd64=1 -DVGO_linux=1 -DVGP_amd64_linux=1 -DVGPV_amd64_linux_vanilla=1 -I/usr/include/valgrind -I/usr/include \
    -c "$here/steps.c" -o "$out/steps.o"
gcc -m64 -O2 -static -no-pie -nodefaultlibs -nostartfiles -u _start -Wl,--build-id=none -Wl,-Ttext-segment=0x58000000 \
    -o "$out/steps-amd64-linux" "$out/steps.o" "$a/libcoregrind-amd64-linux.a" "$a/libvex-amd64-linux.a" -lgcc
rm "$out/steps.o"
