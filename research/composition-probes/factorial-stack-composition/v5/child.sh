#!/usr/bin/env bash
# ARM@child.sh for bench-factorial-v5-i9 (frozen Resolution-V 2^(5-1)_V, 32 interleaved arms).
#
# Zero-subprocess `child` fast path: `validate --arms ARM` compiles (sharing one cargo target-dir
# per build profile), verifies #3820 asm_check.py (F and X absent), checks binary SHA-256, and
# writes target/factorial-v5-ready/<arm>.env. Every timed `child` call sources that file and
# execs the binary directly with zero extra subprocesses before exec.
set -euo pipefail

if [[ ${1:-} == child ]]; then
    [[ $# == 4 && ($3 == 1 || $3 == 10) ]] || exit 2
    envf="${BASH_SOURCE[0]%/*}/../../../../target/factorial-v5-ready/$2.env"
    [[ -f $envf ]] || { echo "arm not validated: $2" >&2; exit 2; }
    # shellcheck disable=SC1090
    source "$envf"
    if [[ $3 == 1 && -n ${CPU0:-} ]]; then
        exec taskset -c "$CPU0" "$EXE" "$3" "$4" "$CLK_TCK"
    fi
    exec "$EXE" "$3" "$4" "$CLK_TCK"
fi

[[ ${1:-} == validate && $# == 3 && $2 == --arms ]] || {
    echo 'expected validate --arms ARM or child ARM THREADS FILE' >&2
    exit 2
}
arm=$3

JCC="-C llvm-args=-x86-branches-within-32B-boundaries"

case $arm in
    d_*) build=default; base_arm=${arm#d_}; flags_env="" ;;
    j_*) build=jcc32;   base_arm=${arm#j_}; flags_env=$JCC ;;
    *) echo "unknown factorial v5 arm prefix: $arm" >&2; exit 2 ;;
esac

case $base_arm in
    arm00_BASE) f_short="" ;;
    arm01_RP)   f_short="R,P" ;;
    arm02_BP)   f_short="B,P" ;;
    arm03_RB)   f_short="R,B" ;;
    arm04_SP)   f_short="S,P" ;;
    arm05_RS)   f_short="R,S" ;;
    arm06_BS)   f_short="B,S" ;;
    arm07_RBSP) f_short="R,B,S,P" ;;
    arm08_MP)   f_short="M,P" ;;
    arm09_RM)   f_short="R,M" ;;
    arm10_BM)   f_short="B,M" ;;
    arm11_RBMP) f_short="R,B,M,P" ;;
    arm12_SM)   f_short="S,M" ;;
    arm13_RSMP) f_short="R,S,M,P" ;;
    arm14_BSMP) f_short="B,S,M,P" ;;
    arm15_RBSM) f_short="R,B,S,M" ;;
    *) echo "unknown factorial v5 arm: $arm" >&2; exit 2 ;;
esac

features="par-fused,worker-kernel-stack"
IFS=',' read -ra flist <<< "$f_short"
for f in "${flist[@]}"; do
    case "$f" in
        "") ;;
        R) features+=",retained-ranks" ;;
        B) features+=",atlas-elim-bm8" ;;
        S) features+=",atlas-settle-v6" ;;
        M) features+=",atlas-magic-avx2" ;;
        P) features+=",elim-pair33" ;;
        *) echo "unexpected flag token: $f" >&2; exit 2 ;;
    esac
done

if [[ ${FACTORIAL_V5_DRY:-} == 1 ]]; then
    echo "ab validate/1 parallel"
    exit 0
fi

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"

compiler="$(cd "$root" && rustc -vV)"
[[ $compiler == 'rustc 1.99.1 (58cf8f9c3 2026-10-13)'$'\n'* ]] || {
    echo "unexpected rustc: $compiler" >&2
    exit 2
}

key="$(printf '%s\n' "$pin" "$compiler" "$(sha256sum "$here/clock.rs" "$here/child.sh" "$here/../asm_check.py")" | sha256sum)"
key="${key%% *}"
src_dir="$root/target/factorial-v5-src/$key"
tdir="$root/target/factorial-v5-build/$key/$build"
bin_dir="$root/target/factorial-v5-bins/$key/$arm"
ready_dir="$root/target/factorial-v5-ready"
exe="$bin_dir/factorial_v5_clock"
want="$pin|$build|$flags_env|$features|$compiler"

if [[ ! -x $exe || ! -s $bin_dir/built || $(< "$bin_dir/built") != "$want" ]]; then
    mkdir -p "$root/target/factorial-v5-src" "$root/target/factorial-v5-build/$key" "$bin_dir"
    if [[ ! -f "$src_dir/.extracted" ]]; then
        tmp_src="$(mktemp -d "$root/target/factorial-v5-src/tmp.XXXXXX")"
        git -C "$root" archive "$pin" Cargo.lock Cargo.toml README.md rust-toolchain.toml \
            src benches tests examples | tar -x -C "$tmp_src"
        mkdir -p "$tmp_src/src/bin"
        cp "$here/clock.rs" "$tmp_src/src/bin/factorial_v5_clock.rs"
        touch "$tmp_src/.extracted"
        mv -T "$tmp_src" "$src_dir" 2>/dev/null || rm -rf "$tmp_src"
    fi
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
        export RUSTUP_TOOLCHAIN=1.99.1
        if [[ -n $flags_env ]]; then
            export RUSTFLAGS="$flags_env"
        fi
        cd "$src_dir"
        cargo build --quiet --release --locked --target-dir "$tdir" \
            --features "$features" --bin factorial_v5_clock >&2
    )
    cp "$tdir/release/factorial_v5_clock" "$exe.part"
    chmod +x "$exe.part"
    # Standing Rule #3820 machine-code parity check (also verifies F and X are absent).
    python3 "$here/../asm_check.py" "$exe.part" "$build" "$f_short" --require-h2 >/dev/null
    mv -f "$exe.part" "$exe"
    printf '%s\n' "$want" > "$bin_dir/built"
    (cd "$bin_dir" && sha256sum factorial_v5_clock > digest.part && mv -f digest.part digest)
fi
(cd "$bin_dir" && sha256sum -c --status digest)

mkdir -p "$ready_dir"
cpu0=""
ab="$root/target/release/examples/ab"
if [[ -x $ab ]]; then
    cpu0="$("$ab" cores-list 1 2>/dev/null || true)"
fi
clk_tck="$(getconf CLK_TCK)"
printf 'EXE=%q\nCPU0=%q\nCLK_TCK=%q\n' "$exe" "$cpu0" "$clk_tck" > "$ready_dir/$arm.env.part"
mv -f "$ready_dir/$arm.env.part" "$ready_dir/$arm.env"

echo "ab validate/1 parallel"
