#!/bin/bash
# Build both layouts before running either. Record actual inner loops.
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
W=$(realpath "$1")
D="$P/data"
cd "$P"
{
    date -u
    rustc +1.99.1 -vV
    uname -mrs
    objdump --version | head -1
    grep Cpus_allowed_list /proc/self/status
    cat /sys/fs/cgroup/{cpu.max,memory.max}
    cat /sys/devices/system/clocksource/clocksource0/current_clocksource
    lscpu | grep -E '(^CPU\(s\)|On-line|Model name|Socket|Thread|L[1-3]|Hypervisor)'
    sha256sum lookup.rs query.rs geometry.rs diagnostic.sh questions.sh
} > "$D/host.txt"
build() (
    label=$1
    shift
    set -x
    rustc +1.99.1 --edition 2021 -D warnings -C codegen-units=1 -C opt-level=3 -C lto=fat -C debuginfo=line-tables-only "$@" lookup.rs -o "$W/lookup-$label"
    sha256sum "$W/lookup-$label"
    objdump -d -C -Mintel "$W/lookup-$label" | awk '/^[[:xdigit:]]+ <lookup::sweep.*>:/ { f=1 } !NF { f=0 } f' | sed 's/[[:space:]]*$//' > "$D/loop-$label.asm"
    test "$(grep -c '<lookup::sweep.*>:$' "$D/loop-$label.asm")" -eq 2
    sha256sum "$D/loop-$label.asm"
)
build D > "$W/lookup-D.log" 2>&1 &
a=$!
build J -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp > "$W/lookup-J.log" 2>&1 &
b=$!
status=0
wait "$a" || status=$?
wait "$b" || status=$?
cat "$W/lookup-D.log" "$W/lookup-J.log" > "$D/lookup-build.txt"
exit "$status"
