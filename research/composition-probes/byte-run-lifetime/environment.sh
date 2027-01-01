#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
git rev-parse 'v0.5.42^{}' 'py-0.5.42^{}' origin/bench-data
rustc -Vv
cargo -V
uname -srvm
getconf PAGESIZE
getconf GNU_LIBC_VERSION
lscpu | grep -E '^(Model name|CPU\(s\)|Thread\(s\)|Hypervisor vendor|L3 cache|Architecture)'
cat /sys/fs/cgroup/{cpu.max,memory.max} /sys/kernel/mm/transparent_hugepage/enabled
grep Cpus_allowed_list /proc/self/status
python3 -V
git --version
for d in baseD baseJ reuseD reuseJ; do
  echo "$d"
  (cd "$1/$d" && sha256sum Cargo.lock src/lib.rs examples/measure.rs)
done
(cd "$1" && sha256sum *.bin)
