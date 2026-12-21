#!/usr/bin/env bash
# ARM@child.sh for bench-factorial-stack-i9 (frozen 2^(6-2)_IV design, 32 interleaved arms).
#
# Builds all 16 Resolution-IV arms x {default, jcc32} sharing ONE cargo target-dir and ONE
# extracted git archive tree per build profile so dependencies compile only once per profile.
# Runs #3820 asm_check.py on every built binary once at build time and caches SHA-256 digests.
set -euo pipefail

JCC="-C llvm-args=-x86-branches-within-32B-boundaries"
MEMBER_SHA=82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child)
        [[ $# == 4 ]] || exit 2
        case $3 in
            1|10) ;;
            *) echo "unexpected threads $3" >&2; exit 2 ;;
        esac
        arm=$2
        t=$3
        file=$4
        ;;
    *) echo 'expected validate --arms ARM or child ARM THREADS FILE' >&2; exit 2 ;;
esac

case $arm in
    d_*) build=default; base_arm=${arm#d_}; flags_env="" ;;
    j_*) build=jcc32;   base_arm=${arm#j_}; flags_env=$JCC ;;
    *) echo "unknown factorial arm prefix: $arm" >&2; exit 2 ;;
esac

case $base_arm in
    arm00_BASE)   f_short="" ;;
    arm01_RXP)    f_short="R,X,P" ;;
    arm02_BXP)    f_short="B,X,P" ;;
    arm03_RB)     f_short="R,B" ;;
    arm04_SP)     f_short="S,P" ;;
    arm05_RSX)    f_short="R,S,X" ;;
    arm06_BSX)    f_short="B,S,X" ;;
    arm07_RBSP)   f_short="R,B,S,P" ;;
    arm08_MX)     f_short="M,X" ;;
    arm09_RMP)    f_short="R,M,P" ;;
    arm10_BMP)    f_short="B,M,P" ;;
    arm11_RBMX)   f_short="R,B,M,X" ;;
    arm12_SMXP)   f_short="S,M,X,P" ;;
    arm13_RSM)    f_short="R,S,M" ;;
    arm14_BSM)    f_short="B,S,M" ;;
    arm15_RBSMXP) f_short="R,B,S,M,X,P" ;;
    *) echo "unknown factorial arm: $arm" >&2; exit 2 ;;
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
        X) features+=",spell-xmm8" ;;
        P) features+=",elim-pair33" ;;
        *) echo "unexpected flag token: $f" >&2; exit 2 ;;
    esac
done

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"

if [[ $1 == validate && ${FACTORIAL_STACK_DRY:-} == 1 ]]; then
    echo "ab validate/1 parallel"
    exit 0
fi

compiler="$(cd "$root" && rustc -vV)"
[[ $compiler == 'rustc 1.99.1 (58cf8f9c3 2026-10-13)'$'\n'* ]] || {
    echo "unexpected rustc: $compiler" >&2
    exit 2
}

key="$(printf '%s\n' "$pin" "$compiler" "$(sha256sum "$here/clock.rs" "$here/child.sh" "$here/../asm_check.py")" | sha256sum)"
key="${key%% *}"
src_dir="$root/target/factorial-stack-src/$key"
tdir="$root/target/factorial-stack-build/$key/$build"
bin_dir="$root/target/factorial-stack-bins/$key/$arm"
exe="$bin_dir/factorial_clock"
want="$pin|$build|$flags_env|$features|$compiler"

if [[ $1 == validate || ! -x $exe || ! -s $bin_dir/built ]]; then
    if [[ ! -x $exe || ! -s $bin_dir/built || $(< "$bin_dir/built") != "$want" ]]; then
        [[ $1 == validate ]] || { echo "binary missing outside validate: $arm" >&2; exit 2; }
        mkdir -p "$root/target/factorial-stack-src" "$root/target/factorial-stack-build/$key" "$bin_dir"
        if [[ ! -f "$src_dir/.extracted" ]]; then
            tmp_src="$(mktemp -d "$root/target/factorial-stack-src/tmp.XXXXXX")"
            git -C "$root" archive "$pin" Cargo.lock Cargo.toml README.md rust-toolchain.toml \
                src benches tests examples | tar -x -C "$tmp_src"
            mkdir -p "$tmp_src/src/bin"
            cp "$here/clock.rs" "$tmp_src/src/bin/factorial_clock.rs"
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
                --features "$features" --bin factorial_clock >&2
        )
        cp "$tdir/release/factorial_clock" "$exe.part"
        chmod +x "$exe.part"
        # Standing Rule #3820 machine-code parity check before marking binary ready.
        python3 "$here/../asm_check.py" "$exe.part" "$build" "$f_short" --require-h2 >/dev/null
        mv -f "$exe.part" "$exe"
        printf '%s\n' "$want" > "$bin_dir/built"
        (cd "$bin_dir" && sha256sum factorial_clock > digest.part && mv -f digest.part digest)
    fi
    (cd "$bin_dir" && sha256sum -c --status digest)
fi

# Materialize wikidata-x4.bz2 once outside any timed region.
concat="$here/wikidata-x4.concat"
flatdir="$root/target/factorial-stack-input"
flat="$flatdir/wikidata-x4.bz2"
if [[ ! -f $flatdir/manifest ]]; then
    [[ $1 == validate ]] || { echo "missing materialized wikidata-x4.bz2 outside validate" >&2; exit 2; }
    mkdir -p "$flatdir"
    : > "$flat.part"
    size=0
    while IFS= read -r m; do
        [[ -n $m ]] || continue
        [[ "$(sha256sum < "$root/$m")" == "$MEMBER_SHA  -" ]] || { echo "member $m not $MEMBER_SHA" >&2; exit 2; }
        cat "$root/$m" >> "$flat.part"
        size=$((size + $(stat -c %s "$root/$m")))
    done < "$concat"
    [[ $(stat -c %s "$flat.part") == "$size" ]] || exit 2
    mv -f "$flat.part" "$flat"
    (cd "$flatdir" && sha256sum wikidata-x4.bz2 > manifest.part && mv -f manifest.part manifest)
fi

if [[ $1 == validate ]]; then
    (cd "$flatdir" && sha256sum -c --status manifest)
    echo "ab validate/1 parallel"
    exit 0
fi

# Dispatch materialized x4 file when ab passes wikidata-x4.concat.
run_file="$file"
if [[ $file == */wikidata-x4.concat ]]; then
    (cd "$flatdir" && sha256sum -c --status manifest)
    run_file="$flat"
fi

# Pin 1T to the first allowed CPU (matching #3812/#3814); leave 10T unpinned.
if [[ $t == 1 ]]; then
    ab="$root/target/release/examples/ab"
    if [[ -x $ab ]]; then
        cpu="$("$ab" cores-list 1 2>/dev/null || true)"
        if [[ -n $cpu ]]; then
            exec taskset -c "$cpu" "$exe" "$t" "$run_file" "$(getconf CLK_TCK)"
        fi
    fi
fi
exec "$exe" "$t" "$run_file" "$(getconf CLK_TCK)"
