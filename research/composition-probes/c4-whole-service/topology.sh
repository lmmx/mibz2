#!/bin/bash
# Isolate the stock host-policy assertion, using the same executable both times.
set -euo pipefail
W=$(realpath "$1")
grep Cpus_allowed_list /proc/self/status
cat /sys/fs/cgroup/cpu.max
for layout in D J; do
    mapfile -t tests < <(find "$W/stock-$layout/release/deps" -type f -executable -name 'mibz2-*')
    test "${#tests[@]}" = 1
    exe=${tests[0]}
    sha256sum "$exe"
    echo "$layout inherited CPU affinity"
    status=0
    "$exe" parallel::plan_tests::the_policy_here --exact || status=$?
    echo "exit $status"
    echo "$layout 0-3"
    taskset -c 0-3 "$exe" parallel::plan_tests::the_policy_here --exact
done
echo "Both quota-matched checks passed"
