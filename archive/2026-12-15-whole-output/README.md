# Whole-output acceleration handoff

This archive is a recovery copy. Leave it out of production history. The owner allowed GitHub's default masked email only on this archive branch. Apply selected files as new changes under the repository's normal identity, ownership and review rules. Never merge or cherry-pick the archive commit. The snapshot has no deployment, publication, ready-tag or queue effect. Additional parents of the initial snapshot preserve the original branch tips, test inputs and frozen experiments in full clones. The archive's source outside this directory matches the first parent.

[Measured whole-output control](evidence/whole-control.md) on [released 0.5.29 source](https://github.com/lmmx/mibz2/releases/tag/v0.5.29) returned **4.718 GB/s** on i9 Wikidata ×4. It used a dedicated measurement executable. [Dispatch by thread count and delivery contract](EVIDENCE.md) identifies the actual workers, output copiers and bypassed paths. The [tagged whole-output job](https://github.com/lmmx/mibz2/tree/0af4fbe6bb3a1289fe44fb6d2fe50eff087b738e/receipts/bench-release-decode-parallel/20261215T151952Z-13b237d20a70) supplied only the two tag arguments and exited 1 without a bundle. The additional ×4 measurement request remains separate.

All [five physical experiments](CONTINUATION.md#latest-state) finished. [Direct placement](spare/TRANSFER.md) is the strongest whole-output result of this tranche. It delivered **4.488 versus 4.052 GB/s on ×1** at ten threads. Its verdict is **REDESIGN**. The optional worker-count patch targets the text ×8 loss alongside the fallible writer. Both changes still need compilation, correctness, safety review and their own physical evidence.

**Target.** Time the default Rust `mibz2::decode_parallel` call from in-memory compressed bytes until the caller has the complete owned vector. On the i9, Wikidata ×4 expands to 838,800,784 bytes. The 10 GB/s budget is 83.880 ms. Track every release and actual thread and affinity setting separately. The [release request](https://github.com/lmmx/mibz2/pull/3463#issuecomment-7738288500) asks for ×4 alongside the standard two-tag comparison without delaying publication.

## Resume in a fresh Codex environment

1. Read current `origin/master` instructions, run the live Frontier brief with the actual capabilities, and verify ownership before implementation. Respect existing work, budgets, approval and release priority. No new general swarm. The owner authorized focused independent reviewers after checking whether someone is already reviewing.
2. Extract and verify this archive as below. Start with [the bounded reference and new worker-count proposal](spare/TRANSFER.md). The [independent readback](https://github.com/lmmx/mibz2/pull/3480) confirmed all 16 focal wins and the blocking loss. Check the status of `decoder-composition--whole-spare-prefix` and any newer repair first. Retain the shipping fallback with exact bytes, errors, resource bounds and no recursive dispatch. Test on the physical i9 only under a new reviewed registration.
3. Coordinate the pinned-five whole-call check against the merged [#3468](https://github.com/lmmx/mibz2/pull/3468) with the release team. Its stream result is independent of direct placement. Retain [#3402's amended registration](low/README.md) and [#3455's review response](signals/README.md) as separate work. Use the [continuation](CONTINUATION.md) for exact pins and validation commands. Do not resubmit the five jobs, duplicate benchmark configuration work, or take over publication.
4. Record the next verified **whole-output ×4** result with the exact production source, features, request, affinity, returned length and clock. Preserve the unsuccessful release attempts. The owner-authorized request on #3463 is already posted.

## Recover from a fresh checkout

```sh
set -eu
git fetch --no-tags origin refs/heads/archive/whole-output-handoff-20261215:refs/remotes/origin/archive/whole-output-handoff-20261215
archive=$(git rev-parse refs/remotes/origin/archive/whole-output-handoff-20261215)
tmp=$(mktemp -d)
git archive "$archive" archive/2026-12-15-whole-output > "$tmp/handoff.tar"
tar -xf "$tmp/handoff.tar" -C "$tmp"
d="$tmp/archive/2026-12-15-whole-output"
python3 "$d/verify.py"
```

Run these commands from the root of a full clone. Resolve any missing exact base by fetching its full hash from origin. Use the repository's live instructions in the new environment. The verifier only reconstructs patch targets in temporary directories. It checks saved file digests and the per-file digests before and after applying each patch independently. It cannot certify Rust, safety, timing or review.

* [Five threads](five/README.md) contains the narrow kernel change, tests for the public call and the separate trace repair. [#3468](https://github.com/lmmx/mibz2/pull/3468) merged the broader change on [master at `93229941`](https://github.com/lmmx/mibz2/commit/932299414300129270dc412b9320aa1b31fc213a). Use only the public tests on that merge.
* [Direct output](spare/STATUS.md) contains the spare-capacity writer, consumer adapter, tests, staging script and deterministic block schedule. [The optional worker-count overlay](spare/worker-count.patch) can be staged with either the bounded reference or the spare writer.
* [Signal recheck](signals/README.md) contains the remaining #3455 response to independent review. The five physical submissions are already made. Do not submit them again.
* [Recovery order](CONTINUATION.md) covers pins, remaining work and decisions. [Evidence](EVIDENCE.md) separates paid whole calls from alternate contracts.

This snapshot preserves working drafts after process exhaustion in the development container. The new patches have had textual reconstruction checks only. Earlier test results belong to their respective earlier versions. Normal releases remain with the existing publication team.
