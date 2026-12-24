# feed-w-format: work the bzip2 format's invariants let the decoder skip or batch, exactly

Status: COMPLETE (climb instance w, task feed-w-format; principal feed item "Work the bzip2 format's invariants
let the decoder skip or batch, exactly | Cell format, run early"; source principal, root any, prior free).
INV1/format.md redirects the format cell here.

**Verdict: STOP for the cell (`fmt-cell-bound`).** No format invariant lets one exact body save the 10.58 ms x1
bar on the direct route. Two sub-bar pieces are recorded for composition and not refined further:
`fmt-injective-cert` (0.9-1.25 ms, master only) and `fmt-quartet-mask` (realistic 0.7-1.5, ceiling 3.2).

Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (pin 10ffe9de12b6), whole call
352.677, bar 10.58. Evidence classes: PROVED (exhaustive check or construction argument with the check named),
PRICED (counts x cited price; lower bound only where marked), SCREEN (a callgrind instruction share inside one
priced stage: a per-unit work ratio, not a time), UNKNOWN. No wall time exists for any body here.

## 1. Free information in the format, and what the shipped direct route already does with it

Pre-BWT text T = the RLE1 token stream; L = its BWT. Captures (fmt_invariants.py, 16 blocks, every block's RLE1
automaton reproduces the stored output length and CRC): alphabet 79-100 used bytes a block; RLE1 runs in every
block (captures 6-94 a block; x1 12,026 runs over 233 blocks, 1 to 1,234 a block, map/code.md 5.10); count
byte equal to its letter 0 times in 626 runs; letters with a quartet 8.25 (x1) / 10.6 (dev) a block; letters
with a nonempty J(a,2) 43.9 / 47.9.

| # | invariant (guaranteed for) | what it implies | shipped use | work it could skip or batch | ceiling x1 ms | class | binding cost / owner |
|---|---|---|---|---|---:|---|---|
| 1 | used-byte bitmap -> seq_to_unseq strictly increasing (every stream, by construction) | MTF list distinct; a nonzero MTF index always changes the front; L's runs from the front are maximal except the 127 cap | `runs.is_injective()` (O(256)); master `try_program` still runs O(records) `records_injective` (open.rs:446-452, called :3602) | the O(records) check | 1.25 | PROVED / PRICED | candidate `fmt-injective-cert` |
| 1b | same | 256-entry per-byte loops over absent bytes (nInUse 79-100) | loops run all 256 | shrink to nInUse | <= 0.4 | PRICED (order) | below 0.1% |
| 2 | alphaSize = nInUse + 2; MTF list of nInUse | front works on 88-96 symbols | front_avx2_u8 | none new | (INV1/mtf <= 8.53) | STOP | INV1/mtf.md |
| 3 | 50-symbol selector groups, 2-6 tables, lengths <= 20 | one table per group | B=10 K<=3 root LUT, per-group switch | selector/table work is <= 3% of scan | (INV1/huffman <= 4.4 realistic) | STOP | L18 L43 L69 L84 L236 L279 #3984; INV1/huffman.md |
| 4 | block CRC over the RLE1-decoded output; stream CRC = rotl1 ^ block CRC | every output byte must be checked (a corrupt stream whose Huffman data still decodes is caught only here) | per-32 KiB tile PCLMUL fold inside emit, 0.043 ns/B measured = 9.02 ms; stage price 12.75 | none: any exact CRC reads every output byte; floor 0.078 cycles/B (L272 port model) = 3.35 ms | 5.67 (measured basis) / 9.40 (stage basis) | PRICED | L272 (MEM+SHARE; fresh tiles 1.059-1.089x); L124 (14.7 ns a combine); L127; L161; L243 |
| 4b | CRC linearity (per-word CRC x x^(8 len)) | CRC could ride in the chase per visit | not used | per visit >= 3 PCLMUL (word multiply + Barrett): 26.57M x 3 = 79.7M port-5 uops >= 16.3 ms of port-5 cycles x1 against the 9.0 ms replaced | negative | PRICED | L124, L161 |
| 5 | RLE1 grammar: c, cc, ccc, cccc+count(0..251); T has no 5-run except count == letter; each quartet is followed by its count byte | the quartets are exactly the 4-runs of T; J(a,5) empty unless count == letter (refused) | J(a,k) interval search (`edited_length`), seal metadata (suffix/interior bands, LONG-word flags), aa-collecting scalar wiring, arena `ret_start` | see section 2.1 row 5; every block has runs, so no skip certificate | all-in if free <= 15.19; unowned part <= 8.28 | PRICED + SCREEN | aa premium -> W00 seed-words pick 3 (triaged sub-bar ~7.6, kept for composition); `ret_start` and try_rank -> live hold #3940; batching piece `fmt-quartet-mask` |
| 6 | origPtr < n, one cycle | validity | checked, refuse | constant per block | 0 | — | — |
| 7 | block size: n <= level x 100,000 <= 900,000 < 2^20 | narrow indices | const BITS 17/18 chase, u16 ranks, Narrow nodes | already exploited | 0 | — | — |
| 8 | block start = previous EOB bit; 48-bit magic | split points | atlas-magic-avx2 scan 3.60 ms total | chaining from EOB | <= 2.57 | STOP | INV1/huffman C-huff-2; local-finish-schedule (<= 4.2 of 136.5 ms wall) |
| 9 | randomised bit, nGroups, nSelectors | per-block constants | one branch a block | none | 0 | — | — |

## 2. Candidates

### 2.1 `fmt-cell-bound` (STOP)

Typed claim: for every exact body B that uses the format's free information (section 1) inside the shipped
direct route, saving(B) < 10.58 ms x1 on Wikidata x4.

| piece | shipped cost replaced (x1 ms) | floor of any exact replacement | ceiling | realistic | evidence |
|---|---:|---:|---:|---:|---|
| 1 records re-check | 0.94-1.25 (18.36M Ir at IPC 4-3) | 0.12 (O(256) seq check, if not already cached) | 1.25 | 0.9 | PRICED (callgrind 1.125 Ir a record, vectorised, Bc 0; runs 16,320,934) |
| 1b absent-byte loops | <= 0.4 | ~0 | 0.4 | 0.1 | PRICED (order of magnitude) |
| 4 CRC | 9.02 (0.043 ns/B) or 12.75 (stage) | 3.35 (0.078 cycles/B) | 5.67 / 9.40 | 0 (L272: no exact fold beats the shipped one on fresh tiles) | PRICED; L272 |
| 5a edited_length | 3.628 (rle1 stage, 0.0173 ns/B, IPC 1.08) | hit search bounded by 4,096 hits a block: part of 0.63 below | — | — | PRICED (stage counters; callgrind sees 8.0M Ir x1 in interval_rle.rs:154-710 of the stage's 19.1M insns) |
| 5b seal RLE1 metadata | 1.83 (bottom-up, 26.8M Ir at IPC 3) to 5.29 (SCREEN: 0.491 of the seal's Ir x 10.766) | — | — | — | SCREEN / UNKNOWN in time |
| 5a+5b unowned total | 5.46-8.92 | 0.63 (one batched quartet test a band >= 4 uops, 0.19 uops a new LONG byte, 0.4 hit search) | **8.28** | 1.5-3 | PRICED + SCREEN |
| 5c arena `ret_start` | 0.39-0.77 (7.53M Ir at IPC 4-2) | held artefact: no second producer | (held) | — | live hold #3940 writes ret_start as nodes are |
| 5d aa-collecting wiring premium | <= 5.5 (map/code.md finding 7: whole direct-vs-stream wiring gap) | interval predicate 0.4-0.8 (pick 3) | (owned) | (pick 3) | owned by seed-words pick 3 |
| 8 block-end chaining | 3.60 scan | — | 2.57 | ~0 | INV1/huffman C-huff-2 STOP |

- Every piece is below the bar alone. The largest unowned piece is the RLE1 metadata plus `edited_length`,
  ceiling 8.28. The all-in RLE1 cost would be 15.19 only if the resolution were free and the owned pieces (aa
  wiring premium, `ret_start`) were counted too. They belong to pick 3 and the #3940 hold.
- The pieces sit on five different stages and need five separate mechanisms. Each has its own floor and its own
  prior STOP, so no single format body collects them. A composition of everything in this cell is realistically
  0.9 + 0.1 + (1.5 to 3) + 0 + 0 = 2.5-4 ms x1.
- Held-out regime (m/n 0.2247 against 0.1267, records/n 0.1396 against 0.1009, 4.45 B a visit). The per-band
  and per-record pieces scale by 1.77 and 1.38. Pricing both:
  - injective 1.3-1.7;
  - seal metadata 3.2 bottom-up to 9.4 SCREEN;
  - unowned RLE1 ceiling 7.5 bottom-up to 13.6 SCREEN upper;
  - CRC 4.45/7.89 of the bytes a visit, so it stays per byte.
  The SCREEN upper there exceeds 10.58. That is a reason to measure the seal's metadata share before any
  composition relies on it (next action), not a candidate: the Wikidata ceiling is 8.28.
- Binding cost: the identification work on the whole set. Every band's code and every new LONG word must be
  tested for a quartet, because quartets occur in every block and at any offset. That test is the metadata the
  seal already collects. The format adds nothing that shrinks the set: the count byte is unconstrained (0..251,
  and 252..255 are accepted by the reference decoder), and the quartet letters are 8-11 of 88-96 but are known
  only after the J search they would gate.
- A per-letter wiring dispatch (AVX2 for letters without quartets) is dominated by pick 3, whose O(1) interval
  predicate lets every band use the AVX2 store. It also needs the quartet-letter certificate that costs the J
  search, so it is not pursued.

### 2.2 `fmt-injective-cert` (marginal, kept for composition)

- **Signature:** `InjCert: UsedMap -> bool` (the bitmap's `seq_is_injective`, O(256), runs.rs) replaces
  `records_injective: Runs.records -> bool` (O(records)) at master open.rs:3602. The new guard is
  `r.is_injective() || records_injective(recs)`, the form #3940 head 3e28f5db already uses at its other call
  sites.
- **Stages replaced:** the records re-check inside `try_program`, which is plumbing inside the finish (no stage
  row of its own). Nothing else changes.
- **Exactness: PROVED.**
  - seq_to_unseq is strictly increasing by construction, so the MTF list is distinct.
  - RUNA/RUNB zero runs repeat the front. A nonzero index j moves list[j], which differs from list[0], to the
    front.
  - So consecutive runs of the front's output differ, and records split only at the 127 cap. `records_injective`
    is therefore true whenever `is_injective()` is.
  - Checks: exhaustive over every MTF index sequence of length <= 7 on lists of size 1..5 with cap 3 (123,039
    cases), and on all 16 capture blocks (16/16).
  - The short-circuit keeps the full check reachable, so it stays exact on any input.
- **Counts and cost:**
  - Removed: 18.36M Ir x1 (1.125 Ir a record x 16,320,934 runs), vectorised, no conditional branch. That is
    0.94-1.25 ms at IPC 4-3. The 32.6 MB x1 L2 read is overlapped inside that.
  - Added: <= 0.12 ms, only if `is_injective()` is not already computed on this path (UNKNOWN; charged).
- **Savings:** ceiling 1.25, realistic 0.9.
  - master: as above.
  - #3940 head: 0 on its `try_program_ranks` path, which has no records; 0.9-1.25 when it falls back to
    `try_program`.
  - It removes a consumer of the records and builds no second producer.
- **Novelty:** recombination (deletion of a redundant check by an existing certificate). The fact: the bitmap
  makes injectivity a per-block O(256) fact, not a per-record one.
- **Plausibility and uncertainty:** plausibility 0.9 (exactness certain; the saving depends on the IPC of a
  vectorised scan), uncertainty 0.3.
- **Next action:** fold the one-line guard into the first composition patch. Alone it is 0.27% of the call,
  below measurement noise, so it does not merit an i9 slot of its own.

### 2.3 `fmt-quartet-mask` (marginal, kept for composition)

- **Signature:** `QuartetMask: Codes(inline16, lens) + NewLongWords(spelling) -> bitset over new codes`. A set
  bit means the code holds a quartet whose count byte lies inside the code. It is produced by one batched AVX2
  pass after the seal and consumed by `edited_length` in place of `interior_bands`.
- **Replaces:** the per-band in-loop `swar_u128_has_interior_quartet` (interval_rle.rs:97-111, called at
  out_scratch_flat.rs:766) and the interior scan of `scan_long_word_flags` (interval_rle.rs:114-153, 13-byte
  u128 stride, called at :804 and :821). The suffix-band check and `raw_mass` stay.
- **Fact that makes it cheaper:**
  - New inline codes are 16-byte lanes of the contiguous `inline16` array, in the band order of the new-code
    bands. One 256-bit vector therefore tests two codes, and the in-lane byte shift (vpsrldq per 128-bit lane)
    is exactly a per-code shift.
  - The RLE1 grammar makes the test exactly "four equal bytes followed by a byte inside the code": three shifted
    compares. The only 5-run case is count == letter, which `edited_length` refuses anyway.
  - LONG words use a 32-byte stride with a 3-byte carry, in place of the 13-byte u128 stride.
- **State bookkeeping:** the consumer needs (dst, span, code) for each flagged band. A u32 band index per new
  code is written in the seal: 827,858 stores, 3.3 MB x1, charged 0.2 ms. Flagged codes are rare (bounded by the
  4,096-hit cap), so their pushes cost about 0.
- **Cost:**
  - inline: about 7.5 uops a code (load, 3 shifts, 3 compares, 2 ands, length mask by compare with broadcast
    lens, movemask, test). 827,858 x 7.5 = 6.2M uops.
  - LONG: 6.4M new LONG bytes x1 x 0.19 = 1.2M uops.
  - Total 7.4M uops at about 3.5 a cycle = 0.43 ms. Reading `inline16` (13.2 MB x1, L2-hot after the seal) is
    overlapped.
- **Removed:** 19.20M Ir x1 of interior tests, 1.31 ms bottom-up at IPC 3, or 2.71-3.79 ms SCREEN (0.352 of the
  seal's Ir x 7.70-10.77).
- **Savings:** ceiling 3.79 - 0.43 - 0.2 = 3.2; realistic 1.31 - 0.63 = 0.7 to about 1.5. Below the bar, so it
  is not refined further. It composes with pick 3, whose fused seal-wire still pays the shipped metadata inside
  its 9.3 ns a band.
- **Novelty:** new representation. QuartetMask is defined from the reference artefacts Codes and Dictionary;
  this is a "batch" in the feed's sense.
- **Plausibility and uncertainty:** plausibility 0.6, uncertainty 0.6 (the seal's time split is unknown).
- **Next action (cheapest step to raise or kill it):** time the seal stage on the 233 blocks with the
  `collect_meta` switch forced off and on. The switch already exists (`rle_meta.enabled`) and the bands are
  identical either way. Below 1.5 ms x1 of difference, kill this candidate; above 4, re-price the RLE1 unowned
  ceiling with it.

## 3. Prior records and owners

- Huffman, selectors: L18 L43 L69 L84 L236 L279 #3984; INV1/huffman.md (C-huff-1, C-huff-2 STOP).
- MTF, alphabet: INV1/mtf.md STOP; L196, L109.
- RLE1 and CRC settle family: L19 L30 L47 L50 L57 L60 L67 L75 L82-L90 L106 L107 L111 L124 L127 L161 L173 L177
  L204-L209 L243 L253 L272 (stops-a, stops-b, stops-c).
- Owners: the aa-interval predicate and the fused seal-wire belong to W00 seed-words pick 3
  (C/seed-words-aa-interval-fused-sealwire.md; LEDGER seed-triage R01). `ret_start`, the records and the try_rank
  re-enable belong to the live hold #3940 (map/live.md).
- Scheduling and stream CRC: local-finish-schedule.

## 4. Witnesses

Everything runs from `research/explorations/paid-inversion-climb/synth/C/scripts/`. Python 3 with numpy, the
shared captures and the shared callgrind outputs; nothing is built.

- `python3 fmt_invariants.py` (sha256 a48eb3a515ac754a..., 2.3 s), writes out/fmt_invariants.json.
  - On all 16 blocks the exact RLE1 automaton gives out_len = meta and the CRC matches (16/16).
  - x1: n 7,199,885; records 726,150; RLE1 runs 194; J2 123,638; J3 7,511; J4 194; letters J4 8.25; alphabet
    88.25.
  - dev: records 1,005,152; runs 432; letters J4 10.6.
  - count == letter: 0.
- `python3 fmt_bound.py` (sha256 b01dd8c82242625e..., 2.9 s), writes out/fmt_bound.json.
  - Inputs: /home/user/scratch/pic/calib/cg-b{1,51,379}.out (sha256 15d982666542eb5b / 4c2f5ff1db034ebe /
    9ac53f772004dfe5; base arm pin 10ffe9de12b6, captures/callgrind.md) and captures x1-b1/b51/b379.
  - Ir over the three blocks: records_injective 318,583 Ir (Bc 0); swar 122,800; scan_long 215,139;
    interval_rle.rs:154-710 140,798; seal meta lines 134,019; seal loop 622,814; arena ret_start 132,624; wire aa
    lines 178,518.
  - Ratios: 1.125 Ir a record; seal metadata share 0.491; interior-test share 0.352.
  - Bounds: injective 0.94-1.25; seal meta 1.83 (IPC 3) or 3.78-5.29 SCREEN; ret_start 0.39-0.77; RLE1 all-in
    if free 15.19; floor 0.63; unowned ceiling 8.28; CRC ceiling 5.67/9.40.
  - Exhaustive MTF check 123,039 cases; captures injective 16/16.
- `python3 fmt_cg_lines.py FILE:LO-HI ...` (sha256 e5929a7fb6e6b02e...): the line-level self-cost reader that
  fmt_bound.py uses.
