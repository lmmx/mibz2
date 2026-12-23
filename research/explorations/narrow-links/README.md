# narrow-links: sixteen-bit links at unchanged m — census and kill on paper

*Claim `narrow-links`, 18 December 2026. Exploratory record only (prototype rule R1): no `src/`
change on master, no production gate touched.*

## Question

Use 16-bit links on Open blocks whose retained rows m < 65,536 and 32-bit links otherwise, with
m and the dictionary unchanged. The claim asked for a census first: Neon A2 reported that 232 of
233 blocks need 17–18 bits for `next` alone, which conflicts with the owner's count of about 143
eligible blocks. Which quantity bounds a link, and how many blocks qualify?

## What a link holds

At this pin (`origin/master` e1f06c29500), each entry of `edges[..m]` that the walk reads
(`out_tail_tour::chase_pages`, `lanes::walk`, `walk_slices`) packs two fields into one `u32`:
`(code << bits) | next`. `next` is a retained row (`< m`) and `bits` is the width that holds it.
`code` is the dictionary word the step spells (`stop = (u32::MAX >> bits).min(u16::MAX)` caps
it). Both are on the chase's critical path: `next` feeds the next load, and `code` goes into the
page tape on the same step. So a 16-bit link must hold `next` and `code` together.

## Census

Method: the patch [`census.patch`](census.patch), applied to a scratch worktree at e1f06c29500,
prints m, `bits`, the dictionary size, the largest code and largest `next`, and a histogram of
`|next - row|` straight after `construct_capped` succeeds. It ran over the pinned corpus
`corpora/wikidata.bz2` (SHA-256 82f65ace…, built with `bench/wikidata.py build` from the
`bench-data` windows), with `examples/bzcat 4` (the one-thread route takes no Open block). The
decoded output's SHA-256 matched `bzip2 -dc` (3f075e30…). 233 Open blocks constructed, none
refused, none with a predecessor or extra slices. One row a block in
[`results/census.tsv`](results/census.tsv) (row order is completion order under four threads,
not stream order).

| Quantity | Value |
|---|---|
| Retained rows m | min 65,112; median 101,980; mean 114,024; max 231,600 |
| m ≤ 65,536 | **1 of 233** |
| `next` bits | 16 on 1 block, 17 on 186, 18 on 46 |
| Code bits (largest code used) | 10 on 4, 11 on 202, 12 on 27 (dictionary 616–3,541 words, median 1,582) |
| Bits a link needs (`next` + code) | 26 on 1, 27 on 2, 28 on 182, 29 on 24, 30 on 24 |
| `links` bytes | mean 445.4 KiB a block (Neon's 446 KiB) |
| `|next - row|` < 2^15 / < 2^16 | 62.2% / 85.4% of all links |

### The 143 blocks reconciled

The owner's count is [research/performance-model/README.md](../../performance-model/README.md)
§"A counted caution": "Under a uniform 38.7% cut, only 143 of the 233 Open blocks fall under
65,536 kept rows." The census reproduces it exactly: m × (1 − 0.387) < 65,536 on **143** blocks
(column `m_after_idea4_cut`). The 143 are blocks that would qualify *after idea 4's row cut* —
the fanout-1 unsplit-run merge that #3654 stopped (7.65× dictionary inflation). This claim
forbids that cut (unchanged m), so the bound is m itself, and Neon A2's reading stands: one
block in 233 has a `next` that fits 16 bits.

## Projection (frozen before any build; R2)

No layout within the claim's scope (width chosen per block from m, unchanged m and dictionary,
plain `u16` loads, no packing or RMW) reaches the 8.5% floor:

1. **One packed 16-bit link** (`next` and code together): needs 26–30 bits. Qualifies on **0**
   blocks.
2. **Split arrays** (`u16 next[m]` on the chase path, codes in a second `u16` array read off the
   critical path): qualifies on **1** block, and the total stays 4 bytes a row, so only the
   dependent chain's footprint halves there. Neon A2's `--scale links=1/2` (all 233 blocks,
   whole table halved) projected about 6–8% of a whole decode; scaled to the qualifying share
   that is about 8% × 1/233 ≈ **0.03%** (an upper bound: the split layout halves less than the
   whole table).
3. **16-bit relative `next`** (`next - row`, signed): plain loads cover 62.2% of links; the rest
   need an escape, which is a branch or a second load on the serial chase — outside "plain u16
   loads", and the dependent-path cost #3654 and dead-ends row 69 (`packed-u16-link`, +8..+10 ms
   from RMW on the serial chase) already price against it.
4. **Three-byte links** are the nearest in-scope width that every block can use (24 bits would
   still miss 182 of 233 blocks, which need 26–30 bits) and were screened already: Neon A2
   `links=3/4` −5.2% walk, #3661 a5 −6.2%, both under the floor.

Projected whole-decode gain on the qualifying blocks: ≈0.03% (default and 32-byte-aligned builds
alike, since nothing is built). Composed with `wide-lane-chase`: nothing to compose — no block
but one carries a narrower link.

## Verdict

**KILL on paper** under the frozen rule ("Kill without building if the census and projection put
it under the floor on the qualifying blocks"). No prototype, VM timing or i9 recipe follows
(R4–R6 not reached). The properties the projectors cannot see (R2) do not arise: no deliverable,
emission order or register allocation changed.

What would reopen it: a construction that cuts m below 65,536 on most blocks *without* growing
the dictionary (idea 4's cut did, and stopped), or a code field narrow enough to share 16 bits
with `next` — neither exists at this pin. A wider-index layout is not a narrow link.

## Reproduce

```sh
git worktree add /tmp/nl e1f06c29500 && git -C /tmp/nl apply "$PWD/research/explorations/narrow-links/census.patch"
(cd /tmp/nl && CARGO_TARGET_DIR=$PWD/target-nlc cargo build --release --example bzcat)
NARROW_LINKS_CENSUS=1 /tmp/nl/target-nlc/release/examples/bzcat 4 < corpora/wikidata.bz2 2> nlc.raw > /dev/null
```
