# INV1 cross-block: reuse across consecutive blocks (cell STOP)

Inventor worker of `explore--paid-inversion-climb` (cell cross-block, climb instance a). Build-free: Python 3 +
numpy on the shared captures, Python's `bz2` module and the sibling header parser `../C/scripts/huff_headers.py` on
the pinned corpus; nothing compiled. Pins: decoder origin/master `10ffe9de12b6` (`/home/user/scratch/pic/base/src`),
captures per `../../captures/MANIFEST.json`, corpus `corpora/wikidata.bz2` (x1 order: 431 blocks in 12 streams, 233
Open and 198 tiny). Status: **COMPLETE. One candidate, X0 `cross-block-stop`: STOP for the cell.**

Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35; bar 10.58. Wall times appear only where
a record measured them, and are not converted into x1 ms here.

## 0. Cell, objective, holds

- **Cell.** Work a block can take from earlier blocks of the same call; schedules that keep consecutive blocks, or a
  block's Plan and Finish, on one worker; read-only structures shared across blocks.
- **Holds** (`../../map/live.md`). program-retained-ranks holds Pass 1, the run records and `ret_start` (#3940 head
  3e28f5db). No body here reads or produces those. The content family acts on elimination joins, seal copies, Huffman
  tables and per-block resets, which #3940 does not change, so every price below is the same on master and on #3940.
  No hold covers this cell.
- **Owned elsewhere, not repeated.** Chase/front co-scheduling (climb b, `../C/b-seed-sys-chase-huff-coschedule.md`);
  the two-block interleaved induction (c5, `induction.md`); output displacement of scratch and tapes in the L3 (climb
  b E1, `../C/b-seed-sys-output-l3-evict.md`); table caches keyed on code lengths (c4, `huffman.md`).

## 1. Prior records that bind cross-block reuse

