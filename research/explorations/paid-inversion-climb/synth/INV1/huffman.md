# INV1 huffman: the Huffman front, `RawRuns -> Syms` (budget 31.01 x1 ms; scan+huffman 41.586)

Inventor for cell `huffman` of `explore--paid-inversion-climb` (wave INV1). Build-free: Python 3 +
numpy on the shared captures only; no compile, no corpus rebuild. Pins: decoder origin/master
`10ffe9de12b6` (shipped source `/home/user/scratch/pic/base/src`), captures per
`../../captures/MANIFEST.json`, repository HEAD at writing `97e0e06a5fea`. Scripts: `../C/scripts/huff_*.py`.
Status: **complete. Verdict: STOP for the cell (C-huff-1), one marginal composition piece (C-huff-2),
six pruned mechanisms (section 4).**

Evidence classes: **PROVED** (Lean file:line or exhaustive check), **PRICED** (counts x measured prices,
derivation shown; a floor only where every term is unavoidable), **UNKNOWN**. Three quantities are kept
apart: search effort (three Python scripts, about 12 s of CPU in all; never charged), charged decoder CPU
(x1 ms below) and wall time (none: no body here has been built or timed).

## 0. Cell, budget, holds

- Hole: `T.hole(["RawRuns"], ["Syms"])` = possible True, minimal, budget_direct **31.01** x1 ms (1.31 ns a
  symbol). The stage is `scan+huffman` = `magic_scan` 5.981 + `huffman_scan` 35.604 (`holes.py:110`,
  `plan.py` 10t_direct at 0.5.35).
- **Price correction (PRICED, this file).** `magic_scan` is STALE (map/prices.md:48: priced before
  `atlas-magic-avx2` shipped). The shipped I1b kernel runs at 0.386x of the scalar one
  (docs/journal/2026-12-20-atlas-hill-climb.md:178), so its compute is about 0.386 x 5.981 = 2.31 ms x1, and
  reading the 11,854,933-byte x1 input once from DRAM at ten threads costs 11.85 MB x `seq_read_dram_byte`
  0.3035 ns = **3.60 ms x1** (47.4 MB at x4 exceeds the 20 MB L3). So the shipped scan is about 2.3-3.6 ms,
  not 5.98, and the true stage is about **37.9-39.2 ms x1**. A body must save 10.58 ms against that, i.e.
  cost at most ~27.3-28.6 ms; the stage table's stale 2.4-3.7 ms is not a saving anyone can take.
- Counts x1 (`T.N`): syms 24,970,771; groups 499,415 (syms/50); coalesced selector runs ~189k (132 symbols a
  run, docs/journal/2026-12-19-hot-loop-chain-huffman.md:15); root lookups ~11.95M (2.09 symbols a lookup,
  stops-b L113/L149); tables 1,398 (233 Open blocks x 6).
- i9 per-unit counters, huffman_scan (map/prices.md:79): 13.446 insns, 6.985 cycles, 0.0477 branch misses a
  symbol; IPC 1.93; misses 1.19M x1 = 4.34 ms x1.
- **Live holds.** #3940 front-ranks (Pass 1 / run records / `ret_start`, head 3e28f5db) does not touch
  `block.rs`/`huff.rs`; nothing here draws on Pass 1, run records or `ret_start`, so every price is the same
  on master and on 3e28f5db, and no second producer is built. The scanner/pool holds (map/live.md:27) are
  not the ten-thread direct route. No live hold on this cell.

## 1. STOPs that bind this cell (read first)

Binding costs, by the four directions the cell was given and the rest:

