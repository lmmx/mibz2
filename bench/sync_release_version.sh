#!/usr/bin/env bash
# Preserve the version commit's ancestry for the next release and keep all
# changes made to master during qualification. Publication uses the tag.
set -euo pipefail

tag=$1
if [[ ! "$tag" =~ ^py-[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Expected a stable Python release tag" >&2
    exit 2
fi
repo=$(git rev-parse --show-toplevel)
worktree=$(mktemp -d)
trap 'git worktree remove --force "$worktree" >/dev/null 2>&1 || rmdir "$worktree"' EXIT
git fetch --no-tags origin refs/heads/master:refs/remotes/origin/master
git worktree add --detach "$worktree" origin/master

for attempt in 1 2 3; do
    git -C "$worktree" reset --hard origin/master
    if git -C "$worktree" merge-base --is-ancestor "$tag" HEAD; then
        exit 0
    fi
    # First parent stays on master. A conflict needs normal integration review.
    git -C "$worktree" merge --no-edit --no-commit -- "$tag"
    python3 "$repo/bench/release_preflight.py" check-version-bump "${tag#py-}" \
        --repo "$worktree" --before origin/master
    if git -C "$worktree" rev-parse --verify -q MERGE_HEAD >/dev/null; then
        git -C "$worktree" commit -m "chore(release): sync $tag version and changelog"
    fi
    if git -C "$worktree" push origin HEAD:refs/heads/master; then
        exit 0
    fi
    git fetch --no-tags origin refs/heads/master:refs/remotes/origin/master
done

echo "Version sync did not reach master after $attempt pushes. The release tag is $tag." >&2
exit 1
