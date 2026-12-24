# INV1 huffman: the Huffman front, `RawRuns -> Syms` (budget 31.01 x1 ms; scan+huffman 41.586)

Inventor for cell `huffman` of `explore--paid-inversion-climb` (wave INV1). Build-free: Python 3 +
numpy on the shared captures and two corpus files only; no compile, no corpus rebuild. Pins: decoder
origin/master `10ffe9de12b6` (shipped source `/home/user/scratch/pic/base/src`), captures per
`../../captures/MANIFEST.json`, repository HEAD at writing `97e0e06a5fea`. Scripts: `../C/scripts/huff_*.py`,
outputs in `../C/scripts/out/`.
Status: **complete. Verdict: STOP for single bodies of this cell (C-huff-1); one composition-only piece
(C-huff-2); nine pruned mechanisms (section 4), one of them a phantom winner on x4.**

Evidence classes: **PROVED** (Lean file:line or exhaustive check), **PRICED** (counts x measured prices,
derivation shown; a floor only where every term is unavoidable), **UNKNOWN**. Three quantities are kept
apart: search effort (four Python scripts, about 18 s of CPU in all; never charged), charged decoder CPU (x1
ms below) and wall time (none: no body here has been built or timed).

## 0. Cell, budget, holds

- Hole: `T.hole(["RawRuns"], ["Syms"])` = possible True, minimal, budget_direct **31.01** x1 ms (1.31 ns a
  symbol). The stage is `scan+huffman` = `magic_scan` 5.981 + `huffman_scan` 35.604 (`holes.py:110`,
  `plan.py` 10t_direct at 0.5.35).
- **Price correction (PRICED).** `magic_scan` is STALE (map/prices.md:48: priced before `atlas-magic-avx2`
  shipped). Its counters (map/prices.md:79) give 2.48 cycles an input byte (0.51 ns at 4.881 GHz), so the old
  scalar scan was compute-bound. The shipped I1b kernel runs at 0.386x of it
  (docs/journal/2026-12-20-atlas-hill-climb.md:178), 0.196 ns an input byte, which is under the ten-thread
  DRAM stream price `seq_read_dram_byte` 0.3035 ns (vocab/prices.md:46; the x4 input is 47.4 MB against a
  20 MB L3). So the shipped scan is DRAM-bound at about 11.85 MB x 0.3035 = **3.60 ms x1** (2.31 if the
  stream were cached), not 5.98, and the true stage is about **37.9-39.2 ms x1**. A body must save 10.58 ms
  against that; the stage table's stale 2.4-3.7 ms is not a saving anyone can take.
- Counts x1 (`T.N`): syms 24,970,771; groups 499,415; coalesced selector runs ~189k (132 symbols a run,
  docs/journal/2026-12-19-hot-loop-chain-huffman.md:15); root lookups ~12.0M (2.08 symbols a lookup,
  hot-loop-chain :46-48); Huffman tables 1,398 in the 233 blocks with >= 48 selectors (`huff_headers.py`).
- i9 per-unit counters, huffman_scan (map/prices.md:70): 13.446 insns, 6.985 cycles, 0.0477 branch misses a
  symbol; IPC 1.93; misses 1.19M x1 = 4.34 ms x1, about 6.3 a run.
- **Live holds.** #3940 front-ranks (Pass 1 / run records / `ret_start`, head 3e28f5db) does not touch
  `block.rs`/`huff.rs`. Nothing here draws on Pass 1, the run records or `ret_start`, so every price is the
  same on master and on 3e28f5db, and no second producer is built. The scanner and pool holds
  (map/live.md:27) are not the ten-thread direct route. No live hold on this cell.

## 1. STOPs that bind this cell (read first)

