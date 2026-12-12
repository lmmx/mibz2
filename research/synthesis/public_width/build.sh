#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/public_width"
w=${1:?scratch}
mkdir -p "$w"
rev=a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c
tour=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
r=research/composition-probes/sentinel-tour-paid
for id in "$rev" "$tour"; do git cat-file -e "$id^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$id";done
git diff --exit-code e5275876c83a0e3d7157a6d29cd988e7906657b8 "$rev" -- src
git -C "$base" archive "$rev" "$r/driver.rs" | tar -xC "$w"
git -C "$base" archive "$tour" research/inverse-floor/order.rs research/inverse-floor/view.rs | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Cembed-bitcode=yes -Cdebuginfo=line-tables-only -Aunused -Aprivate_interfaces)
build(){
 local arm=$1 name=$2
 shift 2
 git -C "$base" archive "$rev" src |tar -xC "$w"
 case "$arm" in
  open) ;;
  tour) python3 "$d/../reader/patch.py" tour ;;
  *) python3 "$d/patch.py" "$arm" ;;
 esac
 rustc "${flags[@]}" "$@" --crate-type=rlib --crate-name=mibz2 src/lib.rs -o "lib$name.rlib"
 rustc "${flags[@]}" -Clto=fat --extern "mibz2=lib$name.rlib" "$r/driver.rs" -o "$name"
}
if [ $# -gt 1 ]; then shift; arms=("$@");else arms=(open tour eager delay broad);fi
for arm in "${arms[@]}"; do
  build "$arm" "$arm"
  if [[ $arm != open ]]; then build "$arm" "${arm}_test" --cfg audit;fi
  echo "built $arm"
done
