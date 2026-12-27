# A third candidate that keeps the memory rule: frozen before it is built

27 December. The last reader found the code exact and sound, and the frozen memory rule (J's peak at most 5% above shipped's on **any** input) broken by two lanes **and by one** on ordinary small files (`M-memory.md`). The rule is not moved, and nobody has waived it. So the candidate changes.
Nothing that decodes a symbol or a rank is touched.

## What the bytes are, on the repaired trees, one worker (nothing varies there)

| | bytes | why |
|---|---:|---|
| list of selector runs | 144,024 | room for the 18,002 selectors of the largest block, at every level |
| seven tables | 64,512 | as large as they are |
| state of the dense front, scratch of the tables | 57,600 | as large as they are |
| **all that one lane adds** | **266,136** | seen: +266,602 on every file with both kinds of block, 2.8 MB to 7.3 MB in all |
| what a pair adds to that | 390,000 to 1,560,000 and more | the second block's symbols, its list and tables, and the first one's plan that waits while the second is made |

## The changes

1. **The list grows to what a header asks for**: its number of selectors, at most 18,002, and the end mark. At level 1 some 2,000 of them, 16 KB for 144.
2. **Blocks are paired only in a file with enough full blocks**, so that what a pair holds beside is small against the file's own bytes: at least `A + B x workers` of them. A and B come from a sweep of the *repaired* trees (`target/cfe-mem/sweep.py`: base64 text, random bytes but one value, 60 letters in fours; 24 to 200 blocks; 1, 4, 10 and 20 workers)
   and are written below before the new trees are built.
3. **Below that, tiny blocks count for the window as they do in shipped.** They are uncounted only for the pairs' sake.

## Forecast

| | |
|---|---|
| one lane, one worker: `openssl` at level 1 (was +6.4%) | +2.8 to +3.6% |
| the same: blocks of 8,600 bytes by turns (+9.4%) | +4.0 to +4.8%: the nearest to the line |
| the same: 20,000 bytes by turns (+5.7%) | +2.4 to +3.1% |
| two lanes, one worker, files under the bound | as one lane, to 1% |
| model, Wikidata and h06, both arms | within 4 k a block of the repaired trees (735 and 1,213; 585 and 940): both files have more full blocks than any bound that is likely |
| guards (text, `cargo`, `librustc_driver`) | two lanes as one lane by counts, to 0.5% of U |

## Rules, before the build

- A median above +5% on any file that this campaign has (this page's, `M-memory.md`'s, the last reader's 31, the corpora) at one worker: **the rule has fired and the candidate stops.** At 4 and 10 workers medians of 15 runs beside a second set of shipped runs, since small files scatter there by more than 5% against themselves; a median above +5% whose range
  lies clear of shipped's stops it too, one inside the scatter is reported as not settled.
- If the bound leaves out Wikidata at ten workers (233 full blocks) it is not taken: the change would then buy the rule with the thing it is for. If it leaves out h06 (136) at ten workers, that is said, and nothing is done about it.
- More than 5 k a block lost on Wikidata: stop.
- The lists' new length is unsafe code's business (the assembly and `selectors` write and read them unseen): a reader who has not written it checks it, with guard pages and planted faults.
