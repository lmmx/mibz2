# Check of fj1-coissue (cell-front-joint, candidate 1): STOP

Independent adversarial check of FJ1, "co-issued decode and queue: the Huffman batch and #3940's literal step
in one instruction stream, one batch behind" (inventor file `front-joint.md`, section FJ1, verdict MARGINAL).
Build-free: Python 3 + numpy on the shared captures, no compilation, no i9.

**Verdict: STOP.** The inventor's inputs reproduce exactly, but its ceiling (23.4 ms x1) and realistic saving
(1.7 ms) do not survive charging in issue slots.

- Own charged ceiling: **11.1 ms x1 [2.6, 16.4]**.
- Own realistic saving, central: **+0.7 ms** on a repaired schedule; **-8.4 ms** for the body as stated.
- To clear the bar with every overhead at its floor, the fused body must sustain **3.96 fused-domain uops a
  cycle**. The i9's Skylake-derived core renames at most 4 a cycle.
- The stated body is not exact: blocks containing symbol 256 break it (section 3).
- Plausibility of clearing the bar on x1 and held-out: 0.02.

Replaces (inventor's statement, kept): on #3940 head 3e28f5db, huffman_scan 35.60 plus front-ranks about 45.5
(81.1 ms x1); on master, huffman_scan plus mtf_rle2 (68.1), with Pass 1 unchanged. Only the batch chain and the
literal loop's idle issue slots can actually be recovered (section 2).

## 1. Reproduction (step 1)

`python3 front_bounds.py` (the inventor's witness) reruns to the same numbers:

- "batch-chain slack at IPC 4.0: 10.5 cycles x 2.80M batches = 5.99 ms"
- "57.7 fused uops/literal into 20.87 cycles/literal; break-even IPC 2.76, bar-clearing IPC 3.31"
- "CEILING 23.4 ms [15.0, 26.0]; batch-only body (sf 0.25) 19.9"
- "realistic central 1.7 ms"

`fj1_check.py` section A reproduces the stage inputs from i9-prices.json (pin 3271d52f,
stage_counters_i9.default.10t_direct):

| stage | ms x1 | insns | cycles | mispredicts | insn-IPC outside mispredicts |
|---|--:|--:|--:|--:|--:|
| huffman_scan | 35.604 | 335.9M | 174.5M | 1.190M | 2.19 |
| mtf_rle2 | 32.537 | 428.4M | 159.9M | 1.086M | 3.05 |
| pass1 | 34.534 | 430.6M | 169.4M | 1.358M | 2.97 |
| front-ranks (derived, UNKNOWN) | 45.5 | 565M | | 1.21M | 2.81 |

The counts reproduce on a real-table replay of `decode_run` over all 16 captures. My own root-LUT builder is
asserted equal to `huff_model.root_lut`, and the replay includes the 1 KiB staging chunk and its flushes.

| quantity | x1 pool | held-out pool |
|---|--:|--:|
| symbols a lookup | 2.033 | 2.007 |
| batch share of lookups | 0.927 | 0.915 |
| symbols a batch | 8.25 | 8.16 |
| literals a batch | 5.50 | 5.32 |
| symbols a literal | 1.497 | 1.530 |

The inventor's counts stand: 2.80M batches at x1, about 5 literals a batch.

**Not reproduced: the ceiling.** It reaches 23.4 ms through three accounting choices. Applying the corrections
in turn, every other charge at its floor:

| step | ceiling, ms x1 |
|---|--:|
| inventor: all of Huffman fused (sf 0), instructions counted as issue slots | 23.4 |
| (a) fused Huffman limited to the 4-lookup batch: 2.797M x 29 cycles = 81.1M, 46.5% of huffman_scan cycles (not 75% or 100%) | 15.6 |
| (b) issue slots counted as fused-domain uops: front 1.13 uops an instruction, batch 74/72 | 11.6 |
| (c) the step's 5 temporaries in the register count, plus a 2-uop per-batch guard | 11.1 |

- (a) The rest of huffman_scan is tails, boundaries (about 30 ns a run), table builds and chunk flushes: 72.1M
  non-mispredict cycles. FJ1 keeps that code serial by its own design, so it has no idle slots to offer the
  interleave. Mispredicts are charged on both sides and cancel.
- (b) Skylake un-laminates indexed 3-operand VEX load-ops. The shipped MTF hot path is 25 instructions but 31 uops
  (journal 2026-12-19-hot-loop-chain-mtf-front.md; untested on the i9, L199). At 4.0 instructions a cycle, the
  inventor's ceiling issues 874M instructions, which is 4.37 fused uops a cycle. No Skylake-derived core issues
  that.
- (c) Register pressure. Huffman's batch holds 14 of 15 GPRs (journal 2026-12-19-hot-loop-chain-huffman.md: "a
  15th spills data_len and r.buf"). The literal step carries 7 values (w, tz, after, spw, steps, q, low) and needs
  5 temporaries (s, c, t2, total, cur): 26 live values against 15 registers. Swapping 11 registers once a batch is
  22 uops a batch, 4.0 uops a literal (floor); central 6.0, high 8.5. The inventor charges 2.76 for the 7 carried
  values only.

Own ceiling: **11.1 ms [2.6, 16.4]**.

- Slack at the 4-wide floor: batch 5.99 ms + front-ranks 8.47 ms (UNKNOWN, from the derived 3.17 uops a cycle),
  minus 3.38 ms of extras.
- Low end, 2.6 ms: front-ranks is already issue-bound, so only the batch's own slack is left. If front-ranks idles
  like the shipped front (about 3.78 uops a cycle), the ceiling is 4.9 ms.
- High end, 16.4 ms: front-ranks at 48 ms, 1.10 uops an instruction, a 54% batch share and 0.9 ms of tails.
- With front-ranks at its high mispredict count (1.84M), the ceiling is 8.8 ms.
- The ceiling equals the bar when front-ranks issues 42.8 fused uops a literal (at 45.5 ms; 46.1 at 48 ms). The
  inventor's hand count, 37.3 instructions, is 42.1 uops; its VM-ratio count, 39.5 instructions, is 44.6. **So the
  central ceiling sits on the bar only by virtue of front-ranks' UNKNOWN inefficiency.**
- Cross-check: pool c1's slot floor caps an exact Syms->Runs body at 8.53 ms. Front-ranks' slack (8.47) is that
  same kind of quantity, so 5.99 + 8.53 - 3.38 = 11.1 ms. The two methods agree.

**Realistic.** The bar-clearing rate with every overhead at its floor is 3.96 uops a cycle (section D of the
script). The inventor's IPC thresholds read in uops, with central charges:

| scenario | rate, uops a cycle | other charges | saving, ms x1 |
|---|--:|---|--:|
| inventor's realistic IPC 2.9 | 3.17 | central | -4.9 |
| inventor's bar IPC 3.31 | 3.61 | central | +2.4 |
| inventor's ceiling IPC 4.0 | 4.37 (not issuable) | central | 11.2 |
| own low | 3.3 | extras 8.5 a literal, fused share 0.897, L1d 2.0 ms, predictor +10% | -5.2 |
| own central | 3.5 | extras 6.0, share 0.98, fed batches 0.924, L1d 1.0, predictor +5% | +0.7 |
| own high | 3.7 | extras 4.0, share 1.0, L1d 0.5 | +6.4 |
| as stated: variable trip, one batch behind | 3.5 | central, plus 9.4 ms of exit mispredicts | -8.4 |

Every own scenario also carries 0.45 ms of gate waste. Bar-clearing rates: 4.10 uops a cycle with floor extras and
central small charges, 4.24 central (break-even 3.33 and 3.44). Today the Huffman batch issues 2.55 uops a cycle,
the shipped MTF front about 3.78 (the best on this route) and front-ranks 3.17 (derived). At 3.78 the fused body
saves about 6 to 8 ms: below the bar.

**Held-out (dev captures).** 5.32 literals a batch; local-16 exit mispredicts 1.04 a batch; fixed-F fused share
0.867 and 0.996; 0.952 of batches fed. The thresholds are in uops a cycle and do not depend on scale, so the
held-out verdict equals x1's.

## 2. Costs the inventor did not charge (step 4)

1. **Exit mispredicts of the variable-trip literal loop.** The body as stated runs, each batch, the literals that
   batch k-1 wrote. On the real batch traces that trip count is 5.0-7.6 +- 2.2-2.6, with a mode share of
   0.17-0.40.
   - A local-history two-level predictor on the loop exit misses 0.92 times a batch at x1 (local-8 and local-16
     alike) and 1.03-1.04 held-out. An in-sample oracle on the previous two trips still misses 0.64 and 0.71.
   - 0.92 x 2.80M x 3.65 ns = **9.4 ms**, unpriced. The new branch is a fresh data-dependent exit, not one of
     front-ranks' existing mispredicts.
   - Repair: run a fixed F = ceil(literals a batch) steps a batch, guarded by supply. Fused share 0.996 (x1) and
     0.996 (dev), with 92 and 103 guard flips a block (about 0.08 ms) and 0.924 and 0.952 of batches fed. With
     F = floor(rate), the fused share is 0.897 and 0.867.
2. **Non-batch Huffman counted as fusable**: -7.8 ms at the ceiling (step a above).
3. **Issue slots in instructions, not fused uops**: -4.0 ms at the ceiling (step b).
4. **Temporaries in the register count**: -0.5 ms at the ceiling; central 6.0 uops a literal (step c). How the
   compiler allocates registers is UNKNOWN. The journal's V7/V8 result applies: adding 3 live values to the batch
   spilled table and batch pointers each batch, +25% a symbol. That is L182's binding cost on the Huffman loop
   itself.
5. **L1d capacity.** The hot set is 24 KiB of roots plus the front's state, 15-25 KiB:
   - slots 2 KiB, done 1 KiB, heads and tails 2 KiB, thick and thick_rows 2 KiB;
   - STEPS, the 224-B row tail, and about 100 active dst chunk lines (ranks.rs:215-226).
   That is 39-49 KiB against a 32 KiB L1d. L69 measured +4.48-6.64% of Wikidata Huffman CPU at 48 KiB of hot
   tables. If that rate applies to the 57.6 ms fused region, it costs 2.6-3.8 ms. I charge 1.0 [0.5, 3]; the
   inventor charged 0.5.
6. **Gate timing.** #3940 tests `MAX_LITERALS` before `dst.resize` (ranks.rs:192-197). In FJ1 the resize to
   max_len + 16 + SPARE must precede the front on every block, including those that later abort. The cost is
   nothing on reuse. The abort waste is 0.45 ms, confirmed: exactly one x1 Open block exceeds 16% (block 270,
   20.6% by block-costs.tsv records). `MIN_SHARE` and `sym_open_compact` decline 0 x1 blocks.
7. Unaffected: first touch, CRC, RLE1 and spelling (the front's output is unchanged). SMT co-residency is minor:
   10 workers on 10 cores, so Linux CFS spreads them one to a core. MLP is unchanged: the front's loads are L1 or
   sequential.
   - Store-forwarding chains through spilled front state cost about 6 cycles a literal, 33 a batch. That is below
     the issue time of about 83 cycles a batch (331 uops a batch at 4 a cycle), so it is not charged.
   - Port 5 carries about 27.5 shuffle uops a batch (4 pshufb and 1 vpbroadcastw a literal) out of 83 cycles,
     which is not binding.
   - UNKNOWN: RS, load-buffer and store-buffer pressure, DSB placement and the JCC erratum. L31 and L46 record
     13-23% layout swings on these loops.

## 3. Exactness (step 2)

**Counterexample to the body as stated: a block containing symbol 256** (nInUse 256, alphaSize 258; the
synthetic block in `fj1_check.py` section C).

- The shipped Huffman writes symbol 256 in two encodings. The 1 KiB staging chunk holds it as 0
  (`huff.rs` patches). At flush, SymBuf.bytes receives 255 plus a pos256 entry (`block.rs` `append_chunk`).
- Reading the chunk gives 255 runs against the reference 256: not equal.
- Reading SymBuf diverges at run 254: the reference has (byte 255, width 2), the SymBuf read gives (byte 0,
  width 2).
- #3940's `try_front` declines such a block (`!b.syms.pos256.is_empty()`, ranks.rs:71), but only after Huffman
  has finished it. FJ1's front runs during Huffman, so pos256 is unknown when the front starts. The stated gate
  list (MIN_SHARE, MAX_LITERALS, Huffman-error precedence, Cap::dense) omits pos256.
- Repair, exact and free on these corpora: decline from the header when alphaSize == 258, or abort at the first
  patch. The largest alphabet on the captures is 99 at x1 and 102 held-out, and no capture contains a 256.

The rest of #3940's gate list (ranks.rs:64-73) also needs a new time of test:

- `sym_open_compact` ((nsym+1)*100 < 32*max_len; the front requires it) is an upper bound on nsym. FJ1 must abort
  when the write cursor crosses it, not test it up front.
- `MIN_SHARE` can be declined early from 50 x nSelectors, as the inventor says, and must be tested exactly at the
  end.
- `seq_is_injective` and the max_len bounds come from the header and stay up front.

**SymLag as typed does not exist in the decoder.**

- Batch k-1's symbols sit in the 1 KiB staging chunk (CHUNK_LEN 1042). SymBuf receives them only at a flush (ck
  > 1000): 90-204 flushes a block, about one every 121 batches.
- The literal step needs its successor's position (t2/q2) to close a run. 17.1% of x1 literals (17.4% held-out)
  have their successor outside their own batch.
- The bitmaps work in 64-symbol words.
- The repaired schedule reads the flushed SymBuf, with a mean lag of about 500 symbols. A literal becomes closable
  once the 64-symbol word holding its successor is in SymBuf; the fixed-F model in section B charges exactly that.
- Reading the live chunk instead would need a ring with a different encoding of symbol 256, and every flush would
  overwrite it.

**No counterexample found for the repaired body** (header decline for alphaSize 258, cursor abort for
sym_open_compact, flushed-SymBuf supply, fixed F):

- It reorders only independent instructions, and the literal step reads values only once they are complete.
- PROVED: `mtfToDomGap_eq_scanDom` (research/lean-bwt/LeanBwt/Observability/Pass1Induction.lean:294; the
  push-back is exact).
- T.possible(RawRuns -> ThinQ+Strips) = True, minimal, budget_direct 98.08; Syms -> ThinQ+Strips is also True.
- `front_counts.py`: the reference inverse MTF+RLE2 equals the maximal runs of L on 16/16 captures.
- The primary row and the strip and epoch logic stay inside #3940's step. The LIMIT cut (codes longer than the
  10-bit root) stays on the serial slow path. The block's last batch drains through #3940's tail.
- Periodic and multi-cycle blocks affect chase and wire, not the front. RLE1, CRC and first touch come
  downstream of an unchanged front output.
- Malformed input: UNKNOWN until the 7,200-file replay. Huffman errors keep precedence because the front's limits
  are tested at block end. Memory safety rests on #3940's bounds (cur + w <= end, chunks == in_out,
  epoch == EPOCHS, strip_end), which do not depend on symbol order.

