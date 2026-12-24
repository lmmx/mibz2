# C3 review: Runs->Strips+ThinQ, ordered phrase column before Pass 1 (adversarial cost review)

Status: COMPLETE. Role: adversarial cost reviewer. Build-free: Python 3 and numpy on the captures, nothing compiled.
Inputs: the worker's file (C3-price.md) and the checker's (C3-check.md), the shipped source at
/home/user/scratch/pic/base/src, INV/captures, INV/vocab/prices.md (including the "climb's first cells"
corrections table, which changed during this review), INV/synth/tools.py and research/lean-bwt. I read no
record of prior outcomes.

## Verdict

**Prune. No native build.** My figures are lb **31.2**, est **102.4** (range 62-160; the stated part-list
design is 124.8; an all-best corner is about 42) and bookkeeping **97.0** ms x1.

The task's budget of 46.0 is over-credited by about 23 ms. On the shipped interface the **corrected
budget is 23.0 (18.9-27.0)**. Only a visit-work credit of unknown sign could raise it to about 35. The
largest correction is new in this review. The phrase alphabet **fragments bands**: on x1-8 the band count
rises from 27,180 to 46,371 (x1.71), so seal and wire pay about 6.5 ms more where the budget credited about
6.3 ms less. The lower bound (31.2) exceeds the strict corrected budget, so the body is pruned by bound
there. The estimate exceeds every variant of the budget by 2.9-5.4x.

This reproduces the worker's and the checker's prune but on a stronger footing. Both of them still priced
the translator's 300-450 MB of sequential traffic at the L1/L2 price (0.006 ns/B), although every per-block
structure is larger than the 256 KB L2. Both also took the downstream band count to shrink with rows when it
grows.

The twin-copy calibration holds here. As framed ("a pass over the run stream", at most 2.82 ns a run), the
body looks like a winner. The state that keeps it exact costs 97 ms against 23-46 allowed. That state is a
classification of all 16.32M records, a position-indexed E-list rank log, a second cursor walk, the exits
and LF state, mark relocation, overflow detection and first touch. It is the same kind of phantom winner
as #4010.

## 1. What the body must do, from the shipped interface

- Shipped Pass 1 (`open.rs`, `construct_first_slot8` / `process_chunk_slot8`) consumes u16 records
  `byte << 8 | len` (len capped at 127, `runs.rs` CAP), keeps 256 per-byte Slot8 queues (`open/outq.rs`:
  CHUNK 1008, STRIDE 1024, EPOCH 65536) and splits records into thin runs and thick strips (LIMIT 16).
  Callgrind shows 23.2-28.0 Ir a record (25.9 on average) and 0.053-0.109 mispredicts a record.
- The reduced column's symbols are **phrases**, not bytes. On x1 a block has 3,085-6,166 distinct phrases
  (2,905-6,145 among thin rows) of 1-8 bytes. The task's "(byte, length)" interface cannot carry them.
  Pass 1' needs (phrase, length) records, or exits (LF_R targets) computed by the translator.
- The translator cannot be one pass, which is PROVED. For a retained row with L[x] > F[x],
  x < C[F[x]+1] <= C[L[x]] <= LF(x), so its image lies ahead. 96.76% of retained parts reach ahead and no
  suppressed part does. It therefore needs the A1 / A2 / B structure of the worker and checker:
  - A1 classifies every record against C[c+1].
  - A2 builds a position-indexed E-list (piece start, length, packed extension code, exit rank) from the
    suppressed parts, whose images lie behind.
  - B walks per-byte cursors over that E-list for the retained parts and emits phrase runs with exits.
  B cannot start until A2 has finished.
- Downstream, the code is byte-specific:
  - ThinQ/thick are `[u32;256]`.
  - The seal loop is `for a in 0..256`, with band code `a` for literal bands.
  - Tile.symbol is u16 (256 = TERMINAL) and band codes are 24 bits.
  - Links pack `(code << bits) | next` with `bits = 32 - lzcnt(m-1)` (17-18 on x1) and
    `stop = (u32::MAX >> bits).min(u16::MAX)`, so link codes have 14-15 bits.
  - The speller treats codes 0..255 as one-byte literals (`spell_codes_fast`).

  Phrase literals therefore need dense ids (a deduplicated table) or wider links, plus speller slots for
  each phrase.

## 2. Counts reproduced (16 captures, identity tiers)