| direction | prior records | binding cost |
|---|---|---|
| selector-group-aware multi-symbol tables | L18 (K=3 B=10, group tails), L43/L69 (B=9/11, K=4: L1d, six tables), L279 fixed-trip 25 x 2 lookups (overflow pairs 2.98 a group, lost triples; 1.033-1.060), L174 budgeted LUTs (Ir +7.8-14.7%), L99 u16 roots (load-port unpacking), #3988 11-bit root (Wikidata level) | L1d capacity of six roots; instructions per symbol; group tails |
| run-token decoding of RUNA/RUNB | L149 run records (every streak producer raises dispatch steps), L150 SWAR streaks (<= 3.27% of steps), L182 RLE2 in the LUT (11 -> 56 insns/step) | the K<=3 LUT already packs RUN digits; RLE2 must stay off the chain |
| canonical-code arithmetic | L265 symbol-counted jumps (dense length work alone 0.38-0.39 of production; O2 oracle 0.53), #3991 length by comparison (no Wikidata symbol uses it), L181 compiled operand (build 4.64x, 3-indirection step) | dense per-bit work; construction |
| two groups / two blocks in lockstep | L84/L99 two-lane interleave (12 roots 48 KiB > 32 KiB), L113 SIMD lanes (13.0 Ir/sym, gathers), L112 two cursors in one same-table run (bookkeeping; oracle split only 0.82-0.89x), L49/L110 speculative self-sync (selector-index ambiguity; complete codes carry no parse evidence) | L1d; bookkeeping; information |
| chain and run boundaries | L227-L235 nine kernel variants (zero keepers), L236/#3971 overrun-rewind (oracle with free batch counts 0.974, ~1.1 ms), #3976 bridge (1.055), #3986 automaton (1.110), #3984 selector shuffle (1.2-1.7% of the scan, nearest miss) | the chain floor; a run's lookup count comes out of the chain |
| handoffs | L252 Huffman->MTF (~2.3 ms free), L258/#3978 flush bitmaps | share, construction |

The reconciled ceilings (docs/journal/2026-12-24-huffman-ceilings-reconciled.md): every lookup's position
and count free (O2) 46-47% of Huffman time; every run boundary free (groups sorted by table, i.e. a
re-encoded file) 14-19%; overlapping, not additive. PROVED: two blocks' six B=10 u32 roots exceed the 32 KiB
L1d, `research/lean-bwt/LeanBwt/LawAwareMath.lean:85` (`dualBlock_b10_u32_exceeds_l1d`, by `decide`; the
footprint definition at `:79`).

## 2. Model of the shipped stage on the captures

`../C/scripts/huff_model.py` re-derives each block's tables and selectors from the captured symbols with an
exact port of libbzip2 1.0.8 `sendMTFValues` + `BZ2_hbMakeCodeLengths` (maxLen 17), builds the B=10 K<=3
root as `huff.rs` packs it, and replays `Huff::decode_run` (4-lookup batches while >= 12 symbols remain,
then the run's tail). The dump is lbzip2-shaped but its lookup counts are encoder-invariant
(encoder-dependence.md: 0.5556 vs 0.5558 lookups a symbol at K=2), so the model is checked against the
dump's published figures:

| quantity (x1 pool, 8 blocks) | model | published (dump, 431 blocks) |
|---|---:|---:|
| bits a symbol (symbol data) | 3.888 | 3.80 incl. headers (11.85 MB / 24.98M) |
| symbols a root lookup, B=10 K<=3 | 2.035 | 2.08-2.09 |
| lookups a 50-symbol group | 24.57 | 23.96 |
| share of lookups in the 4-lookup batch | 92.9% | 93.2% |
| symbols a coalesced run | 127.1 | 132 |
| symbols with codes > 10 bits (slow entries) | 0.60% | n/a |

The model is 2-3% pessimistic on packing (bzip2's tables are slightly worse than lbzip2's), within the
precision any decision here needs. Dev (held-out-like) pool: 3.952 bits, 2.010 symbols a lookup, 114.4
symbols a run, 0.66% slow.

`../C/scripts/huff_bounds.py` adds the floors:

| x1 pool | B=10 | B=11 | B=12 |
|---|---:|---:|---:|
| symbols a lookup, K<=3, boundaries free | 2.048 | 2.172 | 2.412 |
| symbols a lookup, unbounded K, boundaries free | 2.134 | 2.292 | 2.606 |

Root-index spread: a coalesced run's 62.0 lookups touch **27.8 of the root's 64 lines**; the most used line
takes 8.4% of them. Entropy-coded bits make the index nearly uniform, so a table's whole 4 KiB root is hot
whenever its run is live: no hot/cold split frees L1d for a second block's roots (the reason behind
L43/L84/L99). 54.9% of x1 symbols lie in runs of >= 4 groups (46.5% dev): the only place L112's second
cursor could work, and it measured 0.958-0.989 there.

