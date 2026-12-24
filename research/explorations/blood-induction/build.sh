#!/usr/bin/env bash
# Build the Blood library and the harness. BLOOD: the pinned compiler. CARGO_TARGET_DIR is honoured.
set -euo pipefail
cd "$(dirname "$0")"
BLOOD=${BLOOD:-work/toolchain/blood}
BLOOD=$(realpath "$BLOOD")
(cd blood && "$BLOOD" check && "$BLOOD" lint && "$BLOOD" build induct --emit staticlib -o ../work/libinduct.a)
(cd rust && cargo build --release)
