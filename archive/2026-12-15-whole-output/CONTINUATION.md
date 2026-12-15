# Continuation on 15 December 2026

Read current origin/master, AGENTS.md and the live Frontier brief. Resolve ownership through the ordinary tools. No archive branch, lease string, wait entry, old reviewer reservation or historical session is authority to act. The owner authorized bounded follow-up and focused independent reviewers when needed after checking active reviews. No broad swarm. Leave publication with the existing release team. Do not duplicate separate benchmark configuration work.

## Latest state

| PR | i9 ended | Decision |
|---|---|---|
| #3437 | 14:34:02 UTC (passed) | 4.718 GB/s on ×4 through public whole API, matching 0.5.29 source. Wake changes do not advance. |
| #3429 | 14:42:57 UTC (passed) | NOT-ESTABLISHED on Wikidata ×1 at ten. API ratio 0.9962 [0.9802, 1.0125]. |
| #3430 | 15:17:46 UTC (passed) | REDESIGN on Wikidata ×1 at ten. API ratio 0.9100 [0.8930, 0.9273]. Text ×8 regressed at 10 and 20. Repair allocation and dispatch together before a new comparison. |
| #3431 | 14:15:19 UTC (passed) | Five-pinned-worker stream win. #3468 merged as 93229941. Use the tests-only patch there and measure the public whole call before claiming a gain. |
| #3432 | 14:02:41 UTC (passed) | Repair or defer both candidates. Python exact length and block delivery each regressed on primary cells. |

## Physical measurements

Queue repair #3448 and append #3450 landed. All five i9 experiments ran to completion. The final job finished at 15:17:46 UTC. Keep each original reviewed hash and registration. The [receipt index](evidence/attempts.json) lists the immutable final archives and both partial and final batch digests. Successful completion does not imply adoption. Preserve all data including a failed attempt. Never replay a job to get a better result.

| PR | Pin | Independent review | Evidence receipt directory |
|---|---|---|---|
| #3431 | `45b48404ee0f001ba0eab43696e24b0461bfdb50` | 6349208257 | `receipts/bench-middle-workers-open-i9/20261215T134720Z-45b48404ee0f` |
| #3432 | `b526d66b75b45dac080792408825599f2682da1a` | 6349223341 | `receipts/bench-python-lent-i9/20261215T135101Z-b526d66b75b4` |
| #3429 | `1827a6b3ec8fcfe56688ed5833eac5fff81d7459` | 6349220190 | `receipts/bench-whole-pool-parallel-copy-i9/20261215T140301Z-1827a6b3ec8f` |
| #3430 | `a5ae4b37e3a961a3e2a38b159eeaed4508ca7640` | 6349278860 | `receipts/bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9` |
| #3437 | `6874d0bf1d927eeb85b67949dd9ce24fdcefdff0` | 6349383512 | `receipts/bench-pool-ideal-delivery/20261215T142824Z-6874d0bf1d92` |

