# T19 Regular points and reduction (233 Wikidata blocks)

Task (18:01Z): per block, count regular cuts (fixed points of τ) and the reduced band count d_red, rerun T12 (carry depth) and T14 (neutral recompression) on the reduced exchange, and decide whether reduction changes depth or rules measurably on real data. Investigation `decoder-composition--regular-points-reduction`. This is a census with no timing and no decoder change. The full band-level run on block 1 was seen before the corpus run; nothing was tuned after it.

## Answer

**Reducing the original exchange makes no measurable difference.** The real exchanges are already reduced at the start: 4 regular cuts in the whole corpus, one each in 4 blocks, which is exactly the strata census count. On the blocks that have one, merging it changes rules by at most 2 moves in about 10⁵ and the stretch rounds by at most 1.

**Re-reducing as the induction goes does not help either, because the induction keeps making regular cuts.** Along the T12 schedule, the induced exchanges have regular cuts in more than 97% of the sampled rounds of every block (median peak 662 per block, at most 2.1% of r). Merging them after every round makes things worse on the median block:

- rounds +17%;
- paid moves +26%;
- paid rounds ×3.4;
- moves about the same (+1%).

Power rules (the same pair met again at the slid corner) almost never fire: 64 repeats in the whole corpus on the original exchanges, and a median of 89 per block, out of about 80,000 moves, after re-reduction. The rotation family's mechanism (reduction plus a power rule collapses a Θ(r) chain into a single rule) does not occur on Wikidata.

**T12 depth is large, and it is not caused by regular points.** On the batched schedule, R has a median of 4,360 rounds, about 0.074r. The longest carry has a median of 306 free moves. R tracks r (correlation +0.84) and not ρ (R/ρ from 33 to 123) or log₂ n (R/log₂ n from 138 to 563). Since n is about 900,000 on every block, the corpus cannot separate r from n/r. This fits the 18:25Z result that the free closure is P-complete on reduced exchanges, with Θ(d) depth in the minimal stratum.

## Method

**Corpus.** The 12 windows of `bench-data` `a0692452b6`, the same windows that `bench/wikidata.json` pins; w00 was checked against its pinned SHA-256. `extract_runs.cpp` reuses the unpacker of `bwt_surface_and_output_cuts/strata/wikidata_strata.cpp` verbatim. It writes the runs of L for every whole block with n ≥ 65,536: 233 blocks, with the same block numbering as `wikidata_strata.csv`. `runs.txt` (not committed, 79 MB) has SHA-256 `03830be3…202b1`.

**Bands.** Each band is a run of L, with top = start in L, bottom = start in F and width = run length. LF is checked to be one cycle on every block.

**Regular cut.** An interior cut i | i+1 is regular when bottom_i + w_i = bottom_{i+1}, that is, when the runs are also adjacent in F (τ(i) = i in the 16:52Z notation). The reduced exchange `sred` merges every regular pair, and d_red = r − #regular. For the induced exchanges the same test is applied in collapsed coordinates.

**T12 schedules** (`t19_bands.py`, incremental, Proposition 4 wake set):

- *batch* is `binary_family_check.disjoint_rounds`: each round takes all free corners with disjoint participants in corner order, or, if none is free, all corners largest cell first with disjoint participants.
- *single* is the free-first largest-cell schedule of `wake_rule_check.run(..., "largest")`: free closure in synchronous rounds, then one paid move.
- Reported quantities: R, F0 (rounds of the initial free closure), S, U, paid rounds and the longest carry. A carry is a chain of free moves, each at the corner slid by the previous one (c ↦ c − min(w_a, w_b)).
- *pow* adds power rules: a repeat of the same pair at the slid corner, in the same round, is one rule (Z counts rules).
- Each schedule runs on `orig` (runs of L), on `sred`, and on `dred`, which merges regular pairs after every round. `dred` runs on the batch schedule only, on 27 blocks: two per window (the first and the median large block) and the blocks with a regular cut.

