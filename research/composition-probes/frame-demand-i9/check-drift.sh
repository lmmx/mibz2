#!/usr/bin/env bash
# Read-only preflight from the repository root. Supply the independent review's full SHA.
set -euo pipefail
die() { echo "STOP: $*" >&2; exit 1; }
[[ $# == 1 && $1 =~ ^[0-9a-f]{40}$ ]] || die 'expected the reviewed commit'
[[ $(git rev-parse HEAD) == "$1" ]] || die 'head differs from review'
base=b1ae85b5fc506e857441ca9871f6a59bf9b482ae
here=research/composition-probes/frame-demand-i9
[[ -f "$here/SHA256SUMS" ]] || die 'run from repository root'
git diff --quiet HEAD -- || die 'tracked changes'
[[ -z $(git ls-files --others -- "$here" research/composition-probes/strip-constructor-lb64-i9/i9) ]] ||
  die 'unexpected recipe or helper files'
sha256sum -c "$here/SHA256SUMS"
master=$(git ls-remote --exit-code origin refs/heads/master | cut -f1)
[[ $master =~ ^[0-9a-f]{40}$ && $master == "$(git rev-parse origin/master)" ]] ||
  die 'refresh origin/master, then check again'
git diff --exit-code "$base" "$master" -- src || die 'master source changed, withdraw for review'
git diff --exit-code "$base" HEAD -- src || die 'local decoder drift'
git diff --exit-code 98b1cec9fa1e6afb5be4987cb1e7de3dda8a01ba "$master" -- \
  Cargo.toml Cargo.lock rust-toolchain.toml .cargo build.rs || die 'inspect build drift'

# Recreate the three trees without using a cached build or executing any probe.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
digest() { (cd "$1" && find src -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1); }
for arm in base lazy-pages frames; do
  tree=$tmp/$arm
  git init -q "$tree"
  git archive "$base" src | tar -x -C "$tree"
  if [[ $arm != base ]]; then git -C "$tree" apply "$PWD/$here/$arm.patch"; fi
  hash=$(digest "$tree")
  grep -Fxq "  [$arm]=$hash" "$here/run.sh" || die "$arm source mismatch"
  echo "$arm $hash"
done
echo "Verified $1 against master $master. No attempt started."
