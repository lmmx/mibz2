# Remaining signal repair on #3455

Base `56868764e92f4e8fd4902ef3d0f606d8cfb6aa11`, branch `fix/workstation-signal-concurrency`. The existing [independent verdict](https://github.com/lmmx/mibz2/pull/3455#pullrequestreview-6351471198) requires changes. Revalidate live ownership and status before resuming. The patch applies on top of that exact PR head. It includes the last two draft corrections for conflicting grants and taking the decision timestamp after reading the world. Treat the proposed delta as draft text until the tests and recheck succeed.

```sh
git worktree add --detach "$tmp/signals" 56868764e92f4e8fd4902ef3d0f606d8cfb6aa11
(
  cd "$tmp/signals"
  git apply --check "$d/signals/recheck.patch"
  git apply "$d/signals/recheck.patch"
  git diff --check
  python3 bench/test_run_requests.py
  python3 bench/test_workstation_queue.py
)
```

Earlier focused tests passed before the final two edits. The cloud process ceiling interrupted the full run. Repeat the isolated sparse-checkout rehearsal against a disposable **local** bare remote, with the original five grants. Never point that test at the real queue. Check again for a participant already reviewing, then request an independent recheck at the published corrected head. Ordinary identity and exact-head CI apply. Do not take the old review as approval. Do not broaden the work or delay release. All five physical jobs completed on their original submissions.
