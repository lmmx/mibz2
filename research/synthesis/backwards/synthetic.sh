set -euo pipefail
d=$PWD
w=${1:?scratch}
cd "$w"
# Inject only into the temporary archive. The building script overwrites
# src/open.rs and src/open/back.rs on its next invocation.
cat "$d/fixtures.rs" >>src/open/back.rs
echo '#[cfg(confirm)] pub fn fixtures(){back::fixtures()}' >>src/open.rs
echo '#[cfg(confirm)] pub fn fixtures(){open::fixtures()}' >>src/lib.rs
echo 'fn main(){mibz2::fixtures()}' >fixtures.rs
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=skylake)
rustc "${flags[@]}" --cfg confirm --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o libfixtures.rlib
rustc "${flags[@]}" fixtures.rs --extern mibz2=libfixtures.rlib -o fixtures
./fixtures