**Decomposition of huffman_scan on the i9 (x1 ms; PRICED where a price is attached, else UNKNOWN):**

| component | shipped x1 ms | basis | floor | best realizable trim |
|---|---:|---|---:|---:|
| batch chain at its real rate | ~23.8 | VM: chain floor 54% of the kernel pass + ~19% unattributed residual, x (35.604 - 3.06) | **17.1** = 11.95M lookups x 7 cycles / 4.881 GHz | 0 (L227-L235); two chains need a second start that bzip2 does not supply (L49, L110) or a second block's roots (Lean :85) |
| run boundaries (~5.3 misses a run, tails) | ~5.5 | 14-19% (#3976) | 0.69 = 189k x 3.65 ns (one data-dependent exit a run) | <= 1.1 (L236 oracle: free batch counts, 2.6% of the stage) |
| table build, 1,398 tables | 3.06 | 8.6% of S0 (combined-operand probe README:104) | 0.32 = 1,398 x ~1,100 stores / 4.881 GHz | <= 2.7 (no builder record; store floor) |
| slow entries (codes > 10 bits) | ~1.0 | 0.60% x 24.97M = 150k x ~6.5 ns (a miss + cold call) | ~0 | <= 1.0 (#3988: Wikidata level) |
| chunk flushes | ~0.8 | 24,971 flushes x ~150 cycles | ~0.1 | <= 0.7 |
| header, selectors, lengths | ~0.4 | 500k selectors, 1,398 length vectors | ~0.2 | <= 0.65 (#3984, 1.2-1.7% of the scan) |
| magic scan (other half of the stage) | 2.3-3.6 | section 0 | 0.9 (C-huff-2) | <= 2.7 (C-huff-2) |

Two floors, nearly equal, bind the batch: the chain (shr 1 + L1d load 5 + shlx 1 = 7 cycles a lookup, 3.4
a symbol) and issue (72 instructions a batch of 8.36 symbols = 8.6 Ir a symbol, 2.15 cycles at an
unsustainable 4 IPC). Two chains would halve the first and hit the second at 1.6x at most (L112's oracle
split measured 1.12-1.22x). That is why O2 (positions free, 46%) is the cell's absolute ceiling and why it
cannot be approached without positions from outside the chain.

## 3. Candidates

### C-huff-1 — STOP for `RawRuns -> Syms` at the bar (bound)

- **Signature.** `RawRuns -> Syms` (root_sig `scan+huffman`); replaces `magic_scan` + `huffman_scan`.
- **Claim.** No body of this cell, single mechanism or composition of this cell's realizable mechanisms,
  saves 10.58 ms x1 against the corrected stage.
- **Bound.** Bodies split two ways.
  1. *One cursor per block.* They pay the chain at its real rate, which nine kernel variants could not
     lower (L227-L235). Their saving is at most the sum of the realizable trims above: 1.1 + 2.7 + 1.0 + 0.7
     + 0.65 + 2.7 = **8.85 ms**, each term an oracle or floor bound, not an estimate. Adding the only
     measured two-lane gain that fits the i9's L1d (L84 B=9, 28 KiB: Wikidata 0.988, ~0.45 ms) gives
     **9.3 ms < 10.58**.
  2. *More than one cursor per block.* The second start must come from (a) self-synchronising speculation,
     which cannot learn the selector index (L49; L110: complete prefix codes carry no parse evidence, all
     1,606 Wikidata tables have Kraft sum 1), (b) another block, whose six roots do not fit beside the first
     (PROVED, LawAwareMath.lean:85), or (c) a length function at every bit position, whose dense work alone
     is 0.38 of production (L265: 13.5 ms x1) against an O2 gain of at most 16.4 ms, before any walk.
  So the cell's optimistic composed ceiling is **9.3 ms x1** (PRICED as a sum of upper bounds) and its
  realistic one about **3.3 ms** (boundaries 0.5, build 1.0, flush 0.3, sparse scan 1.5).
- **Novel fact (new).** The batch's chain floor and issue floor are within 1.6x, and the root index of an
  entropy-coded stream is near uniform (27.8 of 64 lines a run, top line 8.4%), so neither a second chain
  nor a hot/cold root split can recover the time; the stage table's magic scan is stale by 2.4-3.7 ms.
- **Reopening conditions (UNKNOWN).** (i) ~19% of the kernel's time (about 6-7 ms x1 on the i9) is not
  attributed by the VM decomposition; it is most likely the batch running above its 7-cycle floor, which
  L227-L235 could not move, but it could be a front-end (JCC/DSB) or L1d effect on the i9's 32 KiB L1d. A
  topdown readback of huffman_scan on the i9 (frontend-bound / bad speculation / L1-bound shares) is the
  cheapest falsifier. (ii) If the post-I1b magic scan were above ~5.2 ms x1, C-huff-2's share would carry
  the sum past the bar. Both are measurements this worker may not request.
- **Witness.** `cd research/explorations/paid-inversion-climb/synth/C/scripts && python3 huff_model.py &&
  python3 huff_bounds.py` (inputs: the 16 captures, MANIFEST.json; pins 10ffe9de12b6). Key output: x1 POOL
  2.035 symbols a lookup, 92.9% batch, 127.1 symbols a run, 0.60% slow; B=10/11/12 K<=3 2.048/2.172/2.412;
  27.78 lines a run, top line 0.0842, long-run share 0.549. SHA-256: huff_model.py `8a0401fe...` before the
  output-path edit, outputs in `out/huff_model.json`, `out/huff_bounds.json`.
- **Next action.** None in this cell. The principal may carry the i9 topdown readback into its next i9
  request; until then this cell contributes at most ~3.3 ms (realistic) to compositions, and C-huff-2 is
  its only priced piece.

### C-huff-2 — sparse magic scan completed by end-of-block chaining (marginal, composition only)

- **Signature.** `RawRuns -> Syms` (root_sig `scan+huffman`, the `magic_scan` half). Replaces the full
  parallel magic pre-scan (`contiguous.rs:40 candidates`, `pooled.rs:135 find_blocks`). **Recombination**
  (the I1b scan kernel, Huffman decoding and the stream route's block chaining all exist); the new piece is
  a representation of the candidate list, `SparseStarts` (registered in ../types.md).
- **Mechanism.** Scan only windows `[jD, jD + W + 6)` of the compressed input (W = 64 KiB, D = 256 KiB: 25%
  of the bytes) for block magics. Each found start seeds a segment. A block's Huffman decode ends at the
  exact bit where the next block's magic starts (bzip2 blocks are bit-contiguous within a stream; after
  an end-of-stream record, padding and the next `BZh` header follow), so the worker that finishes a block's
  Huffman publishes its successor's start, which makes the successor's Plan available. A scanned start the
  chain passes without landing on is a false positive: its Plan is discarded (the shipped route instead
  cancels the attempt). `valid()` and the Finish order are unchanged.
- **State that keeps it exact, charged on the whole set.** Every block start is a seed or a chain end:
  per block one release store and wake of the published start (431 blocks x1 x ~0.3 us = 0.13 ms x1, every
  block, including those whose start a window also found); every seed is confirmed or refuted when its
  predecessor's chain reaches it (free: the comparison is one of the `valid()` checks already made).
  `budget()` needs the block count and charges the candidates give today: replace them by the input-length
  bound (`len x 24`, lazily zeroed pages) and a weight estimate that keeps ten workers (UNKNOWN until checked
  on x4 and the held-out corpus: choosing eight workers would cost 20%).
- **Counts.** x1 Open blocks average 50.9 KB compressed (11.85 MB / 233); the captured x1 blocks span 41-108
  KB (`huff_bounds.py` bits 328,477 to 865,302), so a 64 KiB window sometimes holds no start and a segment
  is 2-5 blocks. A segment's serial chain is at most ~5 x 150 us = 0.75 ms wall, and each segment feeds up
  to ~5 concurrent Plans (a block's Huffman is ~20% of its Plan), so the ten workers are fed while at least
  two segments are inside the plan window.
- **Charged cost.** Sparse scan 0.25 x 3.60 = 0.90 ms (DRAM-bound) [0.58 if compute-bound]; publication
  0.13 ms; Plan stalls UNKNOWN, allowed 0.5 ms.
- **Saving.** Ceiling 3.60 - 0.90 - 0.13 = **2.57 ms x1**; realistic ~1.5 ms (stalls, the stale price).
  Below the bar; not refined further; kept for composition with the front-joint and MTF cells.
- **Exactness.** Format-definitional (block k+1 starts at block k's end bit) and already relied on by the
  streaming route; `valid()` unchanged. UNKNOWN until a replay confirms every chained start equals the full
  scan's candidate list on x4 and the held-out corpus.
- **Uncertainty / plausibility.** 0.5 / 0.35 (x 0.3 as a recombination, per the synthesis rules).
- **Prior records.** L9 pooled-scan (KILL: moved scanning onto workers), L38/L39/L61 seam windows (the
  streaming scanner's buffer, not the direct route's pre-scan), live.md:257 (magic pre-pass ~1.1% of wall at
  four workers). None removes scanned bytes on the direct route.
- **Witness.** Counts from `python3 huff_bounds.py` (per-block bits); the scan price from section 0
  (atlas `seq_read_dram_byte` 0.3035 ns, `T.atlas()`; hill-climb I1b 0.386x). No body exists.
- **Next action.** The cheapest step that raises or kills it: time the shipped `candidates()` alone on x4
  at ten threads (it is the whole half of the stage this piece can remove) and count the windows that hold
  no start on x4 and the held-out corpus; drop it if the scan is below ~1.5 ms x1.

## 4. Pruned mechanisms (minimum evidence)

- **Memoised decode of repeated compressed bit strings** (a cache keyed on table and the next 64+ bits; exact
  by prefix-code determinism). Killed: whole 50-symbol groups repeat in 0.08% of x1 groups (0.00% dev) and
  symbols inside >= 16-symbol repeats are 1.41% x1 / 0.31% dev: nothing to hit. `python3 huff_repeats.py`.
- **Length-only prepass, then two interleaved cursors.** The prepass is itself a chain (a 12-bit count-only
  root gives 2.41 symbols a step, `huff_bounds.py`), so prepass + interleaved decode is ~0.8 of the chain:
  at most ~3.4 ms before group-crossing handling and cursor bookkeeping; below the bar, and L112's oracle
  split caps the interleave at 1.12-1.22x.
- **Boundary pair tables** (a root for each ordered table pair at a run's end). Construction 30 pairs x 2
  remainders x ~2.5 us = 150 us a block against ~24 us of boundary cost a block. Killed.
- **Running consecutive runs on one table where codes coincide.** Canonical codes for the same symbol
  rarely match across tables, and a per-symbol membership check would sit on the chain. Killed.
- **Branch-free run-end clamp across all runs** (take min(c, rem) symbols, shift by a cumulative length).
  Adds ~3-4 cycles to every lookup's chain (min, field select): +2-3 ms per cycle over 11.95M lookups,
  more than the ~4.6 ms of boundaries it removes. Killed (agrees with V7/V8, L233/L234).
- **Just-in-time per-block scan** (scan a block's span right before decoding it). Same bytes scanned, so the
  same CPU; only DRAM re-reads by Huffman move, and those are prefetched already. No saving.

## 5. Cell conclusion

STOP. The map's conclusion that "the remaining gap lies in the front" holds for MTF/Pass 1 and construction
but not for this half of the front: `RawRuns -> Syms` can give at most 9.3 ms x1 even as a composition of
oracle-bounded trims, about 3.3 ms realistically, and C-huff-2 (sparse scan, ~1.5-2.6 ms) is the one priced
piece worth carrying into compositions. The stale magic-scan price also overstates this cell's budget by
2.4-3.7 ms. The only reopening path is an attribution of the ~19% residual of the i9 kernel time.
