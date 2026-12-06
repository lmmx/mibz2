# The goal-specification prompt, complete, with the 21:52 findings

6 December 2026, 22:07. This is the consolidated goal-specification prompt with the 21:52 findings folded in, as one self-contained text. At 21:52 Claude gave the findings only as an addendum, to be pasted after the earlier prompt. That made a full prompt a two-part copy on a phone, and a Pro chat received the addendum alone. Its answer was useful but did not do the goal specification.

**Owner rule (22:07):** "NEVER GIVE ME ONLY ADDENDUMS I NEVER WANT THIS TO HAPPEN AGAIN THE PRO CHATS ARE A FINITE RESOURCE!!!!!!!" Every prompt for a Pro chat is given as one complete, self-contained text in a single copy block, never as an addition to an earlier prompt or as a pointer to a file. This joins the standing rules: no length limits, no output-format instructions, and the questions are a floor, not a fence.

````text
You are starting with no context. Spend the first part of this work reading the sources themselves, in the public GitHub repository lmmx/mibz2. Record the commit SHA of master when you start, and cite every statement by path and SHA. Where my description below disagrees with a source, the source wins; say so.

The question is what would have to change across the whole decoder to reach its destination. I want that derived from the destination's definition and the measured machine. Do not derive it from any one line of research that came before.

One rule governs everything below. Before you call any construction, representation, cost model or benchmark new, search the repository for the operation it performs, not only for its name. Use `python3 frontier/tools/frontier.py evidence TERM`, the journals under docs/journal/, the atlas under frontier/atlas/ and frontier/dead-ends.tsv. Cite the closest prior attempt and say what has changed since it. This project has repeatedly re-derived its own earlier work under new names, and the most valuable thing you can do is not to.

THE DESTINATION AND THE MACHINE

The destination is defined in frontier/DECODER.md and frontier/CAPABILITIES.md: 10 GB/s of decoded output on the primary Wikidata workload on the i9-10900K, under the pinned measurement contract.

The latest reference cited in DECODER.md:
- v0.5.23 on Wikidata x4 (about 839 MB decoded), pinned 10 threads with 8 workers: 174.9 ms, 4.80 GB/s;
- scanner service about 140 ms, from a serial Huffman scanner;
- worker service divided by eight: 146.9 ms.

10 GB/s is about 83.9 ms, a log saving of about 0.73 from the reference. DECODER.md says that with unchanged stations the two terms would need roughly 40% and 43% reductions. It also says that changing the computation, its representation or its factorisation changes those demands.

The decoder is a coupled pipeline:
- a serial scanner S;
- an admission-controlled queue;
- parallel workers, each doing M + C + E + R;
- an in-order reader D.

The diagram and the hybrid model are in DECODER.md, and the measured-interaction protocol is in frontier/MODEL.md. The current model matrix (`python3 frontier/tools/frontier.py brief`, section "Decoder hybrid model", measured on the shipped parallel plan) gives:
- direct log savings for an ideal station: C 0.095, M 0.070, S 0.047, D 0.016;
- a joint C×S log saving of 0.452, with a strongly negative interaction.

Read first:
- DECODER.md in full, and MODEL.md;
- the receipts they cite: the zero-copy floor, the pooled scan, the warm paired oracle, the station-balance readbacks and the VM-to-i9 transfer ledger;
- docs/site/blog/2026-11-27-stages-built-to-fit-together.md;
- the Open code in src/open/: lanes.rs and its neighbours.

THE PRIOR FORMULATION

The project formulated this question before. Start from that formulation rather than repeat it.
- docs/journal/2026-11-24-algorithm-level/reports/2026-11-24-from-search-to-formulated-problem.md (24 November). Its main points:
  - It set the currency: addressed reads Q, dependent depth D, passes P and state S, with acquisition included.
  - It defined a breakthrough as fewer than one read per lone row.
  - It built twelve senses of "moving together", and none met that bar once every charge was counted.
  - Its four-arm oracle showed the serial Huffman scan masking emission's gain at 10 workers.
  - It found that the scanner does only the Huffman decode; MTF/RLE2, inversion and emission run in the workers.
  - It set mathematical targets T1–T6, in docs/journal/2026-11-24-algorithm-level/math-targets/.
