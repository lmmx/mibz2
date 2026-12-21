#!/usr/bin/env bash
# From repo root, into a fresh private scratch directory.
set -euo pipefail
here=research/explorations/representation-programme
dest=${1:?scratch}
mkdir "$dest"
cp -R Cargo.toml Cargo.lock src examples benches tests "$dest/"
mkdir -p "$dest/src/bin"
cp "$here/probe.rs" "$dest/src/programme.rs"
cat "$here/parent.rs" >> "$dest/src/open.rs"
echo 'pub mod programme;' >> "$dest/src/lib.rs"
echo 'impl Runs { pub(crate) fn histogram(&self) -> &[u32; 256] { &self.counts } }' >> "$dest/src/runs.rs"
echo 'fn main() { mibz2::programme::run() }' > "$dest/src/bin/constructor.rs"
cp -R research/explorations/primitive-catalogue-synthesis/catalogue-kernels "$dest/catalogue"
printf '\n[dependencies.catalogue-kernels]\npath = "catalogue"\n' >> "$dest/Cargo.toml"
# The sole added dependency is the local zero-dependency catalogue library.
printf '\n[[package]]\nname = "catalogue-kernels"\nversion = "0.1.0"\n' >> "$dest/Cargo.lock"
sed -i '/^name = "mibz2"$/,/^\]$/ { /^dependencies = \[$/a\ "catalogue-kernels",
}' "$dest/Cargo.lock"
