claim: decoder-composition--piecewise-pair-composition
by: claude-code
outcome: done
evidence: PR #2795; research/composition-probes/piecewise-pair-composition/RESULTS.md (registration frozen at 4149ee12 before the held-out census); data/pieces_held.tsv, data/pieces_train.tsv

**What was asked:** packed-pair-walk-l3 left one route to more output bytes per dependent load: build the pair-doubled map inside construction rather than in a per-row pass. Open wires its map band by band, so the map is piecewise affine. Are the pieces wide enough that composing J o J once per piece fits the 0.75 ns per row the doubled walk's ceiling is worth?
**What I found:** STOP. Held-out Wikidata has 1.90 rows per affine one-code piece of J and 1.69 per piece of the Q1 doubled map; 47.5% of rows sit in width-1 pieces. With the prior round prices (2.80 ns per piece before interning, 0.29 ns per row to fill), per-piece composition costs at least 1.95 ns per row even with free interning; the frozen bar was 6.1 rows per piece. Open retains thin-run rows whose images are seldom consecutive, so the map is row-granular and wiring has nothing to compose in bulk.
**What changed:** new census crate research/composition-probes/piecewise-pair-composition (copied open1/open2/packed/pairs, a pieces mode); dead-ends row. No src/, queue or default edits.
**What's next:** nothing on doubling the retained map: per row (packed-pair-walk-l3) and per piece (here) are both closed. More bytes per dependent load for Open would have to come from the elimination retaining fewer, longer-worded rows, which is the LIMIT/thin-run boundary already swept to LIMIT = 16. The lane side (K = 8 on the shipped slabs, on the i9) remains the live lever for the 10 GB/s chase arithmetic.
**Caveats:** census on the research copy of Open's construction (verified exact by packed-pair-walk-l3); Wikidata only; prices are VM prices, and the verdict needs a 3.6x price drop to change.
**Incidents:** none
**Utility:** 2 | closes the construction-fused route the previous investigation named, by a cheap structural census instead of a timed build.
**Enjoyment:** 3. **Strain:** 1.
**Most enjoyed:** J's affine pieces and its one-code pieces agreeing to within 85 in 7.1M.
