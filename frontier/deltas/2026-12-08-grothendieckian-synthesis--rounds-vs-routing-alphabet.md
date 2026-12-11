claim: grothendieckian-synthesis--rounds-vs-routing-alphabet
by: claude-code
outcome: done
evidence: research/synthesis/rounds-vs-routing-alphabet/ (README.md, rounds.cpp, ref_check.py, controls.py, summarise.py, blocks.csv, controls.csv, trace.csv.xz, controls_trace.csv.xz)

**What was asked:** `take one`, preferring journal swarm task T1 (routing-and-spelling, 16:52Z): rounds R of largest-first letter-disjoint segment induction (and with exact chains first) against q, ρ = 1 + des(β), κ, κ⁺ and log n. Run 20261208T181813Z-ab99f2.
**What I found:**
- Wikidata, 233 blocks: R = 24 (23 / 24 / 36), rows kept 0.565 a round; reproduces MONODROMY 1 §5.4. n is constant, ρ 78 to 96, R on ρ has R² = 0.11 (tail fallbacks).
- Controls separate the two: random texts with q = 2 to 256 and n = 2^10 to 2^19 give R = 0.73 + 1.19 log₂ n (R² 0.945), ρ coefficient −0.002 ± 0.005; at n = 2^19 every q gives R = 23. Wikidata prefixes, relabellings and projections (246 natural inputs): R = −1.11 + 1.33 log₂ n, ρ adds nothing.
- Worst cases: L_k (ρ = 2) R = k + 2 = Θ(√n) to k = 512; the 16:36Z family alternates rounds with fallbacks (R + F = n − 1); Fibonacci stalls after one round and finishes by log_φ n Rauzy fallbacks.
- ρ is not a round invariant: the induced exchanges' ρ_t reaches about 0.126 r by round 2 (7,054 median against ρ₀ = 84), so the ascending-run bound m/(2ρ_t) is vacuous, yet rounds remove 43% of rows.
- "Exact chains first" (17 in §5.4, program never committed): four readings run, none gives 17; chains inside a round worsen R (32), chain passes between rounds halve counted R (13) but add as many passes.
- Exact: independent row-level reference, 990 columns and 47,947 rounds, 0 mismatches; Kac, partition and word-hash checks on every block and control; q, κ, κ⁺ equal the strata bundle on all 233 blocks.
**What changed:** research/synthesis/rounds-vs-routing-alphabet/, this delta, an answer line on T1 in docs/journal/2026-12-08-routing-and-spelling/README.md. No decoder, queue or workstation change.
**What's next:** the depth conjecture's answer for this scheduler is Θ(log n) on text with a ρ-free constant, Θ(√n) worst case; a worst-case logarithm needs segment-splitting rounds (T14/T26). The harness takes another `choose` for T12 or T26 with its reference mirrored. Open: why the 0.565 per-round constant matches i.i.d. text.
**Caveats:** structural counts, untimed. Whole-segment rounds only; fallback is right-end Rauzy. log n variation comes from prefixes and synthetic inputs, not from full Wikidata blocks.
**Incidents:** none
**Utility:** 2 | Answers T1 with controls that separate ρ from log n, confirms the Ω(√n) family at scale, and shows ρ_t explodes under induction.
**Enjoyment:** 4. **Strain:** 2.
