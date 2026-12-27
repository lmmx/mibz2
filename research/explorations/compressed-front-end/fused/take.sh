#!/usr/bin/env bash
# take.sh TREE: the candidate's files as they stand in a tree that was worked on, into src/ and pool.patch
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); tree=$(cd "$1" && pwd)
rm -rf "$here/src"; mkdir -p "$here/src"
cp "$tree/src/joined.rs" "$here/src/"; cp -r "$tree/src/joined" "$here/src/"
cp "$tree/src/placed/contiguous/pool_tests.rs" "$here/src/"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
PYTHONDONTWRITEBYTECODE=1 python3 - "$here" "$tmp/a" <<'P'
import importlib.util, pathlib, sys
spec = importlib.util.spec_from_file_location("m", sys.argv[1] + "/make.py"); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
m.join.base(pathlib.Path(sys.argv[2]))
P
mkdir "$tmp/b"; : > "$here/pool.patch"
for f in Cargo.toml src/lib.rs src/placed/contiguous.rs; do
    mkdir -p "$tmp/b/$(dirname $f)"; cp "$tree/$f" "$tmp/b/$f"
    (cd "$tmp" && GIT_CEILING_DIRECTORIES=/ GIT_CONFIG_GLOBAL=/dev/null git diff --no-index --no-color "a/$f" "b/$f" || true) | sed "s#a/a/#a/#g;s#b/b/#b/#g;/^index /d" >> "$here/pool.patch"
done
python3 "$here/make.py" "$tmp/c"
diff -r -x target -x Cargo.lock "$tmp/c/src" "$tree/src" && cmp "$tmp/c/Cargo.toml" "$tree/Cargo.toml" && echo "the same as $tree"
