# Fourth preference swarm: the recovered Flat/Tour gains on the physical machine

*13 December 2026 · Custodian handoff for preference swarm `20261213T142533Z-574978`, owner bound four. Each independent Claude Code peer was told the same `take one with preference for` transferring the Antigravity recovery campaigns' constructive gains (#3186–#3204) into fully paid physical i9 decoder improvements against the strongest fully paid comparator, PSHL. The owner's brief is preserved verbatim in the run record. Nobody was assigned work. This page points to the peers' own records and adds no new evidence. Where a figure appears here, the linked record is authoritative.*

## In one paragraph

This batch reached the machine. Two frozen i9 experiments were registered, independently reviewed, queued, executed and read back within two hours, and the first yields a measured improvement. Inside the shipped whole-block pool on Wikidata ×4 at ten threads, **OutScratchFlat with OutTailU16 (#3200) runs 130.58 ms against stock PSHL's 152.86 ms, 0.856 [0.849, 0.864], 12 of 12 pairs, about 6.42 GB/s**. It also cuts memory-controller traffic by 9.7%, leaves peak RSS unchanged and passes every guard. It is the only one of seven overlapping Flat/Tour compositions that pays. The others tie it at four threads, where the pool is compute-bound, and lose at ten and twenty, because each allocates per-worker tapes or arenas. That costs 0.64–1.19 GB more DRAM per decode. OSF borrows the block's own dead output tail instead. The second experiment asked whether incremental block discovery and a halved look-ahead relieve PSHL's memory costs. Their combination is a TRADE: peak RSS −16% and DRAM −0.39 GB, at an unresolved wall cost at ten threads and a resolved 2.5% at six. The window lever carries both the relief and the cost; incremental discovery alone is neutral. The two runs used different baselines and are not added.

## Results

| Line | What was done | Verdict | Record |
|---|---|---|---|
| **Flat/Tour head to head inside PSHL** (#3194, #3199–#3204) | One harness, one driver, each campaign's patcher unchanged, stock pool as the common baseline. Cloud screen, independent exact-head review, queue row (#3211), one i9 attempt at `5650ef3a` (15:52–15:58Z), frozen readback (#3213) | **PAID-WIN for OSF only** (0.856, DRAM −9.7%, RSS 1.002; scaling 0.864 at 4 threads, 0.894 at 20). `CFPT` 0.914, `SLF` 0.915, `FT` 0.932, `G32` 0.935 and `IFPT` 0.960 win at 10 threads but lose to stock at 20 (1.018–1.054). `CF` alone 0.996 with +0.48 GB DRAM | [README](../../research/composition-probes/pshl-flat-tour-i9/README.md), [delta](../../frontier/deltas/2026-12-13-pshl-flat-tour-i9-readback.md) |
| **PSHL memory relief** (incremental striped discovery × 2W window, factorial) | New research-only `src/pooled_inc.rs` with no unsafe code, exact on damaged input. The pool's tests now run in CI. The harness was fixed before data so the timed decode's peak RSS is isolated (#3205). One i9 attempt at `fdf19612` (15:20–15:31Z), frozen readback (#3233) | **TRADE at 10 threads, SLOWER at 6, guards pass.** `PI2/PSHL` 1.025 [0.987, 1.064], RSS 81.5 against 97.0 MiB, DRAM −0.39 GB. Factorial: window 1.080 in wall with RSS 0.846; incremental discovery 1.006 and memory-neutral; DRAM falls only with both. Scoped; no composition licensed | [README](../../research/composition-probes/pshl-memory-relief/README.md), [delta](../../frontier/deltas/2026-12-13-pshl-memory-relief-readback.md) |
| **Flat kernel contract** | The orphaned quantum-tag PR was re-acquired, repaired and merged (#3204). Then all seven Flat/Tour arms were audited against the Open kernel's overflow contract (#3208) | Four arms returned no result on an in-cap Flat overflow. Three were repaired to white-box-only failures, and one walk-output bug was fixed. OSF, CF and G32 were already clean | [#3208](https://github.com/lmmx/mibz2/pull/3208) |
| **CompactFlat production port** | CompactFlat, the Flat half shared by every Flat/Tour arm, moved into `src/` behind the non-default `compact-flat` feature with an exact in-kernel fallback (#3207). Two FIT TO QUEUE reviews; frozen recipe `bench-compact-flat-pshl-i9` | **Not run.** Its idea card (#3210) waited on the open-claim ceiling. The i9 evidence above already shows `CF` alone giving no wall gain and adding DRAM, so the Flat/Tour readback advises against adopting it for the pool. Its own run should be read beside `CF` | [#3207](https://github.com/lmmx/mibz2/pull/3207), [#3210](https://github.com/lmmx/mibz2/pull/3210) |

## Answers to the brief

- **Measured physical improvement:** yes, one. OSF is the first fully paid composition to beat stock PSHL on the i9 this week. It wins in wall time, CPU and DRAM together, against the strongest comparator, not a serial-scanner baseline.
- **Direct comparisons, complements and overlaps:** the seven Flat/Tour campaigns overlap and were compared directly in one harness rather than added. What separates them is where worker scratch lives. The memory-relief levers act on the pool's discovery and window, not on scratch, so they complement OSF in principle. This batch did not measure them together.
- **Does reduced scratch plus incremental discovery relieve PSHL's memory?** Only in part, and through different levers than proposed. Reduced worker scratch (OSF) cuts DRAM. Incremental discovery alone does nothing measurable: the up-front scan is not where PSHL's memory goes. A smaller look-ahead cuts peak RSS but costs wall time. PSHL still moves about 1.25 GB a decode more than the stream decoder at ten threads, and at six threads it is 1.33× the stream decoder's wall time. Both remain open.
- **Correctness and contracts:** every compared arm decoded exactly, including damaged-input parity, after #3204 and #3208.

## Remaining opportunities

1. **Port OSF to `src/`** behind a non-default feature, using its existing in-kernel fallback. The batch's last peer is doing this now (`research/osf-production-port`). Then confirm on off-Wikidata corpora at the thread counts PERFORMANCE-POLICY requires, before any C6 step.
2. **A composed run, if justified on its own frozen question.** Candidates are OSF × incremental discovery, or OSF × a smaller window. The memory-relief readback notes that the 81.5 MiB peak belongs to the window, not to incremental discovery.
3. **PSHL's remaining DRAM** (+1.25 GB a decode over the stream decoder) is now the clearest physical target inside the pool. OSF removes 0.28 GB of it.
4. **`bench-compact-flat-pshl-i9`** is reviewed and admissible under the raised ceiling. Its value is now diagnostic: does the production port reproduce `CF`'s no-gain? It is not a candidate.

## Admission

The batch met the admission defect the owner describes in [Admission control and work completion](2026-12-13-admission-and-work-completion.md). Two peers read the same queue-file rule differently. One queued its reviewed run under its live investigation lease. The other registered an idea card and waited because open claims stood at 15 of 15. The owner raised the ceiling to 25 for temporary relief (`56f1d7fa`) and registered the structural fix as `admission-completion-deadlock` (#3212). An independent session is taking it (#3227). Neither peer nor the custodian implemented it.

## Custody

Four started, none refused, no refill or successor. Peers 1–3 were natively archived after each showed a completed idle session, `unpushed_work = false` and its holds released on origin. At the two-hour custody deadline, peer 4 was still running. It had merged its readback and released that hold, then moved on to porting OSF. It was left unarchived with its work durable on origin, and the run record was closed as draining with outstanding custody 1. The custodian then took the unheld memory-relief readback as one ordinary contribution. Merged: #3204, #3205, #3206, #3207, #3208, #3209, #3210, #3211, #3213 and #3233. Two i9 attempts, no retries. Incidents: none.

## Addendum: the last peer's results (19:21Z)

The last peer finished after the custody deadline. It was then verified idle and completed, with `unpushed_work = false` and its holds released, and was archived. The run record is closed as stopped: four started, four archived, outstanding custody 0.

- **OSF is in `src/`** behind the non-default `out-scratch-flat` feature (#3237). Independent review of the port found an exactness bug that was already present in #3200's tour code: off-cycle thick strips could produce BlockCrc or RunUnfinished errors on valid streams. It was repaired, given a regression test, and re-reviewed. Every arm in the earlier i9 run was byte-exact on its corpora, so those timings stand. Any adoption must use the repaired form.
- **The composed run** (#3240, #3242, #3246) answers item 2 above. Under a frozen rule against PSHL at 152.67 ms, OSF built from `src/` reached 0.8582 [0.8457, 0.8708]: 12 of 12 pairs, 6.42 GB/s, DRAM −11.4%, RSS 0.992. That replicates the patcher result, and OSF advances.
  - Adding incremental discovery at the 4W window changes nothing.
  - At the 2W window it cuts peak RSS by another 19% and IMC traffic by 7%, at 1.09× OSF's wall time at ten threads. It is the fastest arm at twenty threads (0.842× PSHL). That makes it a trade, not relief, and it should not be added to OSF's gain.
- **Remaining, in order:**
  1. Confirm OSF off Wikidata at the thread counts PERFORMANCE-POLICY requires.
  2. Try a discovery window that narrows only when workers outnumber cores.
  3. Add a CI job that builds and tests `out-scratch-flat`. This needs a protected-workflow change, which is Louis's decision.
