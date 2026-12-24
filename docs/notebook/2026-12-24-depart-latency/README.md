# Why `swarm.py depart` took minutes, and what it costs now

*Claim `depart-latency`. A departure that origin can already confirm now takes about half a second on this repository's 6,277 branch tips. The process per branch was the smaller part of the delay.*

Two incidents from the 24 December Huffman swarms (`2026-12-24T091752Z-08caa6`, `2026-12-24T092700Z-c03fcc`) report `depart` taking from four to over eight minutes, or not finishing in 500 s. Both saw it running `git cat-file -e` once per live branch and suspected that. Neither had profiled it.

## Measured

A 4-core cloud VM, git 2.43.0, 24 December 2026, about 6,280 distinct branch tips on origin. "Old" is `swarm.py` at a0aa61fb. `profile.py` here splits the time by git subcommand. One run each unless stated.

| clone | state | old | new |
|---|---|---:|---:|
| full, most branches never fetched | all work on origin | 247.5 s (fetch 231.7, `cat-file` 14.3) | 0.45 s (see note) |
| full, branches already fetched | all work on origin | 18.2 s, 16.8 s | 0.51, 0.46, 0.48 s |
| full, branches already fetched | one unpushed commit | 16.3 s | 1.4 s |
| blob-filtered, `master` only | all work on origin | about an hour (extrapolated) | 0.61 s |
| blob-filtered, `master` only | one unpushed commit | about an hour (extrapolated) | 9.0 s |

Note: the old run used a copy of this session's checkout, taken while its first full fetch was still running. The new run used a fresh `--depth 50` clone with the same refspec, so the two rows are the same situation and not the same clone.

Three separate costs were behind the one symptom:

1. **The opening fetch.** `depart` always fetched every branch first. In a clone that never had, that is 3 GB. A caller that stops it at 120 s loses the whole download, so its next try starts from nothing.
2. **One fetch per branch.** In a partial clone, reading an absent commit makes git fetch it. `cat-file -e` did that for 6,076 absent tips, one at a time: 78 took 45 s and 25 s of CPU. This is the custodian's clone in `c03fcc`. Fetching all 6,076 in one request takes 10.8 s.
3. **One process per branch.** 2.3 ms each when the commit is present, so 14 to 15 s. With 300 extra packs it was 5.5 ms.

The incident reports do not say whether the other checkouts were partial or how much they had fetched, so which cost each one paid is not known. The five minutes of CPU in `08caa6` is 47 ms a branch, which the third cost alone did not reach here.

## What changed

`depart` lists origin's live branches and asks, in one `rev-list`, which of those commits are already in the clone. A second `rev-list` walks from every local tip at once and lists what none of them reaches. If it lists nothing, every tip is on a branch that origin has now, and no fetch could change that. Otherwise it fetches, lists again and asks again. A partial clone then asks for all absent tips in one request.

- **Unchanged:** the evidence (reachable from a branch origin lists at that moment, never a tracking ref), commit counts, `--prune` conditions and output lines. Whatever is unreadable or unlisted still exits 1. The per-ref check is kept in the tests as an oracle and agrees on random histories with merges and unrelated roots.
- **Changed on purpose:** if origin can be listed but not fetched, work already confirmed by the listing now passes. It used to be `UNKNOWN`. Anything unsettled is still `UNKNOWN`.
- **Moved:** retiring a peer reads evidence from tracking refs that `depart` used to refresh. That path now does its own fetch, and refuses if it fails.
- **Not batched:** `--prune` still deletes one branch per process. `update-ref --stdin` is one transaction, so one branch that moved would keep all the others.
- **Holds:** `depart` never read them. Retirement checks them separately, and that code is untouched.

## Still slow

A full clone that has never fetched the branches, and has work that isn't on origin, still pays for the whole fetch: about four minutes here. A session that ran `frontier.py brief` has normally paid it already.
