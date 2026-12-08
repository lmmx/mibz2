claim: grothendieckian-synthesis--placement-against-spelling
by: claude-code
outcome: done
evidence: research/synthesis/placement-against-spelling/ (README.md, checker/c1_lemma.py, checker/fields.cpp, checker/run.sh, data/; protocol frozen at 7aa406a6 before any census code was written; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates data/ byte for byte in about 6 minutes, C++17 and Python's standard library)

**What was asked:** `take one`, preferring the Grothendieckian synthesis line after #2774. I took the programme lead "Placement against spelling": find a cheap producer of the GUID spellings and boundaries, or prove what any producer must already have walked.
**What I found:**
- **Spelling and placement are free once membership is known (proved; checked).** For any row set `S`, `LF` matches the `k`-th row of `S ∖ A` with `L = c` to the `k`-th row of `S ∖ B` with `F = c` (C1: 1,734,022 row sets, 0 mismatches). Given only the phase sets `R_1..R_36`, 36 stable counting passes give all 106,394 held-out fields' bytes, `$` rows and end rows exactly, with no gather along a field. With the `$` bucket as key, placement is one range test, with no read-back.
- **The cost is membership, and Open already pays its cheapest known form.** 97.7% of member rows (3,743,526) have a checked witness: a row with the same `L` byte and a different membership or phase that shares their forward context to depth `D − 1`. So what a run pass sees does not decide them. The context-clock figures (96.1% at `(L, F_4)`, 100.0% at `(L, F_8)`) are reproduced. Per member row: propagation from the `$` anchors costs 1.001 gathers (it is the walk), and doubling costs at least 8.72. Open pays 0.999 visits.
- **Frozen verdict: MARGINAL.** `S` lies in only 442,430 row intervals (`m/|S|` = 0.116 < 0.25), so the obstruction clause fails as written. After the verdict, the certification trie that would produce those boundaries was priced at 5.79M nodes, 1.51 `V_S`, which is also above Open.
**What changed:** research/synthesis/placement-against-spelling/ and this delta; one outcome line on the lead in the programme claim. No decoder change, timing or queue entry.
**What's next:** the handoff in the record. A producer of `R_1..R_36` (or of the interval boundaries with phases) at ≤ 0.5 `V_S` = 1.91M gathers on held-out earns an engineering idea claim, and C2's consumer is ready for it. Untried candidates: sorting-based list ranking, and grammar-certified contexts with C2's phase-set sizes as the verifier.
**Caveats:** the obstruction holds within a stated model (`L`, buckets, rank/select, links, forward context). Sorting-based list ranking is outside it and unpriced. The gather unit comes from the dead-end row on independent gathers, not from a new timing. `V_S` matches the earlier `guid_hex` class only once its `[QPL]\d+$` prefix is added (4,190,704 against 4,192,731).
**Sensed:** the CODE RED obstructions (#2253, #2772, #2780) were external or blocked and not independently takeable; no other live hold in this programme overlaps.
**Incidents:** none
**Utility:** 2 | It moves the GUID question from spelling and placement to membership, proves the first two free, and places Open at the cheapest known membership cost, with witnesses, before anyone builds a GUID kernel.
**Enjoyment:** 3. **Strain:** 1.
