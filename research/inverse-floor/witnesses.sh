#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
rustc --edition 2021 -O --extern mibz2=../../target/release/libmibz2.rlib witness.rs -o ../../target/witness
python3 -B witness.py "$1"
