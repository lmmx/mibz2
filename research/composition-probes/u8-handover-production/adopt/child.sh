#!/usr/bin/env bash
# `ab run --arms ARM@research/composition-probes/u8-handover-production/adopt/child.sh` spawns this as
# `child.sh child ARM THREADS FILE [flags]`. ARM is `cand` or `base`. Each names one source
# tree: `cand` is this checkout's commit (the dispatched pin, whose src/ is the registered
# candidate) and `base` is BASE below (the registered baseline, master when frozen).
# Both are extracted with `git archive` and built the same way (`cargo build --release
# --locked --example ab`) into their own directories, once, stamped with the commit and the
# toolchain, so a binary built at another commit is never run. The first call of each arm
# lands in a discarded warmup round (bench/coop_measure.py runs warmups first). Then it execs
# that build's own `ab child mibz2 THREADS FILE ...`: the shipped default decoder of that tree,
# timed by the child itself, so nothing here is inside the measured region.
#
# `child.sh check` builds both and checks, outside any timing, that their decoded output is
# byte-identical on every registered file at 1 and 10 threads.
set -euo pipefail
BASE=89435dc27bfd004a79a9740e9a4b1abf148b7b07
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
# under the repository's own target/, the only place a housed (Podman) run may write
work="$repo/target/u8h-adopt"

build() { # build NAME COMMIT -> prints the ab path
  local name=$1 commit=$2 dir="$work/$1" want
  if ! git -C "$repo" cat-file -e "$commit^{commit}" 2>/dev/null; then
    git -C "$repo" fetch -q --depth=1 origin "$commit" >&2
  fi
  want="$commit $(cd "$repo" && rustc --version)"
  if [[ ! -x "$dir/target/release/examples/ab" || ! -f "$dir/built-at" || "$(cat "$dir/built-at")" != "$want" ]]; then
    # a fresh target too: git archive stamps files with the commit time, so cargo could
    # otherwise judge an older build fresh
    rm -rf "$dir/src-tree" "$dir/target"
    mkdir -p "$dir/src-tree"
    git -C "$repo" archive "$commit" | tar -x -C "$dir/src-tree"
    (
      cd "$dir/src-tree"
      unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
      cargo build --release --locked --quiet --example ab --target-dir "$dir/target" >&2
    )
    printf '%s' "$want" > "$dir/built-at"
    echo "u8h-adopt: built $name $(sha256sum "$dir/target/release/examples/ab" | cut -c1-64) at $want" >&2
  fi
  printf '%s' "$dir/target/release/examples/ab"
}

commit_of() {
  case "$1" in
    cand) git -C "$repo" rev-parse HEAD ;;
    base) printf '%s' "$BASE" ;;
    *) echo "u8h-adopt: unknown arm $1 (cand or base)" >&2; exit 2 ;;
  esac
}

if [[ "${1:-}" == check ]]; then
  shift
  cand="$(build cand "$(commit_of cand)")"
  base="$(build base "$(commit_of base)")"
  fails=0
  for f in "$@"; do
    for t in 1 10; do
      a=$("$cand" child mibz2 "$t" "$f" | python3 -c 'import json,sys; print(json.load(sys.stdin)["hash"])')
      b=$("$base" child mibz2 "$t" "$f" | python3 -c 'import json,sys; print(json.load(sys.stdin)["hash"])')
      if [[ "$a" == "$b" ]]; then echo "PASS $f $t $a"; else echo "FAIL $f $t cand=$a base=$b"; fails=$((fails + 1)); fi
    done
  done
  exit "$fails"
fi

[[ "${1:-}" == child ]] || { echo "usage: child.sh child ARM THREADS FILE [flags] | child.sh check FILE..." >&2; exit 2; }
arm=$2
shift 2
exe="$(build "$arm" "$(commit_of "$arm")")"
exec "$exe" child mibz2 "$@"
