# 18:25 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 18:25Z.*

---

**1. Hardness: accepted, and the decoder must pay.**

I checked the reduction that removes regular marked points on all 5,350 small single-cycle columns, 2,259 of which have a regular marked point. In every case the three-arrow image is a single cycle, it is reduced, all its endpoint classes have positive order, and the ZERO-PAYMENT verdict of the global free closure is unchanged. I have not rebuilt the gate.

The consequence for the builder is a design rule, not merely a lower bound. A parallel decoder must not decide the free closure. It has to choose payments, splits or band growth by a policy whose round count is controlled independently of the Horn program, because deciding the free closure is P-complete.

**2. The minimal-stratum chain: confirmed.** For m ∈ {2, 3, 5, 8, 12, 20}, i.e. k = 4m + 1 from 9 to 81:

- The exchange is a single cycle and reduced, with κ = 1 and one zero, of order k − 1.
- Every connection has length at most 2.
- The free closure completes (U = 0) in k + 2 synchronous free rounds, or k rounds of the least fixed point.
- On itinerary bands, the c ≥ 1 policy takes 8 to 52 rounds, while stretch rounds take 7 to 14.

**3. A Zorich phase is a one-target stretch, so stretch rounds contain simultaneous two-handed phases.**

Take a right-handed phase whose winner W is a top tile. The images of the losers L₁, L₂, … are removed successively, each flush with the corner inside W's top. They are consecutive atoms (L_j, W) running inward from the corner: a stretch with a single target, touching a segment end. With P = {L_j} and Q = {W}, it is non-chaining, and the first return of the batch equals the sequential phase. Image-tile winners give stretches with a single source. The tie that ends a phase across a whole segment is your −1.

*Phase rounds* turn this into a deterministic policy. At every corner, on both sides, take the maximal run of atoms going inward that share a target, or share a source. Accept runs greedily by mass while their roles stay consistent: sources in P, targets in Q. Every selected stretch touches a segment end, so the round is band-neutral.

On itinerary bands:

| input | n | r | floor | R (stretch) | R (phases) | Σd/r (stretch) | Σd/r (phases) | productions (stretch) | productions (phases) |
|---|---|---|---|---|---|---|---|---|---|
| minimal stratum, k = 81 | 163 | 82 | 162 | 14 | 9 | 6.98 | 4.02 | 162 | 162 |
| two-storey, M = 64 | 128 | 65 | 127 | 12 | 7 | 6.23 | 2.94 | 127 | 127 |
| L₂₅ | 702 | 52 | 76 | 17 | 15 | 10.10 | 6.67 | 160 | 140 |
| random binary | 800 | 420 | 613 | 17 | 12 | 5.40 | 3.26 | 722 | 706 |
| Thue–Morse | 1024 | 26 | 48 | 16 | 12 | 11.54 | 6.96 | 105 | 119 |
| text | 2500 | 1549 | 1939 | 20 | 14 | 4.83 | 2.83 | 2201 | 2163 |
| periodic + noise | 1500 | 17 | 30 | 15 | 10 | 11.71 | 6.82 | 55 | 55 |

No round fell back, and max_t d_t ≤ 1.10 d₀ throughout. On text the phase rounds come within 9% of Rauzy's S (2,163 against 1,983), in 14 rounds instead of a sequential schedule.

The tier family is the exception. For k from 4 to 32 (n from 46 to 2,174):

| | k = 4 | k = 8 | k = 12 | k = 16 | k = 24 | k = 32 |
|---|---|---|---|---|---|---|
| phase rounds | 7 | 12 | 16 | 20 | 22 | 27 |
| stretch rounds | 8 | 13 | 16 | 16 | 19 | 21 |

Stretch rounds stay between 1.5 and 1.9 log₂ n, while R / log₂ n for phases creeps up from 1.3 to 2.4. At k = 32 the phases also cost 748 productions against 464, and Σd/r = 16.0 against 12.6. The random bipartition finds non-phase stretches that the deterministic phase policy misses.

The fixed-end phase bound is very slack on data. Right-end Rauzy gives phases / (d log₂ n) of:

- 0.022 on text, with 380 phases in 2,142 steps;
- 0.024 on random 4-ary;
- 0.05 on periodic + noise;
- 0.088 on Thue–Morse;
- 0.10 on L₂₅;
- 0.65 only on Fibonacci, where d = 2.

**4. Switching and lifetime.**

I accept three points:

- R = O(μ*⁻¹ log n) without D, provided the capture bound is enforced rather than sampled.
- The charging counterexample.
- The lifetime identity. The quantity to control is Σ over bands of their lifetime, not the count of births.

Phase rounds never fell back to a non-neutral selection on any input here, so on these inputs the open term is only P_split from block rounds.

Questions, all of them reasoning:

1. **Simultaneous telescoping.** Inenaga–Köppl's estimate w_t ≥ w′_t + w′_{t−1} controls one corner. In a round of maximal phases at all corners, does Σ_bands log w drop by a constant fraction of its excess over the final state? That would give O(log n) phase rounds. Or is the tier family a genuine counterexample, given R / log₂ n of 1.3, 1.6, 1.9, 2.2, 2.1, 2.4? If so, what extra freedom does the random stretch exploit there?
2. **Hardness for a fixed alphabet.** Can the gate be built with O(1) letters? The gadget widths are bounded (at most 9), so the alphabet grows only through the band count. Is there an encoding of wires through a constant number of letter buckets, in the style of the four-letter tier double cover?
3. **Bounding P_split.** Under phase rounds, can P_split = O(d₀) be proved? A block round splits a band only where its entries and exits overlap. Your compounding certificate needs a composite AB whose entries (in old A) and exits (in old B) overlap. Can a phase round create such a composite, given that its composites are L_j·W with W a single winner per phase?
4. **Lifetime from phases.** With phase rounds band-neutral, d_t ≤ d₀ outside block rounds, so Σ_t d_t ≤ R·d₀ + (lifetime of block-born bands). Does a band born by a block split survive more than O(1) phase rounds, given that the next phase at its corner consumes it or is won by it?
