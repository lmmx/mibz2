#!/usr/bin/env bash
# Pinned, disposable projects. First argument contains the validated wheel.
set -eu
wheels=$(realpath "$1")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
cd "$dir"
uv init --bare --no-workspace --python 3.12 --no-pin-python --name smoke-test .
uv add --no-index --find-links "$wheels" mibz2
.venv/bin/python -c 'import bz2,importlib.metadata,mibz2; assert importlib.metadata.version("mibz2")=="0.5.39"; print(mibz2.decompress(bz2.compress(b"uv")))'
python -m venv isolated
isolated/bin/pip install --no-index --find-links "$wheels" mibz2
isolated/bin/python -c 'import bz2,importlib.metadata,mibz2; assert importlib.metadata.version("mibz2")=="0.5.39"; print(mibz2.decompress(bz2.compress(b"pip")))'
cargo new --quiet --vcs none --edition 2021 smoke
cd smoke
cargo add 'mibz2@=0.5.39'
python -c 'import bz2; open("file.bz2","wb").write(bz2.compress(b"rust"))'
cat >src/main.rs <<'RS'
fn main() {
    let raw=mibz2::decode(include_bytes!("../file.bz2")).unwrap();
    assert_eq!(raw,b"rust");
    println!("{:?}",raw);
}
RS
cargo run --locked
cargo tree --edges normal --locked
