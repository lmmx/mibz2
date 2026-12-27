#!/usr/bin/env bash
# build.sh WORK NAME=TREE ..: `peaks` and `split` for each tree, to WORK/bin. `split` asks for one edit more, in copies: a call where an attempt has been refused
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); mkdir -p "$1/bin"; work=$(cd "$1" && pwd); shift
for x in "$@"; do
    name=${x%%=*}; tree=$(cd "${x#*=}" && pwd)
    rm -rf "$work/tree-$name"; mkdir -p "$work/tree-$name"
    (cd "$tree" && tar --exclude=./target --exclude=./.git -cf - .) | tar -xf - -C "$work/tree-$name"
    python3 - "$work/tree-$name/src/placed" <<'P'
import pathlib, sys
def put(p, *changes):
    t = p.read_text()
    for a, b in changes:
        assert t.count(a) == 1, (p, a); t = t.replace(a, b)
    p.write_text(t)
d = pathlib.Path(sys.argv[1])
put(d / "contiguous/budget.rs", ("        None => {\n            crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))\n                .map(|out| (out, true))\n",
    "        None => {\n            if let Some(f) = REFUSED.get() {\n                f();\n            }\n            crate::decode_parallel_shaped(data, threads, crate::whole::Shape::for_input(data.len()))\n                .map(|out| (out, true))\n"),
    ("/// Benchmarks: the direct contiguous attempt wherever this runs", "/// (measurement) called when an attempt has been refused and has given everything back\n#[doc(hidden)]\npub static REFUSED: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();\n\n"
     "/// Benchmarks: the direct contiguous attempt wherever this runs"))
put(d / "contiguous.rs", ("pub use budget::decode_direct_within;", "pub use budget::{decode_direct_within, REFUSED};"))
P
    c=$work/crate-$name; mkdir -p "$c/src/bin"; cp "$here/peaks.rs" "$here/split.rs" "$c/src/bin/"
    printf '[package]\nname = "memory"\nversion = "0.0.0"\nedition = "2021"\n[dependencies]\nmibz2 = { path = "%s" }\n[workspace]\n' "$work/tree-$name" > "$c/Cargo.toml"
    (cd "$c" && CARGO_TARGET_DIR=$work/target-$name nice cargo build --release -q --offline -j 2)
    for b in peaks split; do cp "$work/target-$name/release/$b" "$work/bin/$b-$name"; done
done
