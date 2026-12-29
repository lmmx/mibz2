#!/usr/bin/env bash
# Same meter_run build as join/meter/build.sh. Omit unused examples,
# share the dependency cache, serialize cargo and preserve each executable.
set -euo pipefail
here=$(cd "$(dirname "$0")/../compressed-front-end/join/meter" && pwd)
. "$here/env.sh"
arm=$1 src=$2
exec 9>"$work/marked.lock"
flock 9
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
digest=$(cd "$src" && find src Cargo.toml Cargo.lock -type f | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -c1-16)
bin=$work/bin/$arm
out=$results/$arm
mkdir -p "$bin" "$out"
if [[ -f $out/source.txt ]]; then
  grep -qx "source $digest" "$out/source.txt"
  [[ ! -x $bin/run ]] || exit 0
fi
tree=$work/marked/$arm
python3 -B "$here/mark.py" "$src" "$tree" >"$bin/marks.txt"
cp "$here/rust/meter_plain.rs" "$tree/examples/"
cargo build --release --locked --offline -j 2 --example meter_run --manifest-path "$tree/Cargo.toml" --target-dir "$work/build/S-marked"
cp "$work/build/S-marked/release/examples/meter_run" "$bin/run"
{ echo "source $digest"; rustc -V; echo "marks (stage, file, function, how many):"; cat "$bin/marks.txt"; } >"$out/source.txt"
