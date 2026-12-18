#!/usr/bin/env bash
# Minimal stock topology reproducer. No decoder or timing is invoked.
set -euo pipefail
pin=36f630fede3cc69cb7c5995becd1f69a59a372b8
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$(git -C "$here" rev-parse --show-toplevel)"
mkdir -p target
work="$(mktemp -d target/stock-topology.XXXXXXXX)"
git show "$pin":src/parallel.rs > "$work/parallel.rs"
(
    cd "$work"
    echo '980e88dc03799c39911d60396bf6950e6783d2904e86f882d5ddb686afe63f53  parallel.rs' | sha256sum --check
    {
        sed -n '3855,3889p;4452,4466p' parallel.rs
        echo 'fn main() {'
        sed -n '7215,7219p' parallel.rs
        echo '}'
    } > stock.rs
    rustc -A dead_code --edition=2021 stock.rs -o topology
    grep Cpus_allowed_list /proc/self/status
    cat /sys/fs/cgroup/cpu.max
    echo 'Stock Linux assertion with inherited affinity'
    if ./topology; then echo 'pass'; else echo 'failed'; fi
    if [[ $# == 1 ]]; then
        echo "Stock Linux assertion with affinity $1"
        taskset -c "$1" ./topology
        echo 'pass'
    fi
)