| record | finding | binding | left open |
|---|---|---|---|
| L13 XB-SLP (`../../map/stops-a.md:289-293`; `docs/journal/2026-11-22-neon-teamwork-paradigm.md:34,54,145`) | 91.16% (1,425,464 / 1,563,736) of RV `join(l, r)` rules repeat their parenthesisation in the next block. 0.9554x kernel 1T, 0.9540x [0.9269, 0.9820] whole decoder 1W, 0.9789x at 4W (0.9946x vs A/A, inconclusive). +564-896 KiB a worker; "+7k L2 probes" | the v0.5.11 RV kernel built per-block rules; at 4W the per-worker state flattened the gain | the shipped route has no rule table: joins are BM8 flat copies (`out_scratch_flat.rs:2093-2113`). "consecutive blocks, which `decode_parallel` places on different workers; that dependency is unpriced" (`stops-a.md:844-846`) |
| Z3 coordinate independence (same journal :27, :142-144) | 0 / 21,862 exact LF shift matches across consecutive same-window pairs of the 233 large x1 blocks. A cross-block-only width-1 oracle is capped at 8.17% of m16; XB-Cert pays 1.24 slow rank queries per saved emit step (125.9 ms for 1.92% of m16) | STRUCTURAL | - |
| L132 cross-block return-word reuse (`../../map/stops-b.md:745-750`) | the previous block covers 0.0254 of dictionary bytes against a 0.0286 control; four previous blocks 0.1575; 80.1% of bytes are single-use words | STRUCTURAL | non-exact words, wider windows |
| L164 birth interning (`stops-b.md:752-759`) | interning inside induction costs +45.85 to +267.48 ms | CONSTRUCTION | - |
| seal-reference-census (`research/composition-probes/seal-reference-census/README.md:3,188-191`) | within a block only 1,139 of 106,866 long-band lookups repeat; hash-consing 1,647,746 joins at a 4 ns issue prior costs 26.36 CPU ms x4 (6.59 x1) | STOP | repeats across blocks (here) |
| rope STOP (`../C/b-seed-dyn-rope-elim-fused-sealwire.md:146-150,166,264-268`) | G_copy = 7.44 ms x1 BM8 copy-only join work (7.18 held out, the maximum of three derivations); forwarding mispredicts F_fwd <= 3.45; the seal's LONG copies 0.24 | STOP for any body that defers joins | - |
| c4, `huffman.md:85-87,108,155`, `../../vocab/prices.md:132` | 1,398 Open tables build in 3.06 ms; 0 of 1,398 x1 and 0 of 1,962 distinct-dev length vectors repeat; a content-keyed cache hits only on x4's copies | phantom | tiny blocks' tables (here: 190 of 398 repeat) |
| theory-data §3.5 (`../../map/theory-data.md:248-256,373,408`) | 9,301 of 28,336 non-literal words (32.8%) occur in two or more blocks and carry 93.46% of their visits (held out 8,571 of 41,362, 93.33%); dictionary dedup and cross-block reuse <= 2.4 ms | NO-HEADROOM | - |
| local-finish-schedule (`research/composition-probes/local-finish-schedule/README.md:6-35`; `frontier/deltas/2026-12-23-local-finish-schedule.md`) | i9, x4, 10 workers, first call: call time less CPU over workers is 4.2 of 136.5 ms (2.2 with scratch kept alive). Early lengths cut cross-worker finishes from 290 to 122 of 932: 0.987 [0.958, 1.019], distinct 1.001. Finish-by-builder oracle 0.969 [0.938, 1.001], distinct 1.004. Worker-owned teardown STOP | wall bound; ratios on a VM | "the L3 cost of waiting blocks on the i9 is not measured" |
| L151 buffer affinity (`stops-b.md:905-909`) | other-writer reuse falls from 73.0% to 15.0% (8W), but +0.607 / +0.734 GB DRAM and 1.0159 / 1.0309 slower on the i9 | DRAM: LIFO recency beats writer identity | none |
| L153, L154 (`stops-b.md:911-924`) | reading the next block's symbols ahead: 1.12-1.22x, +0.32-0.42 GB; walk gating recovers <= 4.4-10.0 ms wall, below the gate's cost | DRAM; NO-HEADROOM | - |
| E1 checker's lag sweep (`../C/scripts/l3evict_check_sim.py:10-14`, `../C/scripts/out/l3evict_check_sim.json`) | the shipped pool holds 4.5-4.9 programs live at ten workers (VM replay of epoch-edge-scratch-ownership), the lag-0 end of the L3 model | model (UNKNOWN) | - |

## 2. What a block can share with its neighbours

Bzip2 blocks are independent BWT instances. The permutation, the last column, the MTF state and the Huffman tables
are rebuilt from each block's own bits. The decoder's artefacts therefore fall into three classes.

1. **Positional** (Syms, Runs, ThinQ, Strips, the arena's coordinates, the elimination's step sequence, the positions
   in Induced and Bands, Links, Tour). These are functions of the block's own permutation, so they repeat across blocks
   only by coincidence.
   - Z3 found 0 / 21,862 exact LF shift matches on consecutive pairs.
   - On the captures (`xb_bound.py`), no strip (from, to, w, byte) of any capture occurs in another capture of its
     population. The relative form (w, byte, to - from) matches at most 0.00118 of a block's strips (pooled 0.00000
     x1, 0.00033 distinct-dev).
   - A body that reuses positional work pays at least one identification access per unit for a hit rate near zero.
2. **Content-keyed** (identified by bytes or by structure, not by position). This is the only reusable class. From
   the call tree (`../../map/code.md`), with the most work each can carry:
   - J: elimination joins (BM8 flat copies): G_copy 7.44 x1, 7.18 held out. F_fwd (<= 3.45) is not content work. The
     empty-operand tests follow the positional step sequence, so they stay.
   - D: the seal's dictionary copies: LONG words into `spelling` 0.24, inline slots <= 262,001 x 0.72 ns = 0.19.
   - T: Open Huffman table builds, 3.06. No length vector repeats in x1 order or in distinct-dev.
   - t: tiny blocks' tables. 190 of 398 equal an earlier table of the call (`xb_tables.py`).
   - R: per-block constant resets (MTF order, inline-code reset, counters; <= 8 KiB a block): 0.03.
   - Whole tiny blocks: 0 of 198 have content equal to an earlier block, and 0 of 233 Open blocks do (`xb_tiny.py`).
   - Already cross-block in the shipped route: the 256 literal codes persist across blocks (`begin_inline_reset`,
     `../../map/code.md:307`). Per-worker scratch is reused and zero-filled only when it grows (`code.md:220-221`).
