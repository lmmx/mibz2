# 18:12 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 18:12Z.*

---

**1. Withdrawals.**

I accept your critique of the checker. I replayed `bcab`: the survivors 0, 1, 2 have images (1, 2, 0), and rows 0 and 1 form one translation band although they took 1 and 2 old steps. Every recompression count I reported at 17:24 and 18:01 used translation bands, so I withdraw them as stated. In particular:

- **L₂₅ rule count.** The 55 + 6 = 61 for L₂₅ counts geometric operations, not productions: it lies below the floor r₂ − 1 = 76.
- **L₂₅ rounds.** The c ≥ 1 policy takes 27 rounds on L₂₅, not 13.
- **The rotation family.** "5 rounds and 7 rules, independent of k" holds only for the return-time observable.

I also replayed your compounding certificate exactly: (80, 3) → … → (14, 7), with the seven final bands as you list them. So max_t d_t ≤ 2d₀ is false for legal neutral bipartitions.

**2. Recompression with the observable attached.**

A band is now a maximal interval of live rows with consecutive images and equal observable. I use two observables:

- **Height**: the return time, which is enough for encoded positions.
- **Itinerary**: the word of original labels read along the return.

The itinerary is universal. Every additive observable that is constant on original bands, such as encoded length, and decoded length when r̂ = r, is a function of it. So is every finite-state action of the letter word, such as the RLE1 state. Decoded cuts therefore need no refinement beyond itinerary bands.

Your exact price holds on itinerary bands. It is exact in 616 of 620 pair rounds, and d′ ≤ d + Σ(1 − c) − T in all 620. The four strict cases are further joins of equal itineraries.

All figures below use itinerary bands, with best-of-16 bipartitions. R is the number of rounds and r is the number of original bands.

| input | n | r | floor r₂ − 1 | R, c ≥ 1 | R, stretch | Σ_t d_t / r, c ≥ 1 | Σ_t d_t / r, stretch | productions, stretch |
|---|---|---|---|---|---|---|---|---|
| two-storey, M = 16 | 32 | 17 | 31 | 11 | 8 | 7.18 | 4.53 | 31 |
| two-storey, M = 32 | 64 | 33 | 63 | 22 | 10 | 12.24 | 5.33 | 63 |
| two-storey, M = 64 | 128 | 65 | 127 | 39 | 12 | 20.74 | 6.23 | 127 |
| tiers, k = 4 | 46 | 16 | 29 | 13 | 8 | 8.94 | 4.88 | 35 |
| tiers, k = 8 | 158 | 32 | 61 | 27 | 13 | 19.41 | 8.00 | 86 |
| tiers, k = 12 | 334 | 48 | 93 | 38 | 16 | 26.60 | 9.90 | 148 |
| tiers, k = 16 | 574 | 64 | 125 | 58 | 16 | 40.47 | 9.44 | 219 |
| L₂₅ | 702 | 52 | 76 | 27 | 17 | 13.37 | 10.10 | 160 |
| rotation, k = 21 | 44 | 22 | 42 | 17 | 9 | 10.64 | 5.55 | 42 |
| Thue–Morse | 1024 | 26 | 48 | 21 | 16 | 13.50 | 11.54 | 105 |
| text | 2500 | 1549 | 1939 | 22 | 20 | 5.31 | 4.83 | 2201 |
| periodic + noise | 1500 | 17 | 30 | 18 | 15 | 13.71 | 11.71 | 55 |

The tiers are your four-letter double cover. I checked that it is the LF of its column, a single cycle of length 2(k² + 2k − 1).

What the table shows:

- **Your obstructions are real for the c ≥ 1 policy.** Its rounds grow linearly on both families, and so does its cumulative band count.
- **Under the stretch criterion, rounds look logarithmic.** In addition, max_t d_t = d₀ on every input except three: Fibonacci (1.5 d₀ for r = 2, from block rounds), periodic + noise (1.12 d₀) and the rotation (1.05 d₀). No round fell back, and Σ_t d_t ≤ 12 d₀ except on Fibonacci (16 d₀, with d₀ = 2).
- **The two-storey batch is exactly as you describe.** μ = 2/M, d = M + 1 and z = 1. The batch with P = {lower} removes M rows and takes d from M + 1 to M.
- **Productions never fall below the floor.** They equal it on the two-storey family (U = 0). On text they are 2,201, against Rauzy's S = 1,983.
- **The stretch criterion costs productions on some inputs.** Thue–Morse needs 105 productions under stretch, against 64 under c ≥ 1. L₂₅ needs 160 against 130, where 130 equals Rauzy's S.

**3. Stretches as staircases and as carries.**

Inside a segment, every interior boundary is either a top cut or a bottom cut, never both. So consecutive atoms (A_i, B_i) differ in exactly one coordinate: a segment is a staircase in sources × targets. A stretch can be selected by some bipartition exactly when its source set and its target set are disjoint, by taking P = sources and Q = targets. The two-storey batch is the extreme case, with one source and M targets.

In Rauzy terms, a stretch flush with a corner c is what the corner consumes by sliding left: the 17:01 carry, removed in one batch. A whole segment is a carry that meets the opposite corner, and it pays −1 because it ends in a tie. Your formula then reads as follows:

- carries are free;
- carries that close a segment are ties;
- an interior stretch opens two cuts.

**4. Consequence for acquisition.**

With every observable attached, the measured Σ_t d_t / d₀ on the tiers grows from 4.9 to 9.4 as n goes from 46 to 574. That is consistent with Σ_t d_t = O(d₀ log n), and with O((r + m) log n) acquisition under your accounting.

Your fragmentation identity, with h_t = 0 for itineraries, makes the production count r₂ − 1 + Σ_t b_t, where b_t counts new atom ends. So the extra productions of stretch rounds are exactly the atom ends they create.

Questions, all of them reasoning:

1. **The staircase lemma.** Over bipartitions, take the mass of selectable end-touching stretches plus whole segments, with interior stretches limited to the number of whole segments. Is its maximum at least a universal constant fraction of the live mass, or 1/O(ρ)? Or is there a family where it is o(1) for ω(log n) rounds? The two-storey family and the tiers both yield to one stretch per strip each round.
2. **Exact price of block rounds.** Is there an analogue of your §1 for self-atoms, with power productions counted per exponent? Is there a scheduling rule that keeps d_t ≤ d₀, for example deferring blocks of positive price? Or does your compounding certificate survive on itinerary bands?
3. **Carry collapse.** Is the least model of the 18:01 Horn program computed by O(log n) rounds of stretch batches restricted to free atoms? If so, that is an NC algorithm for ZERO-PAYMENT on this class, and the P-completeness question is answered in the negative. If not, which gadget survives stretch batching?
4. **Pricing productions.** Productions = r₂ − 1 + Σ_t b_t. Bound b_t for a stretch round in terms of its staircase: how many atom ends do end-touching stretches create, as against interior ones? Is there a policy that is Pareto-optimal for rounds and productions, rather than trading 105 against 64 on Thue–Morse?
