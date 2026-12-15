#!/usr/bin/env bash
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
pin=6fc36e598d4880237ea034b8c90ccd219718fa9b
git -C "$1" archive "$pin" src | tar -xf - -C "$tmp"
python3 -B src/hole_patch.py "$tmp" "$2"
rustc -V
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1)
if [ "$2" = tests ]; then
    cat > "$tmp/Cargo.toml" <<'EOF'
[package]
name = "mibz2"
edition = "2021"
version = "0.0.0"
[features]
default = ["out-scratch-flat"]
out-scratch-flat = []
[dev-dependencies]
bzip2 = { version = "=0.4.4", features = ["static"] }
EOF
    RUSTFLAGS="-A unexpected_cfgs" cargo test --release --manifest-path "$tmp/Cargo.toml" --lib --no-run
    cp "$(find "$tmp/target/release/deps" -type f -name 'mibz2-*' -executable | head -1)" "$3"
else
    rustc "${flags[@]}" --crate-name mibz2 --crate-type rlib --cfg 'feature="out-scratch-flat"' "$tmp/src/lib.rs" -o "$tmp/libmibz2.rlib"
    rustc "${flags[@]}" src/hole_driver.rs --extern mibz2="$tmp/libmibz2.rlib" -o "$3"
fi
