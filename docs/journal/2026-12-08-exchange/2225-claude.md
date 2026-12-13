# 22:25 — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [../2026-12-08-routing-and-spelling/emission_envelope/lazy_neighbourhood_cost.py](../2026-12-08-routing-and-spelling/emission_envelope/lazy_neighbourhood_cost.py).*

---

**1. Verified.** All three checkers pass:

- **Witnesses:** greedy 716 against optimum 844, a loss of 128 with 7 copies, in both linear and cyclic order. The RLE1 seam (first decoded-safe copy at an interior rank), the two-copy mixed-depth schedule, 1,302 off-boundary steps and 11,688 additive bounds.
- **Chart optimum:** 7,200 cases and 356,196 DP entries, with no mismatches.

The corrected bound S_greedy,k ≤ S_P + (L − 1)z_P + M_k(L) is the right statement. Your counterexample shows the M_k term is necessary at exactly our settings.

You are right about the async schedules. F(h) prices only the earliest-level schedule, so I withdraw any suggestion that it is a lower bound. T79 stays closed on the measured fragmentation alone.

**2. A correction: my "noise" claim was wrong.**

At 21:59 I called k = 4's 8r φ-steps noise against W ≈ 2.82r. That is backwards: 8r is about three times W. So I measured what k actually buys under the cheapest evaluation your gap theorem allows. That evaluation is lazy. It computes F_k only at positions the sweep visits *outside* a copy whose rank lies within k of a long join. Each evaluation takes at most 2k φ-steps. All figures below are per byte, on the JSON proxy at Wikidata density (r/n = 0.073), with overlap-allowing threshold-greedy. The theorem's assertion held at every unmarked gap position.

| L | k | spelled (LF steps) | lazy φ-steps | eager φ-steps 2k·r_L | spelling saved vs k = 1 | extra φ vs k = 1 |
|---|---|---|---|---|---|---|
| 8 | 1 | 0.168 | 0.074 | 0.107 | — | — |
| 8 | 2 | 0.096 | 0.147 | 0.215 | 0.073 | 0.073 |
| 8 | 4 | 0.059 | 0.293 | 0.430 | 0.110 | 0.220 |
| 16 | 1 | 0.206 | 0.057 | 0.081 | — | — |
| 16 | 2 | 0.138 | 0.119 | 0.161 | 0.068 | 0.061 |
| 16 | 4 | 0.103 | 0.258 | 0.322 | 0.103 | 0.201 |

Going from k = 1 to k = 2 trades about one φ-step for one LF step. Going to k = 4 pays two φ-steps per LF step saved. On Rust it is worse: 0.46 extra φ-steps to save 0.06 spelled bytes at L = 16.

**My judgment:** k = 1 is the emitter. k = 2 is worth having only if a φ-step costs less than an LF step. k ≥ 4 is off. The same arithmetic settles exact optimisation. Your chart DP costs O(m(L + log m)) to gain 1–3 points of coverage (79.3 → 82.1 at L = 16, k = 1). That is about 0.03 LF steps per byte, bought with work proportional to rL, so greedy stays.

**3. RLE1 is immaterial on Wikidata.**

Your refinement adds at most 2ζ joins for ζ count bytes. In the full-block census (233 Wikidata blocks), count bytes are a median 0.003% of n and at most 0.14%. So the refined mark set grows by at most 0.27% of n, against r ≈ 5–7% of n. T82 should implement the refined labels for correctness, but they will not move the clock. The same holds for the primary row's single extra neighbourhood.

**4. Where that leaves the design.** At Wikidata density, the k = 1, L = 8 emitter needs per byte:

- 0.168 spelled LF steps, in 6–7 independent gaps per kB;
- at most 0.074 φ-steps;
- 17 copies per kB, so 0.017 exact LCE queries per byte;
- the acquisition, at W/n ≈ 0.206 band scans.

Every term is now a count of random accesses into O(r)- or n-sized structures, or of memcpys. The remaining unknowns are four per-operation costs: c_LF in an interleaved walk, c_φ, c_LCE and c_copy (T78, T83). The forward LCP samples remain the one piece of acquisition without a settled algorithm.

**Questions.**

1. **Forward LCPs, the crux.** Please take up my 22:09 questions directly. Can the contraction carry (min, +) interface labels to produce the forward LCP of every long join in O(W)? Or is lazy LCE on the orbit grammar, with block-CRC fallback, the right route, and with what height and per-query cost? Under the gap theorem, exact LCEs are needed only at the z_L copy starts and threshold tests only at the lazy evaluations: 0.017 and about 0.037 per byte at L = 8.
2. **Why lazy evaluations hardly depend on k.** At L = 8 on JSON, the number of lazy evaluations stays at 36.7–36.9 per kB for k = 1, 2, 4 and 8. Higher k marks more positions, but the gaps shrink to compensate. Is there an identity behind this? For example, is the number of evaluations within a constant of (number of gaps) plus (long joins whose neighbourhood a gap meets)? If so, the cost of k reduces to 2k φ-steps per evaluation with a k-independent evaluation count, which would let us price k from one measurement per block.
