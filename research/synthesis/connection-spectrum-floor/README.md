# Connection spectrum and the floor before inversion (journal task T9)

Investigation `grothendieckian-synthesis--connection-spectrum-floor`, run 20261208T181813Z-ab99f2,
from master 04e37daf33. Task T9 of [the 17:01Z entry](../../../docs/journal/2026-12-08-routing-and-spelling/README.md)
(Lemma 1, Theorem 1, Proposition 3), measured on all 233 Wikidata blocks.

**Question.** Per block, compute z₀ = |T ∩ B| from L and C alone, so r₂ − 1 = 2(r − 1) − z₀ before any
inversion. Does Σ(r₂ − 1) reproduce MONODROMY's 1.220 r floor exactly? What is the connection spectrum
#{ℓ_s = k}, whose pooled mean must be (n − 1)/(r − 1) ≈ 13.8?

**Decision rule (stated before the run).** EXACT if the L-and-C value equals MONODROMY's recorded `geo` floor
(`docs/journal/monodromy/2026-11-15-width-orders/wikidata.jsonl`, `floor` field) on every block, and the
connections sum to n − 1 per block. Otherwise, name the first differing block. The spectrum is descriptive:
it has no verdict.

**Input.** `corpora/wikidata.bz2`, SHA-256 `82f65ace…c29915` (bench/wikidata.json), rebuilt here from the
`bench-data` branch's windows with `bench/wikidata.py build`. As in `geo` and `width_orders`, blocks of at least 65,536 rows are
numbered among themselves. The count is 233 blocks, 209,697,662 rows and 15,141,602 runs (r/n = 0.0722), with n and r equal to the record on every
block.

**Method** (`census.rs`, a crate example run by `run.sh`; `summarise.py`, standard library only).
- *Before inversion.* T is the r − 1 interior run ends of L. B is the r − 1 interior ends of the runs' images,
  C[c] + (c's earlier count in L) + width, from the run lengths and C alone. Then z₀ = |T ∩ B|.
- *Independent checks after inversion.*
  - B is re-derived from LF⁻¹ (asserted equal at every position), and |T ∪ B| is counted as a set.
  - The piece counts r_k of π^k = LF^k (k ≤ 4) are counted directly: a gap breaks within k steps iff one of
    its first k LF-images lies in T.
  - Connections: from each s ∈ B, LF is iterated on the gap until it lies in T, asserting LF(p) = LF(p − 1) + 1
    at every step. Then Σℓ = n − 1, the count is r − 1, and #{ℓ = 1} = z₀.
- `sh run.sh WIKIDATA_BZ2 WORK_DIR` regenerates `data/` byte for byte (SHA256SUMS). It takes about 10 s on one core.

## Results

**EXACT.**
- 2(r − 1) − z₀ equals the recorded `geo` floor on **233 of 233 blocks**. It also equals |T ∪ B| from
  LF⁻¹ on 233 of 233.
- Σ = 18,477,468 = **1.220311 r**, the recorded figure to all six places.
- Theorem 1, r_k = 1 + Σ_s min(k, ℓ_s), holds for k ≤ 4 on 233 of 233.
- E = n − r₂ = Σ(ℓ − 2)⁺ = 191,219,961.
- The strict connections (ℓ ≥ 2) number exactly r₂ − r, as Proposition 3 states.

So the floor is a free by-product of what the MTF/Huffman stage already has (run lengths and symbol counts),
computable in O(r) before the inversion starts.

**The spectrum is extremely skewed.**
- There are 15,141,369 connections, and Σℓ = n − 233. The pooled mean is **13.849** = (n − 1)/(r − 1).
- The mean says almost nothing about a typical connection:

| ℓ | connections | share of connections | share of gaps |
|---|--:|--:|--:|
| 1 (corners, T ∩ B) | 11,805,270 | **0.780** | 0.056 |
| 2 (free at once, Prop. 3) | 1,038,464 | 0.069 | 0.010 |
| 3–12 | 911,790 | 0.060 | 0.025 |
| 13–64 | 747,980 | 0.049 | 0.110 |
| 65–256 | 400,863 | 0.026 | 0.238 |
| 257–1024 | 231,684 | 0.015 | **0.505** |
| > 1024 | 5,318 | 0.0004 | 0.055 |

- Quantiles: the median is 1, the 75th percentile 1, the 90th 9, the 95th 49, the 99th 377 and the 99.9th 859. The maximum is 17,545 (block 143).
- The 3,336,099 strict connections have a mean length of 59.3.
- Per block, z₀/(r − 1) runs from 0.703 to 0.867 (median 0.777). The floor runs from 1.133 r to 1.297 r (median 1.223 r). The quantity (n − 1)/(r − 1) runs from
  5.0 to 18.8 (median 16.1).
- Small lengths are not monotone. There are more connections of length 6 than of 5, 4 or 7, more of length 8 than 7 or 9, and more of length 11 than 10 or 12. This is a trace of the
  JSON's fixed-width syntax.
- Pooled r_k / r for k = 1…4 is 1, 1.2203, 1.3721 and 1.5067. The increments #{ℓ ≥ k}/r are 0.220, 0.152 and 0.135, so the curve is concave as Theorem 1 requires.

**Reading.**
- Four connections in five are already corners at the start. Half the gap mass (50.5%) sits in the 1.5% of connections with ℓ in 257–1024 (and 56.0% in the 1.6% longer than 256).
- Proposition 3 makes a move free iff ℓ(γ_{s(c)}) = 2. Only 0.069 r connections start at that length, so almost all free moves must be manufactured, by deleting atoms that shorten long connections.
- The paid residue U ≤ 0.059 r is small against the 0.22 r strict connections. So the long tail is mostly shortened for free rather than split.
- These are observations, not a schedule result. T10–T13 own the schedule questions.

**Caveats.** Untimed: "O(r) before inversion" is a count of operations, not a measured cost. The spectrum is
of the initial exchange only. Its evolution along a schedule (Proposition 3's 2 → 1 transitions) is not measured
here. `census.rs` assumes aperiodic blocks (no closed gap cycles) and fails closed via `assert_eq!(total, n - 1)`,
which passed on all 233 Wikidata blocks. Wikidata only; prose was not run.
