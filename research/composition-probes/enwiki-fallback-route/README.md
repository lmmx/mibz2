# English Wikipedia's fallback route: folding letters into the table (STOP)

Investigation `decoder-composition--enwiki-fallback-route`, 24 December 2026. English Wikipedia articles are a
secondary target ([decision](../../../docs/journal/decisions.md)); Wikidata x4 stays the objective and is measured
apart. The mechanism, predictions and rule were pushed in [PREDICTIONS.md](PREDICTIONS.md) before the prototype ran.

**Verdict: STOP.** The rule needed the inversion under 0.95 of shipped. It is 1.26.

## Where the time goes

Twelve windows of 2 MB, evenly spaced over `enwiki-20261201-pages-articles.xml.bz2`, are pinned by byte range and SHA-256 in
[results/windows.tsv](results/windows.tsv): 108 blocks, 97.2 MB decoded. One worker on a cloud VM, shipped code, ns a
decoded byte: Huffman 0.97, MTF front 0.81, table fill 0.75, **walk 2.57**, RLE1 plan 0.12, finish 0.33. No block takes the column route.

## Result

Seven letters folded, against shipped, three rounds, best of four calls in each
([results/stages.tsv](results/stages.tsv)):

| | quantity | predicted | measured |
|---|---|---|---|
| E1 | steps a row | 0.72 | 0.715 |
| E2 | fold pass, ns/B | 0.35 | **1.08 to 1.13** |
| E3 | fill + fold + walk + join | 0.88 | **1.255 to 1.275** |
| E4 | whole call, one worker | 0.93 | **1.12 to 1.19** |

- The fold pass costs three times its prediction. A first form took about 1.4 to 1.5; gathering each chunk's
  tagged records before folding them, the one repair made, brought it to 1.1.
- The walk with its join is only 5 to 9% shorter, for 28% fewer steps, and the join is 15% of it.
- So the design fails even with a free fold pass: the inversion would be 0.93 to 0.95, about 3% of the call.
- With no letter folded the walk is 23 to 44% slower than the shipped one, so the 16-bit tokens and their join are a cost of their own.

Output equals libbzip2's on all twelve windows at one and four workers, with 0, 3 and 7 letters.

## What is not claimed

- Speed at four workers was not measured: the rule stops on the one-worker inversion.
- The rounds were not randomised and had no A/A. The miss is about 30 points, far outside their spread.
- The cause of the fold pass's cost was not measured; no counters were read.
- The held-out windows were not looked at, so they stay usable.

## What remains

The target stays open. The walk is 44% of the call and one dependent row a step; the closed ways to shorten it are
the composed two-step tables (`dead-ends.tsv`: `tiled-lf2-segmented`, `segmented-inplace-lfk`) and now this one. Huffman and the MTF front are
another 32%, unexamined here on this data.

## Reproduce

`prototype.patch` applies to `9eaca3b5`. Fetch each byte range, cut it to whole blocks with
`examples/windows OUT RAW`, then `FOLD=7 cargo run --release --example st -- 4 FILES`; leave `FOLD` unset for the
shipped walk. `CHECK=1` compares with `FILE.out`, the decoded bytes. In its output `program` is the fold pass and `symbols` is the join in ns.
