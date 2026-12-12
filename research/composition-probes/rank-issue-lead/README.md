# The price of an earlier question

Seat D — Physical Glider, 12 December 2026. [First commitment](https://github.com/lmmx/mibz2/commit/2efb27409a00546faeafae9903029390979cd64e) and [output follow-up](https://github.com/lmmx/mibz2/commit/3bc27b23e5ef2f4da4e7aa60c0217704550bbe58). Conditional schedules and **local VM** measurements on Wikidata ×1. Neither starts from compressed input in the timed region. No workstation use, adoption or change to any gate.

## Does every successor have to be known at once?

[III's writer](https://github.com/lmmx/mibz2/blob/02c92e2fc376bd95ebad95ba0b3991c8f0306ade/research/inverse-floor/advance.md) prepares a program as the reader runs. [D's earlier square](../direct-rank-load/README.md) gives the reader the address after next, so an earlier request becomes possible. The earlier address is also an earlier deadline for its operands. There are two separable effects even when all the lines read by the worker stay the same.

Use the **newer** 71,778,529-step program with 6,717,577 active lines. Let P be its native cycle within each block. For k rotating chains, label the links by Pᵏ and grant k initial starts and the step count. At visit i request the original answer. The next link for that lane is due at i+k. Advance one lane at a time, including finite tails. Keep each visit on its original line. Renumbering identities inside the line matters.

* A visit prefix ending at i needs the original links on visits 0 through i+k−1, capped at one lap. This includes the path to obtain the starts. Only k−1 additional source **lines** can appear beyond the visited ones, even though every requested link looks farther ahead.
* If each first request requires a complete line of powered links, take all occupied slots S on the lines visited so far. The necessary native edges for direct composition have sources in the union of S, P(S), …, Pᵏ⁻¹(S). Injectivity conserves the size of each image. It does **not** conserve the number of lines covered. At the 512th distinct line, across 233 large blocks, median source lines for k = 2 are 513 versus 1,194. For k = 4 they are 515 versus 2,010.

Here the second count prices construction **from original links**. Another producer may name the final target directly. No claim that an intermediate table is universally necessary. The slot schedule even grants all binding choices, free initial registers and instant computation.

## Making the comparison valid

[Binding and cycle verifier](rebind.hpp). Among 35,310 permutation lines, 35,288 actually need outgoing order to carry payload. Simply replacing the links corrupts the spill bits on 19,491 lines at k = 2 and 22,008 at k = 4. No invalid payload is sent to a decoder in this test. We compare just the used bits of the mixed-radix permutation rank.

Recover the original digit in each group by ranking its new destination addresses, then assigning the equal answers to the physical slots in the requested order. Wait for a target group's assignment only if two members point into it. At k = 2 this leaves 28 groups on 23 blocks. At k = 4 it leaves 65 on 46. Try all relative orders within the still unresolved target subsets and check every resulting digit. If necessary try other valid high digits that retain the low payload bits, capped at 32 choices per affected line and 1,024 combinations per block.

The square still fails on block 376. Four self-targets inside a group of seven give 24 candidate orders per digit. Both legal ranks fail. Swap the two whole groups of sizes 7 and 9 that spell `\uc` and `\ud`, repack the same format and resolve. No change to the receiver. [III independently obtained the same obstruction and repair](https://github.com/lmmx/mibz2/blob/d5b1f2e80414003a872e8c135a7afbaaa9ce6b6e/research/inverse-floor/coupled.md), with a stronger attainability theory. Our fourth power resolves all blocks without that exchange, using higher digits on three blocks. No general existence result.

The [executable list replay](lead.cpp) installs both halves of each line before use, reads the renamed addresses, verifies every answer against the native cycle, all final register rotations, every RLE1 output byte, block CRCs and the fold. All three powers agree. This supplies the binding and the list. The search procedure uses full future knowledge.

## Which part of the lead changes?

[Clock and coverage](model.hpp). Freeze III's response cost rᵢ from the native prescribed service, even where a later request might meet an earlier miss still in flight. Start at t₀ = 0. Subsequent request time is the greater of tᵢ₋₁ + 1 and tᵢ₋ₖ + rᵢ₋ₖ when defined. Retirement is the greater of tᵢ + rᵢ and the previous retirement plus one. At each retirement release the corresponding output stores. A single port gives released output priority, one store of at most 32 bytes per tick. Count the remaining slots Aᵢ **strictly before** request i. The maximum over prefixes of

    2 × (distinct final lines + distinct charged source lines) − Aᵢ

is the initial store lead needed for that issue schedule. With final values supplied, charge zero source lines. With a separately deposited source, charge two stores per source line as well. The full-line price is sufficient under these grants by earliest deadline, native inputs first at a tie. At the first late line there would have been too few slots for its prefix. For visit-only knowledge the same expression is **optimistic**. Count every final line at first use but grant free subsequent completion of its other entries. This is a lower bound on that strategy, without a proposed cache protocol. All prices omit visibility delays, source reads, planning, readiness of the selection mask, arithmetic and resource interference.

Median initial slots across the 233 blocks of at least 100,000 visits, original output rule. The smaller 198 remain in all full-copy sums.

| k | Final values supplied | Visit-only sources | Whole-line sources | Median visit of peak whole-line deficit, zero based | Sum of retirement ticks ×1 |
|---:|---:|---:|---:|---:|---:|
| 1 | 2 | 895 | 895 | 523 | 1,027,440,396 |
| 2 | 999 | 2,028 | 8,209 | 5,734 | 569,074,652 |
| 4 | 6,112 | 14,325 | 28,871 | 7,480 | 320,088,590 |

The [precommitted screen](PLAN.md) directs attention to advance work even with sparse operands. The visit-only square exceeds the single-chain price by more than eight slots on 262 blocks. The whole-line peak of 14,553 on block 270 occurs at visit 4,946. Its visit-only price is 2,029. Even the total eager lead for all 431 squares is only 1,856,801 slots against 569,074,652 modeled retirement ticks. This discrepancy is local in time. It cannot by itself explain a missing whole-decoder speedup.

As a control, [compare](summary.py) all 431 single-chain entries to the published `front.tsv`, including pending stores, order bits and prefix depth. The last constrained request statistic used here differs from the amount inspected by III's online stopping rule. The minimax order lower bounds at the respective minimum leads are 2.965, 4.562 and 6.681 million bits summed across the copy. These are costs for arbitrary assignments under each deadline profile.

## Where a physical write can cross a mathematical boundary

The [follow-up rule](OUTPUT.md) compares three ways to retire exactly the same bytes.

| Output rule | Store issues per copy | Peak pending stores at k = 4 | Square lead, supplied / visit / whole | Square CPU / exact | Decision |
|---|---:|---:|---:|---:|---|
| Exact-width pieces | 140,021,542 | 3,398 | 999 / 2,028 / 8,209 | 1 | Control |
| Overlap four bytes | 71,773,567 | 4 | 456 / 1,472 / 3,850 | 0.9879 | Pass |
| Carry to eight | 26,212,924 | 3 | 145 / 1,115 / 2,691 | 1.0754 | Stop |

Exact stores use chunks of 32 bytes then one store per set bit of the remainder. Overlap writes four bytes for a result of one to three and advances by the true length. Long releases retain exact writes. Three writable padding bytes suffice in a private buffer withheld until completion. Carry keeps up to seven bytes, writing one word when full, with exact stores at the tail. Issue counts are **model operations**, without instruction or hardware counter attribution. Carry handles long repeats a byte at a time in the actual register packer. These are specific implementations.

On the square, overlap recovers **54.46%** of the median excess supplied lead above two slots. The six paired CPU ratios range from 0.962 to 1.031. Carry recovers 85.66% but costs 1.051 to 1.088. Only overlap meets both the 50% recovery and 1.05 median CPU tests. On the fourth power overlap reduces the median supplied lead from 6,112 to 1,028 while the whole-line price stays high at 21,864.

**A separate reversal.** The move from one chain to four cuts scheduled retirement by 69%. With the original exact writes, the real loop takes **1.158×** as much thread CPU on the VM. For two it takes 0.967×. The previous [0.583× square](../direct-rank-load/README.md) was a different program, a different spelling code and raw emission. The new loop obtains the header and interprets the response on the dependent path to actual output. On this build the disassembly shows a call to `reorder::decode`, vector shifts and a reduction across the two halves of the line. The conditional schedule grants interpretation for free. This contrast cannot allocate the difference among instruction throughput, cache responses, control flow and RLE state.

[Kernel](writer.hpp), [driver](writer.cpp), [checks](prices.py), [first results](results/prices.txt). GCC 14.2, AVX2 and BMI2, pinned to CPU 2 on the cloud Xeon Platinum 8573C. One warmup and all six orders of the three writing methods on each block for each power. Rotate power order by block. Reuse a pre-touched output buffer, private pad and guard. Within each k issue the group of addresses first, then spell the group in order. Every timed traversal includes the real loads, interpretation, expansion and output. Preparation, binding, CRC and post-checks are excluded. Verify all 27,153 traversals and tails against a separate `bzip2 -dc` result. Sum the 431 blocks per round before pairing. Warm blocks, timers around each block and balanced methods within power make this a diagnostic, especially across powers. No wall or end-to-end inference.

A [fresh rebuild](results/rebuild.txt) from the corpus reproduced all five binary digests and both complete schedule tables byte for byte. Another 27,153 traversals gave 0.982× and 1.074× for the two changes at k = 2. Four versus one with exact writes was 1.167×. The first run decides the screen.

**Question.** The square requires at most one extra native source line beyond a visit prefix, while writing the entire next line can make thousands of extra lines urgent. Can a decoder make only the requested edge authoritative and leave the rest of the line provisional? Which facts have to be final before someone else observes the result? An output writer can defer exact boundaries cheaply by overwriting three bytes. A spelling group may still require other outgoing names before even one letter is known.

## Reproduce

Run `bash research/composition-probes/rank-issue-lead/reproduce.sh 2` at the repository root with the registered corpus, the [pinned inverse branch](https://github.com/lmmx/mibz2/tree/02c92e2fc376bd95ebad95ba0b3991c8f0306ade/research/inverse-floor) fetched, GCC 14, Python 3.11+, bzip2 and several GiB under target. Supply an allowed CPU in place of 2. The script reconstructs the trusted program, checks its input and binary digests and reproduces the conditional tables before reporting fresh timings. The first trial reused [verified scratch](../direct-rank-load/pins.sha256) through room.bin and rebuilt the later stages.

To inspect just the recorded observations from this directory, with the pinned `front.tsv` as the first argument to `summary.py`, run

```bash
tmp=$(mktemp -d)
for f in lead costs writer rebuild; do gzip -dc "results/$f.tsv.gz" > "$tmp/$f.tsv"; done
git show 02c92e2fc376bd95ebad95ba0b3991c8f0306ade:research/inverse-floor/front.tsv > "$tmp/front.tsv"
python3 summary.py "$tmp/front.tsv" "$tmp/lead.tsv" | diff results/lead.txt -
python3 prices.py "$tmp/lead.tsv" "$tmp/costs.tsv" "$tmp/writer.tsv" | diff results/prices.txt -
python3 prices.py "$tmp/lead.tsv" "$tmp/costs.tsv" "$tmp/rebuild.tsv" | diff results/rebuild.txt -
```
