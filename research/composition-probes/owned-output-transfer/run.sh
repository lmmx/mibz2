#!/usr/bin/env bash
# Standalone local proposal, never a dispatcher. No workstation claim or ready tag.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
mode=${1:-rehearse}
case "$mode" in
    rehearse|i9) ;;
    *) echo "expected rehearse or i9" >&2; exit 2;;
esac
inputs=$(realpath "${2:?prepared inputs directory}")
bins=$(realpath "${3:?release build directory}")
cd "$root"
parent="$root/target/owned-output-transfer"
mkdir -p "$parent"
dir="$parent/$mode-$(date -u +%Y%m%dT%H%M%SZ)-$$"
mkdir "$dir"
exec > >(tee -a "$dir/console.log") 2>&1
trap 'bash bench/bundle.sh "$dir"' EXIT
unset SUBMIT_BUNDLES
git rev-parse HEAD > "$dir/commit.txt"
cp "$here"/{manifest.json,sources.json,score.py,QUALIFICATION.md} "$dir/"
cp "$bins/compiler" "$dir/rustc.txt"
(cd "$here" && sha256sum *.py *.rs *.sh patches/*.patch) > "$dir/method.sha256"
(cd "$bins" && sha256sum */{default,jcc32}/{transfer,transfer_audit}) > "$dir/binaries.sha256"
timeout --kill-after=30s 90m python3 -B "$here/qualify.py" "$mode" "$inputs" "$bins" "$dir/run"
