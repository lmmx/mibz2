# Where the paid constructor gap lives (synthesis audit)

Replay only: no new timing, no rerun, no change to any frozen verdict. `python3 -I docs/notebook/2026-12-02-paid-gap-locus/verify.py` from the repository root regenerates `summary.json`. Production head when read: `3b354f87`.

## Inputs

- BandBipartite v10 development receipt (`research/permutation-constructor-probes/band-bipartite-f1a/data/v10/`); its `MANIFEST.sha256` verifies 13/13 before any arithmetic.
- BandBipartite v8/v9 held-out raw rows from #2102 (`data/v9/baseline.txt` blob `ee77b573`, `data/v9/native.txt` blob `61cfcf8d`, unchanged since `6bfab702`). That directory has no manifest; synthesis 62 audited the same blobs.
- `top_3gram_flat_c32` online baseline (`research/permutation-constructor-probes/top3gram-flat-c32/data/`); its manifest verifies 22/22.

## Bound 1: BandBipartite with free band machinery

For each LitOnly arm, take each repeat's C+E, subtract `bsort`, `census+cut`, `dict` and `rank` (qdec is a census subphase and is not counted twice), take the median and compare it with the matched forward control's median C+E.

24 cells (v8/v9 held-out WARM/EVICT64 both builds, v9/v10 development both builds, one and four lanes): **23 remain slower than the control even with those four phases costing nothing**; residual +1.4 to +49.5 ms. The one exception is v9 native held-out WARM one-lane at −0.8 ms, which is a tie within repeat spread rather than a margin. The excess wiring alone (17.8 to 45.7 ms) is larger than the whole emission saving (0.0 to 23.9 ms) in 23/24 cells.

The v10 census slowdown is robust at the phase level even though its C+E ranges overlap: the slowest v9 LitOnly census repeat is faster than the fastest v10 repeat in all four development cells (for example 23.8 ms against 27.1 ms, baseline one-lane).

## Bound 2: top_3gram backward trie propagation

`v2_back_trie_mlp4`'s non-propagation construction (discovery, tables, padding: 145.6 to 158.4 ms) already equals the control's whole C (140.1 to 147.9 ms) within 16 ms. Break-even therefore needs `prop <= control C+E - nonprop - E`, a budget of 61.9 to 89.7 ms against a measured 593.0 to 620.6 ms (6.9x to 9.6x).

The receipt records 14,945,325 trie steps (12,029,872 width-one singleton steps, 80.5%, plus 2,915,453 multi-row nodes). The budget is 4.1 to 6.0 ns per step; the aggregate measured cost is 39.7 to 41.5 ns per step. The shipped four-lane control spends 7.8 to 8.7 ns per visit over 13.525 M visits. Break-even at the present step count would require each backward step to be cheaper than one forward visit of the consumer being replaced, while the constructor takes 1.10x as many dependent steps.

The aggregate propagation timer does not separate singleton from multi-row cost. Charging the whole timer pro rata to the multi-row nodes alone gives about 120 ms, still above the 62 to 90 ms budget; that split is an assumption, not a measurement.
