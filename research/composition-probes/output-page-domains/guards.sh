#!/bin/bash
# Use a disposable crate. No mutation of the measured source or library.
set -euo pipefail
case_dir=$(realpath -m "$2")
src=$(realpath "$1/src")
mkdir -p "$case_dir"
cp -r "$src" "$case_dir/"
git -C "$(git rev-parse --show-toplevel)" archive c5caa69d0e7229d91849cbc6716d49aa4dce5e3a Cargo.toml Cargo.lock tests examples benches |tar -xC "$case_dir"
python3 - "$case_dir/src/whole.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
text=p.read_text()
key='mod b5 {'
assert text.count(key)==1
p.write_text(text.replace(key,key+'\n'+Path('guards.rs').read_text()))
PY
cat >> "$case_dir/src/pooled/parallel_copy/tests.rs" <<'RS'
#[test]
fn mode_errors_and_order() {
    for mode in [1, 3, 5, 14, 16, 24, 25, 26, 28, 29, 30] {
        crate::mode(mode);
        ordered_output_across_epochs_and_false_candidates();
        exact_errors_and_no_partial_output();
    }
    crate::mode(0);
}
RS
cd "$case_dir"
export RUSTFLAGS="-C target-cpu=native"
taskset -c 0-3 cargo test --locked --offline --lib --profile test --config 'profile.test.opt-level=2' -- placement_modes mode_errors_and_order streamed_guards --test-threads=1