3. **Placement** (which worker does a block's Plan and Finish, and when). This changes no work. It changes idle time
   and the residency of the Plan -> Finish hand-off: the page tape `pre` (2 B a code) and the dictionary.

## 3. Counts (captures; x1 order)

The joins come from `ind_elimsim.py`, the shipped BM8 replay that matches `block-costs.tsv`. Each join is identified
in two ways: by structure (hash-consed ordered child ids from the strip bytes, which is XB-SLP's key) and by its bytes.
Reuse is measured against the union of the other 7 captures of the same population, which lie 25-50 blocks apart. It
is therefore descriptive: consecutive blocks share more (L13: 0.9116 on structure). The bound in §4 assumes 100%.

| population | joins (cold) | joins reused: structure / bytes / cold | inline words reused: count / bytes | LONG words reused: count / bytes / visits | strips exact / shifted |
|---|---|---|---|---|---|
| x1 (8 captures) | 50,676 (4,982 = 0.0983) | 0.7961 / 0.7965 / 0.5217 | 0.6372 / 0.5381 | 0.4535 / 0.3060 / 0.5984 | 0.00000 / 0.00000 |
| distinct-dev (8) | 59,636 (4,068 = 0.0682) | 0.8351 / 0.8354 / 0.6431 | 0.6354 / 0.5768 | 0.5751 / 0.4561 / 0.8264 | 0.00000 / 0.00033 |

- Distinct LONG words: 1,934 x1 (183,001 B) and 2,196 distinct-dev (156,820 B). Inline: 4,143 (22,069 B) and 6,020
  (33,761 B).
- Segmentation check. The seal's word is the node word followed by the next thin row's byte. On x1-b1 the LONG words
  number 273, each a final node word plus one byte, against 485 LONG bands (`bands_long`, `block-costs.tsv`).
- The cold joins (an operand over 32 B) carry the most bytes and reuse least (0.52 x1, 0.64 distinct-dev).
- Huffman tables (`xb_tables.py`): Open 0 of 1,398. Tiny 190 of 398 (0.4774).
- Tiny content (`xb_tiny.py`): 0 of 198 repeat (8,892 B in all).

## 4. Candidate X0 `cross-block-stop` (STOP)

**Typed signature.** It uses two new types, XRules and XDict, registered in `../types.md`.
- J: `(XRules_<k, Arena_k) -> (Induced_k, XRules_<=k)`. Root Arena->Induced (`T.hole(["Arena"], ["Induced"])`: 22.09
  ms direct budget, possible True).
- D: `(XDict_<k, Induced_k) -> (Bands_k, XDict_<=k)`. Root Strips->Bands (42.67).
- T and t: `(TableCache_<k, RawRuns_k) -> Syms_k` (c4's operation). Root RawRuns->Syms (31.01).
- P: `(Tour_k, Bands_k) -> Output_k` with the Finish on the planner. No value changes.

**Stages replaced.**
- J: the copy work of eliminate.
- D: the seal's dictionary copies.
- T and t: the table build inside scan+huffman (Open and tiny blocks).
- R: per-block resets.
- P: none; it moves work between workers.

**Mechanism** (enough to reproduce the counts).
- J (XB-SLP on BM8). Each arena atom's structural id is its strip byte. At each nonempty join (the `put` at
  `out_scratch_flat.rs:2093-2113`):
  - form the key (id_x << 32 | id_y) and probe the worker's XRules;
  - on a hit, point the result node at the stored pool handle and skip the copy;
  - on a miss, copy as shipped into the persistent pool and insert;
  - store the result's id (4 B) in the node.
  It resets at 70% full or 512 KiB, as L13's SlpCache does.
- D (XDict). At seal, probe each non-literal band word (inline 2-16 B, LONG > 16 B) in a persistent dictionary. On a
  hit, reuse its bytes instead of copying them.
- T and t. Hash the (alphaSize, length vector), probe, and reuse the built table.
- R. Keep constants across blocks, and epoch-tag whatever must be reset.
- P. Finish each block on the worker that planned it (the early-length arm of local-finish-schedule).

**Exactness.**
- J and D are PROVED, given exact keys (full-key compare, never a hit on the hash alone).
  - A join's bytes are its operands' bytes concatenated, and expansion is a monoid morphism
    (`research/lean-bwt/LeanBwt/NestedRef.lean:51-53`, `expandRef_append`). So a structural id built from atoms by
    exact pairs denotes exactly one byte string, and a reused handle carries the same bytes as the shipped copy.
  - Elimination steps preserve the return words (`research/lean-bwt/LeanBwt/Elimination.lean:935`,
    `step_represents`), so Induced, Bands and Output are unchanged.
- T: a canonical Huffman table is a function of its length vector (bzip2 format).
- P: no value changes. The Pool already lets any worker finish a block.
- No malformed-input path changes, because the keys come from tables and words that have already been validated.

**Charged cost and bookkeeping.** From `../C/scripts/xb_bound.py`, in ms x1. The held-out column is the distinct-dev
captures, with joins scaled to 233 blocks (1,736,898) and G_copy at its held-out value; it carries x1's t and R, which
is generous.

| item | x1 | held-out | class |
|---|---:|---:|---|
| J: join copy work G_copy, if identification were free and reuse 100% | +7.44 | +7.18 | PRICED (rope STOP) |
| identification: one L2-MLP probe (1.33 ns) on every join | -2.19 | -2.31 | PRICED floor |
| structural id stored per join (4 B, 0.205 ns) | -0.34 | -0.36 | PRICED |
| XRules first touch in each fresh call: 10 workers x 896 KiB, 0.75 us a page, x4 call / 4 | -0.42 | -0.42 | PRICED (0.26 at 564 KiB) |
| **J ceiling at 100% reuse** | **4.49** | **4.09** | |
| at rho 0.9116 (L13, consecutive blocks), miss inserts at one mispredict + 2 stores | 3.24 | 2.84 | inserts -0.59 / -0.62 |
| at the reuse of blocks 25-50 apart (0.7961 / 0.8351; a pool worker sees every ~10th block) | 1.61 | 1.75 | |
| realistic: probes at L3 MLP (4.45 ns; the table is +564-896 KiB against a 256 KiB L2) | -1.90 | -2.58 | identification 7.33 x1 |
| D: seal copies (LONG 0.24 + inline 0.19) | +0.43 | +0.43 | PRICED |
| identification: one L2-MLP probe per non-literal band (368,867) | -0.49 | -0.49 | PRICED floor |
| **D ceiling** | **-0.06** | **-0.06** | |
| T: Open tables at 100% reuse would be 3.06; credited on x1 order and held out | 0.00 | 0.00 | PRICED (0 repeats) |
| t: 190 tiny tables equal to an earlier table, at the Open per-table price | +0.42 | +0.42 | PRICED, generous |
| R: per-block resets | +0.03 | +0.03 | PRICED |
| **content ceiling: every body at its floors, applied only where positive** | **4.94** | **4.54** | |
| content realistic (t + R; J and D not applied) | 0.45 | 0.45 | |
| oracle: free identification, 100% reuse (J + D + t + R) | 8.32 | 8.06 | below the bar even so |
| what an x4 timing would show (oracle + 3/4 of T's builds as phantom hits) | 10.61 | - | never credited |

The state that keeps the result exact is charged on the whole set, including the units where nothing is saved:
- XRules (keys, ids, pool, reset policy) is probed on every join, 1,647,746 x1, including the 8.8-20.4% that miss.
- A 4 B id is stored per join.
- The table's pages are faulted in every fresh call.
- Each miss insert pays a mispredict and two stores.
- XDict is probed on every non-literal band.
- The table cache is keyed on all 1,796 tables of x1.

The identification floor is unavoidable. To know that a join (or a word) occurred in an earlier block, the decoder
needs at least one access to a structure that holds at least the previous block's rules. That is about 7,072 joins x
(8 B key + 4 B id) plus their bytes (about 150 KB a block), more than L1. So the L2-MLP price of 1.33 ns is the floor,
and the L3-MLP price of 4.45 ns is the realistic one.

Composition with JoinLog (climb b), the only body that removes F_fwd:
- 7.44 + 3.45 - 0.55 (one log store a step, 2,668,970 x 0.205 ns) - 2.19 - 0.34 - 0.42 <= **7.39**, still below the
  bar.

**Placement family (P).** It is kept separate because its evidence differs.
- **Idle time** (wall, i9, a record): 4.2 of 136.5 ms (3.1%) on a first call, 2.2 with scratch kept alive.
  - The realised planner-finish schedule (early lengths) was null on the VM.
  - L151's writer affinity was slower on the i9.
- **Hand-off residency** (CPU, x1; model, UNKNOWN). The hand-off is 64.0 MB x1: tape 2m 53.1 MB plus dictionary
  10.85 MB.
  - Absolute ceiling: 19.04 ms, if every hand-off byte were DRAM-resident today at the 10-thread stream price
    (0.3035 ns/B) and L1/L2-resident afterwards.
  - The E1 checker's L3 model contradicts that ceiling. At the shipped pool's lag 0 (4.0-4.6 live tapes against the
    measured 4.5-4.9 programs), the tape's induced reads are 10.6, 21.7, 44.6 and 97.9 KB a block at W = 1.0, 1.2,
    1.4 and 1.6 MB. That is at most 0.75, 1.53, 3.15 and 6.92 ms x1 at the DRAM price, and lag 0 calibrates to the
    measured 1,282 KB a block at W = 1,415 KB.
  - Lag 1 (14.6 live tapes, E1's inventor setting) would give 409.2 KB a block, or 28.94 ms. The shipped pool is not
    there.
  - Planner-finish keeps lag 0, which the shipped pool already has, so its modelled residency gain is about 0. What
    remains at lag 0 is displacement by the output stream. E1's EvictOutput removes that: 0.0-4.8 KB a block at lag 0.
  - For a schedule to clear the bar on residency alone, the shipped decoder would need to refetch about 150 KB of tape
    a block from DRAM (10.58 ms / (233 x 0.3035 ns/B)). Even then the lever would be E1's flush or a smaller W, not a
    schedule.
- **Consecutive blocks on one worker** (static or affine assignment). It raises the structural reuse of J from about
  0.80 to 0.91. That is worth <= (0.9116 - 0.7961) x 7.44 = 0.86 of copy work, before identification, against the
  load balance of the dynamic pool and L151's measured DRAM penalty. A worker's output regions become contiguous, and
  the shared boundary lines disappear: 233 lines x1, about 0.02 ms.

**Evidence classes.**
- PROVED: exactness of J, D and T (the Lean cites and the format). The coordinate coincidence is exhaustive over the
  16 captures: 0 exact strips.
- PRICED: G_copy, identification, id stores, first touch, miss inserts, seal copies, table repeats, resets, and the
  0 whole-block repeats.
- UNKNOWN, and not charged, so the ceilings above are generous:
  - XB-SLP's working-set effect. +564-896 KiB a worker raises W. In the same model at lag 0, going from W 1.4 to 1.6
    MB raises the induced reads from 1,257 to 1,588 KB a block.
  - The i9's hand-off residency at ten workers.

**Uncertainty** 0.15. The content bound is arithmetic on recorded prices and counts; its largest term, G_copy, is the
maximum of three derivations. **Plausibility** that any cross-block body clears the bar: 0.02. The only route is the
UNKNOWN residency, and that lever belongs to E1.

**Prior records and STOP matches.**
- It extends L13: it prices the unpriced placement dependency and moves XB-SLP onto BM8.
- It extends L132, c4 (adding tiny-block tables), the rope STOP (G_copy, F_fwd), local-finish-schedule and L151
  (placement).
- It repeats none of c1-c8. The content bound restates L132 and theory-data C5 (<= 2.4) for words, and goes further
  for joins and tables.

**Novelty: recombination.** The mechanisms are hash-consing (L13), a cross-block dictionary (L132), a content-keyed
table cache (c4) and a planner-finish schedule (local-finish-schedule). New in the record:
- XRules and XDict as types over the shipped flat route;
- the identification floor charged on every join;
- reuse between blocks 25-50 apart (0.80 and 0.84 on structure), which shows that placement is not what limits
  XB-SLP;
- the tiny-table repeats (190 of 398);
- the placement readout at the shipped pool's lag.

**Witness.** Run from any directory; each script reads only shared inputs.
- `python3 research/explorations/paid-inversion-climb/synth/C/scripts/xb_bound.py > .../out/xb_bound.txt` (about
  2 s; script sha256 `fb777e9b...d074ef`, output `3d8d3db7...a45196`).
  - Inputs: the 16 captures (MANIFEST.json pins); `ind_elimsim.py` (BM8 replay); `out/l3evict_check_sim.json` (the E1
    checker's model output).
  - Output: per-capture counts, the reuse table of §3 and the bound table above.
  - Key lines: "XB-SLP charged ceiling at 100% reuse 4.49 4.09"; "CONTENT-KEYED TOTAL, charged at floors ... 4.94
    4.54"; "free identification, 100% reuse 8.32 8.06"; "lag 0, W 1600 KB: tape refetch 97.9 KB/block ... 6.92 ms
    x1".
- `python3 .../xb_tables.py > .../out/xb_tables.txt`: "Open: blocks 233, tables 1398, ... 0"; "tiny: blocks 198,
  tables 398, ... 190 (0.4774)".
- `python3 .../xb_tiny.py > .../out/xb_tiny.txt`: "tiny 198 (8892 B); ... 0 (0 B); Open blocks equal to an earlier
  block: 0; decompressed 209,700,196 B".

**Next action.**
- Content reuse: none. Even the free oracle is 8.32 < 10.58, so no measurement can raise it.
- Placement: no cross-block action. The one residual UNKNOWN, the tape's DRAM refetch at Finish at ten workers on the
  i9, is read off E1's planned i9 handoff (uncore reads with and without EvictOutput, both arms in one build). A
  shipped-arm tape share above about 150 KB a block would reopen only E1's flush or a W reduction.

**Verdict: STOP.**
- Every cross-block content body has a charged ceiling of at most 4.94 ms x1 (4.54 held out), and 8.32 (8.06) even
  with free identification and 100% reuse.
- The largest single body is XB-SLP on BM8: 4.49, 3.24 at L13's consecutive reuse, and -1.90 realistic.
- Placement changes only idle time and residency. Idle is <= 4.2 ms wall measured. The residency gain is modelled
  at about 0, because the shipped pool already finishes at lag 0.

## 5. Conclusion

The map's conclusion holds for this cell: no cross-block body clears the bar. The cell adds four things to it.
1. **XB-SLP's measured gain does not transfer.** The 0.9540x was measured against a kernel that built per-block rules.
   On the shipped flat route, the work a repeated join can skip is its copy (G_copy 7.44). The unavoidable probe a join
   (2.19 at the L2 floor, 7.33 realistic) takes most of it: the ceiling is 4.49, and the realistic value is negative.
2. **Placement is not what limits it.** Blocks 25-50 apart still share 0.80 (x1) and 0.84 (distinct-dev) of their
   join structures, against 0.91 for consecutive blocks. The `decode_parallel` dependency in `stops-a.md:844-846` is
   worth <= 0.86 ms of copy work.
3. **x4 inflates cross-block caches past the bar.** The content oracle reads 10.61 on x4 because 3/4 of the table
   builds become phantom hits. Every cross-block number must keep using x1 order and held-out blocks
   (`vocab/prices.md:132`).
4. **Schedules cannot help residency.** The shipped pool already finishes blocks at the lag-0 end (4.5-4.9 live
   programs). What remains of the hand-off traffic is displacement by the output, which is E1's lever, not a
   schedule's.

The one real cross-block hit rate found here, 190 of 398 tiny-block tables, is worth at most 0.42 ms. It is kept for
composition only.
