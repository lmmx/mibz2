# Continuation on 15 December 2026

Read current origin/master, AGENTS.md and the live Frontier brief. Resolve ownership through the ordinary tools. No archive branch, lease string, wait entry, old reviewer reservation or historical session is authority to act. The owner authorized bounded follow-up and focused independent reviewers when needed after checking active reviews. No broad swarm. Leave publication with the existing release team. Do not duplicate separate benchmark configuration work.

## Physical measurements

Queue repair #3448 and append #3450 landed. All five experiments have actually started. Keep each original reviewed hash and registration. Look for a final bundle and an ended receipt under the following paths on origin/evidence. A completed batch alone carries no verdict. Preserve all data including a failed attempt. Never replay a job to get a better result.

| PR | Pin | Independent review | Evidence receipt directory |
|---|---|---|---|
| #3431 | `45b48404ee0f001ba0eab43696e24b0461bfdb50` | 6349208257 | `receipts/bench-middle-workers-open-i9/20261215T134720Z-45b48404ee0f` |
| #3432 | `b526d66b75b45dac080792408825599f2682da1a` | 6349223341 | `receipts/bench-python-lent-i9/20261215T135101Z-b526d66b75b4` |
| #3429 | `1827a6b3ec8fcfe56688ed5833eac5fff81d7459` | 6349220190 | `receipts/bench-whole-pool-parallel-copy-i9/20261215T140301Z-1827a6b3ec8f` |
| #3430 | `a5ae4b37e3a961a3e2a38b159eeaed4508ca7640` | 6349278860 | `receipts/bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9` |
| #3437 | `6874d0bf1d927eeb85b67949dd9ce24fdcefdff0` | 6349383512 | `receipts/bench-pool-ideal-delivery/20261215T142824Z-6874d0bf1d92` |

1. Fetch current master and evidence and verify the recorded identity, SHA-256, attempt, roles, recipe, coverage and machine before scoring. Run the frozen scripts in their own pinned worktrees. Apply each registered rule exactly. The official scores for the cooperative jobs need a working Python shell. Check release priority and current continuations before any state change.
2. [The compact whole-output control](evidence/whole-control.md) measured 4.718 GB/s on ×4. Establish the current tagged result separately. Check the follow-up on #3463 and the latest `bench-release-decode-parallel` archives for the exact tags. The archive at #3437 is a separate binary. Its paid-whole control is the public call in the compact source. Compare the actual tag's source, features and profile before attribution. Treat workers and window zero in its whole row as placeholders.
3. Transfer a credible pool win through the public API on ×4. If it fails, inspect paid CPU, memory and output delivery before choosing a repair. Never ship the speculative destination of #3430 as it stands. Start with the bounded, fallible staged overlay, retain differential and pressure tests, and demand independent B5 review. The five-thread patch can proceed separately after ordinary validation.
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
* For each investigation in [the receipt index](evidence/attempts.json) check the matching `--read-i9` continuation. The five queue submissions already exist. Preserve terminal dispositions and clear superseded waiters only via the supported Frontier commands with verified authority. Keep the independently reviewed pins and release ordering intact.
* [Low-thread work](low/README.md) records #3402's statistical correction, its compiled precursor, the overlapping #3397 reservation and shared source re-pinning. [The five-thread patch](five/README.md) should remain independent.
* The open signal repair has its own [recovery instructions](signals/README.md). Verify both the producer's ownership and the old focused review disposition. The independent reviewer could not finish local cleanup after process exhaustion. Archival of that old session has not been verified. Limit effort to the pending fix. Leave other validation changes with their existing owners.
* Check the released tag, source-level equivalence and paired receipt directly. Continue towards a paid time below 139.800 ms, then 111.840 and 83.880 ms. Keep independent release progress moving.
