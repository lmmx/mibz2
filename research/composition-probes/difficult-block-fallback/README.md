# Open refuses no block across the Wikidata dump: the refused ones are at its very start

Investigation `decoder-composition--difficult-block-fallback`, 24 December 2026, source `8cc3954e`. Exact block
counts, and one-core times on a 4-core VM. No i9 run and no `src/` change. Predictions and the frozen rules:
[PREDICTIONS.md](PREDICTIONS.md).

## Result

- **No block is over the retained-row cap.** 288 windows spread over the whole 104.6 GB dump hold 9,849 full
  blocks (8.9 GB decoded). None exceeds 0.27 n; the largest is 0.265 n. The one-sided 95% upper bound is 0.030% of
  blocks, or 1.03% of windows.
- **The refused blocks are a feature of the start of the file.** Its first 60 MiB has 20 of 703 over the cap, and mean
  retained rows of 0.224 n. The windows average 0.123 n. Each tenth of the dump averages 0.113 to 0.131 n.
- **The benchmark file is typical.** Its mean is 0.127 n and it has no refused block, like the dump. #3932 said
  it hides a cost that real Wikidata pays; that holds only for the start of the dump.
- **STOP, by the frozen rule**, for any Wikidata mechanism that acts only on refused blocks. Nothing was built.

| | windows | full blocks | over the cap | capture declined | mean m/n | off the program, share of time |
|---|--:|--:|--:|--:|--:|--:|
| round 0 | 24 | 1,975 | 0 | 0 | 0.118 | 0 |
| round 1 | 72 | 4,249 | 0 | 1 | 0.124 | 0.03% |
| round 2 | 192 | 3,625 | 0 | 11 | 0.123 | 0.66% |
| **all windows** | **288** | **9,849** | **0** | **12** | **0.123** | **0.25%** |
| first 60 MiB | | 703 | 20 | 0 | 0.224 | 6.1% |

## The rules, applied

**Refused blocks, under 1% of block time: STOP.** Rounds 0 and 1, which the rule names, have one block of 6,224 off
the program: at most 0.076% of blocks. With round 2 it is 12 of 9,849, at most 0.197%, at 2.1 times a program block's
time: about 0.4%, for a replacement that costs nothing. For blocks over the cap alone, at the 7.4 ms they take in the
first 60 MiB, the bound is about 0.12%.

Blocks in one window are alike, so the block bound is too tight. The window bound does not assume otherwise: at most
1.03% of windows hold a block over the cap. If all of those were like the start of the dump, the cost would be about 0.06%.

**Blocks that barely pass, under 1%: STOP.** The costs only they pay:

- The scan before Open runs at `r/n >= 0.15`: 23 of 9,849 blocks. At #3928's 2.07 ns a record that is at most
  0.4 ms each, 0.05% of block time.
- The limit checked inside the first pass costs nothing measurable. On 260 blocks at `0.10 <= r/n < 0.15`, removing it
  gives a median of 1.003 of shipped, with the A/A at 1.014 in total (`results/cap-check.txt`).
- Blocks at 0.20 n and up take 10.9% of block time, but on ordinary Open work: more rows, more symbols. That is not
  rejected or repeated work.

**The 12 declined captures** have few retained rows (0.04 to 0.14 n), so a cap would not find them. Ten stop at
`edited_length`'s entry check, before any search; which clause of it was not isolated. Two stop at its guards. All
leave the construction intact, so #3935's first commit already covers them.

## What it changes

- **#3935's third commit (the 0.30 n cap)** has at most about 0.1% to gain over a whole dump, against `runs` 3.0%
  slower with 14% more memory. Its frozen i9 rule tests the first 1,200 blocks of a dump, so it can pass on a
  gain that a whole-dump decode does not have. Recommendation: merge the first two commits on their own rule and leave
  the third out.
- **"1,200 distinct blocks" is not a sample of Wikidata.** Every recipe using that prefix over-weights dense
  blocks. It remains a good stress input for them. For a claim about the dump, use the windows in `results/windows.tsv`.
- **#3928** saves its scan on 0.23% of Wikidata blocks, not the 1.3% of time expected from the prefix.

**Wikidata x4:** no effect. It has no refused block, and nothing here changes the decoder.

## Where the fallback does matter

Four windows of 3 MB from each of three other Wikimedia dumps, described and not judged:

| dump | full blocks | on Open's program | m/n mean | ms a block off the program |
|---|--:|--:|--:|--:|
| English Wikipedia articles, XML | 57 | 2 | 0.532 | 8.2 |
| Wikidata `truthy`, N-Triples | 280 | 278 | 0.128 | 2.8 |
| Wikidata lexemes, JSON | 135 | 135 | 0.207 | none |

**On English Wikipedia the fallback is 99% of block time.** Forcing Open there is no answer: 17 and 25 ms to plan a
block against 5.6 and 6.5 (two windows; `results/forced-open.txt`). Of the 55 blocks off the program, 53 are over the r/n limit, so no cap on
retained rows reaches them. A faster fallback would have to be judged on that data; this investigation required a Wikidata budget.

## Limits

- One dump, 23 December 2026 (ETag `6b2c00bb-1859838e5c`), sampled at 0.48% of its bytes.
- Rounds 1 and 2 were timed once a block. The verdicts rest on counts, and the times only weight them.
- The 60 MiB prefix is shorter than the 3,532 blocks #3932 counted, whose last 1,749 had no refusal.
- `latest-all.json.bz2` is replaced weekly. The hashes identify these bytes; the same offsets in a later dump will differ.

## Files

`census.py` prints the table from `results/blocks.tsv.gz` (every block: window, stored CRC, n, records, retained
rows, strips, route, times). `results/windows.tsv` has each window's offset, length and SHA-256. The probe is
`../open-admission-recrossover/overlay.py` and its `adm.rs`, applied to `8cc3954e`; `examples/windows.rs` cut the windows
into streams, checking each block's CRC. Its later comparison with lbzip2 did not run, as lbzip2 was not installed.
