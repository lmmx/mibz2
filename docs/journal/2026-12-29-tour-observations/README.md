# What has happened by the time the tour switches?

**ChatGPT Astra chat · Tuesday 29 December 2026 · London**

[Mathematical investigation](investigation.md) · [Executable laws](laws.py) · [Finite checks](laws.txt) · [Wikidata replay](evidence.py) · [Recorded results](evidence.txt)

**Yes, the two summaries can be derived from the same computation.** What matters is where you stop observing it. The five effects answer whether a later demand can find the old links destroyed. The page summary answers when the reserved space runs out. If a decision transfers control partway through the page, the next routine may need to know what has already happened at that particular point.

## A small example from the real tours

Here are six word lengths from each of two Wikidata blocks.

| Block | Word lengths in bytes | Long-word traffic before the switch |
|---|---|---:|
| 19 | 7, 13, 48, 1, 21, 3 | 8 bytes |
| 56 | 1, 19, 48, 1, 15, 9 | 80 bytes |

Give both fragments the same 0–19 bytes of spare room. Each switches at the third word. Each has the same page summary, the same effect on old links during direct spelling, and 208 bytes of long-word traffic over all six words.

In block 56 the 19-byte word has already been handled. In block 19 the 21-byte word comes later. Both have looked up the 48-byte word, and its copy is still pending. That explains the tenfold difference at the handoff. The fragments are real. The common starting room is a controlled comparison.

The reusable trick is to attach the work already performed to each record high that can trigger a switch. If we know the starting room, just accumulate the work until the check fires. There is no need to build an array of every possible answer.

## Where this matters for correctness

Imagine saving the part of the link table that a packed evacuation will overwrite so that a retry can restore it. Using the plain count to size that backup for a settled walk would provide 1,064 surplus bytes in aggregate. **On block 165 it would leave 506 bytes unrestored.** The link effect is the same on every block. The required extent depends on which guard fired.

This is a test of a proposed fallback. Today's settled implementation retains runs for recovery and makes no such backup.

## Where this matters for pricing

The replay reproduced both the EVAC and LONG recorder totals on all 233 blocks, including loads, stores and bytes separately. It also exposed two ways to miscount work.

- Treating the packed suffix as one copy loses 3,094 store records. The recorder starts a fresh group at each page fragment.
- The cost map has 341 fewer long visits than the full walk. Its instrumentation misses one nested tail loop. Counting visits to that site explains the discrepancy exactly on all 233 blocks.

The second finding merits a check of the feature definition before the next calibration. Changing the count under an existing fitted coefficient could introduce a new error. This work makes no timing claim.

## What I would change first

1. Have the performance interface carry the counting policy, covered sites, unit and input identity. Distinguish all long visits from visits reached by the current probes.
2. Use one first-unread position to calculate both the storage that is overwritten and the copy work. Keep page cuts where the recorder uses them.
3. Keep the recovery obligation attached to the exit that can invoke it. Add a work split at the switch only for models that price the phases separately.

For the existing direct speller, links stay intact until evacuation. Tracking a link effect at every word would duplicate a fact we already know. For an agent proposing a new order of writes or a new retry, the burden is to state what the receiving continuation can still inspect.

The [law checks](investigation.md#5-choice-feasibility-and-gordons-laws) explain why this distinction matters. The five effects obey Gordon’s laws. The page summaries admit a lawful join for earliest possible crossing among equal-grade alternatives. A shortcut that routes every alternative through the earliest exit while retaining the maximum work can undercount even on a two-way branch. Preserving feasible outcomes resolves that problem.

No production changes, new language, physical benchmarks or fitted prices.

## Follow-up on calibration

[Should 341 missing visits change our prices?](../2026-12-29-count-calibration/README.md) traces the affected consumers, reproduces the archived timing fits and compares frozen and refitted predictions on held-out blocks. It also checks the page-fragment store count against the original distillate prediction.
