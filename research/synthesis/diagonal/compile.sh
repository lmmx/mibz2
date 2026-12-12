#!/usr/bin/env bash
# After build.sh. Build one different implementation in the same archived crate.
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd)
w=${1:?directory with archived baseline}
name=${2:-direct}
python3 "$d/variant.py" "$name" > "$w/src/diagonal.rs"
cd "$w"
rustfmt --edition 2021 src/diagonal.rs
cat >>src/diagonal.rs <<'RS'
pub fn note(n:usize) {
  #[cfg(audit)] eprintln!("admit {n}");
  let _=n;
}
RS
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1)
for o in "$name" audit; do
 extra=()
 if [ "$o" = audit ]; then extra=(--cfg audit); fi
 rustc "${flags[@]}" "${extra[@]}" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o libmibz2.rlib
 rustc "${flags[@]}" "$d/bench.rs" --extern mibz2=libmibz2.rlib -o "$o"
done