**T14/T22** (`t19_recompression.py`) runs `observable_recompression_check.run` with the itinerary observable, c1 and stretch policies, best of 16 bipartitions and seed 9. Each of the 4 blocks with a regular cut is run once with the original labels and once with the reduced labels. On every other block the two label partitions are identical, so the runs are identical by construction. The original runs also record d_itin − d_trans per round: the itinerary bands that a translation band would merge, which are the regular points the observable keeps apart.

**Checks** (`validate.py`, output in `validate.out`), over all 5,350 single-cycle columns (binary up to length 12, ternary up to 8, quaternary up to 7):

- batch equals `disjoint_rounds` in R, S and U;
- single equals `wake_rule_check` largest in S and U;
- S − U = r₂ − 1 holds in every mode;
- the incremental free set equals a brute-force recomputation after all 148,746 refreshes;
- on the rotation family (k = 7 to 31), the split column's free closure takes k + 1 synchronous rounds (18:01Z), and the reduced two-band exchange finishes in one power rule.

On Wikidata, the single schedule reproduces the recorded figures: S = 1.2769r against the recorded 1.279r, and floor (r₂ − 1)/r = 1.2203 against 1.220r. Every run asserts one band at the end, and asserts S − U = r₂ − 1 for `orig` and `sred`.

## Results

Full output: `summary.txt` (from `analyse.py`), `t19_bands.csv` (one row per block) and `t19_recompression.csv`.

**Static reduction.** There are 4 regular cuts: w05:5, w05:33, w06:19 and w10:1, one each, so d_red = r − 1 on those blocks and d_red = r on the other 229. Under T12, `sred` equals `orig` in R, S and U on 230 blocks. On the 3 blocks that differ, S falls by 1 or 2, U changes by at most 1, R changes by at most 1, and carries are unchanged.

T14/T22 on the 4 blocks, original → reduced:

| block | d₀ | stretch R | stretch Σd/d₀ | stretch productions | c1 R | c1 productions | max d_itin − d_trans | Σ over stretch rounds |
|---|---|---|---|---|---|---|---|---|
| w05:5 | 57,968 | 39 → 39 | 6.573 → 6.596 | 114,204 → 115,572 | 1,337 → 2,909 | 95,897 → 101,955 | 507 | 2,599 |
| w05:33 | 60,760 | 40 → 39 | 6.614 → 6.624 | 121,311 → 120,927 | 3,696 → 3,294 | 108,206 → 109,178 | 614 | 2,979 |
| w06:19 | 51,297 | 39 → 39 | 7.134 → 7.138 | 112,756 → 111,901 | 3,578 → 2,256 | 102,407 → 98,733 | 619 | 2,804 |
| w10:1 | 85,984 | 40 → 39 | 6.412 → 6.392 | 163,412 → 162,733 | 4,509 → 4,251 | 154,265 → 153,169 | 1,055 | 4,231 |

In every run, max d/d₀ = 1.0 and no round fell back.

- Stretch is stable under reduction: rounds change by at most 1, Σd/d₀ by at most 0.4%, and productions by at most 1.2%.
- c1 rounds swing by up to a factor of 2.2 when a single band is merged. Merging shifts the band numbering, so every random bipartition changes. c1's round count is therefore set by its bipartition draws and not by the exchange. It is also in the thousands, which confirms the 18:12Z c1 obstruction at production scale.
- Along stretch recompression, the itinerary keeps apart at most 1,055 bands per level that a translation band would merge. That is under 1% of Σd.

**T12 on the original exchange** (min / median / max over 233 blocks):

| schedule | R | F0 | paid rounds | longest carry | S/r | U/r |
|---|---|---|---|---|---|---|
| batch | 2,738 / 4,360 / 11,136 | 20 / 42 / 230 | 36 / 113 / 929 | 90 / 306 / 1,410 | 1.20 / 1.59 / 1.84 | 0.063 / 0.368 / 0.545 |
| single | 5,768 / 10,646 / 30,281 | 20 / 42 / 230 | 721 / 3,201 / 11,351 | 34 / 144 / 379 | 1.14 / 1.28 / 1.38 | 0.004 / 0.056 / 0.106 |

