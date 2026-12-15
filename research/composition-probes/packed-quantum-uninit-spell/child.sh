#!/usr/bin/env bash
# One cold build in the first discarded warmup building four separate zero-dispatch fat-LTO
# `ab` children from committed HEAD: `stock`, `u_only`, `w_u_s_o`, and `p_u_s_o`.
set -euo pipefail
[[ $# -ge 4 && $1 == child && $3 == 10 ]] || exit 2
case $2 in
  stock|u_only|w_u_s_o|p_u_s_o) name=$2 ;;
  *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc --version)" | sha256sum)"
cache="$root/target/pq-uninit-spell-${stamp%% *}"
if [[ ! -e "$cache" ]]; then
  mkdir -p "$root/target"
  work="$(mktemp -d "$root/target/pq-uninit-spell.XXXXXXXX")"
  (
    unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
    echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $root/corpora/wikidata.bz2" | sha256sum --check --quiet
    for arm in stock u_only w_u_s_o p_u_s_o; do
      mode=standalone
      stage_arm=$arm
      if [[ $arm == stock ]]; then
        mode=stock
      elif [[ $arm == u_only ]]; then
        stage_arm=u
      fi
      python3 "$here/stage.py" "$work/$arm" --mode "$mode" --arm "$stage_arm" --ab-arm "$arm" --from-git-head
      (
        cd "$work/$arm"
        cargo build --quiet --release --locked --example ab --target-dir "$work/t-$arm"
      )
      cp "$work/t-$arm/release/examples/ab" "$work/$arm-child"
    done
    cd "$work"
    sha256sum stock-child u_only-child w_u_s_o-child p_u_s_o-child >manifest
    echo "pq-uninit-spell $pin $(cat manifest)"
  ) >&2
  [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
  mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
exec "$cache/$name-child" child mibz2-inmem-lent "${@:3}"