## 4. STOP records (step 3)

- **L31** names "Huffman+MTF fusion (not closed)" as its rescue. FJ1 is that rescue, not a repeat of L31's
  binding cost.
- **L182** (binding INSTRUCTIONS + SPILLS on the serial Huffman step; "RLE2 must stay off the Huffman dependency
  chain"): partly repeated. FJ1 keeps the front's work off the chain but puts 26 live values on a loop with 15
  registers. Spill placement decides whether the chain's own registers survive. That is priced here at 4.0-8.5
  uops a literal, with the allocation UNKNOWN.
- **L69 and L84** (L1d capacity at 48 KiB): partly repeated, at 39-49 KiB of hot state. Priced 1.0 [0.5, 3] ms;
  L69's rate gives up to 3.8 ms.
- **L258** (bitmap classification moved into Huffman's flush: +1.4/1.8 ms added against 0.7/1.3 ms saved,
  binding CONSTR + SHARE): FJ1 moves the same bitmap pass into the fused stream. Only idle-slot filling is
  credited for it here. L258's measured relocation loss is the warning, and its rescue points at list moves and
  queue writes, not at schedule.
- **L199-L203** (the shipped front is issue-bound at 17-18 fused uops a record): the front has little idle-slot
  slack. That is why the ceiling's low end is 2.6-4.9 ms.
- **L109** (an interleave hides nothing unless one stream is latency-bound): the batch is latency-bound, and only
  that 5.99 ms is solid. Front-ranks' latency-boundness is UNKNOWN.

## 5. Novelty, duplicate, live holds (step 5)

- Novelty: **recombination**, as the inventor also says. FJ1 interleaves two existing stages (the shipped
  Huffman batch and #3940's literal step) in one instruction stream. `SymLag` is a view of Syms, and as specified
  it is not an artefact the decoder holds.
- duplicate_of: none. Pool c1 is a slot-floor STOP for Syms -> Runs bodies: the same kind of bound, applied in
  section 1 as a cross-check, on a different mechanism.
- Live holds: the candidate modifies #3940's producer rather than adding a second one. It is only alive on
  #3940 (3e28f5db). On master the shipped front at about 3.78 uops a cycle leaves 2.26 ms of slack, so the
  ceiling is about 4.9 ms. That is dead, in agreement with the inventor (bar IPC 3.62, realistic 0.2).

## 6. Judgement (step 6)

- **Plausibility 0.02** (P(saves >= 10.58 ms on x1 and held-out)). It needs all of:
  - front-ranks' UNKNOWN i9 cost to sit at or above 45.5 ms, with its idle slots real rather than memory- or
    branch-bound;
  - every overhead at its floor;
  - a sustained 3.96 or more fused uops a cycle over a body of about 331 uops a batch, with 14 resident chain
    registers.
  No loop on this route sustains more than about 3.78.
- **Uncertainty 0.4.** The front-ranks uops a cycle moves the ceiling between 2.6 and 16.4 ms. The realistic
  verdict does not depend on it: it is held by the 4-wide issue limit.
- **refine_hint / next action (cheapest kill).** Run a static Skylake throughput screen (uiCA or
  `llvm-mca -mcpu=skylake`; the principal schedules it, since this worker is Python-only) of #3940's literal loop
  alone.
  - If it predicts 3.6 or more fused uops a cycle (idle slots under about 4 ms), FJ1's ceiling falls to 2.6-4.9
    ms: kill.
  - Only if front-ranks idles at 3.2 or below, screen the repaired fused body: one batch plus F = ceil(rate)
    guarded steps, Huffman's 14 GPRs resident, front state in memory. Kill below 3.96 predicted uops a cycle.
  - The i9 equivalent is UOPS_ISSUED.ANY and cycles for front-ranks.

## 7. Witness

```
cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts
python3 fj1_check.py > out/fj1_check.txt     # about 5 s; also writes out/fj1_check.json
python3 front_bounds.py                       # the inventor's witness, reproduced unchanged
cd .. && python3 -c "import tools as T; print(T.hole(['RawRuns'],['ThinQ','Strips']), T.possible(['Syms'],['ThinQ','Strips']))"
```

Inputs and pins:

- research/cost-map/results/i9-prices.json (pin 3271d52f) and research/cost-map/results/block-costs.tsv (233 x1
  Open blocks);
- INV/captures (MANIFEST.json; 8 x1 and 8 held-out blocks);
- shipped source /home/user/scratch/pic/base/src at 10ffe9de12b6 (huff.rs `decode_run`, CHUNK_LEN/CHUNK_STOP;
  block.rs `append_chunk`);
- #3940 head 3e28f5db, src/runs/ranks.rs:58-73 (gates), 192-197 (MAX_LITERALS before resize) and 215-253
  (slots, chunks, epochs), and src/open.rs:2919 (`sym_open_compact`).

Key output lines (out/fj1_check.txt):

- `batch chain 81.1M cycles = 46.5% of huffman_scan cycles`
- `POOL x1: ... lits/batch 5.50 ... variable-trip exit mispredicts a batch: local-8 0.92, local-16 0.92, in-sample
  oracle(2 prev) 0.64; fixed-F fused share floor(rate) 0.897, ceil(rate) 0.996 (guard flips 92 a block, batches
  carrying front work 0.924)`
- `symbol 256 probe: reference 256 runs; read from the staged chunk 255 runs, equal False; read from SymBuf.bytes
  256 runs, equal False`
- `first divergence (SymBuf read) at run 254: reference (255, 2) vs (0, 2)`
- `CEILING ... 11.1 ms [2.6, 16.4]`
- `decomposition: ... 23.4; ... 15.6; ... 11.6; ... 11.1 ms`
- `bar-clearing rate with every overhead at its floor: 3.96 uops a cycle`
- `realistic central ... 0.7 ms`; `as stated ... 9.4 ms -> realistic central -8.4 ms`
- `inventor's IPC 2.9 = 3.17 uops a cycle ... saving here -4.9 ms`

Evidence classes:

- PROVED: Pass1Induction.lean:294, the 16/16 capture check, and T.possible.
- PRICED: the batch chain, the uop decomposition, the register floor (a floor only), the exit mispredicts and the
  fixed-F shares.
- UNKNOWN: front-ranks' i9 uops, cycles and mispredicts; sustained issue rate; L1d (L69-scale); register
  allocation; malformed-input parity.

No new body has a wall time. Callgrind was not used.