- docs/journal/2026-11-20-carbon-depth-audit.md. An earlier cost model retrodicted 13 of 13 outcomes. The audit showed that this was a fit with hand-chosen constants, not a prediction, and that a fair blind test needs the model frozen first. It also priced Chiang-style list ranking.

Say what has changed since then that bears on those conclusions, whether the formulation still stands, and where it must be corrected.

THE EVIDENCE SO FAR (evidence, not a preferred direction)

- **The Rauzy–Veech lineage.** LF is an exchange of r intervals, the runs of L. Rauzy–Veech induction renormalises it by updating bands instead of following points.
  - Cells (docs/site/blog/2026-11-10-rauzy-veech-reconstruction.md, docs/journal/monodromy/2026-11-10-rauzy-veech.md) ran the induction to the end. It produced a straight-line program of the block with 1.81 r rules, the Lyndon SLP, and replaced the walk-based kernel of its time.
  - The shipped decoder, Open, keeps a set of rows and decodes by first return (docs/site/blog/2026-11-18-cutting-the-loop-open.md; see its "How this relates to Cells" passage). It splits the exchange by run width: wide strips go through the induction, and narrow runs are wired by the stable sort.
  - On the frozen block, 68.6% of runs are a single row long, though they hold 3.9% of the rows.
  - Later outcomes are recorded in docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md, results-2/README.md and the rauzy rows of frontier/dead-ends.tsv. The best induction order cuts Open's steps by 16.7%, a 1.41% ceiling on one-worker wall time. Expanding the grammar during emission was 1.08× slower than flat spelling.
  - One reading: Cells removed the walk but not the work, and Open brought the walk back where composing tiny bands cost more than following them. Test that reading; do not assume it.
- **Where Open's work lies.** On 116 held-out Wikidata blocks (104.4 MB), Open takes 13.53M edges. 62.7% of them fall in the 17% of bytes used once, at 2.09 bytes per visit, against 17.20 elsewhere (research/composition-probes/open-selective-contraction/RESULTS.md).
- **Derived-column construction.** Its i9 receipt is a valid STOP at 2.46–3.00× Open, construction and emission paid (research/permutation-constructor-probes/derived-column-wavefront-constructor/ and frontier/atlas/constructors/2026-12-06-derived-column-wavefront-constructor.md). The top-3-gram online constructors ended at 2.99–3.15× Open (frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md).
- **The assembly investigation.** docs/journal/2026-12-05-algebra-of-computational-structures/assembly.md, with its checkers in assembly-checks/. Their preparation script reconstructs and verifies all 431 corpus blocks from the bench data, so you can measure for yourself. That investigation:
  - found that Open's residual visits are not the context graph's choice points;
  - built exact two-byte transfers from the BWT runs alone. These displace 5.12M visits on paper but need 6.44M descriptors, and 75% of the once-used saving sits in descriptors covering a single row.

  Composing two translations is the same local move as a Rauzy–Veech step, but one pass of such compositions over a fixed kept set is not an induction. Establish whether Cells already does this work on the narrow runs, and if so, where it paid for it.
- **Context clocks, numeric rank charts and sparse synchronisation certificates** are recorded obstructions or withdrawn (the "Settled" list in docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md, and residual-first-reply.md there).
- **The four-lane walk.** It already takes free starting rows and keeps output in pieces (docs/site/blog/2026-11-27-stages-built-to-fit-together.md).

A one-row band has nothing to share in BWT row order. That is not an impossibility theorem. Sorting, or another coordinate system, might let those rows move together, but finding that order is work too. The open question is whether such a rearrangement can be paid for for less than Open pays to chase the rows, on the actual machine.

THE WORK

1. The anatomy. State exactly what each station computes and what it costs on the reference. Place every operation the mathematics has touched: Open's 13.53M visits; their construction (links, the kept set, inline words); run records; MTF; RLE1 and CRC; output movement. In particular:
   - In which station does the traversal live, and what share of worker service is it?
   - Which station produces the run records that the two-byte construction consumes?
   - If any proposal in the evidence would move work into the serial scanner, say so plainly.

