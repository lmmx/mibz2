#!/bin/bash
# Use the four existing traced executables. Input setup is outside every call.
set -eu
cd "$(dirname "$0")"
d=$2
python3 screen.py "$1" "$3" 9 x4,d1200,alerts,trail,decoy,mixed,stair,boundary \
  base="$d/base" ring="$d/ring" coverage="$d/coverage" joint="$d/ring+coverage"