| direction | prior records | binding cost |
|---|---|---|
| selector-group-aware multi-symbol tables | L18 (K=3 B=10, group tails), L43/L69 (B=9/11, K=4: six roots and L1d), L279 fixed-trip 25 x 2 lookups (stops-c.md:191: overflow 2.98 a group, lost triples; 1.033-1.060), L174 budgeted LUTs (Ir +7.8-14.7%), L99 u16 roots, #3988 11-bit root (Wikidata level) | L1d capacity of six roots; instructions a symbol; group tails |
| run-token decoding of RUNA/RUNB | L149 run records, L150 SWAR streaks (<= 3.27% of steps), L182 RLE2 in the LUT (11 -> 56 insns a step) | the K<=3 entry already packs RUN digits; RLE2 must stay off the chain |
| canonical-code arithmetic | L265 symbol-counted jumps (stops-c.md:183: dense length work alone 0.38-0.39 of production; O2 oracle 0.53), #3991 length by comparison, L181 compiled operand (build 4.64x) | dense per-bit work; construction |
| two groups / two blocks in lockstep | L84 two-lane interleave (stops-a.md:118: B=10 48 KiB roots overrun L1d, Wikidata 0.949x against a 0.92 bar; B=9 28 KiB 0.988x), L113 SIMD lanes, L112 two cursors in one same-table run (stops-b.md:98: keeps 0.958-0.989x; even the oracle split only 0.82-0.89x because the kernel is partly throughput-bound), L49/L110 speculative self-sync (stops-b.md:89: all 1,606 Wikidata tables have Kraft sum 1, so a parse carries no phase evidence) | L1d; bookkeeping; information |
| the chain and run ends | L227-L235 nine kernel variants (stops-c.md:145-177, zero keepers), L236/#3971 overrun-rewind (deployable 0.9962; oracle with free batch counts 0.974, ~1.0 ms), #3976 bridge, #3986 automaton (0.94-1.09 at real run lengths), #3984 selectors by shuffle (1.2-1.7% of the scan, nearest miss) | the chain floor; a run's lookup count comes out of the chain |
| chain shortened, symbols spelled beside it | #3977 D1: a chain 19% shorter, table construction paid, 4-6% of Huffman time | the spelling's issue slots and the second table |
| handoffs | L252 Huffman->MTF (~2.3 ms free), L258/#3978 flush bitmaps | share; construction |

The reconciled ceilings (docs/journal/2026-12-24-huffman-ceilings-reconciled.md:20-33), as shares of Huffman
time with something supplied free: every lookup's position and count (O2) 46-47%; every symbol's position
(O1) 15-16%; every run boundary (a re-encoded file) 14-19%; each run's batch count and end state 11-15%;
#3977 D1 4-6%; #3971 W4o 2.6-2.7%; all selector parsing <= 3% of the scan. They are nested, not additive.

PROVED: two blocks' six B=10 u32 roots exceed a 32 KiB L1d
(`research/lean-bwt/LeanBwt/LawAwareMath.lean:85`, `dualBlock_b10_u32_exceeds_l1d`, by `decide`; footprint
definition `:79`; the B=9 u32 pair fits, `:82`). Lockstep decoding of two streams is exact
(`LawAwareMath.lean:55`, `dualStreamStep_eq`), so the binding cost of lockstep is capacity, not correctness.
The VM class the L84 numbers come from has a 48 KiB L1d (`lscpu` on this container: 192 KiB over 4
instances, Xeon @ 2.30 GHz with AMX), so L84's B=10 0.949x was measured where 48 KiB of roots just fit; on the
i9's 32 KiB they are PROVED to overrun.

## 2. Model of the shipped stage on the captures

