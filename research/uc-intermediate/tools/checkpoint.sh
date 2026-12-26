#!/usr/bin/env bash
# Commit research/uc-intermediate, push the campaign branch with retry, then verify the remote SHA and that a
# fresh clone can retrieve the commit. Usage: tools/checkpoint.sh "message"
set -euo pipefail
BR=claude/focused-mayer-sr9l03
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
cd "$ROOT"
[ "$(git rev-parse --abbrev-ref HEAD)" = "$BR" ] || { echo "not on $BR"; exit 1; }
git add research/uc-intermediate
if ! git diff --cached --quiet; then
  GIT_AUTHOR_NAME="Louis Maddox" GIT_AUTHOR_EMAIL=louismmx@gmail.com \
  GIT_COMMITTER_NAME="Louis Maddox" GIT_COMMITTER_EMAIL=louismmx@gmail.com \
    git commit -q -m "$1"
fi
SHA=$(git rev-parse HEAD)
for i in 1 2 3 4 5; do
  if timeout 120 git push -q -u origin "$BR"; then break; fi
  [ "$i" = 5 ] && { echo "push failed"; exit 1; }
  sleep $((2 ** i))
done
REMOTE=$(git ls-remote origin "refs/heads/$BR" | cut -f1)
[ "$REMOTE" = "$SHA" ] || { echo "remote $REMOTE != local $SHA"; exit 1; }
TMP=$(mktemp -d)
git -C "$TMP" init -q && timeout 120 git -C "$TMP" fetch -q --depth=1 "$(git remote get-url origin)" "$SHA"
N=$(git -C "$TMP" ls-tree -r --name-only FETCH_HEAD -- research/uc-intermediate | wc -l)
rm -rf "$TMP"
echo "checkpoint $SHA remote-verified, fresh fetch ok, $N files under research/uc-intermediate"
