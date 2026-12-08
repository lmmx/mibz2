# Encoder provenance beyond libbzip2: 7-Zip's block splitting, and runt shape

Explore, 30 November 2026, master `78ce5166`, 4-vCPU cloud VM (no i9 transfer claimed).
The rule (`rule.txt`) was frozen before any data.

## Question

The map covers lbzip2/pbzip2 provenance: runt slot dilution (`runt-exempt-window-rows`)
and multistream heads (`multistream-head-split`). Nothing on it covers 7-Zip's BZip2
encoder. At `-mx=9` that encoder optimises in several passes and splits a block whenever
the halves compress smaller. Does that encoder change correctness or decode cost?

## Setup

- **Corpora.** Two 48 MiB cuts: `text` is `git archive HEAD` of this repository, and
  `bin` is a tar of `/usr/lib/x86_64-linux-gnu`. Digests are in `sha256.txt`.
- **Encoders.** bzip2 1.0.8 `-9` (the reference), lbzip2 2.5 `-9 -n4`, pbzip2 `-9 -p4`,
  7-Zip 23.01 `-tbzip2 -mmt=1` at `-mx=5` and at `-mx=9`. All ten files round-trip
  through `bzip2 -d`.
- **Decoder.** `target/release/examples/bzcat` (default features), timed in 9
  interleaved rounds at t=1 and t=4 (`harness.py`, `rows.jsonl`, `analyse.py`, `table.txt`).
- **Census.** `census/main.rs` is a throwaway program over `mibz2::scan` that parses block
  headers. Per-block decoded sizes come from `bzip2recover` (`census/*.recsizes.tsv`).

## Results

1. **Correctness: 20/20 cells byte-exact** (2 corpora x 5 encoders x t = 1, 4). Two
   paths the reference never exercises are covered here:
   - lbzip2 writes **18- and 19-bit codes** on text (4 of 56 blocks), which libbzip2's
     17-bit cap never produces. They reach the 2nd-level `SubLut` and decode exactly.
   - 7-Zip `-mx=9` writes blocks with **2-5 tables**; libbzip2 always writes 6 at this
     size.
2. **Structure, 7-Zip `-mx=9` on `bin`.** The file has 333 blocks against bzip2's 56.
   Of these, 265 are split pieces of about 14 KB decoded (min 14,062 B, median
   14,345 B), and they come in **consecutive runs**, one split block at a time.
   lbzip2/pbzip2 instead put one tail runt of about 600 B after almost every full block
   (44 of 100 blocks), which alternates F R F R.
3. **Cost, under the frozen rule.** The 7-Zip files are null at both `t` on both corpora,
   whatever their block count. The only MATERIAL cells are `bin` lbzip2 at t = 1 (1.327
   [1.219, 1.330]) and at t = 4 (1.144), and `bin` pbzip2 at t = 1 (1.241). Text is null
   for every encoder.
4. **The t = 1 verdict is a harness artefact.** This finding is descriptive and was made
   after the rule's data (`slots.py`, `slots.txt`, 7 rounds, medians only). `bzcat`
   defaults to `2 x threads` slots, while production uses `SLOTS_PER_THREAD = 4`.

   | t | slots | lbzip2/bzip2 | 7z9/bzip2 |
   |---|---:|---:|---:|
   | 1 | 2 | 1.286 | 1.060 |
   | 1 | 4 (production) | 0.975 | 0.987 |
   | 1 | 8 | 1.002 | 1.017 |
   | 4 | 8 | 1.107 | 1.092 |
   | 4 | 16 (production) | **1.158** | 0.987 |
   | 4 | 32 | 1.005 | 1.030 |

   At 2 slots and one worker, an alternating runt holds the only spare place, so the
   scanner cannot run ahead into the next full block. Scan and decode then serialise.
   At production's slot count the penalty disappears at t = 1. It **persists at t = 4,
   s = 16 (about +16% on this binary corpus)** and disappears at s = 32. This is the
   window dilution of `runt-exempt-window-rows`. The 44%-runt, strictly alternating
   binary corpus gives a larger effect than the 3-5% that claim measured on Wikidata.

## What it means

- **Runt shape matters as well as runt count.** 265 grouped 14 KB pieces cost nothing.
  44 alternating 600 B runts cost about 16% at production t = 4. That claim's
  `RUNT_ROWS = 1_200` classifier exempts the second kind and not the first, which is the
  right split: the 7-Zip pieces need no exemption.
- **The ad hoc caveat.** `bzcat THREADS` without an explicit `SLOTS` argument is not
  the production configuration. Pass `4 x threads` when using it for timing. No
  `bench/` or `.just` recipe calls it (checked by grep).
- No defect was found. No new claim was opened, given the elevated consolidation
  pressure. The evidence was added to `runt-exempt-window-rows`.
