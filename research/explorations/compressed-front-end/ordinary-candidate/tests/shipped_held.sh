#!/usr/bin/env bash
# shipped_held.sh TREE WORK: the numbers `SHIPPED` of src/placed/contiguous/worker_tests.rs: what a worker of the shipped decoder holds after each
# of the test's blocks, and its peak. From a copy of the base with the test and the two files that it uses, and nothing else of the candidate.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); tree=$(cd "$1" && pwd); mkdir -p "$2"; work=$(cd "$2" && pwd)
rm -rf "$work/shipped"
PYTHONDONTWRITEBYTECODE=1 python3 - "$here" "$work/shipped" <<'P'
import importlib.util, pathlib, sys
spec = importlib.util.spec_from_file_location("m", sys.argv[1] + "/make.py"); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
to = pathlib.Path(sys.argv[2]); m.join.base(to)
only = '#[cfg(all(test, target_os = "linux", target_arch = "x86_64", not(miri)))]\n'
for f, at, name in (("src/lib.rs", "mod cells;\n", "closed_pages"), ("src/lib.rs", "mod cells;\n", "made_blocks"), ("src/placed/contiguous.rs", "// Included by CI's", "worker_tests")):
    t = (to / f).read_text(); assert t.count(at) == 1
    (to / f).write_text(t.replace(at, f"{only}mod {name};\n{at}"))
P
cp "$tree/src/closed_pages.rs" "$tree/src/made_blocks.rs" "$work/shipped/src/"; mkdir -p "$work/shipped/src/placed/contiguous"
# (a shipped worker has no pool to ask)
sed '/^    let pool = Pool::new/d; s/decoder.plan(&pool, 0, /decoder.plan(/' "$tree/src/placed/contiguous/worker_tests.rs" > "$work/shipped/src/placed/contiguous/worker_tests.rs"
cd "$work/shipped"
CARGO_TARGET_DIR="$work/build" nice cargo test --offline -q -j 2 --config profile.dev.opt-level=1 --config profile.dev.debug=0 --lib -- a_worker_holds --nocapture > "$work/shipped.txt" 2>&1 || true
grep "^    \[(" "$work/shipped.txt"
