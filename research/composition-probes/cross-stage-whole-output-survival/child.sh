#!/usr/bin/env bash
# Cooperative i9-10900K child wrapper for `cross-stage-whole-output-survival`.
# Builds isolated release `examples/ab` binaries for `stock`, `e` (#3492 B3_movups),
# `ce` (#3487 ord_regw_pre + #3492 B3_movups), and `sce` (+ #3475 D11g) once per exact
# commit pin, checks SHA-256 manifest, and execs the matching `ab` child.
#
# Usage from `examples/ab`:
#   --arms mibz2-lend@.../child.sh,... or custom arm names:
#     stock-lend, e-lend, ce-lend, sce-lend       -> ab child mibz2-lend ...
#     stock-read, e-read, ce-read, sce-read       -> ab child mibz2 ...
#     stock-whole, e-whole, ce-whole, sce-whole   -> ab child mibz2-whole ...
set -euo pipefail
[[ $# -ge 4 && $1 == child ]] || exit 2
arm_arg="$2"
shift 2

case "$arm_arg" in
  stock-lend)  variant=stock; ab_arm=mibz2-lend ;;
  e-lend)      variant=e;     ab_arm=mibz2-lend ;;
  ce-lend)     variant=ce;    ab_arm=mibz2-lend ;;
  sce-lend)    variant=sce;   ab_arm=mibz2-lend ;;
  stock-read)  variant=stock; ab_arm=mibz2 ;;
  e-read)      variant=e;     ab_arm=mibz2 ;;
  ce-read)     variant=ce;    ab_arm=mibz2 ;;
  sce-read)    variant=sce;   ab_arm=mibz2 ;;
  stock-whole) variant=stock; ab_arm=mibz2-whole ;;
  e-whole)     variant=e;     ab_arm=mibz2-whole ;;
  ce-whole)    variant=ce;    ab_arm=mibz2-whole ;;
  sce-whole)   variant=sce;   ab_arm=mibz2-whole ;;
  *) echo "unknown arm: $arm_arg" >&2; exit 2 ;;
esac

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/cross-stage-i9-${stamp%% *}"

if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/cross-stage-i9.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    for v in stock e ce sce; do
      python3 -c "
import shutil, sys
from pathlib import Path
sys.path.insert(0, '$here')
import stage
d = Path('$work') / '$v'
d.mkdir(parents=True)
shutil.copytree(Path('$root') / 'src', d / 'src')
shutil.copytree(Path('$root') / 'examples', d / 'examples')
shutil.copytree(Path('$root') / 'tests', d / 'tests')
for f in ('Cargo.toml', 'Cargo.lock', 'build.rs', 'rust-toolchain.toml'):
    p = Path('$root') / f
    if p.exists():
        shutil.copy2(p, d / f)
if '$v' in ('sce',):
    stage.patch_s(d / 'src')
stage.patch_c_and_e(d / 'src', with_c=('$v' in ('ce', 'sce')), with_e=('$v' in ('e', 'ce', 'sce')))
"
      (cd "$work/$v" && cargo build --quiet --release --locked --example ab --target-dir "$work/build-$v")
      cp "$work/build-$v/release/examples/ab" "$work/$v-ab"
      rm -rf "$work/build-$v"
    done
    (cd "$work" && sha256sum stock-ab e-ab ce-ab sce-ab > manifest)
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi

(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/${variant}-ab" child "$ab_arm" "$@"
