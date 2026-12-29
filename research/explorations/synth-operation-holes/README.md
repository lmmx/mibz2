# Synthesis with holes: result

**STOP for the one new operation built.** Nested strip composition builds Open's bands and dictionary exactly,
with fewer than half the shipped nodes and no elimination, and takes about twice as long. The rule was
frozen in [PLAN.md](PLAN.md) before timing. No `src/` change; no i9 run is asked for.

**STOP for twin copies (part 2, links to output).** Copying output from an adjacent rank's strand is exact
and keeps the tour's state, but leaves 76% of link reads. The bookkeeping that makes it exact triples the chase,
3.21 times on the VM, 71.7 ms projected against 17.6 allowed.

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

## Part 2: links to output, copies in place of visits

`Links -> Output` is the largest hole: 159.9 ms on `10t_direct` and 90.6 ms on `10t_par_fused`. The fresh-output floors are
charged before any body is credited:
- first touch, 41.3 ms, on `10t_direct` only;
- CRC, 10.1 ms;
- byte stores, 3.6 ms.

That leaves 104.9 and 77.0 ms. Most of what remains is per visit:
- the chase, 1.6 ns a row;
- spelling, about 2.6 ns a row, besides its per-byte part.

So the operation sought is one that removes visits. It must not encode the same chase another way.

**Copies.** A copy of earlier output replaces every visit it covers. LZ77 phrases on Wikidata average 42.5 bytes
against Open's 7.89 bytes a visit (`links/copy_parse_bound.py`, 12 pieces of 900,000 bytes, three corpus positions).
Given free, as an oracle, an LZ77 parse would be worth 96.2 ms net on `10t_direct`. No decoder can have it:
- the parse needs suffix positions and LCPs;
- every resumed phrase needs the tour's state, a rank, at its end.

Both are the chase's output.

**The copy a decoder can follow.** At rank x, the strand on x - 1 or x + 1 spells the same text for as long as
every step is a twin: two adjacent ranks with one word and consecutive links. The decoder can test that from
its own links and codes, and it keeps the tour's state, because the target's rank is the source's plus or minus
one. Every copy in the census (`census/src/bin/twins.rs`, all 233 blocks) is asserted exact.

| copies (233 blocks) | link reads left | spellings left | copies | bytes copied |
|---|---:|---:|---:|---:|
| full-row adjacency, source earlier (not followable) | 0.686 | 0.624 | 1.67 M | 34.4% |
| twins, source earlier in the text | 0.712 | 0.693 | 0.50 M | 25.5% |
| twins, source already stepped by the twelve lanes | 0.760 | 0.744 | 0.42 M | 21.2% |

Twins are much rarer than bands suggest. 16.5 M adjacent pairs of the 26.6 M break, against 0.83 M bands,
so bands are not runs of twins.

**Price, then screen.** The frozen pricing scheme passes the lane-timed twins at 19.0 ms on `10t_direct`, against a
bar of 10.6 ms. That scheme leaves out what every chased visit must then do:
- log its rank;
- scatter it to its visit;
- probe both neighbours wherever a twin bit allows a copy.

The screen frozen next (PLAN.md) times exactly that work, on the real links of all 233 blocks:

| VM, one worker, 10 paired rounds | per pass | ratio |
|---|---:|---:|
| plain twelve-lane chase | 167.6 ms | 1 |
| plus twin bits, rank log, scatter and probes, no copies | 540.0 ms | **3.213** [3.160, 3.328] |

The projected cost added to the chased visits is 71.7 ms. The rule stopped at 17.6, the saving less the bar. **STOP:**
the bookkeeping that keeps a copy exact costs about 2.5 times what the copies save. Under callgrind (14 blocks) the probe runs 2.79 times the instructions and 2.04 times
the simulated conditional mispredictions of the plain chase.

**What this leaves.** A copy can skip visits only if the decoder knows where the copy ends in the tour. Twins
keep that state, but they are short, and the decoder pays for them at every visit, copied or not. Long copies
need state at each phrase end, about one rank per 42 bytes. That needs a construction that produces ranks at
phrase ends without the chase, and this ledger has none. Such a constructor must cost under 85.7 ms
(the oracle's 96.2 ms less the bar), with output, first touch and CRC already charged. Prior records:
- `packed-pair-walk-l3` found that a doubled map's build dominates;
- `word-capped-labelled-doubling` found that a constructor must be sublinear in m or fused into the constructor.

## Files

`census/` counts and exactness (`src/bin/adjacent.rs` and `twins.rs` for part 2, `twinscreen.rs` its screen);
`links/` the copy-parse bound; `body/` both versions, the paired timer and `stage.py`, which stages them into a
copy of the decoder; `results/` outputs.
