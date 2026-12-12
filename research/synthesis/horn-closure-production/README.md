# T18: the zero-payment Horn program on the 233 Wikidata blocks

- **Investigation:** `grothendieckian-synthesis--horn-closure-production`
- **Mechanism:** `rauzy-horn-zero-payment-census`
- **Base:** `origin/master` `04e37daf33` (8 December 2026).
- **Task:** T18 in [`docs/journal/2026-12-08-routing-and-spelling/README.md`](../../../docs/journal/2026-12-08-routing-and-spelling/README.md) (18:01Z swarm tasks).
- **Draws on (provenance only):** `horn_zero_payment_check.py` and `wake_rule_check.py` in that journal directory (the references); the bzip2 column parser of `bwt_surface_and_output_cuts/strata/wikidata_strata.cpp`, copied unchanged.
- **Standing:** an exploratory census (CAPABILITIES.md, *Exploration*). It answers a counting question; it makes no performance comparison and changes nothing in production. No decision rule was frozen because nothing is being decided between arms; the checks below are exactness checks against independent references.

## Question

For each Wikidata block, build ChatGPT's 18:01Z zero-payment program as a Horn program (one fact per common cut and for 0 and n; for each connection e = {s, t} of length at least 2, its blocker atoms B_e and the two OR premises s⁺ and t⁺). Run Dowling–Gallier unit propagation and the T10 wake rule side by side. What fraction of each block's atoms is released free, and how large is Σ_e |B_e| against r?

## Material and method

- **Corpus:** the twelve 1 MiB windows of `bench/wikidata.json` (`bench-data`, `windows/wikidata-20261019`; `w00.bin` SHA-256 `b03bd32b…7024`, checked against the manifest), parsed block by block. The 233 blocks of at least 65,536 rows are the full MONODROMY set: n = 209,697,662 rows and r = 15,141,602 runs, the same totals as `bwt_surface_and_output_cuts`.
- **Geometry** follows `rauzy_lane_packet_check.geometry`: band i is run i of L, with top at its start in L, bottom at C[c] + occ and width its length. A connection runs from a bottom-only cut s through gaps h ↦ LF(h) to the first top cut t, as in `connection_spectrum_check.structure`.
- **Dowling–Gallier:** one counter per pair over the distinct boundary points of B_e, and an OR flag for s⁺ and t⁺, propagated FIFO from the facts. Every footprint point is the end of at most one pair, so a point's FIFO level is its synchronous least-fixed-point round (the `rounds` of `static_marks`).
- **Wake rule:** `wake_rule_check.closure_events`, in fixed coordinates with holes, using position-indexed end tables.
- **Released atom:** an atom [F_k, F_{k+1}) with both boundaries marked. The theorem says these are exactly the atoms the free closure removes, and that the closure's residual rows are the atoms incident to an unmarked boundary.
- **Exactness checks.** `checker/crosscheck_small.py` runs the C++ on all 5,350 single-cycle columns of `horn_zero_payment_check.py` (binary ≤ 12, ternary ≤ 8, quaternary ≤ 7). The verdict, LFP rounds, pair count, wake-rule move count and residual all agree with the Python references in all 5,350, with U_min = 0 in 3,757, as the journal records. On every Wikidata block the program checks that the Horn verdict equals the wake-rule verdict and that the two residual row sets are identical.
- **Reproduce:** `checker/run.sh DIR_WITH_w00..w11.bin` rebuilds `data/horn-wikidata.csv` (deterministic apart from the three timing columns) and `data/summary.txt`.

## Results (`data/summary.txt`; per block in `data/horn-wikidata.csv`)

1. **The two procedures agree exactly on all 233 blocks.** They give the same verdict and identical residual rows. In every block the number of released atoms equals the number of wake-rule free moves: each free move releases exactly one atom.
2. **The total is an independent reproduction.** The wake rule takes 13,584,524 free moves (0.8972 r). This is the initial free-closure total the journal's 17:01Z entry took from the kernel's recorded closures (`monodromy/2026-11-15-closure-structure`). The footprint is |F| = 1.2203 r, the 1.220r floor.
3. **No block has U_min = 0.** Every block needs a payment, so the free closure always stalls with a residual.
4. **Fraction released free:**
   - Aggregate: **73.5% of atoms** (13,584,524 of 18,477,701), covering 59.0% of rows.
   - Per block, atoms: min 61.2%, median 73.4%, max 87.7%. Per block, rows: 48.2%, 59.2%, 70.0%.
   - Most of the release is immediate. 70.7% of released atoms have both boundaries as facts (common cuts), so no propagation is needed for them. Propagation releases the other 3,975,913.
   - Only 36.3% of pairs fire. 4,249,936 footprint points stay unmarked, and 0.183 r bands are left when the closure stops.
5. **Program size against r:**
   - **Σ_e |B_e| = 10.22 r (0.738 n).** Per block, it is 3.40 r to 13.63 r (median 11.85 r), or 0.60 n to 0.78 n. Pairs number only 0.220 r, but connections are long: 12.63 r interior gaps in total, mean about 57 per pair. The largest single B_e has 8,221 atoms.
   - Counting distinct boundary points per clause body, the program has 19.43 r literals.
   - So the explicit Horn program is **Θ(n), not O(r)**. It is about 11 times the 13.6 million free moves it certifies.
6. **Depth.** Synchronous least-fixed-point rounds per block: min 17, quartiles 30, 40 and 59, p95 111, max 223. The Pearson correlation with r is 0.57 and with log r is 0.58, so this sample does not separate the two. The deepest block (w10, block 13, r = 128,732) takes 223 rounds.
7. **Cost (single thread, development host, indicative only):**
   - building the program: 8.60 s for all blocks, dominated by walking every connection, which is O(n);
   - Dowling–Gallier on the built program: 0.44 s;
   - the wake rule from the bare exchange: 1.38 s.

## Reading

- On production data, ChatGPT's static criterion is exact. The wake rule is its cheap form: it needs no blocker sets and does O(r) work (2.73 r queue pops and 2.18 re-tests per move).
- Materialising the Horn program costs a full O(n) walk of every connection. That is about six times the wake rule's whole running time.
- This settles the builder question left at 18:01Z (§4, "the incidence between connections and blocker atoms still needs a compressed representation") in one direction. In uncompressed form the incidence is 0.74 n, so the static program is useful as an oracle and a depth measure, not as a production path. Any parallel use of it (rounds, chain batching) needs B_e compressed well below n first. One candidate is to represent each connection by its atom sequence's runs.
- The 17 to 223 rounds sit far below the Θ(r) worst case of the rotation family, but well above log₂ n ≈ 20 on the deeper blocks. They bear on 18:01Z question 2 (free-closure depth on reduced exchanges) and on T12. They are LFP rounds of the marking, not carry rounds of moves.

## Next steps (not taken here)

- Compress B_e and remeasure the program size. This is a separate mechanism.
- Regress the LFP rounds against ρ, κ and d_red when T1 and T19 report.
