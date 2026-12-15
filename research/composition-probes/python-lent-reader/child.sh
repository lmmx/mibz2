#!/usr/bin/env bash
# ab's external child. A discarded warmup builds both pinned abi3 modules.
set -euo pipefail
[[ $# == 4 && $1 == child ]] || { echo "child.sh child ARM THREADS FILE" >&2; exit 2; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
cd "$repo"
head="$(git rev-parse HEAD)"
work="$repo/target/python-lent/$head"
want="$head $(rustc -V) $(python3 -I -S -V)"
if [[ ! -f "$work/stamp" ]]; then
  mkdir -p "$work/mibz2"
  (
    export PYO3_BUILD_EXTENSION_MODULE=1 PYO3_NO_PYTHON=1
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --release --locked --quiet --lib --features python --target-dir "$work/build"
    cp "$work/build/release/libmibz2.so" "$work/mibz2/_mibz2.abi3.so"
    cp python/mibz2/__init__.py "$work/mibz2/"
    cargo build --release --locked --quiet --manifest-path "$here/Cargo.toml" --target-dir "$work/build"
    cp "$work/build/release/lib_lent.so" "$work/_lent.abi3.so"
    cd "$work"
    sha256sum _lent.abi3.so mibz2/_mibz2.abi3.so mibz2/__init__.py > modules.sha256
    printf '%s\n' "$want" > stamp
  ) >&2
fi
[[ "$(cat "$work/stamp")" == "$want" ]] || { echo "build identity changed" >&2; exit 1; }
exec python3 -I -S -B "$here/child.py" "$work" "$2" "$3" "$4"