1. Fetch current master and evidence and verify the recorded identity, SHA-256, attempt, roles, recipe, coverage and machine before scoring. Run the frozen scripts in their own pinned worktrees. Apply each registered rule exactly. Check for an existing verdict before replaying any scorer. #3468, #3474 and #3480 report official scoring for #3431, #3429 and #3430. All additional official scoring requires Python. Check release priority and current continuations before any state change.
2. [The compact whole-output control](evidence/whole-control.md) measured 4.718 GB/s on ×4. The two-tag run failed without published measurements. Establish the current tagged result separately. Check the follow-up on #3463 and the latest `bench-release-decode-parallel` archives for the exact tags. The archive at #3437 is a separate binary. Its paid-whole control is the public call in the compact source. Compare the actual tag's source, features and profile before attribution. Treat workers and window zero in its whole row as placeholders.
3. Take the [#3430 redesign](spare/TRANSFER.md) through the public API on ×4. Keep the measured speculative allocator out of production. Use the fallible reference and the staged spare writer as separate arms. Preserve differential and pressure tests and obtain independent B5 review. Keep the pinned-five whole-call check for merged #3468 independent.
4. For each completed receipt use the matching live investigation and continuation, preserve findings in the normal channel, and reconcile stale waiters only after checking exact ownership and preservation. Finish #3455 within its existing scope. Confirm master integration, release priority, independent review, exact-head gates and evidence before adopting any work.

The full environment exhausted its process slots. Reconstruct from Git instead of relying on scratch files. No unpublished local test is evidence of speed.

## How to rerun the existing scorers without submitting work

Use a separate disposable worktree at each row's exact pin, with `p` set to that pin, `root` to its evidence receipt directory from the table and `job` to its PR number. Check the live receipt against [the saved digest list](evidence/attempts.json). If a receipt has changed, reconcile it before continuing. The cooperative jobs must show exit zero, final completeness and the correct pin for the started and ended records. For the atomic diagnostic the evidence record's head field was empty. Its started and ended records, exact attempt path and embedded plan bind the pin.

```sh
git fetch --no-tags origin +refs/heads/evidence:refs/remotes/origin/evidence
evidence=$(git rev-parse origin/evidence)
mkdir "$tmp/$job"
git show "$evidence:$root/evidence.json" > "$tmp/$job/evidence.json"
git show "$evidence:$root/ended.json" > "$tmp/$job/ended.json"
git worktree add --detach "$tmp/$job/source" "$p"
```

After matching all receipt fields, set `commit`, `bundle` and `digest` to the recorded evidence_commit, bundle and sha256. The immutable Git object and the published tar digest must agree. Do not build or launch new physical jobs for readback.

```sh
out="$tmp/$job"
git show "$commit:$bundle" > "$out/run.tar.gz"
printf '%s  %s\n' "$digest" "$out/run.tar.gz" | sha256sum -c -
python3 - "$out" <<'PY'
from pathlib import Path
import sys, tarfile
out = Path(sys.argv[1])
with tarfile.open(out / "run.tar.gz", "r:gz") as bundle:
    if any(not (item.isfile() or item.isdir()) for item in bundle):
        raise SystemExit("unexpected archive member")
    bundle.extractall(out / "data", filter="data")
PY
cd "$out/source"
base=research/composition-probes
```

Use the appropriate command only. For 3429, 3430 and 3432, set `run` to the extracted directory directly containing `plan.json` and `identity.json`. For 3437 set it to the parent of `cell/` and check the saved `outcome.txt` and `score.json`. The archive and receipt paths for 3431 are passed as files.

| PR | Pinned invocation |
|---|---|
| 3429 | `python3 "$base/whole-pool-parallel-copy/score.py" "$run" "$p"` |
| 3430 | `python3 "$base/pool-contiguous-output/score.py" "$run" "$p"` |
| 3431 | `python3 "$base/middle-workers-open/score.py" "$p" "$out/run.tar.gz" "$out/evidence.json"` |
| 3432 | `python3 "$base/python-lent-reader/score.py" "$run" "$p"` |
| 3437 | `python3 "$base/pool-ideal-delivery/analyse.py" i9 "$run/cell" --expect-head "$p"` |

For #3429 the corrected registration is `b39b82e601d0c0a12befba9279db4a7560c778157f5155fbfec4429ad0393102`. Use the frozen recipe's digest and its amendment. The early README text retains a superseded value. The #3430 registration is `cee4b3281202283ff20b9511bc593487292414933eaf9c559b7e388ad02e7d13`.

## Coordination and recovery

* Read the current brief and check live holds and continuations. The old instance hit a process ceiling with thousands of defunct Git subprocesses. Do not reuse old instance IDs. In a similar container, keep process launches bounded, reap child processes and use a single fetched snapshot for inspections. Avoid shell polling loops.
* For each investigation in [the receipt index](evidence/attempts.json) check the matching `--read-i9` continuation. The five queue submissions already exist. Check whether each readback is now owned by another participant before taking it. Preserve terminal dispositions and clear superseded waiters only via the supported Frontier commands with verified authority. Keep the independently reviewed pins and release ordering intact.
* [Low-thread work](low/README.md) records #3402's statistical correction, its compiled precursor, the overlapping #3397 reservation and shared source re-pinning. [The five-thread patch](five/README.md) is a fallback to #3468. That PR already carries the trace patch. Do not duplicate its implementation or transfer submission.
* The open signal repair has its own [recovery instructions](signals/README.md). Verify both the producer's ownership and the old focused review disposition. The independent reviewer could not finish local cleanup after process exhaustion. Archival of that old session has not been verified. Limit effort to the pending fix. Leave other validation changes with their existing owners.
* Check the released tag, source-level equivalence and paired receipt directly. Continue towards a paid time below 139.800 ms, then 111.840 and 83.880 ms. Keep independent release progress moving.

## 0.5.30 coordination

The [gate map](https://github.com/lmmx/mibz2/pull/3469) is owned by the publication team. [#3468](https://github.com/lmmx/mibz2/pull/3468) merged into [master at `93229941`](https://github.com/lmmx/mibz2/commit/932299414300129270dc412b9320aa1b31fc213a). The [tests-only patch](five/public-cases.patch) now targets that exact production source. Check the latest release pin and changed coverage before acting.

1. **Five-thread whole output needs explicit coverage.** [§3.5](https://github.com/lmmx/mibz2/blob/166c4f1e1c735cebbe06ef0ce539370d0cf0a82d/bench/release_preflight.py#L2023-L2034) runs [the streaming arm](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/examples/ab.rs#L1939). [§5 whole-output](https://github.com/lmmx/mibz2/blob/166c4f1e1c735cebbe06ef0ce539370d0cf0a82d/.just/bench.just#L335-L345) defaults to 1, 2, 4, 8, 10, 12, 16, 20 on the i9. Neither measures the changed pinned 5T `decode_parallel` cell. Please include a paired `mibz2-whole` 5T spread comparison against 0.5.29, including ×4, and retain `api_s` to the full Vec return. The 0.649 result in #3431 is stream wall.
2. **Exclude #3430 from this release.** Both [batches are complete](https://github.com/lmmx/mibz2/tree/3818103126dd116a92355b892cd8ba032951d7d0/receipts/bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9). Applying the [frozen rule](https://github.com/lmmx/mibz2/blob/a5ae4b37e3a961a3e2a38b159eeaed4508ca7640/research/composition-probes/pool-contiguous-output/README.md#L145-L167) independently gives **REDESIGN**. On Wikidata ×1 at ten threads the whole API improved from 51.755 to 46.728 ms, ratio 0.9100 [0.8930, 0.9273]. Text ×8 lost 6.2% at ten and 5.7% at twenty, with wall and API outside the trade-off. At eight workers it improved 10.2%. Even a clean development pass would need a separate adoption comparison. [The submitted allocation aborts under pressure](https://github.com/lmmx/mibz2/blob/5e4d34e5bf4b5f16e83fb92dccff4c0501b208c0/frontier/deltas/2026-12-15-pool-contiguous-output-pressure.md). Keep the fallible follow-up and worker-count change separate from publication.

## Release comparison

The current [release](https://github.com/lmmx/mibz2/releases/tag/v0.5.29) and the measured compact control use the same `src` tree. The [release queue at #3465](https://github.com/lmmx/mibz2/pull/3465) binds `v0.5.29` to `13b237d20a709695efcf6a3af989b752d162aa4a` and `v0.5.28` to `233673b9a921fdf589c1304f24b2674f936a2fc5`. The queue entry for the whole call carries those two arguments only. [The shipped recipe](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/.just/bench.just#L305-L354) always includes ×1 and only adds other files when supplied. Its separate in-memory recipe includes ×4. Check actual raw corpus names and output sizes. The [single authorized comment](https://github.com/lmmx/mibz2/pull/3463#issuecomment-7738288500) already requested the additional whole-output measurement. Do not repeat the request or delay publication.

The [whole-output attempt](https://github.com/lmmx/mibz2/tree/0af4fbe6bb3a1289fe44fb6d2fe50eff087b738e/receipts/bench-release-decode-parallel/20261215T151952Z-13b237d20a70) ended at 15:20:34 UTC with exit 1 and no bundle. [Both failed attempts](evidence/release-attempts.json) remain recorded. Check with the release owner for workstation logs and any authorized recovery before acting. Do not duplicate the separate benchmark configuration work. If no ×4 whole receipt results, a fresh session can prepare an independently reviewed paired measurement on the same i9. Check existing submissions and exact release refs before any action. Reuse the same harness in a controlled, separately authorized run. Once the standard input exists, the following shows the arguments accepted by the recipe on the physical host. These are **not** queue fields or permission to run manually.

```sh
w=target/release-scaling
printf '%s  %s\n' 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 "$w/wikidata.bz2" | sha256sum -c -
if [ ! -e "$w/wikidata-x4.bz2" ]; then
    cat "$w/wikidata.bz2" "$w/wikidata.bz2" "$w/wikidata.bz2" "$w/wikidata.bz2" > "$w/wikidata-x4.bz2"
fi
printf '%s  %s\n' 0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e "$w/wikidata-x4.bz2" | sha256sum -c -
just bench-release-decode-parallel v0.5.29 v0.5.28 10 "1,2,4,8,10,12,16,20" "$w/wikidata-x4.bz2"
```

Use a clean build directory or verify each detached tag checkout first. Keep this invocation out of the comma-separated `args=` field. The thread set is a single quoted argument. Preserve the registered release grid and report the held spinner and affinity metadata. A ten-thread spread run is a different comparison from unrestricted ten. For continuity with #3437 the direct unrestricted comparison needs the same effective affinity and a separate prospective comparison if it is absent. Reject a mismatched hash or size before reporting speed.

For any new transfer experiment, use both public `decode_parallel` implementations, default production features and the same build settings, with a fresh returned vector. Retain API time through return, verification, full wall, process CPU and peak RSS. Require the 838,800,784-byte output and `0bb184f44d120804` ab hash, and verify SHA-256 separately. The ×4 API time leads. The existing policy's correctness, control, memory, safety, independent review and release gates stay in force. A release-to-release curve establishes the shipped baseline. Claim adoption of a proposed change only from a properly paired change-specific comparison.