2. The requirement. From the reference and the measured interactions, derive what must be true for 83.9 ms: which combinations of station reductions suffice, under stated assumptions about coupling. Answer directly: can any improvement confined to the traversal reach 10 GB/s? If not, what is the largest wall-time gain it could give even if it were free?

3. A price list that predicts.
   - Calibrate per-operation costs on the i9 from the existing receipts: a dependent load at the measured lane occupancy; a run record processed in a sequential sweep; a byte written; a Huffman symbol decoded; a sort pass over a block; and whatever else the anatomy needs. Give the uncertainty.
   - Before calibrating, choose at least one existing timing receipt, say which one and why, and hold it out. Predict it from the calibrated model, and report the prediction against the receipt before using it.
   - Then report retrodiction separately. Within its stated error it should reproduce:
     - the derived wavefront STOP;
     - the top-3-gram online constructors;
     - the forward wiring (2.7–3.0× faster than the XOR wiring);
     - Cells against the kernel it replaced, and Open against Cells;
     - the U10 instruction attribution;
     - the sampled-anchor lane occupancy.
   - A model that uses every result to set its prices has fitted them; it has not shown it can choose the next experiment. Where it cannot predict, say which single measurement is missing, and how a workstation recipe would obtain it.

4. The map. Place every mathematical lever we have on this model:
   - the derived BWT;
   - the Rauzy–Veech induction and its grammar;
   - Open's choice of kept set;
   - the two-byte transfers, both as a standalone directory and carried in Open's own per-row record;
   - a sort-based or other rearrangement of the narrow-run rows;
   - the assembly certificates;
   - the Φ-phrase identity;
   - choice points.

   For each, give the station and term it can move, its ceiling if acquisition were free, and its acquisition price from (3). Say which stations the mathematics can plausibly move and which it cannot touch.

5. The goal, specified. Write the problem the programme should actually solve as a precise statement:
   - the information each station receives;
   - the class of permitted computations;
   - the calibrated cost functional;
   - the target.

   Where it is true, Open, Cells, the derived BWT and the transfers should appear as feasible points of one family. The scanner should appear in it too. Then derive the subproblems this statement implies, ranked by ceiling and by how plausibly mathematics rather than tuning can reach them. Name the first one worth a frozen workstation registration, if any is.

Treat this as a floor, not a fence. If the anatomy shows that the real mathematical opportunity is somewhere none of us has been looking, follow it as far as it goes and make it the main event. It might be in the scanner's Huffman and MTF stream, in construction, in how blocks are parallelised, in a different coordinate system for the residual, or in the coupling itself. The standard of proof and the honesty of the accounting are the only things that do not bend: no credit for structure a station would have to discover by doing the work it replaces, and no wall-time claim the model has not earned.

Record the work in lmmx/mibz2 as docs/journal/2026-12-05-algebra-of-computational-structures/goal-specification.md, with any checkers beside it.

Three findings landed after this prompt was first written; treat them as live discrepancies, not settled facts:
- research/synthesis/open-residual-run-floor/README.md (#2595): hex GUIDs produce 31% of all Open visits from 4.7% of the bytes, and Open is near the run floor there. An earlier probe found GUID phase often readable but almost never a useful exact transfer, in the representation it tested. Neither result proves these bytes cannot be moved, placed or emitted more cheaply. Ask: are we paying to recover unpredictable bytes, or paying to discover where they go? Look for a representation that separates ordering from spelling differently, or prove what a proposed representation cannot forget.
- docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md (#2597): any contiguous row interval induces an ordinary BWT of its return words under uv<vu, and the retained input slice supplies their interleaving. A half-column cut leaves 4.49M of 13.53M visits at 13.34M strip visits to build.
- The same record recomputes the i9 ideal-parts receipt: 170.05 ms all real, 108.71 ms with ideal scanning and construction together. That is a measured oracle for that pipeline, not a bound. Do not treat the remaining 25 ms as a bill to split among stations. Ask which further change, paired with ideal scanning and construction, would actually close the gap to 83.9 ms, and what measurement would distinguish the strongest candidates.
````