| quantity | value | agrees with |
|---|---|---|
| records = 127-capped MTF runs | x1-8 726,150; x1 16,320,934 (b1: 51,184 maximal runs, 56,386 records) | checker (record interface) |
| retained rows | 50.2-51.9% of n (rows fall ~48.8%) | checker |
| straddling records | 0 in 16/16 | checker |
| phrase length max | 7 on x1-8, 8 on dev (b25, b175, b225, one phrase each) | both |
| x1-8 suppressed / retained parts | 318,586 / 407,564 | checker |
| x1-8 merged segments supp / ret | 336,428 / 441,855; multi-segment parts 27,777 (~0.62M x1) | checker |
| x1-8 phrase runs, merges | 415,401; ~26,454 | checker |
| reduced/shipped ratios | records 0.5984, strips 0.6044, thin visits m' 0.5963 | checker's 0.4016 / 0.3956 / 0.4037 reductions |
| phrase concentration | top-256 phrases hold 72-77% of phrase runs, top-1024 88-92% | new |
| **bands, shipped model** | x1-8 27,180 (block-costs.tsv 27,235; per block within 0.3%; long bands 3,675 vs 3,687) | validates the model |
| **bands, reduced column** | x1-8 **46,371 (x1.706)**; dev-8 41,384 -> 64,854 (x1.567) | new |
| reduced bands by type (x1-8) | literal 13,939 -> 34,715 (x2.49); 2-16 B 9,566 -> 7,453; >16 B 3,675 -> 4,203 | new |
| reduced bands scaled to x1 | OLS bands2 = 0.806 bands + 0.0319 records (16 blocks, max error 10.9%): **1.188M** vs 0.828M; by records 1.04M, by blocks 1.35M | new |

Band model: sort the thin rows by image, then start a new band wherever the word changes or the destination
row is not the predecessor's plus one. Here a word is the text from the previous thin row's position to this
row's, compared by a 64-bit polynomial hash and its length. For the reduced column I used the same rule on
the thin reduced rows (LIMIT 16 on reduced runs, mark relocated), with LF_R images and reduced-rank
destinations.

## 3. Attack

**3.1 Band fragmentation, a downstream cost nobody charged (PRICED, budget side).** With byte symbols a
literal band holds a run of equal bytes with consecutive destinations. With phrase symbols the same rows
split by phrase, because each of 3-6k phrase buckets starts at least one band. Mean band length falls from
32.1 visits to about 13.3. The prices are elim_seal_band 9.3 (long 18.5) and wire_band 8.65; the latter
carries the 42% bad speculation. Seal pays +3.33 ms and wire +3.12 (+3.8..+9.4 over 1.04-1.35M bands). The
task's proportional budget instead credited the band parts of seal (8.68 ms) and wire (7.16 ms) at about
0.4, worth 6.3 ms. Swing: **-12.8 ms** on the budget (-10.1..-15.7). This is the "currency law" of
prices.md: wire_band for each new band.

**3.2 Sequential traffic at the wrong level (PRICED).** The checker priced E-list writes (183.5 MB) and
part lists (130.6 MB written and read) at seq_read_l1l2 0.006 ns/B, 2.67 ms. The worker's 1.34 + 1.57 used
the same price. Per block, the E-list is 0.6-2.1 MB at 24 B a piece (0.49 MB on average even at 16 B) and
the part lists are 0.45-1.5 MB. Both exceed the 256 KB L2, and B cannot start until A2 has finished
(section 1), so the E-list makes an L3 round trip. The atlas has no L3 stream price, so I used the checker's
own L3 read price per byte (4.45 ns x 0.5 / 64 B = 0.035 ns/B), with writes at 0.035-0.07 (RFO plus
write-back). The stated design then pays **20.3** (15.5-26.5) instead of 2.67. A lean variant pays **6.5**:
16 B pieces, a classification bitmask with a 4 B suppressed-position list, and B iterating retained bits by
tzcnt, fused with Pass 1'. It pays for that with +2.6 ms of seek instructions in B.

