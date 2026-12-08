#!/usr/bin/env bash
# ARM@EXE shim for the cooperative plan bench/cooperative/bench-u9u10-i9-wikidata.json and
# bench/cooperative/bench-u9u10-i9-text.json.
# `ab run` spawns `coop-arm.sh child ARM THREADS FILE`; this builds the child at the checkout's
# exact HEAD once (a stamp keyed by HEAD; the first call is inside the discarded warmup round)
# and then execs it. Cargo.lock is untracked (no registry dependencies; --offline), so a root
# version bump between registration and dispatch never fails the build; so the measured process is the child alone (its own wall, CPU and VmHWM).
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
bin=$here/target/release/u9u10-child
stamp=$here/target/.built-head
head=$(git -C "$here" rev-parse HEAD)
if [[ ! -x $bin || ! -f $stamp || $(<"$stamp") != "$head" ]]; then
  env -u CARGO_TARGET_DIR -u CARGO_BUILD_TARGET_DIR \
    cargo build --release --offline --quiet --manifest-path "$here/Cargo.toml" \
    --target-dir "$here/target" >&2
  mkdir -p "$here/target"
  printf '%s' "$head" > "$stamp"
fi
export U9U10_BUILD_HEAD=$head
exec "$bin" "$@"
