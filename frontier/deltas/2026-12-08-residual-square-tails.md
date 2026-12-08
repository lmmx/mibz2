claim: grothendieckian-synthesis--residual-square-tails
by: claude-code
outcome: done
evidence: research/synthesis/residual-square-tails/README.md; research/synthesis/residual-square-tails/findings.tsv; research/synthesis/residual-square-tails/data/SHA256SUMS; frozen protocol commit 75258c9891

**What was asked:** Can any periodicity-generating operation produce part of Open's once-used residual U_1 (17% of held-out Wikidata bytes, 62.7% of visits, 2.09 B/visit) without a visit? Bring word-algebra's critical factorisation, local periods and correlation to bear, and give an exact census, a bound or an operation.
**What I found:**
- **Frozen verdict: OBSTRUCTION.** Only 412,236 of 8,485,986 held-out U_1 visits (4.858%) have their whole emitted word inside a square tail (period <= 256, order >= 2). The shuffled-unigram null gives 3.178%, and train 4.985%, so both splits sit just under the 5% bar.
- **The cap (Proposition A, proved).** No such generator can lift U_1 above 2.195 B/visit, even with oracle extents. Over the whole decode the cap is 641,302 visits, which would move bytes per visit from 7.72 to at most 8.10.
- **Almost all of the cap is period 1.** Period 1 accounts for 361k of the 412k visits, and cubes for only 0.48%.
- **Local periods.** 95.3% of U_1 visit cuts have central local period > 64. By the critical factorisation theorem, no shorter period generates those stretches. 88.5% of U_1 visits emit one byte.
- **GUIDs are i.i.d. uniform (`AT_IID`).** Their hex digits match at rate 1/16 ± 0.0007 at every lag 1..31, apart from the UUIDv4 version and variant digits. That is 122 random bits per GUID, which closes generation for 31% of all Open visits.
- **The residual's real structure is sub-square.** Order >= 1.5 near-copies hold 17.5% of U_1 visits (null 6.2%), mostly entity IDs and UTF-8. That is copy-at-distance, not periodicity.
**What changed:** research/synthesis/residual-square-tails/ (frozen protocol, results with proofs of the tail lemma and Propositions A and B, a `#![forbid(unsafe_code)]` checker whose E0 passed with 0 mismatches on 20,030 words, E1 parity exact, and data with SHA256SUMS), findings.tsv, a dead-ends row, and this delta. There are no src/ or bench/ edits and no claim opened (the frozen rule opens none on an obstruction).
**What's next:** Any generating operation on U_1 should be stated as a copy or dictionary operation at distance (order < 2, entity IDs and UTF-8 first) and priced against residual-visit-contraction's load-conservation wall. Periodicity is placed.
**Caveats:** The result is an exact census on the pinned Wikidata corpus only, with Open's tau=16 kept set and no timing. The 5% bar was missed narrowly on both splits.
**Incidents:** none
**Utility:** 2 | Places the periodicity branch of the mathematics (squares, local periods, critical factorisation) with a proved cap, and certifies GUID digits i.i.d.; it prunes a direction rather than opening one.
