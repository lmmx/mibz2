#!/usr/bin/env bash
# `ab run --arms ARM@research/u10-one-thread-port-production/child.sh` spawns this as
# `child.sh child ARM THREADS FILE [flags]`. ARM is `cand` or `base`. Each names one source
# tree: `cand` is this checkout's commit (the dispatched pin, whose src/ matches roles.candidate
# d1c9d4d80ec96b15cd98d9672d78ee43201b0deb) and `base` is BASE below (the registered merge-base
# on origin/master). Both are extracted with `git archive` and built identically (`cargo build
# --release --locked --example ab`) into separate directories stamped with the commit and
# rust-toolchain.toml, so a binary built at another commit or toolchain is never run. The first
# call of each arm runs in the discarded warmup round (bench/coop_measure.py runs warmups
# first). Subsequent calls resolve the stamp with bash builtins only (zero subprocess forks) and
# `exec` that build's own `ab child mibz2 THREADS FILE ...` so wall, CPU and VmHWM are unpolluted.
#
# `child.sh check FILE...` builds both and checks, outside any timing, that their decoded output
# hashes match on every given file at 1 and 4 threads.
set -euo pipefail
BASE=0cdde4240e076476d9f3967e044dfd2bd6f942e7

script="${BASH_SOURCE[0]}"
case "$script" in
  /*) here="${script%/*}" ;;
  */*) here="$PWD/${script%/*}" ;;
  *) here="$PWD" ;;
esac
repo="${here%/research/u10-one-thread-port-production}"
if [[ ! -e "$repo/.git" ]]; then
  repo="$(git -C "$here" rev-parse --show-toplevel)"
fi
work="$here/target"
if [[ ! -d "$work" ]] && ! mkdir -p "$work" 2>/dev/null; then
  work="${TMPDIR:-/tmp}/u10-one-thread-port-production-target"
  mkdir -p "$work"
fi

head_commit() {
  local h ref
  if [[ -f "$repo/.git/HEAD" ]]; then
    h="$(< "$repo/.git/HEAD")"
    if [[ "$h" == ref:\ * ]]; then
      ref="${h#ref: }"
      if [[ -f "$repo/.git/$ref" ]]; then
        printf '%s' "$(< "$repo/.git/$ref")"
        return 0
      fi
    elif [[ "${#h}" -eq 40 ]]; then
      printf '%s' "$h"
      return 0
    fi
  fi
  git -C "$repo" rev-parse HEAD
}

toolchain_stamp() {
  if [[ -f "$repo/rust-toolchain.toml" ]]; then
    printf '%s' "$(< "$repo/rust-toolchain.toml")"
  else
    (cd "$repo" && rustc --version)
  fi
}

ensure_built() { # ensure_built NAME COMMIT -> sets EXE
  local name=$1 commit=$2 dir="$work/$1" want
  EXE="$dir/target/release/examples/ab"
  want="$commit|$(toolchain_stamp)"
  if [[ -x "$EXE" && -f "$dir/built-at" && "$(< "$dir/built-at")" == "$want" ]]; then
    return 0
  fi
  if ! git -C "$repo" cat-file -e "$commit^{commit}" 2>/dev/null; then
    git -C "$repo" fetch -q --depth=1 origin "$commit" >&2
  fi
  rm -rf "$dir/src-tree"
  mkdir -p "$dir/src-tree"
  git -C "$repo" archive "$commit" | tar -x -C "$dir/src-tree"
  (
    cd "$dir/src-tree"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --release --locked --quiet --example ab --target-dir "$dir/target" >&2
  )
  printf '%s' "$want" > "$dir/built-at"
  echo "u10-one-thread-port-production: built $name $(sha256sum "$EXE" | cut -c1-64) at $commit ($(cd "$repo" && rustc --version))" >&2
}

commit_of() {
  case "$1" in
    cand) head_commit ;;
    base) printf '%s' "$BASE" ;;
    *) echo "u10-one-thread-port-production: unknown arm $1 (cand or base)" >&2; exit 2 ;;
  esac
}

if [[ "${1:-}" == check ]]; then
  shift
  ensure_built cand "$(commit_of cand)"
  cand="$EXE"
  ensure_built base "$(commit_of base)"
  base="$EXE"
  fails=0
  for f in "$@"; do
    for t in 1 4; do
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
ensure_built "$arm" "$(commit_of "$arm")"
exec "$EXE" child mibz2 "$@"
