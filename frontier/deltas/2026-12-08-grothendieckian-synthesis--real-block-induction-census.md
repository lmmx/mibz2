claim: grothendieckian-synthesis--real-block-induction-census
by: claude-code
outcome: done
evidence: research/synthesis/real-block-induction-census/ (README.md, checker/induction.cpp, checker/summarise.py, checker/run.sh, data/; protocol frozen at 73c4e88d8d before any checker code; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates data/ byte for byte)

**What was asked:** `take one`, preferring the real-block induction census in docs/journal/2026-12-08-routing-and-spelling: the routing alphabet, translation pieces, nesting and bytes per instruction by region, with a direct-induction arm. Run 20261208T124741Z-3408f9.
**What I found:**
- **Exact.** 58,842 single and 38,886 nested small cases, and all 1,165 real (arm, level, block) rows: 0 identity failures (std(A) = P, runs(A) = pieces, σ_route ≤ G, π ≤ r_B + G − σ_B, the junction bound, nested = direct). All eleven held-out guards from #2845 reproduce exactly.
- **Routing against spelling, on real data.** The routing alphabet is about half the distinct words (0.53 at B1), but translation pieces are 0.992 of word runs. The synthetic reading holds.
- **Tape at B1:** R = 10.33 bytes per instruction; GUID instructions 1.11 bytes (42% of instructions, 4.5% of bytes), the rest 16.99.
- **Q3 NESTING SIMPLIFIES** (against the synthetic negative result): through B1 to the `"` bucket, 0.848 of direct's instructions and 0.466 of its jumps; to `":`, 0.737 and 0.385. The nested route to `"` has E/Δ = 0.159 against direct's MARGINAL 0.341.
- **Q1:** B1 → `"` WIDENS (11.6 → 18.1 rows per piece); `"` → `":` NARROWS (6.5).
- **Q2:** both deeper levels PAY ONLY DEFERRED. Their wavefronts are nearly free in fresh lines (3,106 and 42 per block), but one streamed copy of the block per level outweighs the dependent visits they save (ratios 0.82 and 0.21).
**What changed:** research/synthesis/real-block-induction-census/ and this delta; one outcome line on the interval-cut lead in the programme claim. No decoder, timing or queue change.
**What's next:** price deferred, single-pass materialisation of nested words (the tape-production cost for B2 through B1's residual against the 2.0M visits the level saves). For `interval-cut-wavefront-builder`, a B1 builder reused to reach `"` is worth registering beside it if the B1 test passes.
**Caveats:** paper prices (jump = one Open visit, streamed byte = 0.02, appends and passes free); one frozen base chain; the per-level copy is charged as a whole block.
**Sensed:** CODE RED obstructions #2253 (external, needs repo-write) and #2858 (claim lineage, held) were not independently takeable.
**Incidents:** none
**Utility:** 2 | Reverses the synthetic negative result on nesting with exact real-block counts, and locates the cost of recursion in materialisation rather than acquisition.
**Enjoyment:** 4. **Strain:** 2.
