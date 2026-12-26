# Facts pack for inventors and checkers

Everything here is measured or read from source. Per block means one full Wikidata block (index 73 for
model figures: 104,353 symbols, 64,630 literals, 3,786 strips; means over the file otherwise).

## The pipeline that ships (one worker, one block)

1. **Huffman** (`src/huff.rs` `decode_run`, `src/block.rs` `decode_runs`): six tables of 1,024 u32 (4 KiB each):
   up to 3 symbols a lookup with a 10-bit index, count in the top bits, bits used in the low 4. A selector
   run (neighbouring groups of 50 symbols with one table, joined) is one call; whole batches of 4 lookups, then a tail. Output:
   one byte a symbol (0 RUNA, 1 RUNB, else rank + 1) into a 1 KiB stage, copied to a 107 KB array.
2. **Bitmaps** (`src/runs/ranks.rs`): 64 symbols a word: literal? not RUNA?
3. **Front** (`front`, same file), one iteration a literal: next literal by `tzcnt`; width of the run from the bitmap
   bits between literals; move-to-front of a 32-entry list in two xmm registers (4 `vpshufb` with masks from memory, 2 `vpor`), ranks
   32 and up in a slow call; append the run's retained ranks (u16, up to 16 by one 32-byte store) to the queue of its byte;
   a run over 16 rows becomes a strip record instead. 36 instructions, 35 issue slots a literal.
4. **Constructor** (`src/open.rs` `construct_ranks`, `src/open/endpoint/out_scratch_flat.rs`): nodes from the strips; elimination (needs
   strips and per-byte counts only, not the ranks); seal into about 3,550 bands; **wiring** copies each byte's queue
   into the link table `edges[dst..dst+span] = code << bits | rank`, band by band (an interval exchange: queue order to
   table order); RLE1 edit (needs each band's first and last link).
5. Chase (12 lanes over the 456 KB link table), then emission by another job.

## What the constructor needs (nothing else is read)

(a) for each byte, the ordered retained ranks of its thin rows (runs of 1 to 16 rows); (b) each strip: L row, retained
rows of its byte before it, width, byte; (c) rows, thin rows and strips of each byte; (d) the retained rank of the primary row;
(e) alphabet map, CRC, bounds. MTF ranks and symbol positions are discarded. Final positions of a byte's ranks are known only
once all bytes are counted.

## Counts a block (mean)

symbols 106,773; literals 64,490 (one a run); run digits 42,283; payload bits 399,729; selectors 2,136; selector runs 806 (56% are one group);
10-bit lookups 50,991 (2.09 symbols each); retained rows 113,657; strips 3,252; rows 899,990; bands 3,553; alphabet 65-100.

Ranks: 1 14.6%, 2 8.3, 3 7.0, 4 6.3, 5-7 16.4, 8-15 32.3, 16-31 13.7, 32+ 1.5. Widths: 1 71.4%, 2 10.6, 3 3.3, 4 2.6, 5-8 3.5, 9-16 3.6, over 16 5.
Neighbouring literals are always different bytes (runs are maximal), so rank >= 1 always.
Code bits: up to 4 67.5%, over 10 0.7%. Literals in 32 symbols: 4 to 32, mean 19.3.

How often a history-based predictor would miss (simulated on the real sequence, `results/joint-wikidata.txt`), per event:
rank >= 16 16%; either of two has rank >= 16 28%; rank >= 32 1.6%; strip 4.7%; width != 1 23%; either of two has width != 1 28%;
width 9-16 3.3%. So a branch on any of the common classes loses.

Lookups with other tables: root 11 (3 symbols) 47,672; 12 (3) 43,336; 12 (4) 40,555; 12 (8) 39,262; 13 (4) 37,412; 14 (6) 33,461; 16 (8) 28,647.

## Where the cycles go (model of the i9's core, `sim/README.md`; good to about 13% a stage)

| part | cycles a block | slots | mispredicts |
|---|---:|---:|---:|
| Huffman, all (656 k by the simulator's present rules) | 616 k | 1,298 k | 4,000 |
| - decode loop and tails | 483 k | 1,070 k insns | 2,790 |
| - table construction | 62 k | | 1,200 |
| - codes over 10 bits | 32 k | | |
| - selectors, header, copies | 40 k | | |
| Front (783 k by the present rules; 798 k traced alone) | 801 k | 2,450 k | 6,600 |
| Nodes, elimination, seal | 853 k | | 14,000 |
| Wiring | 216 k (i9 at 10 workers: 270 k) | | 5,300 |
| Chase | 521 k (i9 at 10 workers: about 545 k for the shipped twelve lanes, derived; 787 k was for eight) | | |

With perfect branch prediction Huffman would be 509 k and the front 659 k. With every load hitting L1 both hardly move.
Huffman is a dependency chain: shift 1 + load 5 + shift 1 = 7 cycles a lookup, 18 slots of the 28 available used.
The front is bound by issue: 35 slots of 4 a cycle, with 16 free cycles nowhere.
At ten workers on x4: 1,000 cycles a block saved = 0.19 core-ms = 0.0185 ms of wall. (Front + Huffman today: about 300 core-ms.)

## The machine

i9-10900K: 4 issue slots a cycle; ports: p0 p1 p5 p6 integer, p0 p1 p5 256-bit vector logic and add, **p5 the only shuffle port**, p2 p3 loads, p4 one store;
mispredict about 18 cycles plus the chain that must be rebuilt; L1d 32 KiB, L2 256 KiB, L3 shared. No AVX-512. BMI2, AVX2.
Slots from `sim/tables/cfl.tsv` (form, slots, slots when the address has an index, ports, ...): grep it. Surprises:
`vpshufb x,x,[m]` 2 slots always; `vpor y,y,[m]` 1, 2 with an index; `vinserti128 y,y,[m]` 2; `vpbroadcastd y,[m]` 1 and no shuffle port; `vpbroadcastw y,[m]`
shuffle port; `vpmovzx y,[m]` 2; `vpblendvb` 2; `add r,[m]` 1 with any address; `cmp r,[base+index]` 2; `add [m],r` 2, 3 with an index; `movzx r,byte[m]` 1; stores 1.

## Rules

Exact output; every codebook and format limit; malformed input rejected as now (a failed guard may fall back to the shipped path, and the fall-back must be rare
and its cost priced). No PGO, GPU, stored indexes, CPU-model dispatch. Safe public behaviour; unsafe allowed inside with stated invariants.
A saving that another stage pays back is not a saving. Do not repeat `CLOSED.md` (cards: `cd evidence; python3 show.py NAME cfg`, NAME in huffman-round lanes mtf rle2-fusion consumer pricing other-routes).

## Other corpora (secondary targets, reported apart)

The rank-writing front admits few of their blocks: text 3 of 52, `cargo` 4 of 39, `librustc_driver` 23 of 170 (censuses
in `results/`, corpora by `ab gen DIR 16` and `bzip2 -9` of the 1.99.1 toolchain's two files; block counts by the census's
admission rule). The rest take the records front and the ordinary inverse BWT. So a mechanism that ends in rank queues does nothing for
them. One that finds widths and labels faster can serve them only if it also has a form that ends in run records.
Their blocks have three to five times Wikidata's symbols (`cargo`'s and text's average blocks: 511,000 and 355,000), and
more selector runs of one group (62-69%).

Pricing lessons from the check against past arms: a mispredict costs about 22 cycles in the front and 27 in Huffman; the front is
slots / 4 + 22 a mispredict, but queue code can be bound by the one store port and the two load ports; Huffman is its chain plus
mispredicts, and not its slots; a ceiling seen on a 6-wide VM is smaller on this core.
