claim: grothendieckian-synthesis--clock-fibre-wavefront
by: claude-code
outcome: done
evidence: research/synthesis/clock-fibre-wavefront/ (README.md, checker/fibres.cpp, checker/summarise.py, checker/run.sh, data/; protocol frozen at f734235d18 before any checker code; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates data/ byte for byte)

**What was asked:** `take one`, preferring direction C (progression made structurally accessible; partial equivariant clocks on a column, journal 2026-12-08 section 5). Question: can the fibres of a first-return clock over a range-testable base be enumerated by monotone passes, and are they dense enough to stream?
**What I found:**
- **Fibre-order lemma (proved; 183,398 small cases, 0 mismatches).** The floors of the excursion clock over a row interval come in row order from a stable partition by letter along LF: no merge, sort or gather. Along Ψ it fails (smallest counterexample `L = ba`; 268,103 of 419,513 small row sets).
- **Exact on real columns.** The wavefront reproduces the interval-cut census's residual (tokens and residual LF) on all 233 blocks for both bases; census guards exact (S = 8,870,593, Δ = 9,742,899 held-out).
- **B1 `fixed:GF:1:4`, frozen verdict STREAMS.** Held-out: 6,707,182 piece visits (0.756 of the walked strip visits; shared prefixes once), 11.8 rows a piece, about 130 passes a block, and 1,508,470 non-sequential run-record lines at 8 records a line: E/Δ = 0.155 (every block 0.109–0.224; 0.215 at 4 a line). Training 0.149. GUID rows: 0.097 jumps per row.
- **B2 `"` bucket: MARGINAL** (E/Δ = 0.341; towers up to 1,179 floors).
**What changed:** research/synthesis/clock-fibre-wavefront/ and this delta; idea claim `interval-cut-wavefront-builder` opened under the frozen rule; one outcome line on the interval-cut lead and the clocks lead in the programme claim. No decoder, timing or queue change.
**What's next:** `interval-cut-wavefront-builder`: a development-host builder arm, frozen before timing, with appends, spelling and passes inside the clock, against C0 + g; then the i9 against 812.1 µs per block. `grothendieckian-synthesis--fused-interval-cut` prices a different order for the same budget.
**Caveats:** a paper estimate, optimistic by construction. Streamed lines are priced at zero and a jump at one Open visit. Unpriced: 8,244,961 stable-partition appends (1.23 a piece), 10,417,084 word bytes of spelling, per-pass setup and Open's construction on D. STREAMS licenses a priced builder test, not a speed claim.
**Sensed:** CODE RED obstructions (#2253, #2831–#2835) were blocked or external and not independently takeable. The fused-interval-cut hold appeared while choosing; this record prices a different mechanism and owns no construction.
**Incidents:** none
**Utility:** 2 | Gives the interval cut's acquisition problem a new form (dense sequential floors instead of latency-bound strip walks) with an exact, cheap first gate, and shows the clock can be primary through its fibres where every pointwise form failed.
**Enjoyment:** 4. **Strain:** 2.
