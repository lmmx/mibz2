#!/usr/bin/env bash
# build.sh ARM SOURCE: the arm with marks (meter_run, meter_plain) and without (meter_plain, meter_bytes), into WORK/bin/ARM.
# Default release profile, default features, no flags but METER_FLAGS: `--cfg join_pairs` for arms with two lanes, which pair blocks
# only in files with room for it, and the meter's slices of a file are small ones. A source's digest names what was built: another source under the same name is refused.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
arm=$1 src=$(cd "$2" && pwd)
digest=$(cd "$src" && find src Cargo.toml Cargo.lock $(ls -d build.rs .cargo 2> /dev/null || true) -type f | LC_ALL=C sort | xargs sha256sum | sha256sum | cut -c1-16)
mkdir -p "$results/$arm" "$work/bin/$arm"
if [[ -e $results/$arm/source.txt ]]; then
    grep -q "^source $digest\$" "$results/$arm/source.txt" || { echo "$arm: results are of another source; remove $results/$arm first" >&2; exit 1; }
fi
[[ -e $work/bin/$arm/built && $(cat "$work/bin/$arm/built") == "$digest" ]] && exit 0
unset RUSTFLAGS
[[ -z ${METER_FLAGS:-} ]] || export RUSTFLAGS=$METER_FLAGS
stages=$here/stages/$arm.tsv
[[ -e $stages ]] || stages=
python3 -B "$here/mark.py" "$src" "$work/marked/$arm" $stages > "$work/bin/$arm/marks.txt"
rm -rf "$work/plain/$arm"; mkdir -p "$work/plain/$arm"
(cd "$src" && tar --exclude=./target --exclude=./.git -cf - .) | tar -xf - -C "$work/plain/$arm"
grep -q '^\[workspace\]' "$work/plain/$arm/Cargo.toml" || printf '\n[workspace]\n' >> "$work/plain/$arm/Cargo.toml"
cp "$here/rust/meter_plain.rs" "$work/marked/$arm/examples/"
cp "$here/rust/meter_plain.rs" "$here/rust/meter_bytes.rs" "$work/plain/$arm/examples/"
make() { # KIND EXAMPLES
    nice cargo build --quiet --release --locked --offline -j 2 $2 --manifest-path "$work/$1/$arm/Cargo.toml" --target-dir "$work/build/$arm-$1"
}
make marked "--example meter_run --example meter_plain"
make plain "--example meter_plain --example meter_bytes"
cp "$work/build/$arm-marked/release/examples/meter_run" "$work/bin/$arm/run"
cp "$work/build/$arm-marked/release/examples/meter_plain" "$work/bin/$arm/plain-marked"
cp "$work/build/$arm-plain/release/examples/meter_plain" "$work/bin/$arm/plain"
cp "$work/build/$arm-plain/release/examples/meter_bytes" "$work/bin/$arm/bytes"
{
    echo "source $digest"
    [[ -z ${METER_FLAGS:-} ]] || echo "flags $METER_FLAGS"
    rustc --version
    echo "marks (stage, file, function, how many):"
    cat "$work/bin/$arm/marks.txt"
} > "$results/$arm/source.txt"
echo "$digest" > "$work/bin/$arm/built"
