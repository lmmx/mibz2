#!/usr/bin/env bash
# `ab run --arms ARM@research/low-thread-worker-only-adopt/child.sh` calls this twice over:
# `child.sh validate --arms ARM` once before any run, then `child.sh child ARM THREADS FILE [flags]`
# for each run. ARM is `cand` or `base`. Each names one source tree: `cand` is this checkout's
# commit (the dispatched pin, whose src/ matches the plan's roles.candidate) and `base` is BASE
# below (the plan's roles.baseline). Both are extracted with `git archive` and built identically
# (`cargo build --release --locked --example ab`) into separate directories stamped with the commit
# and rust-toolchain.toml, so a binary built at another commit or toolchain is never run.
#
# `validate` builds the arm and makes the distinct-block corpus, so both happen before the first
# warmup. `child` then resolves the stamp with bash builtins only (zero subprocess forks) and
# `exec`s that build's own `ab child mibz2 THREADS FILE ...`, so wall, CPU and VmHWM are unpolluted.
#
# `child.sh check FILE...` builds both and checks, outside any timing, that their decoded output
# hashes match on every given file at 2 and 3 threads.
set -euo pipefail
BASE=371555799c7d587f57388020af37941104d6e313
# the member that wikidata-distinct-1200.concat names, relative to the repository root (ab's
# working directory): the first 1,200 blocks of the dump prefix kept on `bench-data`
# (bench/wikidata-distinct.json), the corpus of research/whole-output-provisioning/r2/inputs.sha256
DISTINCT=target/low-thread-worker-only-adopt/wikidata-distinct-1200.bz2
DISTINCT_SHA=7a5e6d1c2143485d3de8810d039f4a227cbb5828b423bb8731f38f4fe0427ba2
CHUNKS=prefix/wikidata-20261214

script="${BASH_SOURCE[0]}"
case "$script" in
  /*) here="${script%/*}" ;;
  */*) here="$PWD/${script%/*}" ;;
  *) here="$PWD" ;;
esac
repo="${here%/research/low-thread-worker-only-adopt}"
if [[ ! -e "$repo/.git" ]]; then
  repo="$(git -C "$here" rev-parse --show-toplevel)"
fi
work="$here/target"
if [[ ! -d "$work" ]] && ! mkdir -p "$work" 2>/dev/null; then
  work="${TMPDIR:-/tmp}/low-thread-worker-only-adopt-target"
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
  echo "low-thread-worker-only-adopt: built $name $(sha256sum "$EXE" | cut -c1-64) at $commit ($(cd "$repo" && rustc --version))" >&2
}

ensure_distinct() { # DISTINCT present with its SHA-256, else made from the bench-data branch
  local out="$repo/$DISTINCT" ref=refs/remotes/origin/bench-data c tmp
  if [[ -f "$out" ]] && sha256sum --check --quiet --status <<< "$DISTINCT_SHA  $out"; then
    return 0
  fi
  if ! git -C "$repo" cat-file -e "$ref:$CHUNKS/c03.bin" 2>/dev/null; then
    git -C "$repo" fetch -q --no-tags --depth=1 origin "+bench-data:$ref" >&2
  fi
  mkdir -p "${out%/*}"
  tmp="$(mktemp -d "${out%/*}/distinct.XXXXXXXX")"
  for c in c00 c01 c02 c03; do
    git -C "$repo" cat-file blob "$ref:$CHUNKS/$c.bin" >> "$tmp/head.bin"
  done
  (
    cd "$repo"
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    cargo build --release --locked --quiet --example cut --target-dir target >&2
    target/release/examples/cut "$tmp/head.bin" "$tmp/out.bz2" 1200 >&2
  )
  sha256sum --check --quiet --status <<< "$DISTINCT_SHA  $tmp/out.bz2" \
    || { echo "low-thread-worker-only-adopt: $DISTINCT is not $DISTINCT_SHA" >&2; return 2; }
  mv "$tmp/out.bz2" "$out"
  rm -r "$tmp"
  echo "low-thread-worker-only-adopt: made $DISTINCT" >&2
}

commit_of() {
  case "$1" in
    cand) head_commit ;;
    base) printf '%s' "$BASE" ;;
    *) echo "low-thread-worker-only-adopt: unknown arm $1 (cand or base)" >&2; exit 2 ;;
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
    for t in 2 3; do
      a=$("$cand" child mibz2 "$t" "$f" | python3 -c 'import json,sys; print(json.load(sys.stdin)["hash"])')
      b=$("$base" child mibz2 "$t" "$f" | python3 -c 'import json,sys; print(json.load(sys.stdin)["hash"])')
      if [[ "$a" == "$b" ]]; then echo "PASS $f $t $a"; else echo "FAIL $f $t cand=$a base=$b"; fails=$((fails + 1)); fi
    done
  done
  exit "$fails"
fi

if [[ "${1:-}" == validate ]]; then
  [[ $# == 3 && "$2" == --arms ]] || { echo "usage: child.sh validate --arms ARM" >&2; exit 2; }
  commit="$(commit_of "$3")"
  ensure_built "$3" "$commit"
  # (validate.py's CI dry run leaves the 90 MB corpus out; the workstation never sets this)
  [[ "${LOW_THREAD_WORKER_ONLY_DRY:-}" == 1 ]] || ensure_distinct
  exec "$EXE" validate --arms mibz2
fi

[[ "${1:-}" == child ]] || { echo "usage: child.sh validate --arms ARM | child.sh child ARM THREADS FILE [flags] | child.sh check FILE..." >&2; exit 2; }
arm=$2
shift 2
ensure_built "$arm" "$(commit_of "$arm")"
exec "$EXE" child mibz2 "$@"
