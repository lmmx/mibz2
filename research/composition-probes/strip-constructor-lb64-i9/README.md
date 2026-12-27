# Which strip constructor, and does width-class spelling add to it?

One registered i9 comparison, [bench-strip-constructor-lb64-i9](../../../bench/cooperative/bench-strip-constructor-lb64-i9.json),
in place of the unrun ones in #4105 and #4106.

**Result, 26 December 2026: H81 passes and is taken, b2v9 passes, LB64 stops.** On Wikidata ×4 H81
takes 0.9918 [0.9884, 0.9951] of stock's time, about 1 ms, and LB64 1.0332 [1.0290, 1.0373].
[The read-back](../../../frontier/deltas/2026-12-26-strip-constructor-lb64-readback.md) has the
figures. What follows was frozen before the run, but for this paragraph, the one on `src/` below, and the
name of the base: it said "the decoder of 0.5.38" and left out #4027, which every arm has.

The number at stake is one fresh public `decode_parallel` of Wikidata ×4 (838,800,784 bytes) at ten
unrestricted workers on the i9-10900K: 125.77 ms for 0.5.38, and 83.88 ms at 10 GB/s.

## The four sources

All start from master at `29ce1ebc82` (0.5.38 and #4027) and are built as shipped: default
features, no target flags. [`i9/arms.py`](i9/arms.py) makes each from git and one patch, and refuses
any source whose digest differs.

| arm | change | unsafe added |
|---|---|---|
| `stock` | none | |
| `h81` | [H81](patches/h81.patch): the inverse BWT's strips are linked in one pass that also places the RLE1 candidates, so the later scan of every spelled word goes | none |
| `b2v9` | [b2v9](patches/b2v9.patch): the same result from three short passes (domain, image, merge of the gaps) instead of H81's one branchy pass | none |
| `lb64` | [LB64 on b2v9](patches/lb64.patch): words are numbered by width class, so a page is spelled without a width lookup, and CRC seeds of long words are computed once | two calls, below |

At the run's pin `src/` held b2v9, byte for byte the `b2v9` arm. H81 was taken, so its patch has
replaced it and `src/` is byte for byte the `h81` arm: what merges is what was measured. The run
read none of it: every arm is built from git and a patch.

What the ports changed from #4105 and #4106:

- Settled-front blocks (#4027) use the same constructor without RLE1 candidates. They keep stock's.
- #4106's b2v9 had lost the check that every link names a strip, which the unsafe elimination
  after it relies on. It is back, with a test that a stale id is refused in both constructors.
- Both constructors used `as_chunks`, newer than the crate's Rust 1.80. The replacement costs
  0.15–0.3% of the counts below, in both.
- LB64 is chosen at run time from the CPU's features. #4105 compiled every arm for AVX2, which also
  sped its stock arm up. The two `unsafe` blocks are the calls into its AVX2 and PCLMULQDQ
  functions, each behind a proof token that only detection makes. It still needs restating for
  Rust 1.80 and an independent unsafe review before it can ship.
- LB64 stops trying after three refused blocks in a row and tries again fifteen blocks later. On
  the distinct blocks of h06 only 4 of 136 blocks accept it, and it was paying for the other 132.

## Counts on one base

Callgrind over the planning and finishing of every block, one worker. `U` weighs instructions/4,
branch mispredictions ×14 and cache misses. These are model figures, not times. The other
weightings and the parts are in [`results/counts.tsv`](results/counts.tsv).

| ratio of U | Wikidata D | J | h06 D | J |
|---|--:|--:|--:|--:|
| h81 / stock | 0.9647 | 0.9638 | 0.9765 | 0.9755 |
| b2v9 / stock | 0.9622 | 0.9612 | 0.9756 | 0.9742 |
| b2v9 / h81 | 0.9974 | 0.9973 | 0.9992 | 0.9987 |
| lb64 / b2v9 | 0.9834 | 0.9862 | 1.0008 | 1.0015 |
| lb64 / stock | 0.9462 | 0.9479 | 0.9764 | 0.9756 |

**H81 or b2v9.** The counts do not decide it. b2v9 executes 13.7 million more instructions on
Wikidata and mispredicts 458,000 fewer branches, so it is ahead only if a misprediction costs more
than about 9 cycles, its extra cache misses included; counting instructions alone, H81 leads by 0.6%.
Both therefore run.

**LB64 on h06.** #4105 had it 0.53–0.59% worse than H81 alone. The pause brings that to 0.08–0.15%
worse than b2v9. It is still a loss in the model, and the rule treats a measured one as a loss.

## Forecast

Carrying 60% of each difference to `api_s`, for ×4 in D and J:

| | D | J | at 125.77 ms |
|---|--:|--:|--:|
| h81 / stock | 0.979 | 0.978 | −2.7 ms |
| b2v9 / stock | 0.977 | 0.977 | −2.9 ms |
| lb64 / b2v9 | 0.990 | 0.992 | −1.1 ms |
| lb64 / stock | 0.968 | 0.969 | −4.0 ms |

The 60% is a planning guess and no measurement supports it. If it all holds, LB64 on b2v9 reaches
about 121.8 ms, a tenth of the way to 83.88 ms.

## Rounds

Four batches of 32 rounds: 128 pairs in each layout. Earlier i9 comparisons at this cell had a
paired standard deviation of 1.7 to 3.2% on ×4, and 3.0% (1.6 to 4.3%) over thirteen pairs of arms
(#4104). At 3.0% the pooled 95% interval is ±0.40%, against a smallest forecast of 0.9% for LB64
over b2v9; at 4.3% it is ±0.57%. The 0.2% between the constructors will not be resolved, and the
rule says what happens then.

At about 16 s a round, with builds and settling, the run should take about 42 minutes. There is no
pause between runs (`--settle 0`). The comparison of 17 December kept 2 s because unpinned pairs
spread wider without it, but over 9,216 runs that is another five hours. The machine settles once
before each batch. The short guards will be noisier for it, and a noisy guard is less likely to
show a loss, so every guard's interval is read out with the verdict.

## Rule

[`i9/score.py`](i9/score.py) is the rule and [`i9/validate.py`](i9/validate.py) tests it on
synthetic attempts. Per round it takes log(new/old) of `api_s`, the time of the public call alone.
It reports the geometric mean and a 95% *t* interval over the sixteen eight-round cycles, in which
every arm takes every position once, for each layout and for their average.

1. An arm is **faster** if its ×4 mean is below 1 in both layouts and the pooled interval lies
   below 1. The constructors are judged against stock, LB64 against stock and against b2v9.
2. A guard **loses** if its pooled interval lies above 1, for Wikidata ×1 and h06. For text, runs,
   pattern, records, random and onebyte the mean must also be above 1.015. Peak memory loses above
   1.05 on any input.
3. Faster and no loss is **PASS**. Faster with a loss is **LOSS**: Louis decides, and nothing is
   waived here. Anything else is **STOP**.
4. If both constructors pass, the one with the lower ×4 mean is taken. With LB64 passing too,
   b2v9 stays unless H81's lead is resolved, because LB64 is measured only on b2v9.
   LB64 goes forward only if b2v9 passes and is the one taken. Otherwise its PASS becomes
   **WAITS**: nothing opens from this run, not b2v9 with LB64 as one change either, and LB64 needs
   its own comparison on whatever constructor ships.
5. LB64 against b2v9 on h06 is printed on its own, whatever the verdict.

One attempt. A constructor's PASS sends its production PR to the normal gates. LB64's PASS only
opens a production PR, with its own unsafe review.

## Inputs

All nine run in every round and all nine are scored. ×4 is `corpora/wikidata.bz2` joined four times,
h06 the 142 whole blocks in the first 12 MiB of one window of the December dump, all distinct. Both
are written while the arms are being validated, before the first round, and checked by digest. The
timed process only opens a finished file. Every arm runs `mibz2-whole`, the public
`decode_parallel` into a fresh `Vec`.

## Checks

[`results/checks.txt`](results/checks.txt) lists them with their outcome. To repeat the registration's own,
`just validate-bench-strip-constructor-lb64-i9`; the counts, `lab/build.sh`, `lab/count.sh` and
`lab/score.py`. To score a finished attempt:

```sh
python3 -B research/composition-probes/strip-constructor-lb64-i9/i9/score.py EVIDENCE_DIR PIN
```
