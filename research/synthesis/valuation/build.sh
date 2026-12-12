#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch}
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/valuation"
mkdir -p "$w"
rev=a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
if [ "${2:-all}" = all ]; then
 for arm in open tour edit;do bash ../reader/build.sh "$w" "$arm" "$arm";done
fi
r=research/composition-probes/sentinel-tour-paid
git -C "$base" archive "$rev" src "$r/driver.rs"|tar -xC "$w"
cd "$w"
python3 "$d/patch.py"
flags=(--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Cembed-bitcode=yes -Cdebuginfo=line-tables-only -Aunused -Aprivate_interfaces)
for name in later early; do
    rustc "${flags[@]}" --cfg "$name" --crate-type=rlib --crate-name=mibz2 src/lib.rs -o "lib$name.rlib"
    rustc "${flags[@]}" -Clto=fat --extern "mibz2=lib$name.rlib" "$r/driver.rs" -o "$name"
done
