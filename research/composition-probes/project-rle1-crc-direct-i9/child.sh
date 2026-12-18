#!/usr/bin/env bash
# Three isolated external binaries sharing one Cargo target-dir during the single cold build:
# - stock-child: exact released v0.5.31 src/ (020a96d397ab, verified by tree SHA-256)
# - prod3491-child: exact unmodified HEAD src/ (#3577 production port of #3491)
# - project-child: exact #3503 project construction on v0.5.31 src/ (carried, lifetime, project)
# Both `validate --arms <arm>` and `child <arm> ...` execute the compiled child binaries.
set -euo pipefail
case ${1:-} in
    validate) [[ $# == 3 && $2 == --arms ]] || exit 2; arm=$3 ;;
    child) [[ $# -ge 4 && $3 == 10 ]] || exit 2; arm=$2 ;;
    *) exit 2 ;;
esac
case $arm in
    stock) name=stock ;;
    prod3491) name=prod3491 ;;
    carried|lifetime|project) name=project ;;
    *) exit 2 ;;
esac
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
pin="$(git -C "$root" rev-parse HEAD)"
stamp="$(printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" \
    "${CARGO_ENCODED_RUSTFLAGS:-}" | sha256sum)"
cache="$root/target/project-qual-${stamp%% *}"
if [[ ! -d "$cache" ]]; then
    mkdir -p "$root/target"
    work="$(mktemp -d "$root/target/project-qual.XXXXXXXX")"
    (
        unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR
        python3 -B "$here/stage.py" "$work/stock" stock
        python3 -B "$here/stage.py" "$work/prod3491" prod3491
        python3 -B "$here/stage.py" "$work/project" project
        cd "$work/stock"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/stock-child"
        cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
        cd "$work/prod3491"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/prod3491-child"
        cargo clean --quiet --release -p mibz2 --target-dir "$work/build"
        cd "$work/project"
        cargo build --quiet --release --locked --example ab --target-dir "$work/build"
        cp "$work/build/release/examples/ab" "$work/project-child"
        rm -rf "$work/build" "$work/stock" "$work/prod3491" "$work/project"
        cd "$work"
        s_stock="$(sha256sum stock-child | awk '{print $1}')"
        s_prod="$(sha256sum prod3491-child | awk '{print $1}')"
        s_proj="$(sha256sum project-child | awk '{print $1}')"
        [[ "$s_stock" != "$s_prod" && "$s_stock" != "$s_proj" && "$s_prod" != "$s_proj" ]] || exit 2
        sha256sum stock-child prod3491-child project-child >manifest
        echo "project-qual $pin $(cat manifest)"
    ) >&2
    [[ "$(git -C "$root" rev-parse HEAD)" == "$pin" ]] || exit 2
    mv -T "$work" "$cache"
fi
(cd "$cache" && sha256sum --check --quiet manifest)
# Before any timed samples, run the untimed x4 SHA-256 exactness gate once per cache on
# all three compiled binaries. The compiler-only validator needs no external corpus.
if [[ "$1" == child && ! -f "$cache/x4-ok" ]]; then
    (
        cd "$root"
        echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum --check --quiet
        "$cache/stock-child" check-project-x4
        "$cache/prod3491-child" check-project-x4
        "$cache/project-child" check-project-x4
    ) >&2
    touch "$cache/x4-ok"
fi
exec "$cache/$name-child" "$@"
