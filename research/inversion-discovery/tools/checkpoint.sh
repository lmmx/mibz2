#!/usr/bin/env bash
# Commit the campaign tree (captures excluded by .gitignore), push to the work branch (no PR; no
# workflow triggers on non-master pushes), and verify the remote holds every tracked campaign file.
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
branch=claude/peaceful-hamilton-f8pwye
msg=${1:-"research: inversion-discovery checkpoint"}
git add -A research/inversion-discovery
if ! git diff --cached --quiet; then
  git -c user.name="Louis Maddox" -c user.email="louismmx@gmail.com" commit -q -m "$msg"
fi
for i in 1 2 3 4; do
  if git push -q origin "$branch" 2>/dev/null; then break; fi
  sleep $((2 ** i))
done
head=$(git rev-parse HEAD)
remote=$(git ls-remote origin "refs/heads/$branch" | cut -f1)
[ "$head" = "$remote" ] || { echo "checkpoint: remote $remote != local $head"; exit 1; }
# verify from a fresh clone that every tracked campaign file is present with equal content
tmp=$(mktemp -d)
git clone -q --depth 1 --branch "$branch" --filter=blob:none "$(git remote get-url origin)" "$tmp/c" 2>/dev/null
local_list=$(git ls-files research/inversion-discovery | sort)
remote_list=$(git -C "$tmp/c" ls-files research/inversion-discovery | sort)
[ "$local_list" = "$remote_list" ] || { echo "checkpoint: file lists differ"; diff <(echo "$local_list") <(echo "$remote_list") | head; exit 1; }
lt=$(git rev-parse HEAD:research/inversion-discovery)
rt=$(git -C "$tmp/c" rev-parse HEAD:research/inversion-discovery)
[ "$lt" = "$rt" ] || { echo "checkpoint: tree differs"; exit 1; }
rm -rf "$tmp"
echo "checkpoint ok: $head ($(echo "$local_list" | wc -l) files, tree $lt)"
