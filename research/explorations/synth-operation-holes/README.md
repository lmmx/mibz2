# Synthesis with holes: result

**STOP for the one new operation built.** Nested strip composition builds Open's bands and dictionary exactly,
with fewer than half the shipped nodes and no elimination, and takes about twice as long. The rule was
frozen in [PLAN.md](PLAN.md) before timing. No `src/` change; no i9 run is asked for.

## The pricer

`python3 holes.py` (3 s) gives the existing enumerator the whole span, from bits to checked output, at the cost
map's 0.5.35 stage prices. It then adds one empty operation at a time. A signature is refuted if two of the
4,476 exhaustive small blocks agree on all it reads and differ on what it writes. Budgets are forecasts.

| control | result |
|---|---|
| #3940, `Syms -> ThinQ + Strips` | possible; budget 57.6 ms, body 45.6 ms (x1 CPU): affordable |
| #3993, ordered phrase columns | budget 2.82 and 2.06 ns a run, bodies at least 8.77 and 6.78: rejected |

The first run called #3940 impossible, because the check left the block header (primary, strip limit) out of
what an operation reads. With it in, 198 of 234 signatures are possible and 36 refuted. The #3940 body price
comes from that PR's own VM laps, so this control tests the signature and the arithmetic, not the price.

The largest budgets that do not simply contain a neighbour's (x1 CPU ms, `10t_par_fused`, after the 3% bar):

| hole | budget | nearest record |
|---|---:|---|
| `Links -> Output` | 90.6 | chase and spelling: `deferred-tour-writer-cost`, `wide-lane-chase`, `chase-prefetch-under-spelling`, all STOP |
| `RawRuns -> Runs` (bits to runs) | 65.1 | `rle2-executing-huff-front`, STOP |
| `Syms -> ThinQ + Strips` | 57.6 | #3940, small gain on the i9, open |
| `Strips -> Bands` | 39.8 | no body without elimination that avoids copying exits: built here |
| `ThinQ + Bands -> Tour` | 39.0 | walking bands in place of links, STOP |
| `ThinQ + Bands -> Links` | 0.9 | wiring alone cannot pay |
| `Strips -> Arena` | 0.8 | the arena alone cannot pay |

This matching was by hand. A longer hole, such as `Syms -> ThinQ + Bands`, has a larger budget, but no body here
does better than its parts.

## The body

A strip's image lies inside one strip 83.2% of the time. So compose it with that strip, whose own steps are
already composed; cut it only where it straddles.

| 233 Wikidata Open blocks, x1 | shipped | nested |
|---|---:|---:|
| nodes | 1,802,974 | 863,799 |
| dependent steps | 2,668,970 | 1,052,020 compositions + 446,349 hops |
| bands (same end, row and word) | 827,858 | 827,858 |

| VM, one core, 15 paired rounds | body / shipped | range |
|---|---:|---|
| v1: every piece of an image stored | 1.971 | 1.871 to 1.988 |
| v2, the one rescue: end pieces only, words grown in place | 2.103 | 2.075 to 2.124 |
| needed | 0.832 | |

**Why.** On 14 blocks under callgrind, v1 runs 1.52 times the shipped instructions and 2.57 times the simulated
branch mispredictions. Where an image is cut depends on the data, so each lookup, cut and return is a guess.
Elimination takes more steps, but each is the same short comparison. Counting steps, as the frozen plan did
before timing, missed this.

v2 cut the word bytes written from 59.2 to 12.9 MB and was slower, so copying was not the cost.

## What this does not show

- Times are from a 4-vCPU Xeon VM, default build, not the i9. The JCC-32B build, held-out blocks, cyclic
  blocks and the exhaustive small suite were not run on the body: it had already failed.
- **Order.** PLAN.md put the controls before any body. The body was built and timed first.
- The body is safe Rust and the shipped elimination is not. Bounds checks are part of the ratio and were not
  separated. They do not explain the mispredictions.
- `open-strip-chain-precollapse` already had the exact-chain part (36.1% of strips). Containment and nesting
  are the new parts, as far as the ledger shows.

## What a next body would need

The hole is still worth 39.8 ms. A body must cut work without adding data-dependent branches, so price
mispredictions beside steps before writing one.

## Files

`census/` counts and exactness; `body/` both versions, the paired timer and `stage.py`, which stages them into a
copy of the decoder; `results/` outputs.
