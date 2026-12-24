#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
mkdir -p target
modules=$(mktemp -d "$PWD"/target/adjacent-lean.XXXXXX)
cd research/lean-bwt
lake build LeanBwt.Cost
cd ../composition-probes
# Use the existing permutation theorems without adding a permanent package import.
(cd ../lean-bwt; lake env lean -DwarningAsError=true -R ../composition-probes/fenced-prefix-links -o "$modules/Fence.olean" ../composition-probes/fenced-prefix-links/Fence.lean)
(cd ../lean-bwt; LEAN_PATH="$modules${LEAN_PATH:+:$LEAN_PATH}" lake env lean -DwarningAsError=true ../composition-probes/implicit-first-link/Adjacent.lean)
