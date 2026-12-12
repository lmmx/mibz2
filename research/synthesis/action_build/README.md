# Apply the same operation to every continuation of a first leaf

[Direct construction](PLAN.md) · [Count and spelling theorem](../operands/README.md) · [Earlier paid mask trial](../letter_queue/README.md)

**The algebra paid for a much cheaper letter recovery, then spent the saving.** The per-symbol work has been replaced at the far end, with very different assembly at the near end. This realization is a negative against shortening the paid path. Leave the action of restoring a symbol stream as the immediate objective.

## How to build it from scratch

[Prefixes and capacity](construct.hpp) · [Interval fill](fill.hpp) · [Actual scanner and receiver](run.hpp). The compiler sees ordinary length lists. Use canonical order excluding EOB and long exceptions. At the greatest candidate depth build proper prefixes indexed from the right by the length histogram. Decrease the ceiling until all live contexts fit. Give the shape a byte of location and a profile counting live leaves within each of one to seven bits. At most sixteen columns after one preceding bit, including root. If the componentwise maximum profile admits a single dictionary, take it. For variant P otherwise reserve the minimum count bins for all individual columns, then append each column to the first bank whose enlargement still fits. Open a new one if needed. S instead continues decreasing the ceiling until one bank suffices.

Index the 127 possible following suffixes with a leading bit. Following the bits from the root gives an exact exit, and a key for just the complete part and all its letters. For each such complete part of width b, allocate adjacent tokens for the profile count within 7−b. Each token stores the same following letters and the same number of completions, differing only in a low-byte ordinal. The first leaf will supply that ordinal from its position in the live subtree. Each suffix now has a 16-bit answer, the exit state and token **before** adding that relative ordinal. All raw windows beginning with a particular first completion occupy a whole contiguous range. Fill it by adding a broadcast of one integer to the short suffix table.

Visit each retained code and ascend at most seven ancestors for all these ranges. Shared columns require only the representative. Default other entries to stop. Every possible no-hit live exit must be a proper prefix at depth at least seven. It has exactly **one ancestor seven steps up** and one seven-bit string from there. Repair those entries directly. Copy the root for both histories and transpose the filled arrays once. This avoids enumerating all control entries against all raw words by tree descent. The shuffles issue in seven-bit steps. A second pair of half tables and blend recover counts from eight arbitrary token bytes. At the end of a stretch take the last required tile from those counts, subtract its entering depth and add the actual lengths within that one tile. On the worker the code plus the incoming state deliver up to seven letters. A fresh code group can write over dead slots. A bounded output allowance suffices.

[All checked transitions](checks.csv), [totals](totals.txt). P uses the same ceilings as the exact bank assignment at all 1,606 books. 415,259 first-leaf ranges before dropping duplicates, 35,138 unique deep-prefix repairs. 2,402 tables with 518,336 pooled slots (versus 2,186 and 462,640 with the search). 57,606 exceptions. S with 1,606 tables has 233,342 exceptions. Both modes compared with exact individual descent at every reachable input and seven-bit key, respectively 9,200,000 and 8,063,744 checks. [Wire check](wire.cpp) on all 24,979,299 symbols and ending bits in each, also with address and undefined behaviour sanitizers, [including sizes](wire.txt).

## What it costs

[Driver](compare.cpp) · [Raw scanner trials](price.txt) · [Summary](result.txt). Same x4 Rust 1.90.0 real scanner harness as [first hit](../first_hit/README.md), same VM CPU 3, all symbol outputs checked separately. Twelve measured trials per mode with reversed orders. N is stock. M builds and applies P with just the delivery and expansion omitted. P and S both expand the actual symbols and widen them to the same u16 vector. No stored tables reused across blocks or copies.

| Mode | Total ms | Plan ms | Build ms | Scan ms | Spell ms | Widen ms | Paired / N |
|---|---:|---:|---:|---:|---:|---:|---:|
| N | 220.41 | | | | | | 1 |
| M | 185.39 | 25.03 | 20.50 | 131.75 | | | .8423 |
| P | 289.70 | 25.26 | 20.84 | 138.68 | 81.44 | 6.50 | 1.2985 |
| S | 327.99 | 28.09 | 18.28 | 179.65 | 84.13 | 6.43 | 1.4528 |

The earlier mask trial B spent 174.60 ms on the spelling step, versus 81.44 here in a different sample. This is evidence that delivery can really change the work. The earlier B/N was 1.228, and the new P/N is 1.299. Faster spelling has not produced a faster front.

## Entire decoder

[Ownership](ticket.cpp), [build](ticket.sh), [verification](paid/verified.csv), [prices](paid/prices.csv), [summary](paid/paired.txt). Same controls and workload as [the earlier split](../letter_queue/README.md), eight randomized paired rounds at each width, using P. Every active book's packed bank(s) and the three 256-byte maps move through the real slot beside the tokens. The worker copies those dictionaries to its scratch space. It has **no reference to the coded input**. There is also a conservative scratch allocation for cut metadata on the scanner. All phases including the actual parser, transfer, segmented tour, RLE, both CRC checks and real ordered consumption. All 838,800,784 bytes in every verification route checked against the external decoder. Separate audit sees 1,724 token jobs, **147,064,576 bytes** crossing to the worker, 99,917,196 entropy symbols recovered. The largest job is 294,664 bytes. This is already more than the prior mask job total despite transmitting no bitstream.

| Route | P / Tour elapsed | Second to seventh | Wins | CPU tick ratio | Peak KiB ratio | P / stock elapsed |
|---|---:|---:|---:|---:|---:|---:|
| w3 | 1.2619 | .8248–1.3635 | 2/8 | 1.2162 | 1.1141 | .9658 |
| d10 | 1.0492 | .8909–1.4411 | 3/8 | 1.0888 | 1.0901 | 1.0446 |

These wall samples on the shared VM have conspicuous variability, including in both controls. No fine distinctions or i9 extrapolation. The improvement needed would have to survive even the loss of the earlier stock control to the tour. These results justify **leaving this execution split**, despite the constructive positive.

Run `bash research/synthesis/action_build/replay.sh "$scratch" "$data" 3 paid` with absolute scratch and [fixture](../diagonal/replay.sh) paths, available CPU and the two Rust toolchains. Reuses the [first-hit](../first_hit/replay.sh) scratch or creates one. Omit the last argument for just scanner trials. As before this private adapter is only for the checked full file on the stated parallel routes.
