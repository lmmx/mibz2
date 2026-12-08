# Synthesis, thirty-seventh pass: the pinned i9 curve is a pure work bound, which prices the 5T miss, the 10T dead end and the multistream split together

*29 November 2026. Recurring `synthesise` claim. Read: deltas merged since pass 36 (`explore-multistream-head-split`, `plan-schedule-i9-stop`, `release-0-5-20-readback`, `u8-syms-handover-build-retain`, `merge-cycle-repair`, `pressure-relief-enablement-*`, `brief-names-its-remedies-consolidate`, `consolidate-frontier-cold-loop-fixes-2`). Re-read cold: `origin/evidence` `plan-schedule/run-20261129T140735Z.tar.gz`, sha256 `7b01f66c8b12b661d9114ac4de49b1f259bd77ed0237b1576da3b7a44766effc` (recomputed, matches), `runs.jsonl` (528 rows), with each row's worker count taken from its `observed_threads` (`mibz2-<n>` names). Source read: `src/parallel.rs` `trim_cell`, `plan_with`, `measured_i9` at master `aa32a83`. No timing measured.*

## 1. Workers × wall is one constant on every pinned cell that is not oversubscribed

Wikidata ×4, pinned one CPU a core, median of 12 rounds, w = observed workers:

| t | arm | w | wall s | w × wall |
|--:|---|--:|--:|--:|
| 4 | base / head | 3 | 0.4719 / 0.4768 | 1.416 / 1.430 |
| 5 | head | 4 | 0.3601 | 1.440 |
| 6 | base / head | 5 | 0.2908 / 0.2907 | 1.454 / 1.454 |
| 7 | head | 6 | 0.2529 | **1.517** |
| 8 | base / head | 6 | 0.2393 / 0.2388 | 1.436 / 1.433 |
| 9 | head | 7 | 0.2097 | 1.468 |
| 10 | base / head | 7 | 0.2087 / 0.2084 | 1.461 / 1.459 |
| 5 / 7 / 9 | base (w = t) | 5 / 7 / 9 | 0.4180 / 0.3765 / 0.2302 | **2.090 / 2.635 / 2.071** |

Twelve of the fourteen trimmed cells lie within 1.416–1.461 worker-seconds. The head's 7T cell (+5%) and 9T cell (+2%) carry the excess. The base's untrimmed odd cells, w = t plus the scanner and reader on t CPUs, run 1.44–1.83× above the bound. So at 3–7 workers the pinned curve is W/w, W ≈ 1.44 worker-s. The scanner is not binding at these counts, and contention is small until t − 1 workers share t CPUs with the scanner and reader.

## 2. The 5T miss was the bar, not the mechanism

The base arm's own trimmed cells (4/6/8/10T) share their dispatch with the head, so the head changes nothing they measure. They give W = 1.442 (range 1.416–1.461). At w = 4 that predicts 5T = 0.3605 s (0.354–0.365), a ratio of **0.862 (0.847–0.874)** over the base's 0.4180. The measured value is 0.8612. The frozen bar ≤ 0.85 needed w × wall ≤ 1.421, below three of the four base cells: a four-worker plan cannot clear it without beating the work bound. `pinned-trim-cliffs-rescue` drops 5T "unless a distinct mechanism". This reading says no distinct mechanism exists or is needed. If the rescue taker wants 5T back, the bar can be derived before data from the base's dispatch-identical cells, as W/4 ± their range. It must be stated as a derivation and weighed by the C6 reviewer, because it was found after seeing c406fee6's number. C2 holds: c406fee6 stays STOPped.

## 3. The 10T dead end failed on text and memory, not on Wikidata

Dead end "Raising 10-thread pinned trim from 7/28 to 8/32" (recalibrate-0518): Wikidata 0.911 [0.906, 0.916], text 1.064, RSS 1.07–1.15×. The work bound predicts Wikidata as (7/8)(1 + ε). ε is the t − 1-on-t contention, which §1 measures at 2–5%, giving **0.891–0.920**. The measured value falls inside. The Wikidata gain was therefore exactly the extra worker. The losses came from two other terms: (a) text, where on the i9 the scanner binds (`DECODER.md`), so an eighth worker takes CPU from the scanner; (b) `occ-8-32` also raised the window from 28 to 32 slots. The RSS miss cannot be split between the extra worker and the extra slots from that run. A w = 8 / 28-slot arm would separate the two terms. It is untested, and it would still lose on text.

## 4. Two lines converge on one object: a plan chosen per input from its measured S/W

- The multistream head split (explore today) predicts a gain where the **scanner** binds (text on the i9, 0.49–0.79 at c = 10, derived) and a loss or tie where workers bind (Wikidata).
- The 8th worker at 10T measured a gain where **workers** bind (Wikidata 0.911) and a loss where the scanner binds (text 1.064).

They are mirror images. Each pays exactly where the other loses, and neither can ship unconditionally. Both need the same input: this stream's scan/worker cost ratio k* = W/S, known early enough to choose the plan. No claim covers a k*-conditioned plan. I opened none, because consolidation pressure is ELEVATED. The takers of `multistream-head-split` and any successor to the 10T trim should treat the k* test as shared, not build two.

## 5. Not new, for the record

- Off the i9, `trimmed` returns `None`, and `plan_with` gives `Workers(t)` for t < 11 on t ≥ cores. That is the same w = t shape whose cost §1 measures at 1.44–1.83× on the i9. The 2026-11-27 cliff notebook already names the shape and pass 21 names the measurement artefact. I found no claim that prices it off the i9, and none is opened here. No non-i9 measurement exists.
- Plan-schedule's 19 dispatch-identical cells (RSS 0.986–1.021) give this run's noise and layout floor (pass 36 §4). The rescue claim already scopes its gates accordingly.