Correlations of R with each quantity (batch):

| quantity | corr(R, ·) |
|---|---|
| r | +0.84 |
| n/r | −0.84 |
| q | +0.70 |
| ρ = 1 + des(β) | +0.70 |
| log₂ n | −0.31 |

The ratios, over blocks: R/r from 0.033 to 0.125, R/ρ from 33 to 123, and R/log₂ n from 138 to 563. The log-log slope of R on r is 0.88; r spans only 1.7× in this corpus.

Batching paid moves buys rounds with payments. The batch schedule runs at about 0.4× the single schedule's R, but U/r rises from 0.057 to 0.36.

**Dynamic re-reduction** (`dred` against `orig`, batch schedule, 27 blocks, min / median / max of the ratio):

| | R | S | U | paid rounds | longest carry (retracted*) |
|---|---|---|---|---|---|
| elementary | 0.87 / 1.17 / 1.64 | 0.94 / 1.01 / 1.12 | 0.93 / 1.26 / 2.04 | 1.38 / 3.38 / 8.58 | 0.07 / 0.20 / 0.58* |
| with power rules | 0.87 / 1.17 / 1.63 | 0.94 / 1.01 / 1.12 | 0.93 / 1.26 / 2.04 | 0.96 / 3.17 / 8.40 | 0.07 / 0.20 / 0.58* |

*\*Retracted measurement artifact:* during the `t19_bands.csv` / `summary.txt` run, `t19_bands.py` executed `carry = {}` after `merge_regular` collapsed coordinates on every `dred` merge round, wiping active carry counts at unrelated surviving corners (verified on 48/50 synthetic n = 300 single-cycle BWT columns, where remapped `dred` carries can exceed `orig`). The `dred` carry column in `t19_bands.csv` and `summary.txt` is therefore not used; `R`, `S`, `U`, `P`, `Z`, `merged` and all `orig`/`sred` figures (including `orig`/`sred` carries) are unaffected. `t19_bands.py` is now fixed to remap surviving corner coordinates across `merge_regular`.

Each block merges a median of 2,666 pairs, between 2,100 and 7,171. A regular cut can sit at a corner: the top end of one band can be the bottom end of another. Merging the pair removes that cut, and with it the moves the elementary schedule would make there, so free moves become paid ones.

## Consequences

- No builder or induction should reduce its exchange first. The Wikidata exchanges are already reduced to within 4 cuts in 15 million.
- Regular points are not the source of the Θ(r) depth seen on real data. Re-reducing during induction costs payments and buys no power rules. The acceleration that matters is Zorich phases (same winner, different losers; 18:25Z), not same-pair powers. T28 measures those directly.
- When measuring c1 recompression rounds, report a distribution over seeds or bipartition draws; a single seed is not a property of the block.

## Reproduce

```sh
git fetch --depth 1 origin bench-data
mkdir -p src && for i in $(seq -w 0 11); do git show FETCH_HEAD:windows/wikidata-20261019/w$i.bin > src/w$i.bin; done
c++ -std=c++17 -O2 extract_runs.cpp -o extract_runs && ./extract_runs src/w*.bin > runs.txt   # 233 blocks
python3 validate.py
python3 t19_bands.py runs.txt --jobs 4 > t19_bands.csv            # about 85 min on 4 cores
python3 t19_recompression.py runs.txt w05.bin:5 w05.bin:33 w06.bin:19 w10.bin:1 > t19_recompression.csv   # about 75 min
python3 analyse.py t19_bands.csv runs.txt > summary.txt
```

The window names in the CSVs are file names; the extractor numbers blocks as `wikidata_strata.csv` does.