`../C/scripts/huff_model.py` re-derives each block's tables and selectors with an exact port of libbzip2 1.0.8
`sendMTFValues` + `BZ2_hbMakeCodeLengths`, builds the B=10 K<=3 root as `huff.rs` packs it, and replays
`Huff::decode_run` (4-lookup batches while >= 12 symbols remain, then the run's tail).
`../C/scripts/huff_headers.py` then parses every block header of the real files (bit-aligned magics, used
map, MTF-coded selectors, delta-coded lengths) and replays the captured blocks on their **real** tables.
Exhaustive check: for all 16 captured blocks, the captured symbols coded with the real tables and selectors
fill exactly the bits between the header's end and the next magic, and the block CRCs match (16/16).

| quantity (8-block pools) | emulated tables, x1 | real tables, x1 | real tables, dev | published (dump, all 431 blocks) |
|---|---:|---:|---:|---:|
| bits a symbol (symbol data) | 3.888 | 3.884 | 3.954 | 3.80 incl. headers |
| symbols a root lookup, B=10 K<=3 | 2.035 | 2.033 | 2.007 | 2.08-2.09 |
| lookups a 50-symbol group | 24.57 | 24.55 | 24.88 | 23.96 |
| share of lookups in the 4-lookup batch | 92.9% | 92.7% | 91.5% | 93.2% |
| symbols a coalesced run | 127.1 | 124.6 | 107.9 | 132 |
| symbols with codes > 10 bits | 0.60% | 0.59% | 0.61% | n/a |

The emulation matches the real tables to 0.1-0.2% on lookups; the gap to the published figures comes from
the choice of eight blocks, not from the model. Table census (`huff_headers.py`): wikidata.bz2 has 431 blocks
in 12 streams, 233 with >= 48 selectors and six tables (1,398 tables); 1,588 of its 1,796 tables have codes
longer than 10 bits (38.8% of a table's codes fit the root). pic-distinct-dev.bz2: 400 blocks, 327 large,
1,962 large-block tables.

`../C/scripts/huff_bounds.py` adds the floors (emulated tables, boundaries free):

| x1 pool | B=10 | B=11 | B=12 |
|---|---:|---:|---:|
| symbols a lookup, K<=3 | 2.048 | 2.172 | 2.412 |
| symbols a lookup, unbounded K | 2.134 | 2.292 | 2.606 |

Root-index spread: a coalesced run's ~62 lookups touch **27.8 of the root's 64 lines**; the most used line
takes 8.4% of them. Entropy-coded bits make the index nearly uniform, so a table's whole 4 KiB root is hot
whenever its run is live, and every table serves ~135 runs a block: no hot/cold or lazy split frees L1d for
a second block's roots. 54.9% of x1 symbols lie in runs of >= 4 groups (46.5% dev), the only place L112's
second cursor could work.

**Decomposition of huffman_scan on the i9 (x1 ms; PRICED where a price is attached, else UNKNOWN):**

| component | shipped x1 ms | basis | floor | best realizable trim |
|---|---:|---|---:|---:|
| 4-lookup batch on the chain | ~16.5 | 11.1M batch lookups x 7.24 cycles (VM) / 4.881 GHz | 15.9 at 7 cycles | 0 on one chain (L227-L235) |
| run boundaries (exits, tails, prologue) | 5.0-6.8 | 14-19% (#3976) | 0.69 (one data-dependent exit a run) | <= 1.0 (#3971 W4o oracle) |
| table build, 1,398 tables | 3.06 | `build_S0` 8.6% of S0 (research/composition-probes/combined-operand-direct-u8-decode/README.md:104) | ~0.3 (1,398 x ~1,100 stores) | <= 2.7 (no record) |
| slow entries (codes > 10 bits) | ~1.0 | 0.59% x 24.97M = 147k x ~6.5 ns | ~0 | <= 1.0 (#3988: Wikidata level) |
| chunk flushes | ~0.8 | 24,971 flushes x ~150 cycles | ~0.1 | <= 0.7 |
| selectors, lengths, header | ~0.5-1.1 | <= 3% of the scan (#3984) | ~0.2 | <= 1.07 |
| unattributed | ~4-7 | remainder of 35.6 | UNKNOWN | UNKNOWN |
| magic scan (other half of the stage) | 3.60 | section 0 | 0.90 | <= 2.57 (C-huff-2) |

Why a second chain cannot reach O2's 46%: the batch is 72 instructions and 74 uops for four lookups
(hot-loop-chain :52; llvm-mca `Block RThroughput 12.3`, with 95.65% of backend pressure from register
dependencies). At the i9's 4-wide rename that is 18.5 cycles a batch against ~29 on the chain, so even a
free, perfectly interleaved second chain is issue-bound at 1.57x on the batch, and L112's free oracle split
reached only 0.82-0.89x of the kernel. A second chain also needs its start: speculation cannot learn the
selector phase (L110), another block's roots overrun L1d (PROVED, `:85`), and a dense length function costs
0.38 of production before the walk (L265).

## 3. Candidates

### C-huff-1 — STOP for single bodies of `RawRuns -> Syms` at the bar (bound)

- **Signature.** `RawRuns -> Syms` (root_sig `scan+huffman`); replaces `magic_scan` + `huffman_scan`.
- **Claim.** No single body of this cell saves 10.58 ms x1 against the corrected stage. Composing every
  realizable family of the cell gives about 4.4 ms realistically; only a composition in which all eight
  families reach their oracle or floor value at once (about 11.6 ms, overlaps not removed) reaches the bar.
- **Bound, by family (x1 ms; optimistic = oracle or floor; realistic = measured deployable or argued).**

  | family | optimistic | realistic | basis |
  |---|---:|---:|---|
  | chain shortened, symbols spelled beside it (#3977 D1) | 2.1 | ~1.0 | 4-6% of 35.6; unbuilt |
  | run ends with information the decoder holds (#3971 W4o) | 1.0 | 0.14 | oracle 2.6-2.7%; deployable W4a 0.9962 |
  | selector parsing (#3984) | 1.07 | 0.5 | <= 3% of the scan; measured 1.2-1.7% |
  | table build | 2.7 | ~1.0 | 3.06 shipped against a ~0.3 store floor; no record |
  | slow entries | 1.0 | ~0 | #3988 at Wikidata level |
  | chunk flushes | 0.7 | 0.3 | 25k flushes |
  | two lanes inside the i9's L1d (L84 B=9) | 0.43 | 0 | 0.988x on the VM; STOP |
  | magic scan (C-huff-2) | 2.57 | ~1.5 | section 0 and C-huff-2 |
  | **sum** | **11.6** | **~4.4** | |

  Every row is below the bar; the largest single ceiling is 2.7 ms. The families that would each clear the
  bar alone need information only the chain supplies: O2 (16.4-16.7 ms) needs every lookup's position, O1
  (5.3-5.7 ms) every symbol's position, the 14-19% run-boundary row a re-encoded file. The optimistic sum
  exceeds the bar by 1.0 ms only by adding non-nested oracles and floors whose measured deployable fractions
  are 15-60% (W4a 0.4% of an oracle's 2.6%; #3984 1.2-1.7% of 3%), so the composition is not formally killed,
  but it has no realistic path to the bar.
- **Novel facts.** (1) The batch's issue floor and chain floor are within 1.6x (18.5 against ~29 cycles a
  batch), and the root index of an entropy-coded stream is near uniform (27.8 of 64 lines a run, top line
  8.4%), so neither a second chain nor a hot/cold root split recovers the chain's time. (2) The stage table's
  magic scan is stale by 2.4-3.7 ms. (3) No table of a large block repeats an earlier table's code lengths
  (0 of 1,398 x1, 0 of 1,962 dev), so a built-table cache can only hit on x4's copies.
- **Exactness.** Not applicable (a bound). The model inputs are PROVED by exhaustive check (16/16 blocks).
- **Reopening conditions (UNKNOWN).** (i) About 4-7 ms x1 of the i9 kernel is not attributed; it is most
  likely the batch above its floor plus the tails, which L227-L235 could not move, but an i9 topdown
  readback of huffman_scan (front-end, bad-speculation and L1-bound shares) is the cheapest falsifier.
  (ii) A cheap builder that realizes most of the 2.7 ms, with D1 and C-huff-2 realized near their ceilings,
  would bring the cell to ~6-7 ms: still short. Neither is a measurement this worker may request.
- **Witness.** `cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 huff_model.py &&
  python3 huff_bounds.py && python3 huff_headers.py` (inputs: the 16 captures, MANIFEST.json,
  corpora/wikidata.bz2 11,854,933 B and corpora/pic-distinct-dev.bz2; pin 10ffe9de12b6). Key output: real
  tables, x1 POOL exact 8/8, sym/lookup 2.033, batch 0.927, 124.6 symbols a run, slow 0.0059; dev exact 8/8,
  2.007; emulated B=10/11/12 K<=3 2.048/2.172/2.412, unbounded 2.134/2.292/2.606; 27.78 lines a run, top line
  0.0842; 0 of 1,398 large-block tables repeat. SHA-256 in section 6.
- **Next action.** None in this cell. The principal may add the i9 topdown readback of huffman_scan to its
  next i9 request; until then the cell offers ~4.4 ms (realistic) to compositions, of which C-huff-2 and the
  table build (2.7 ceiling, unrecorded) are the unbuilt pieces.

### C-huff-2 — sparse magic scan completed by end-of-block chaining (marginal, composition only)

- **Signature.** `RawRuns -> Syms` (root_sig `scan+huffman`, its `magic_scan` half). Replaces the full
  parallel magic pre-scan (`pooled.rs:135` `find_blocks`, `magic_avx2.rs:51` `find_blocks_stride2`).
  **Recombination** (the I1b kernel, Huffman decoding and the stream route's block chaining exist); the new
  piece is a representation of the block list, `SparseStarts` (registered in ../types.md).
- **Mechanism.** Scan only windows `[jD, jD + W + 6)` of the compressed input (W = 64 KiB, D = 256 KiB: 25%
  of the bytes) for block magics. Each found start seeds a segment. A block's Huffman decode ends at the
  exact bit where the next block's magic starts (blocks are bit-contiguous within a stream; after an
  end-of-stream record come its CRC, padding and the next `BZh` header; x1 has 12 streams), so the worker
  that finishes a block's Huffman publishes its successor's start, which releases the successor's Plan. A
  windowed start that no chain lands on is a false positive; its Plan is discarded, as the shipped route
  discards a failed candidate. `valid()` and the Finish order are unchanged.
- **State that keeps it exact, charged on the whole set.** Every block start is a seed or a chain end. Per
  block, one release store and one wake of the published start (431 blocks x1 x ~0.3 us = 0.13 ms x1, every
  block, including those a window also found). Every seed is confirmed or refuted when its predecessor's
  chain reaches it (one comparison of the `valid()` checks already made). `budget()` needs the block count
  and the weights the candidates give today: replace them by the input-length bound (`len x 24`, lazily
  zeroed pages) and an estimate that keeps ten workers (UNKNOWN; choosing eight workers would cost 20%).
- **Counts.** Large x1 blocks average 50.9 KB compressed; the captured ones carry 328,437-863,202 data bits
  (41-108 KB, `huff_headers.py`), so a 64 KiB window sometimes holds no start and a segment is 2-5 blocks. A
  segment's serial chain is at most ~5 x 153 us (35.6 ms / 233 blocks) = 0.76 ms, and x4's 181 segments keep
  ten workers fed if blocks may be taken out of order across segments.
- **Charged cost.** Sparse scan 0.25 x 3.60 = 0.90 ms (0.58 if compute-bound); publication 0.13 ms; Plan
  stalls UNKNOWN, allowed 0.5 ms.
- **Saving.** Ceiling 3.60 - 0.90 - 0.13 = **2.57 ms x1** (1.60 if the stream were cached); realistic
  ~1.5 ms. Below the bar; not refined further; kept for composition with the front-joint and MTF cells.
- **Exactness.** Format-definitional (block k+1 starts at block k's end bit), already relied on by the
  streaming route; `valid()` unchanged. UNKNOWN until a replay confirms that the chained starts equal the
  full scan's list on x4 and the held-out corpus.
- **Uncertainty / plausibility.** 0.5 / 0.35 (x 0.3 as a recombination, per the synthesis rules).
- **Prior records.** L9 pooled scan (KILL: scanning moved onto workers), L38/L39/L61 seam windows (the
  streaming scanner's buffer, not this pre-scan), map/live.md:257 (magic pre-pass ~1.1% of wall at four
  workers), the I1b ablation at 4T (hill-climb :489: 0.985 [0.928, 1.045] wall, default build). None removes
  scanned bytes on the direct route.
- **Witness.** Per-block bits from `python3 huff_headers.py`; the scan price from section 0 (`T.atlas()`
  `seq_read_dram_byte` 0.3035 ns; hill-climb :178 0.386x). No body exists.
- **Next action.** Time the shipped `find_blocks` pre-scan alone on x4 at ten threads (all this piece can
  remove) and count the windows without a start on x4 and the held-out corpus; drop it if the scan is under
  ~1.5 ms x1.

## 4. Pruned mechanisms (minimum evidence)

- **Built-table cache keyed on the code-length vector** (copy or reuse a root instead of building it). No
  table of a large block repeats an earlier one: 0 of 1,398 (x1) and 0 of 1,962 (dev); the 190 repeats in x1
  are all in its small blocks. On wikidata-x4 every table repeats three times, so this would price as a
  ~2.3 ms win that exists only because x4 is four copies of x1: a phantom winner of the #4010 twin-copy kind.
  `python3 huff_headers.py`. Killed.
- **Memoised decode of repeated compressed bit strings** (exact by prefix-code determinism). Whole 50-symbol
  groups repeat in 0.08% of x1 groups (0.00% dev); symbols inside >= 16-symbol repeats are 1.41% x1 / 0.31%
  dev. `python3 huff_repeats.py`. Killed (x4's copies excluded for the same reason as above).
- **Run tokens: a RUNA/RUNB sequence a lookup.** Within the 10-bit root, unbounded symbols a lookup give at
  most 2.134 against 2.048 (+4.2% of lookups, <= 0.7 ms); wider roots hit L43/L69. `huff_bounds.py`. Below the
  bar.
- **Count-only 12-bit u8 table on the chain, symbols spelled off the chain from a register copy.** 2.41-2.61
  symbols a step, but six 4 KiB count tables beside six 4 KiB symbol roots are 48 KiB; spelling by canonical
  comparisons needs ~12 uops a symbol, which makes the loop issue-bound above the chain. This is #3977 D1
  (4-6%). Covered.
- **Length-only prepass, then two cursors.** The prepass is itself a chain; prepass + decode is ~0.87 of one
  chain at best (split at x = 1/(2 - 0.85)), before group crossing and L112's bookkeeping. Killed.
- **Boundary pair tables** (a root for each ordered table pair at a run's end). Construction 30 pairs x 2
  remainders x ~2.5 us = 150 us a block against ~24 us of boundary cost a block. Killed.
- **Branch-free run-end clamp on every lookup.** Adds ~3-4 cycles to each lookup's chain (min, field
  select): +2-3 ms per added cycle over 12M lookups, more than the boundary time it removes (agrees with
  L233/L234). Killed.
- **Lazy `SubLut` build.** 1,588 of 1,796 tables have long codes, and each table serves ~105 slow symbols a
  block (0.59% of ~17.8k), so nearly every `SubLut` is touched. No saving.
- **Just-in-time per-block magic scan.** Scans the same bytes; only moves DRAM traffic. No saving.

## 5. Cell conclusion

STOP for single bodies. The map's conclusion that "the remaining gap lies in the front" holds for
`RawRuns -> Syms` only as a sum of small pieces: no mechanism of this cell has a charged ceiling above 2.7 ms
x1, the realistic composition is ~4.4 ms, and only an all-oracle composition (~11.6 ms, overlaps not
removed) touches the bar. Two corrections matter beyond this cell: the stage table's magic scan is stale by
2.4-3.7 ms, and any pricer that sees x4 must not credit cross-copy repeats (tables, bit strings), which are
absent from every distinct corpus. The unbuilt pieces worth carrying into compositions are C-huff-2 (sparse
scan, ~1.5-2.6 ms) and a cheaper table builder (<= 2.7 ms, unrecorded); the only reopening path for the cell
is an attribution of the ~4-7 ms unattributed kernel time on the i9.

## 6. Witness pins

Run from `research/explorations/paid-inversion-climb/synth/C/scripts`:
`python3 huff_model.py; python3 huff_bounds.py; python3 huff_headers.py; python3 huff_repeats.py`
(about 1.6 s, 8 s, 6 s and 3 s). Outputs: `out/huff_model.json`, `out/huff_bounds.json`,
`out/huff_headers.json`; `huff_repeats.py` prints only. SHA-256 of the scripts at this checkpoint:

```
a7544c71b0cb1badd4e6e97dd2b82a0778a7de68428f25cfbfa9d747d153e8ad  huff_model.py
d4d51fb5d8058a6f4e617a61d5fd625e51ed521fbe01bd2bcec8768a35afb823  huff_bounds.py
46760c7d046e90d419155b59473e7b410d8303ca86370d9d7db27da819bb37cf  huff_headers.py
e44c4a7a9c8b24ffbf6f7f83838a659c2927515c585ce378f8cb4206ccb037d9  huff_repeats.py
```
