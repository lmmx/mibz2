#!/usr/bin/env bash
# From the repository root, with the directory populated by prepare.sh.
set -euo pipefail
d=$(cd "${1:?private work directory}" && pwd)
p=$(dirname "$0")
ref=a18959da0d325b17d8b65197d189c2b97771c46a
export CJ="$d/deps"
mkdir -p "$CJ"
for name in lengths gradespay service; do
    git show "$ref:research/inverse-floor/$name.rs" > "$CJ/$name.rs"
done
{
    sed -n '103,153p' "$CJ/gradespay.rs"
    sed -n '1,11p' "$CJ/service.rs"
} > "$CJ/pieces.rs"
check_fixture() {
    printf '%s  %s\n' 7df180cc9731143e958e63408372db2eee9dc325d359a80e80256cb9cdc9fc43 "$1" | sha256sum -c - >&2 || return 1
    printf '%s  %s\n' 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf "$2" | sha256sum -c - >&2 || return 1
}
check_fixture "$d/joined.bin" "$d/raw"
printf 'untrusted fixture\n' > "$d/negative"
if check_fixture "$d/negative" "$d/raw" 2>/dev/null; then exit 1; fi
if check_fixture "$d/joined.bin" "$d/negative" 2>/dev/null; then exit 1; fi
opt=(--edition 2021 -O -C target-cpu=skylake)
unit=replay
if [[ ${2:-screen} == charge ]]; then
    python3 -B "$p/score.py" "$p/screen.tsv" | grep -Fx "Bounded construction earned" >&2
    unit=charge
fi
rustc "${opt[@]}" --test "$p/$unit.rs" -o "$d/check"
"$d/check" >&2
rustc "${opt[@]}" "$p/$unit.rs" -o "$d/$unit"
"$d/$unit" "$d/joined.bin" "$d/raw"