**3.3 E-list cursor fetches (PRICED, argued exposure).** Each of about 90 live byte cursors moves forward
through its own bucket, interleaved in row order. That is more streams than the L2 streamer tracks, so
prefetch covers only part. I took exposure 0.7 (0.5-1.0) of rand_hop_mlp_open_l3 4.45. That gives 1.91M
lines (16 B pieces) x 3.1 = **5.95** (24 B: 2.889M lines -> 9.0; the checker's 6.43 used 0.5).

**3.4 Ten-thread L3 share (UNKNOWN).** The per-thread footprint is E-list, part lists or mask, records and
queues, about 24 B a record. That is ~1.7 MB on an average block and ~4.5 MB on dense blocks (x1-b270, and
the held-out regime at m/n 0.2247), against ~2 MB of L3 per thread at 10T. Dense blocks spill to DRAM at
0.30 / 0.62 ns/B: 0-15 ms, central 2 (lean) or 4 (stated).

**3.5 Code space and dense ids (UNKNOWN, inside LF/symbol state).** The exits design avoids a dictionary in
Pass 1', but the links' 14-15-bit codes and the speller's slot table still need dense phrase ids. A lookup
on each band or phrase run and a table build for 3-6k distinct phrases a block lie between the checker's
"u64 carriage ~4" and its "dictionary ~15". The dense-id interface priced by the worker is 46.6. I carry
**12 (4-25)**.

**3.6 First touch (UNKNOWN).** `placed/contiguous.rs` builds a fresh `Decoder::default()` per call per
worker, so new buffers fault in each call unless pooled. The worker charged 0, which is wrong in principle.
The lean variant needs ~2.5-4 MB a thread (2 ms, range 0-7); the stated design needs 3.6-5.4 MB (checker's
3.5, range 0-10.6).

**3.7 IPC (checked, accepted).** Shipped Pass 1 averages 2.116 ns a record over 25.9 Ir, which is 0.0817
ns/Ir. Taking out its mispredicts (0.074 x 3.65 = 0.27 ns) leaves 0.0713. The checker's 0.07 ns/Ir is
consistent once mispredicts and traffic are charged apart, as here.

**3.8 Per-unit work against the shipped kernel (PRICED from counts).** The lean translator executes about
**57.8 Ir per original record**: A1 15, A2 17.2 (7.16M parts x 5 + 7.646M iterations x 32), B 25.7
(9.16M parts x 9 + 10.195M iterations x 33). Shipped Pass 1 executes 25.9, a ratio of 2.2x. The body
removes about 40% of Pass 1 (10.4 Ir a record). It also removes 40% of the chase (8-10 Ir a visit) and of
Program::record (11-12 Ir a visit) at 1.63 visits a record, 12.5-14.5 Ir a record. That is 23-25 Ir removed
for every 58 added, so the body adds 2.3-2.5x the instructions it saves. The core alone (A1 + A2 + B, 66
ms) exceeds every budget variant.

**3.9 RLE1 and CRC (PRICED, 0).** The output bytes are unchanged, so CRC (10.09 floor) and RLE1 expansion
are unchanged. The fused speller must spell multi-byte phrase literals, and that cost is in 3.10.

**3.10 Downstream widening (UNKNOWN).** This covers the checker's u16 symbols, 24-bit band codes and longer
words. To that I add the speller's slot table, which grows from 256 literal entries (4 KB) to D + words
(64-96 KB). About 77% of reduced visits are literal-phrase visits, and on those the table misses L1. Total
**3.5 (1-8)**.

**3.11 Fallback (UNKNOWN off-corpus).** No phrase on the captures exceeds 8 bytes. Under identity tiers
the length is unbounded off-corpus: a hex table "0123456789abcdef" is one 16 B phrase, an alphabet 52 B.
Detection is inside A2. A tiering capped at K <= 8 bounds phrases but loses the saving (3.12).

**3.12 Points accepted from the checker.**
- Record-level interface: +7% iterations, 1.169M exit mispredicts = 4.27 ms.
- Mark relocation: ~0.1 ms. The worker's 1.27 over-charges; TERMINAL handling is still open.
- Classify, selects and merges must be branch-free (gshare 0.2535 / 0.37 / 0.045 misses if branchy).
- Coarse tierings: every K=2 and K=3 tiering has lb > its budget, so they prune by bound.

## 4. Budget correction (x1 ms, on the shipped interface)

| step | budget | change |
|---|---|---|
| task: 0.394 x 143.741 - 10.58 | 46.05 | |
| per-stage ratios (records, strips, m') | 46.88 | +0.83 (checker) |
| chase at the shipped ~29.2, not 42.644 | 41.46 | -5.42 (checker) |
| eliminate corrected 18.2-24.6 (prices.md, climb's first cells) | 37.0 | -4.46 (-3.19..-5.72), new |
| chase put_bytes do not shrink | 35.7 | -1.26 (checker) |
| **band fragmentation** (3.1) | **23.0** | **-12.8**, new |

Range 18.9-27.0 (bands 1.04-1.35M by eliminate range). The finalist line (0.8x) is 18.4.

A visit-work credit could be added: visit work 0.557 plus Program::record 0.22 ns on 10.73M removed visits,
+8.3. Its sign is UNKNOWN because phrase literals add spelling work to each visit, so it is not in the
strict budget; with it the budget is at most ~35. prices.md notes that spelling is byte-bound (209.7 MB at
the DRAM write price), so there is no spell credit.

## 5. My lb, est, bookkeeping (x1 ms)

| item | lb | est (lean) | stated design | class |
|---|---|---|---|---|
| A1 classify every record (16.32M), branch-free | 6.67 | 17.14 (15 Ir) | 21.71 (19 Ir) | UNKNOWN |
| A2 E-list build, suppressed parts (7.646M iterations) | 7.44 | 19.60 | 19.64 | UNKNOWN |
| B second cursor walk, retained parts (10.195M iterations) | 9.82 | 29.31 (+tzcnt seek) | 26.75 | UNKNOWN |
| E-list and part or list traffic, L3 level | 3.4 (170 MB x 0.02 floor) | 6.52 | 20.28 | PRICED |
| E-list cursor line fetches | in traffic | 5.95 | 9.00 | PRICED |
| loop-exit mispredicts (1.169M) | 2.16 | 4.27 | 4.27 | PRICED |
| LF / symbol state, dense phrase ids | 1.67 | 12 | 12 | UNKNOWN |
| mark relocation | 0 | 0.1 | 0.1 | UNKNOWN |
| first touch | 0 | 2 | 3.5 | UNKNOWN |
| 10T L3 spill (dense blocks) | 0 | 2 | 4 | UNKNOWN |
| downstream widening | 0 | 3.5 | 3.5 | UNKNOWN |
| **total** | **31.2** | **102.4** | **124.8** | |

The lb uses the instruction floors of the cursor design at IPC 3.7 (worker and checker, 28.8). It adds the
E-list round trip at an L3 streaming floor of 0.02 ns/B for 12 B pieces (+2.4). It is a floor for this
construction only: nobody has shown that no cheaper exact constructor exists.

Bookkeeping is the est less the phrase-run hand-off to Pass 1' (~1.9) and the downstream widening (3.5):
**97.0**. The est range is 62-160. Its low end is the checker's low point plus the traffic floor. The
all-best corner is about 42: 10 Ir A1, 20-22 Ir an iteration, IPC 3.5, 12 B pieces at cheap L3, LF 4, no
first touch. Even that exceeds the strict corrected budget, the finalist line and the task's 0.8 x 46.

## 6. State that keeps the result exact, charged wherever produced or consumed

1. Classification of every record against C[c+1], including the ~50% where nothing is saved: A1, every
   record.
2. Image counters per byte, which give positions at part boundaries: A1/A2.
3. The E-list rank log (piece start, length, packed extension, exit rank). It is written on every
   suppressed part and read by cursors on every retained part, at L3 (3.2, 3.3).
4. Cursor state for ~90 bytes and variable segment-count exits: A2 and B, with 1.169M mispredicts.
5. Exits (LF_R targets) or per-phrase queues, and the scatter to store each thin run at its target: the
   LF/symbol state.
6. Dense phrase ids for 14-15-bit link codes and speller slots: the LF/symbol state and widening.
7. Mark relocation to (x, k), needed in 12/16 captures where p is suppressed.
8. Overflow detection (phrase > 8 B), on every A2 iteration.
9. First touch of the new buffers on each call.

The saving is on 40% of visits. Its identifying work (items 1-4) runs on all records and parts, and it is
charged there.

## 7. Exactness and fallback

- I reproduced it on six captures (x1-b1, b51, b106, b160, dev-b25, dev-b75). LF_R computed from the phrase
  column (lexicographic, prefix first) equals the chased first return with **0 mismatches**; p is
  suppressed in 5 of these 6. This is PROVED for those blocks. I did not rerun the checker's 4,476 small
  blocks.
- In general exactness is UNKNOWN: there is an informal proof but no theorem. The task cites "the
  ordered-decoder theorem in research/lean-bwt", and it does not exist. lean-bwt has FirstReturn and
  LiteralMonotone only, and grep finds no tier or phrase theorem.
- The fallback (section 3.11) never fires on the captures and is unbounded off-corpus.

## 8. Search effort, charged CPU, wall time

- **Search effort**: Python and numpy on this container over the 16 captures, a few minutes of CPU. It is
  not charged to the decoder.
- **Charged decoder CPU**: every figure above, in x1 CPU ms on route 10t_direct.
- **Measured whole-call wall time**: none. Nothing was built or run natively, and no wall claim is made.

## 9. Witness (scratch, not committed)

Scripts in /tmp/claude-0/s/467982003294/scratchpad/c3/:
- basic.py: maximal runs against records.
- phr.py: suppressed fraction and phrase lengths.
- red.py: the reduced column, parts, segments and phrase runs; writes red_identity.json.
- exact.py: LF_R against the first return.
- bands.py and rbands.py: the band model, shipped and reduced; writes rbands.json.
- btypes.py: bands by type.
- scale.py: x1 scaling.

The arithmetic for the budget chain and the estimates is in section 4 and section 5.
