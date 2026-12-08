#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
parent=target/forward-slot4-transfer
mkdir -p "$parent"
dir="$parent/$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$dir"
exec > >(tee -a "$dir/console.log") 2>&1
trap 'bash bench/bundle.sh "$dir"' EXIT
python3 research/composition-probes/forward-slot4-i9-transfer/screen.py "$dir" "$@"
