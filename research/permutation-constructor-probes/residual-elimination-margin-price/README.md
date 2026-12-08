# Eliminating Open's width-1 residual: the margin price

- **Investigation:** `permutation-constructor-golf--residual-elimination-margin-price`, mechanism
  `width-one-strip-elimination-marginal-price`.
- **Registration:** [`registration.md`](registration.md), frozen at `e3a01772` before any data.
- **Verdict under the frozen rule: CLOSED.** At the width-1 margin (`LIMIT 1 -> 0`) Open's own
  elimination costs 8.26 times the walk it removes (`X = e/w`), and C+E rises by 361 ms on 233
  blocks. A selective elimination built on the endpoint step would need each step to cost about
  4 times less to break even (9.1 ns against 36.7 ns on this VM).

## What was asked

`piecewise-pair-composition` (#2795) recorded one `unknown`: whether the elimination could retain
fewer, longer-worded rows on the thin-run residual at a lower total cost than `LIMIT = 16`. The
residual is mostly width-1 `L`-runs, which Open's kept-set rule retains at every `LIMIT >= 1`. The
pinned LIMIT sweep ([rauzy-census results-2](../../../docs/journal/2026-11-24-algorithm-level/rauzy-census/results-2/README.md))
stops at `LIMIT = 2`, so the residual's own margin had never been priced.

Closest prior attempts, and what is new here:
- The rauzy-output LIMIT sweep (dead end, row 13) priced `LIMIT 2..64`, not 1 or 0.
- `selective-open-contraction` priced `LIMIT 8, 16, 32` and a trigram overlay, not the width-1 margin.
- `packed-pair-walk-l3` and `piecewise-pair-composition` priced doubling by a pass or by affine
  pieces; this prices the remaining producer they named, the elimination.

## Method

`src/main.rs` is `examples/rauzy_output_census.rs` at `de58e8b8` (the harness that produced the
pinned sweep, mirroring `src/open.rs`, `endpoint.rs` and `outq.rs`), plus a `margin` command for
`LIMIT` 0, 1, 2, 3 and 16 and a `build-corpus` command (`src/corpora.rs`, from packed-pair-walk-l3).
Every arm decodes every block byte-identical to `bwt::walk` before timing. Five interleaved
repeats, one pinned thread; environment and hashes in [`data/env.txt`](data/env.txt) and
[`data/SHA256SUMS`](data/SHA256SUMS); raw rows in [`data/margin.tsv`](data/margin.tsv); the
frozen rule is applied by [`summarize.py`](summarize.py) into [`data/summary.txt`](data/summary.txt).

## Results

**Exactness:** 233/233 Open blocks × 5 arms byte-identical, including `LIMIT 0` (every run a strip,
one retained row per block) and `LIMIT 1`. Counts at `LIMIT 2`, `3` and `16` reproduce the pinned
sweep exactly (`m` 14,055,081, 15,529,148 and 26,567,581; steps 9,009,727, 7,308,293 and 2,668,970).

**Timings** (all cells VALID; C+E spread 1.04–1.21; medians in ms over 209.7M rows):

| arm | A6a | A6b | A6c | A7 | C+E |
|---|---:|---:|---:|---:|---:|
| `LIMIT 0` | 42.4 | 914.7 | 0.3 | 17.1 | 974.7 |
| `LIMIT 1` | 72.9 | 436.5 | 38.4 | 66.8 | 613.5 |
| `LIMIT 2` | 62.0 | 239.3 | 30.8 | 72.0 | 404.2 |
| `LIMIT 3` | 60.5 | 195.6 | 30.5 | 77.0 | 364.8 |
| `LIMIT 16` (production) | 55.0 | 71.2 | 41.5 | 107.7 | 275.4 |

**Per-margin exchange rates:**

| margin | codes removed | steps added | steps/strip | ΔC+E ms | e ns/code | w ns/code | X = e/w | step ns | break-even step ns |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 16 -> 3 | 11,038,433 | 4,639,323 | 3.22 | +89.4 | 10.78 | 2.78 | 3.88 | 26.8 | 7.8 |
| 3 -> 2 | 1,474,067 | 1,701,434 | 3.46 | +39.4 | 30.90 | 3.43 | 9.01 | 25.7 | 1.9 |
| 2 -> 1 | 3,203,332 | 5,397,180 | 3.37 | +209.3 | 67.32 | 1.63 | 41.2 | 36.5 | none (wiring grows) |
| **1 -> 0** | **10,851,516** | **13,033,082** | **1.20** | **+361.2** | **37.75** | **4.57** | **8.26** | **36.7** | **9.1** |

`e` is the construction price per removed code (A6a + A6b + A6c), `w` the walk saving (−ΔA7). The
break-even step price credits every saving (A6a, A6c and A7) against the added steps.

Held-out 116 blocks (counts): the width-1 margin removes 5,303,672 codes for 6,419,859 added steps,
1.21 steps per strip, the same structure as the whole corpus.

## What it means

1. **The residual's elimination is the most expensive per code of any margin except 2 -> 1.**
   Width-1 strips are cheap in steps (1.20 per strip, against 3.2–3.5 for wider margins), but each
   removes only one code, and a removed code saves only 4.6 ns of walk plus 6.3 ns of first pass
   and wiring on this VM. The step costs 36.7 ns.
2. **No selection of width-1 strips can pay with this step.** A subset changes which strips are
   eliminated, not the price of a step. In aggregate a displaced code costs 1.20 steps, about 44 ns,
   against about 11 ns saved. A subset could pay only if its strips averaged below about 0.30 steps
   each. That per-strip distribution was not measured, so this is an aggregate observation, not a
   proof that every strip needs a step.
3. **Full contraction confirms the external benchmark.** `LIMIT 0` is Open's own complete
   construction (one retained row, every byte spelled by the elimination). It costs 3.54× the
   production C+E, in line with the 2.5–3.2× of the derived and top-3-gram complete constructors.
4. **The bar for any future residual route.** Through the endpoint machinery the residual can be
   displaced only by a step about 4× cheaper (≤ 9.1 ns against 36.7 ns here). Through anything else
   the bound from packed-pair-walk-l3 still applies: about 0.75 ns per row on its machine for a
   separate pass. The `unknown` left by piecewise-pair-composition is answered for Open's elimination.

## Limits

- One 4-vCPU cloud VM (Xeon 2.30 GHz, AVX2), wall clock, five repeats; not the i9 and not a decoder
  price. Ratios between phases on the i9 are unmeasured; a 4–8× gap is unlikely to close there, but
  that is an inference.
- The harness is the November research mirror of the production kernel. Production has since
  changed A6a and A6b (Slot8 first pass, register-cached elimination); a cheaper step on master would
  move the break-even. The pinned sweep used the same harness, so the comparison across margins is
  like for like.
- `LIMIT 0` and `1` are outside production's tested limits. They pass exactness here on all 233
  blocks; no malformed-input or B5 claim is made for them.
