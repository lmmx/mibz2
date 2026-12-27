# The joined front end: what was measured of it, against what was frozen

Not final: the independent check has not been made. Model prices and counts of one worker. **No figure here is a time, and none is a physical result.**

Candidate: `join/patches/j.patch` (J1: `j1.patch`). Measured on the tree `da16b3029c04...`, which is the frozen one (`e9e3449fb32b...`) but for one statement that does nothing. Frozen beforehand: `J-join.md`, `J-protocol.md`. Corrections made
before this result: `J-reconciliation.md`. Meter: `join/meter`.

## Model, thousands of cycles a full block

| | Wikidata, shipped | join | saved | h06 (held out), shipped | join | saved |
|---|---:|---:|---:|---:|---:|---:|
| Huffman | 706.8 | 319.9 | 386.8 | 1,192.5 | 545.9 | 646.6 |
| front | 800.7 | 444.0 | 356.7 | 1,362.6 | 786.6 | 576.0 |
| constructor | 833.5 | 835.4 | -1.8 | 971.3 | 973.8 | -2.5 |
| wiring | 232.7 | 233.0 | -0.3 | 371.4 | 372.6 | -1.2 |
| edit | 62.9 | 63.3 | -0.4 | 79.8 | 80.0 | -0.2 |
| walk | 609.1 | 611.2 | -2.1 | 1,267.1 | 1,270.3 | -3.2 |
| finish | 824.7 | 826.5 | -1.7 | 1,221.4 | 1,222.3 | -0.9 |
| pool | 0.6 | 1.3 | -0.7 | 0.6 | 1.4 | -0.8 |
| **all** | **4,071.0** | **3,334.6** | **736.5** | **6,466.8** | **5,252.9** | **1,213.9** |
| frozen forecast | | | 738 (660-755) | | | 1,205 (1,050-1,300) |

One lane, nothing paired (J1): **584.1** saved on Wikidata (479 to 908) and **941.1** on h06. So the second lane and the pairing earn 152 and 273, all of it in the Huffman stage (476.4 to 319.9); they cost 1.1 more second-level misses a block (thousands) and
nothing later that the meter can see. J1's Huffman stage is 476 where `J-join.md` guessed "430 and not 292" for its loop: that was the loop alone, this is the stage with headers and tables.

All 32 pairs are cheaper: 604 to 1,155 a block on Wikidata, 966 to 1,267 on h06.

| frozen rule | figure | |
|---|---|---|
| stop below 600 saved over the sample | 736 | holds |
| stop if a later stage is dearer by more than 15 | 2.1 (h06: 3.2) | holds |
| h06 outside 1,050-1,300 weakens the Wikidata forecast | 1,214 | inside |
| stop if peak memory is 5% above shipped | -0.7%, 0.0%, -1.2% (Wikidata, x4, h06; ten workers) | holds |
| the interaction with b2v9 and LB64 is under 10 | +3.5 and -9.9 (h06: +9.2 and -6.1) | holds, close to the limit of the meter |

## Counts, whole files (Callgrind; U = Ir/4 + 14 a mispredict + D1 misses + 4 a 256 KiB miss + 8 an I1 miss)

| ratio to shipped | instructions | mispredicts | D1 misses | 256 KiB misses | 2 MiB misses | U |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata, as counted | 0.790 | 0.847 | 1.011 | 0.971 | 1.023 | 0.832 |
| Wikidata, the walk taken as unchanged | 0.810 | 0.847 | 1.026 | 1.008 | 1.013 | **0.849** |

**The walk's 46 million fewer instructions are not work.** They are one instruction a byte of buffers zeroed again (`out.resize(n, 0)` in `src/open.rs`, a `rep stosb` that Callgrind counts byte by byte): full blocks no longer get a buffer
that a tiny block had cut short. The model, which prices such a fill as a fill, has the walk 2 k dearer. So the second line is the one to quote.

Guards, U to shipped: text 0.949 and 0.953; `cargo` 1.000 and 0.966; `librustc_driver` 1.000 and 0.881; runs 0.986; pattern 1.000; records 1.001; random 1.000; onebyte 1.003 (0.08 million in all). None loses anything that a clock could see.
Text and binaries gain only what the shipped and the dense front take of them; most of their blocks still go the shipped way.

## Memory (counting allocator, MB of 1e6, medians of five runs; one worker, two)

| peak live, the contiguous attempt | 1 worker, shipped | join | 4, shipped | join | 10, shipped | join |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata | 456.8 | 456.8 | 473.9 | 473.8 | 504.0 | 500.5 |
| Wikidata x4 | 1,807.7 | 1,807.7 | 1,826.1 | 1,826.0 | 1,859.8 | 1,859.2 |
| h06 | 271.2 | 271.0 | 286.9 | 286.5 | 315.9 | 311.9 |

The destination is most of it. Without pieces of 32 MiB and more the workers hold 95.3 for 89.6 on Wikidata and 119.1 for 107.2 on x4 at ten workers: +6% and +11%, about 0.6 and 1.2 MB a worker. The rule is about the peak, and holds; the
working memory is given so that nobody is surprised by it. The join's builder measured other files with another program (`join/README.md`): medians up to +3.6% (text), and single runs further apart than 5% on text and `cargo`, where the
shipped decoder's own runs are 7% apart.

## With the strip constructor (b2v9) and the page speller (LB64) of the other branch

Each pair of changes was built and priced as one decoder. Savings a full block against shipped, thousands of model cycles:

| | alone | on the join | both together | interaction, model | interaction, counts (instructions) |
|---|---:|---:|---:|---:|---:|
| b2v9, Wikidata | 126.0 | 129.5 | **865.9** | +3.5 | +1.3 |
| b2v9, h06 | 109.9 | 119.1 | **1,333.0** | +9.2 | +0.5 |
| LB64 (on b2v9), Wikidata | 146.4 | 136.5 | **872.9** | -9.9 | -0.6 |
| LB64 (on b2v9), h06 | 93.1 | 87.0 | **1,300.9** | -6.1 | -0.1 |

- The join and b2v9 do not stand in each other's way: what the constructor reads twice is still there in the form it wants, and its saving arrives whole.
- **LB64 adds 7 on Wikidata and loses 32 on h06 once the other two are in.** 7 is what the meter can just tell from nothing. By this model it has no place in the first run of the join. Its own branch prices it a little better alone.
- LB64's constructor is 11.7 dearer on the join in both files, with no more instructions. Not explained yet; it may be how the code lies.

## In milliseconds, by the rule of 0.0185 a thousand cycles a block (still a model)

Sample to file: the sample's blocks are 3% larger; the file's saving is 717 (`J-reconciliation.md`). 717 is 13.3 ms; less the file's end, where nothing is paired, 13.2; **9.9 with a quarter off**; 6.6 with half off. The whole call was 125.77.
