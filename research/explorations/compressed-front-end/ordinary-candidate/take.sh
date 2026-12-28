#!/usr/bin/env bash
# take.sh TREE: the candidate's files as they stand in a tree that was worked on, into src/ and shipped.patch
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); tree=$(cd "$1" && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
PYTHONDONTWRITEBYTECODE=1 python3 - "$here" "$tmp/a" <<'P'
import importlib.util, pathlib, sys
spec = importlib.util.spec_from_file_location("m", sys.argv[1] + "/make.py"); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
m.join.base(pathlib.Path(sys.argv[2]))
P
rm -rf "$here/src"; mkdir -p "$here/src"; : > "$here/shipped.patch"
(cd "$tree" && find src Cargo.toml -type f | sort) | while read -r f; do
    if [ ! -e "$tmp/a/$f" ]; then mkdir -p "$here/$(dirname "$f")"; cp "$tree/$f" "$here/$f"; continue; fi
    cmp -s "$tmp/a/$f" "$tree/$f" && continue
    mkdir -p "$tmp/b/$(dirname "$f")"; cp "$tree/$f" "$tmp/b/$f"
    (cd "$tmp" && GIT_CEILING_DIRECTORIES=/ GIT_CONFIG_GLOBAL=/dev/null git diff --no-index --no-color "a/$f" "b/$f" || true) | sed "s#a/a/#a/#g;s#b/b/#b/#g;/^index /d" >> "$here/shipped.patch"
done
python3 "$here/make.py" "$tmp/c"
diff -r -x target "$tmp/c" "$tree" && echo "the same as $tree"
