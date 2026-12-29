# The five blocks and the 4,069 codes

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** Follow-up to [the five failed joins](../2026-12-29-tour-page-tail/investigation.md) and [the two reported totals](../2026-12-29-storage-effects/residual-search.md).

[233-block ledger](blocks.tsv) · [Full replay](replay.py) · [Quick audit](check_ledger.py) · [Audit output and every nonzero delta](summary.txt)

**The five blocks contribute zero to the 4,069-code difference.** Twenty other blocks explain it exactly. The five explain a separate net difference of 532 codes between plain spelling and the settled walk. The two sets are disjoint. All three counts agree on the other 208 Open blocks.

| What the counter does | Evacuated codes | Difference from the plain count |
|---|---:|---:|
| Check at page entry only | 8,139,476 | 4,069 fewer |
| Plain spelling, also check after a long word | 8,143,545 | 0 |
| Same two checks with in-place RLE1 settlement | 8,143,013 | 532 fewer |

The unit is an unread 16-bit code copied at the crossing. The first number reproduces the [spelling study’s aggregate](../2026-12-19-hot-loop-chain-spelling.md#L34-L46). The second matches the cost map **on every block**. The third is reconstructed. Its predicted evacuation load count, store count and byte volume all match the recorded settled walk **on every block**.

## One difference comes from where we check

The output grows towards pages of unread codes. Let `d` be the output position, `cnt` the number of valid codes on the current page, and `safe_top = n − 512 × num_pages` the beginning of the reserved page area. At page entry, spelling allows 16 bytes for each remaining code. If `d + 16 × cnt > safe_top`, the walker evacuates this page and everything after it.

The [width-stratified study](../../../research/composition-probes/width-stratified-swar-osf-spell/README.md#L55) reports the same 8,139,476 as the December 19 spelling article. Its [static census](../../../research/composition-probes/width-stratified-swar-osf-spell/stage0_census.py#L561-L582) makes that one decision per page, counts whole pages once the flag is set, then advances the simulated output by the actual lengths.

A word longer than 16 bytes can spend more than its allowance. The [plain Rust loop](../../../src/open/out_tail_tour.rs#L1314-L1338) checks again after consuming that word. If its end plus the allowance for the remaining codes crosses the boundary, the walker copies the suffix **after** the word, plus every later page. The [cost-map hook](../../../research/cost-map/patch_wt.py#L398-L409) counts what was copied as `bpos / 2`. Its [count driver](../../../research/cost-map/cost_driver.rs#L84-L94) uses plain decode.

On exactly 20 blocks that second check fires. In all 20, the page-entry census first fires on the *next* page. The difference is the unread suffix of one page per block. For a valid page length `c` and triggering word number `j` counted from one, it is `c − j`. Two triggering pages have fewer than 256 valid codes. Using a fixed 256 for every page would be wrong.

| Block | Extra codes | Block | Extra codes | Block | Extra codes | Block | Extra codes |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 19 | 24 | 57 | 82 | 252 | 242 | 355 | 184 |
| 29 | 244 | 141 | 248 | 261 | 203 | 361 | 220 |
| 30 | 239 | 178 | 247 | 293 | 132 | 367 | 94 |
| 35 | 244 | 216 | 253 | 307 | 250 | 381 | 230 |
| 54 | 253 | 244 | 241 | 335 | 221 | 417 | 218 |

For example, block 19 starts page 322 (zero-based) with 762 bytes of spare room under the entry test. Word 232 is 899 bytes long. After it, allowing for the remaining 24 codes would exceed the boundary by 77 bytes. The cost map counts 17,444 codes. Waiting until page 323 counts 17,420. Across all 20, the differences sum to **4,069 codes**, or 8,138 bytes of packed payload.

**Provenance limit.** The [spelling screen’s T0 code](../../../research/explorations/hot-loop-chain-spelling/spell-screen/src/main.rs#L1227-L1295) has both checks. The study’s published figure describes the page-only quantity exactly on this corpus. I did not find a per-block census from that article or evidence establishing how its author obtained the number. The replay reconciles the aggregate and supplies a concrete mechanism. It does not show that the timed T0 kernel skipped the second check or establish the editorial history of the figure.

## The other difference comes from where the output cursor is

The [distillate](../../../research/distillate/README.md) records a settled walk. At page boundaries it can commit RLE1 output. Four identical bytes and a count byte become four plus the count copies of the byte. Relative to the five input bytes the cursor moves by `count − 1`. A count of zero contracts the output. A positive net expansion moves it closer to unread pages. Only runs committed **before** the decision matter. Final block expansion cannot substitute for that prefix.

The five blocks flagged by the earlier inverse test have identical page-only and plain counts. The sign below is plain minus settled. The shift is settled minus plain output position in bytes at the first page where their decisions separate.

| Block | Page-only = plain | Settled | Difference | Shift | Why the crossing changes |
|---:|---:|---:|---:|---:|---|
| 41 | 128,831 | 128,575 | +256 | −8 | Page 424 goes from 2 bytes over to 6 spare. One more page fits. |
| 165 | 110,841 | 111,094 | −253 | +48 | On page 452, after word 3, 44 bytes spare becomes 4 over. The remaining 253 codes move earlier. |
| 166 | 54,838 | 54,821 | +17 | −746 | Page 398 goes from 733 over to 13 spare. Word 17 then puts the settled cursor 32 bytes over. |
| 301 | 35,471 | 35,215 | +256 | −8 | Page 364 goes from 6 over to 2 spare. One more page fits. |
| 425 | 31,442 | 31,186 | +256 | −176 | Page 313 goes from 147 over to 29 spare. One more page fits. |

The signed sum is `256 − 253 + 17 + 256 + 256 = 532`. Disabling settlement while retaining the long-word test recovers the plain count. Disabling the long-word test in that plain walk recovers the page-only total. This separates the two changes without attributing the entire disagreement to whichever blocks first looked anomalous.

## What was independently checked

1. **Input and route.** The full replay used all 12 repository windows from the `bench-data` branch. It verified every SHA-256 and the rebuilt 11,854,933-byte [corpus pin](../../../bench/wikidata.json). It read all 431 blocks with the repository’s [reference bitstream reader](../../../research/explainer-film/trace/bz2ref.py). The Open membership and output slices come from the cost table. For every Open block the expanded reconstruction equals its slice of Python libbzip2’s decoded corpus. Input CRC fields agree with both historical CRC columns.
2. **Tour.** Following [the reference Open model](../../../research/explainer-film/trace/open_model.py#L86-L106), retain rows of maximal runs of length at most 16 and the primary row. A stable sort of the last column gives the forward permutation. Follow it from the primary row. The distance between successive retained visits gives each word length. The 96 evenly spaced anchors in retained rank order split the walk into segments in encounter order. Split each into pages of at most 256. All 233 retained counts and page counts agree with both tables. The crossing calculations receive no reported evacuation counts.
3. **Settled route.** The replay models the [8,192-byte page threshold, seam carry and high-water check](../../../research/distillate/src/tour.rs#L299-L412) with raw offsets and a signed cursor shift. It keeps up to four trailing bytes without splitting a processed run, and defers a settlement if its maximum temporary expansion would cross the reserved area. It stops at the first evacuation. This is a counter model for the pinned successful blocks. It does not execute RLE1 intrinsics or model all malformed-input exits.
4. **Independent prices are unnecessary.** For every predicted settled crossing, count one load and store per 64-byte copy chunk, rounding up *each fragment* separately. Let `F` be later pages, `G` later segments and `E` evacuated codes. The [recorder](../../../research/distillate/src/tour.rs#L574-L616) adds `2(F+G)` loads, with total bytes `4E + 4F + 10G`. All 699 values match [the recorded EVAC rows](../../../research/distillate/results/footprint-233.tsv). These are aggregate checks, not equality of complete traces.

The earlier flag inverted those equations with the **plain** count. Given `H = (loads − stores)/2`, a proposed count requires `G = (bytes − 4E − 4H)/6` to be an integer in 0–95 with `2G ≤ H`. All five impossible results vanish when supplied the settled count. Passing this necessary condition alone would not have proved that the other 228 agreed. Reconstructing the route establishes that on this corpus.

## Practical consequence for performance interfaces

Keep the three quantities distinct. For a design estimate based on page boundaries, label that approximation. Charge the plain copy using the two-trigger plain count. For a settled trace use the settled cursor or a count from that exact route. Record the trigger, page, first unread code and cursor shift with the block ID. A join on corpus, block and total page count alone would silently mix these three meanings.

This resolves the question in the [earlier investigation](../2026-12-29-tour-page-tail/investigation.md). Its full-walk metadata result is unchanged. No machine price was fitted, no production code was changed and no physical benchmark was run.

## Reproduce

From the repository root, the quick audit uses Python 3.10+ and the standard library. It checks the ledger against the original TSVs, redoes the inverse test, checks the signed margins and accounts for both sums. It does not reconstruct the corpus.

```sh
j=docs/journal/2026-12-29-evacuation-census
python3 -B "$j/check_ledger.py"
```

For the full replay install NumPy in the Python environment. With the pinned corpus available, run

```sh
j=docs/journal/2026-12-29-evacuation-census
python3 -B "$j/replay.py" corpora/wikidata.bz2 --tsv | diff -u "$j/blocks.tsv" -
```

Or use the repository windows, as in this investigation. The replay extracts complete blocks from these exact windows and checks the final corpus hash before using any data. The marker scan is specific to this verified fixture. No Rust toolchain or timing harness is needed.

```sh
j=docs/journal/2026-12-29-evacuation-census
git fetch origin bench-data
tmp=$(mktemp -d)
git archive FETCH_HEAD windows/wikidata-20261019 | tar -x -C "$tmp"
python3 -B "$j/replay.py" "$tmp/windows/wikidata-20261019" --tsv | diff -u "$j/blocks.tsv" -
```

A successful comparison produces no diff. Omit `--tsv` and the pipe for a readable summary. Inputs and code were inspected at [b859ecf](https://github.com/lmmx/mibz2/tree/b859ecf365b591de409bae952431dfe3477b04b1).

**Ledger conventions.** Block IDs and page ordinals are zero-based. `page_at`, `plain_at` and `settled_at` locate the three crossings. `first_page` is the earlier of the plain and settled pages. `shift` is the settled cursor displacement at the settled crossing, also checked at the earlier page if different. `count` is the number of valid codes on that earlier page. Margins are spare bytes in the plain coordinate system, so subtract the shift to obtain the settled margin. `long_index1` is one-based, with length and post-word margin for the triggering long word where applicable. The last three columns are predicted settled EVAC records and bytes. `prev_flag` repeats the old inverse test using the plain count.

## Follow-up

[When can we reuse an evacuation count?](../2026-12-29-evacuation-contract/README.md) derives the policy distinction and the page information needed to reproduce these three observations. It checks all 233 blocks and identifies a two-block regression test.
