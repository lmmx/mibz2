#!/bin/bash
set -eu
cd "$(dirname "$0")"
dest=$1
shift
python3 stage.py "$dest" "$@"
cd "$dest"
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --locked --release --example transfer -j4
