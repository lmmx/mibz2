#!/usr/bin/env bash
# Safe, deterministic refusal injection only in a new test crate.
set -euo pipefail
export TRANSFER_FIXTURES=$(realpath "$1")
dest=$(realpath -m "$2")
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=1.99.1
python3 stage.py "$dest" ring+coverage
python3 - "$dest" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1], "src/placed/contiguous/budget.rs")
s = path.read_text()
if s.count("crate::demand_zero::try_zeroed(") != 6:
    raise ValueError("unexpected reservation sites")
path.write_text(s.replace("crate::demand_zero::try_zeroed(", "injected::request(")
                + "\n" + Path("refusal.rs").read_text())
PY
cd "$dest"
CARGO_TARGET_DIR="$dest/target" cargo test --offline --locked --lib transfer_refusal -- --nocapture
