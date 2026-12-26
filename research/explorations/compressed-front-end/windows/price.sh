#!/bin/sh
# usage: price.sh KERNEL CORPUS LEVEL TRACED BIT... [-- SIM ARGS]   traces the kernel on the blocks at these bits and prices it
# BUILD is the directory of the build to use, by default target/cfe-windows/build
root=$(cd "$(dirname "$0")/../../../.." && pwd)
build=${BUILD:-$root/target/cfe-windows/build}
kernel=$1; file=$2; level=$3; traced=$4; shift 4
bits=
while [ $# -gt 0 ] && [ "$1" != "--" ]; do bits="$bits $1"; shift; done
[ $# -gt 0 ] && shift
mkdir -p "$root/target/cfe-windows/traces"
t=$root/target/cfe-windows/traces/$$.t
VALGRIND_OPTS=--vex-guest-chase=no "$root/target/cfe-sim/release/trace" "$t" "$build/release/price" "$kernel" "$root/corpora/$file.bz2" "$level" "$traced" $bits > "$t.log" 2>&1 || cat "$t.log"
"$root/target/cfe-sim/release/sim" "$t" "$@"
rm -f "$t" "$t.log"
