#!/bin/bash
# Materialize in a clean disposable checkout. Does not run hardware or queue work.
set -euo pipefail
pin=58b4ce5b0990e3d17aed8c3bc81a726a1a11ec99
base=b1ae85b5fc506e857441ca9871f6a59bf9b482ae
here=$(realpath "$(dirname "$0")")
src=research/composition-probes/frame-pool-i9
dest=research/composition-probes/frame-demand-i9
mkdir "$dest"
git archive "$pin:$src" | tar -x -C "$dest"
test "$(git rev-parse "$pin:research/composition-probes/strip-constructor-lb64-i9/i9/arms.py")" = "$(git hash-object research/composition-probes/strip-constructor-lb64-i9/i9/arms.py)"
mkdir -p target
tmp=$(mktemp -d target/demand.XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
git archive "$base" src | tar -x -C "$tmp"
patch=$(realpath "$dest/frames.patch")
(
 cd "$tmp"
 git init -q
 git add -f src
 git apply "$patch"
 git apply "$here/demand.patch"
 git add -N -f src
 git diff --full-index --no-renames --no-ext-diff >"$patch"
 find src -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum
) | grep '^ede5835386240eae2fac2e760a6f406c48bc29f83829e8804be06252717fc19b '
cd "$dest"
sha256sum frames.patch
sed -i -e "s/99861413a851ad19c3360d1ede2520adadaf212258115ef8ebd68aed2a87c71f/$(sha256sum frames.patch|cut -c1-64)/" \
 -e 's/6019b182ec6a3f7c3c1e6c734d8f4970e9f13e7bf3d5209deae26851f407d4ad/ede5835386240eae2fac2e760a6f406c48bc29f83829e8804be06252717fc19b/' \
 -e 's/frame-pool-i9/frame-demand-i9/g' run.sh
mv REGISTRATION.md ORIGINAL.md
cp "$here/FREEZE.md" REGISTRATION.md
sed -i '/^FORECAST = {/,/^}/c\FORECAST = {\n    "x4 reads MB": {"frames": (-250,-330,-160), "lazy-pages": (70,20,130)},\n    "x4 writes MB": {"frames": (-350,-460,-230)},\n    "x4 faults": {"frames": (-5000,-5600,-4100), "lazy-pages": (-4700,-5300,-3800)},\n    "x4 ms": {"frames": (-9,-12,-5), "lazy-pages": (-2.7,-4,-1)},\n    "x1 ms": {"frames": (-3.2,-5,-1)},\n    "records ms": {"frames": (0.15,-0.15,0.45)},\n    "onebyte ms": {"frames": (0.06,-0.05,0.17)},\n}' plan.py
# Only forecast fixtures change. Gate, invalidity and timing assertions are untouched.
sed -i '248s/0.975/0.925/;250s/== 7/== 10/;252s/0.95/0.975/;291s/== 4/== 5/' test_score.py
bash -n run.sh
python3 -B -I score.py --selftest
