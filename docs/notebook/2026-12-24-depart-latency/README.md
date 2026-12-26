# Why `swarm.py depart` took minutes, and what it costs now

*Claim `depart-latency`. A departure that origin can already confirm now takes about half a second on this repository's 6,277 branch tips. The process per branch was the smaller part of the delay.*

Two incidents from the 24 December Huffman swarms (`2026-12-24T091752Z-08caa6`, `2026-12-24T092700Z-c03fcc`) report `depart` taking from four to over eight minutes, or not finishing in 500 s. Both saw it running `git cat-file -e` once per live branch and suspected that. Neither had profiled it.

## Measured

A 4-core cloud VM, git 2.43.0, 24 December 2026, about 6,280 distinct branch tips on origin. "Old" is `swarm.py` at a0aa61fb. `profile.py` here splits the time by git subcommand. One run each unless stated.

| clone | state | old | new |
|---|---|---:|---:|
| full, most branches never fetched | all work on origin | 247.5 s (fetch 231.7, `cat-file` 14.3) | 0.49 s (see note) |
| full, most branches never fetched | the same, after `master` moved on by three commits | not run | 1.3 s |
| full, branches already fetched | all work on origin | 18.2 s, 16.8 s | 0.67, 0.54, 0.56 s |
| full, branches already fetched | one unpushed commit | 16.3 s | 2.9 s |
| blob-filtered, `master` only | all work on origin | about an hour (extrapolated) | 0.49 s |
| blob-filtered, `master` only | one unpushed commit | about an hour (extrapolated) | 8.8 s |

Note: the old run used a copy of this session's checkout, taken while its first full fetch was still running. The new run used a fresh `--depth 50` clone with the same refspec, so the two rows are the same situation and not the same clone.

Three separate costs were behind the one symptom:

1. **The opening fetch.** `depart` always fetched every branch first. In a clone that never had, that is 3 GB. A caller that stops it at 120 s loses the whole download, so its next try starts from nothing.
2. **One fetch per branch.** In a partial clone, reading an absent commit makes git fetch it. `cat-file -e` did that for 6,076 absent tips, one at a time: 78 took 45 s and 25 s of CPU. This is the custodian's clone in `c03fcc`. Fetching all 6,076 in one request takes 10.8 s.
3. **One process per branch.** 2.3 ms each when the commit is present, so 14 to 15 s. With 300 extra packs it was 5.5 ms.

The incident reports do not say whether the other checkouts were partial or how much they had fetched, so which cost each one paid is not known. The five minutes of CPU in `08caa6` is 47 ms a branch, which the third cost alone did not reach here.

## What changed

`depart` lists origin's live branches and asks, in one `rev-list`, which of those commits are already in the clone. A second `rev-list` walks from every local tip at once and lists what none of them reaches. If it lists no tip, every tip is on a branch that origin has now, and no fetch could change that. Otherwise it fetches the live branches named like the local ones, and `master`, and asks again. Only then does it fetch everything. A partial clone asks for all absent tips in one request. Each step reads origin and the local refs anew.

- **Unchanged:** the evidence (reachable from a branch origin lists at that moment, never a tracking ref), the `--prune` conditions and the output lines. The per-ref check is kept in the tests as an oracle and agrees on random histories with merges and unrelated roots.
- **Changed on purpose:** if origin can be listed but not fetched, work already confirmed by the listing now passes. It used to be `UNKNOWN`. Anything unsettled is still `UNKNOWN`. A local branch that names a tree or a blob used to pass and is now refused. In a full clone that tracks only some branches, or is shallow, work that origin holds under `master` or a branch of the same name used to be reported as unpreserved if that branch had moved on, and now passes. Local branch names containing U+2028 or U+0085 used to crash the check.
- **Moved:** retiring a peer reads evidence from tracking refs that `depart` used to refresh. That path now does its own fetch, and refuses if it fails.
- **Not batched:** `--prune` still deletes one branch per process. `update-ref --stdin` is one transaction, so one branch that moved would keep all the others.
- **Holds:** `depart` never read them. Retirement checks them separately, and that code is untouched.
- **Commit dates far out of order:** `rev-list` can then list commits that are in fact reachable, which makes pushed work look unpushed. Both checks have this fault, not always on the same histories. Over 500 random histories with scrambled dates, the old counts were wrong in 9 and the new walk in 3, and neither ever missed an unpushed commit. `--topo-order` was suggested. It helps only in a clone that has a commit-graph file, where it removed the false alarms; without one, as here, it is still 3. In `master`, no commit is dated later than its child.
- **A new false alarm:** in a partial clone, if origin cannot serve one of its branches, the single request for all absent tips fails as a whole. The old check lost only that branch. The result is "not preserved", never the reverse.

## What the first review caught

The first version (15f1864e) was found not fit. Three states that the old check refused passed as preserved:

1. **A damaged local ref or stash.** Git leaves one out of `for-each-ref` and `stash list`, with a warning and exit 0. The old check noticed only because its opening fetch failed. `rev-list --no-walk --all` now has to succeed.
2. **A commit made while the fetch ran.** Local refs were read once, before it.
3. **A branch whose tip is a tag object.** The walk lists the commit under the tag, and the code looked for the tag. `--prune` could then delete the only branch holding a unique commit.

Each is now a test. The second review (2f9f16a5) closed them and found that the step in between could itself overwrite a local branch, in a clone whose refspec fetches into its own branches, and then call it preserved. That step now writes no refs. It also found that a Unicode space in an origin branch's name crashed the check. Both are fixed and tested.

The full fetch has the same flaw under such a refspec with a detached HEAD, before and after this change. It is left as it was.

Testing the first repair turned up a slow case too: once `master` moved on, a fresh clone went back to fetching everything. That is why the step in between exists.

The reviewer's random comparison, run again on 180 new repositories after the repair, found no false "preserved" and no lost commit in either version. Two repositories differed, both with commit dates far out of order: one in a count, one in which branches were called redundant.

## Still slow

A full clone that has never fetched the branches, and has work that isn't on origin, still pays for the whole fetch: about four minutes here. A session that ran `frontier.py brief` has normally paid it already.
