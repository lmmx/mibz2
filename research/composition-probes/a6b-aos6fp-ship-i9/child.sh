#!/usr/bin/env bash
# `ab run --arms ARM@research/composition-probes/a6b-aos6fp-ship-i9/child.sh` spawns this with
# `child ARM THREADS FILE`. It builds the probe's child at this checkout's commit once (the
# build lands in a discarded warmup round: bench/coop_measure.py runs warmups first), stamped
# with the commit and the toolchain, so a binary built at another pin is never run, then execs
# it. The child times its own decode, so nothing here is inside the measured region.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
target="$here/target"
bin="$target/release/a6b-aos6fp-ship-i9"
stamp="$target/built-at"
# (no commit to stamp with, outside a git checkout: cargo's own check, every time)
commit="$(git -C "$here" rev-parse HEAD 2>/dev/null || true)"
want="${commit:-unstamped} $(cd "$here" && rustc --version)"
if [[ -z "$commit" || ! -x "$bin" || ! -f "$stamp" || "$(cat "$stamp")" != "$want" ]]; then
  (
    cd "$here"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --release --locked --quiet --target-dir "$target" >&2
  )
  printf '%s' "$want" > "$stamp"
  echo "a6b-aos6fp-ship-i9: built $(sha256sum "$bin" | cut -c1-64) at $want" >&2
fi
exec "$bin" "$@"
