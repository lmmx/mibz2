# Thirty-ninth synthesis pass (29 November 2026)

Read since pass 38 (#1634, master `afd75be4`): deltas `2026-11-29-release-0-5-20-published.md` and `2026-11-29-segmented-scratch-rss-trim.md`, the gate-3 note `2026-11-29-segmented-scratch-gate3.md`, its premise `2026-11-28-segmented-scratch-rss-dissection.md`, and the two bundles archived since: `release-scaling/run-20261129T173502Z` (origin/evidence `1bca6b46`, sha256 `6f0b2a409dcf…c9787`) and `crossover/run-20261129T174602Z` (`378827fc`, sha256 `dd7a770bd1f6…83827`). Both digests were recomputed from the tarballs and match their sidecars. Master at writing: `8904c6a9`.

## 1. One missing file sits under four sensing mechanisms

The workstation delivered v0.5.20's release-scaling run at 17:35 (console: "bench-release-scaling: v0.5.20 against v0.5.19", i9-10900K, 10 rounds, wikidata 1–20T, every arm byte-identical). Forty minutes later `brief` still says:

- Release due: "bench-release-scaling pinned at 6fe898c9 awaiting i9 bundle";
- Sensed first priority, not takeable: "await-evidence:bench-release-scaling:6fe898c9 … external; the workstation owes this exact-pin bundle";
- Workstation pressure: "replenished (1 runnable ready entry(ies) without archived evidence: bench-release-scaling)".

The cause is that `_bundle_inspect` (`frontier/tools/frontier.py`) learns a bundle's pin only from `commit.txt`/`commits.txt` or `provenance.json` inside the tarball, and `bench-release-scaling` (`.just/bench.just:231-293`) writes neither. (The crossover bundle has `commit.txt` = `6fe898c91b84…`.) There is no fallback, so no release-scaling bundle can ever match, for any release. The same omission already appears three times in the record:

- v0.5.19's `bench-release-scaling` at `d7f1e388`, "whose bundle names its commit differently" (`2026-11-29-ready-tag-inventory.md`);
- the ten `bench-astra-e-*` / `bench-scalar-vs-open` entries of 19 November, whose bundles "do not record their tagged commits": the reason `RECENT_QUEUE_TAIL = 3` exists (queue-sensor-tail-window's card);
- the same ten pins are #1540's "10 queued pins with no exact-pin bundle" that would hold pulse generation 1.

So the release-completion card, the workstation ledger, the queue sensor's tail bound and the pulse barrier rest on one missing provenance file. Each mechanism then works around the gap in its own way: a tail bound, manual readback, a fail-closed barrier. The remedy is in the recipe, not in four sensors: write `commit.txt`, or have `bench/bundle.sh` add it when absent. Opened `bundle-pin-provenance` (idea, P1). For v0.5.20 itself the release holder's readback and dequeue clear the entry; nothing here duplicates that readback (I did not score the bundle).

## 2. The segmented arena's gate-3 miss: the denominator moved with the machine

The gate-3 note says the ~3 MiB saving fell short of the ratio bars because "the control has shrunk under it" (text/1W 23.32 → 17.87 MiB). The only `src/` change between the prototype's base `b4135e21` and the gate's `aa32a836` is #1343 (the scanner). Rebuilt here (4-vCPU Xeon, glibc 2.39, THP `madvise`; `ab run`, n=5, fresh processes):

| cell | b4135e21 | aa32a836 | gate 3 ctrl | dissection ctrl |
|---|--:|--:|--:|--:|
| text/1W | 17.95 | 17.64 | 17.87 | 23.32 |
| onebyte/1W | 29.68 | 29.45 | 29.53 | 50.14 |
| runs/1W | 19.43 | 19.15 | 19.25 | 29.63 |
| records/1W | 23.36 | 23.16 | 23.32 | 22.73 |
| random/1W | 23.20 | 23.08 | 23.17 | 22.53 |

(Median MiB of `ru_maxrss`.) The code did not shrink the control; the dissection's machine had a larger one. One candidate cause is the heap's huge-page policy. One child each: `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` takes text/1W to 23.23 MiB, almost exactly the dissection's figure, but records goes to 25.37 and onebyte to 31.62, so it accounts for part of the gap only. `MALLOC_MMAP_THRESHOLD_=131072` changes nothing (≤0.3 MiB). No `ab` bundle records THP (`bench/fingerprint.py` and `bench/thermal.py` do).

The two failing 1W cells kept their controls; it was their saving that shrank, -2.78 vs -3.40 MiB (records) and -2.60 vs -3.21 (random). Both rescue rules on the card inherit the problem. Under (a), ratio bars set on one machine's denominator are judged on another's. Under (b), the absolute saving moves by ~20% between machines. A rescue registration should name the gate machine and record THP and malloc settings, or go straight to the i9, the adoption machine. A dated correction now sits in the claim's question; gate 3's verdict stands (C2).

This rhymes with pass 38's point 3, where RSS bars on dispatch-identical cells sit inside the control's own spread. RSS ratio bars at ±2–12% depend on allocator and kernel policy the bundles don't record.

## Not done

No bundle was scored and no verdict reopened. The THP attribution rests on one child per setting; the onebyte/runs gap (20 MiB, 10 MiB) remains unexplained.
