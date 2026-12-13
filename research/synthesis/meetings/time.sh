#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
w=$1
g++ -O3 -std=c++20 -Wall -Wextra -Werror -pedantic -mpclmul -mavx2 -mbmi2 -I "$w/research/inverse-floor" -fopenmp time.cpp -o "$w/sound"
cat /sys/fs/cgroup/cpu.stat >&2
GOMP_CPU_AFFINITY="${4:-0 1 2 3}" OMP_WAIT_POLICY=ACTIVE OMP_DYNAMIC=FALSE "$w/sound" "$2/wiki.bz2" "${3:-12}"
cat /sys/fs/cgroup/cpu.stat >&2
