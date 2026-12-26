# W1 inventor: compressed permutations and residency

Angle: find an exact intermediate whose working set fits beside the 0.88 MiB fresh output (≤ ~1.1 MiB) by storing
the permutation compactly, then price it constructor first. TRAIN only. HELD was never read.

**Verdicts (frozen in §3):**
- **A, QC-chase** (wiring-free composed chase): **stop**. Net −3.4 ms x1 [−19.1, +3.0].
- **B, QC-chase with the tape over the dead arena**: **stop**. It dies with A, even though it is the only body here
  that takes traffic under 3.39 B/B.
- **C, QueueTape** (the rank queue and the page tape share one span): **sub-bar** composition element. Net
  +0.2 ms x1 [−0.4, +0.8]. Traffic −0.19 B/B over A2, −0.34 B/B over 0.5.38.

Together these close the family "compressed permutation consumed per hop", with a measured per-hop law (§2.4).

## 0. Decisive findings

1. **The composition identity is exact on 117/117 TRAIN blocks.** For every retained, non-sentinel row x,
   S(x) = Q16[x + δ_b] | ε_b << 16. Here b is x's piece in D order: maximal runs of constant (band, queue chunk,
   epoch). Q16 is the front's own u16 queue, chunked as shipped.
2. **The directory is small.** At Open's piece count it is W + DB = 27.2 + 30.1 = **57.3 KiB a block**, against
   435.4 KiB of links (13.2%).
   - W is a 32-row rank directory: prefix << 32 | bitmap.
   - DB is 8 B per piece. Open's piece count (3,856.5) is bands 3,405.9 + chunk splits 83.4 + epoch splits 70.9 +
     anchors 186.0 + twice the RLE1 runs.
   - The permutation therefore fits in 2 B a row plus 0.53 B a row, and the per-block working set drops from
     1,432.7 KiB (Open) to 1,235.7 KiB (A) or 1,055.1 KiB (B, 101/117 blocks under the 2 MiB cliff).
3. **Every per-hop composed lookup is dead on CPU.**
   - A composed hop is three dependent loads (W, then DB, then Q16) plus shlx, popcnt and add. That is 20 fused
     µops a lane-step, against Open's 5.
   - Measured on the VM (E2, reject-only) with everything L2-resident, 8 lanes and zero spills: **≥ 9.07
     cycles/hop**. The calm-regime median is 9.74; the Open replica on the same core runs at 2.61–4.21.
   - Transferred to the i9 with a 0.906 floor, that is **≥ 8.22 i9 cycles/hop**, against Open's 5.28–5.39
     (1.10 ns/hop frozen). The chase is ≥ +15.3 ms x1 slower.
   - That cancels the whole 20.42 ms of wiring it deletes. An independent µop count gives the same answer: +16.4
     µops a hop at R8's 0.0391–0.0513 ns/µop is +17.0–22.3 ms.
4. **Residency cannot pay for decode µops.** On the VM, Open's links (435 KiB) fit in the 1 MiB L2, and the Open
   chase runs at 2.6–4.2 cycles/hop against the i9's 5.3. Even perfect L2 residency of the links is worth at most
   ~1.1–2.7 i9 cycles/hop, which is below the ≥ 2.8 cycles/hop the composed decode adds. This confirms, with a
   measured kernel, the atlas row "link entropy / residency" and R8's closure; R8's FENCE0 assumption of a free
   fence decode is now priced and false.
5. **QueueTape is the cheap residency element.**
   - The queue's only content reader is wiring (map §2.5); the tape's first write is the chase.
   - So one Program-owned span can hold both, removing min(queue span, tape) = 266.5 KiB a block from the working
     set: 88/117 blocks under the cliff, at zero decode µops.
   - The frozen-rule credit is 140.7 MB x4 (−0.336 B/B). Over A2, which removes most of the tape memset already,
     the increment is 81.5 MB (−0.194 B/B), or 0.2 ms x1 of CPU.
   - Cost: it turns the queue's lines from worker-lived into Buffer-lived (rotating). That forecloses crediting the
     queue's own +192 MB cliff to any later body that would make the worker set fit.

## 1. Inputs read, and the closure rows and STOPs this angle touches

Read in full or in the relevant part:
- README.md, model/MODEL.md (frozen), map/open-route.md (§0, §2.4–2.9, §3 inventory),
  model/inputs/twm-LEDGER.md (§1–§5), model/inputs/pic-DECISION.md.
- The prior campaign at ref `ph`: MANIFEST, rounds/R8 link-decoder-residency, rounds/R5 qfree-consumer.
- Ref `kd`: synth/INV1/wiring.md and pool.jsonl.
- frontier/dead-ends.tsv row 187.
- src/runs/ranks.rs:276–562 (the queue! macro and the `in_out` chunk guard), src/open/out_tail_tour.rs:960–1060 and
  :1600–1725 (chase_pages, run_out_u16_const_bits), src/placed/contiguous.rs:118–215 (route selection, fallback).

| row / STOP | exact assumption of the closure | how this angle relates |
|---|---|---|
| Atlas: link entropy / residency (R8) | Open has 0.59 L2-missing events a run; a hop into an L1/L2-resident table is not cheaper than the dependent-load chain allows | Confirmed with a measured kernel: making the permutation small adds ≥ 2 dependent loads a hop (§2.4) |
| Atlas: Links → Output via link decoders (R8) | m probes × cheapest 10T probe 0.67 ns = 17.80 > 15.27 room; reopen only with fewer probes than m | A still has exactly m probes, each ≥ 1.69 ns on the i9; no escape |
| R8 "u16 Q + fences, 2 B/row" (FENCE0) | fence decode free; L2 miss 0.074/probe (12-lane LRU 256 K), 0.043 under OPT | A *is* this layout with the fence decode priced: +2.8–5.9 i9 cycles/hop. FENCE0 is false |
| L186/L277 self-contained links | a self-contained link needs 26–30 bits; 0/233 blocks fit 24; C3 (3 B) 1.54–1.69x the chase, C2 2.28–2.30x; CHAIN+BOOK+SPILL | A escapes "self-contained" with a shared directory (2.53 B/row), and pays for it per hop: 2.7–3.9x Open's cycles on the VM core, and on the i9 ≥ 1.53x (central 1.69x) Open's chase, no better than the closed C3 (1.54–1.69x) |
| Atlas: wiring variants (aliased links, dst-order DBands, backward LF) | Links = Q ∘ D⁻¹ is random on one side; band crossings are 5.44% of thin runs; rescue only with ThinQ ≤ ~128 KB a block | A deletes wiring, so the random side moves into the chase, where it is priced per hop. Q16 payload is 217.7 KiB > 128 KB, so the DBands rescue condition is not met |
| R5 qfree-consumer | (A) inverse-G wiring ceiling 6.38; (B) Q-free chase ceiling 6.65; both STOP | A is the opposite (a Q-chase, links-free). Its free ceiling is 18.3 (wiring + traffic CPU − constructor lo), higher than R5's, but the measured hop kills it |
| wide-lane-chase dead end (frontier/dead-ends.tsv row 187) | AVX2 vpgatherdd lane-state chase 1.51–1.75x; worse on GDS-mitigated cores (the i9 is) | All kernels here are scalar; gather variants stay closed |
| Ledger variants A2, B1–B3, C_nostrip, D | A2 (separate Program tape) −2.15% Ir, −68.6 MB 2M DLmw, survives; queue chunk shrinks (B1–B3) raise Ir/misses | C is not a chunk shrink. It composes with A2: C's memset removal *is* A2's mechanism, so C is priced as an increment over A2 |
| Atlas: output residency (evict, NT stores, role-affine) | credits unpriced; the cache model failed out of sample | C is a scratch overlay, not an output-residency change. Only the frozen s4 credit is used; within-block reuse upside is UNKNOWN-transfer |

## 2. New invariants and operations (TRAIN, exact)

All per-block counts come from `out/qc_train.tsv` (117 TRAIN blocks, 13,042,101 retained rows) and
`out/ws_ledger.tsv`. Commands are in §5.

### 2.1 The composition identity (operation)

- Q(k) is the front's queue: for each byte a, the D-ranks (retained ranks) of a's rows in L order. It is stored as
  u16 in 2 KiB chunks of 1,008 ranks plus a 16-rank guard, chunk ids in order of first need, with epoch cuts at
  multiples of 2^16.
- The shipped wiring writes `links[x] = code << bits | S(x)` with S = Q ∘ σ⁻¹, where σ is the band map.
- A **piece** is a maximal D-run of rows with constant band, constant queue chunk and constant epoch. On a piece,
  S is a translation: S(x) = Q16[x + δ_b] | ε_b << 16, with δ_b the chunk-address offset.
- `qc_census.py` asserts four things on every block:
  1. the identity, against S taken from the tour oracle, used for checking only;
  2. that the 32-row rank directory W recovers the piece id: rank = (W[x>>5] >> 32) + popcnt((u32)W[x>>5] << (~x & 31)) − 1;
  3. that the word length (code) is constant within a piece;
  4. that following the composed successor from the root gives one cycle of length m.
- **exact = 1 on 117/117.**

### 2.2 Piece census (TRAIN means [min, max])

| quantity | value |
|---|---|
| m (retained rows) | 111,470.95 [65,112, 231,600] |
| maximal pieces (bands merged where S stays one translation) | 2,764.0 [1,041, 5,287] |
| splits inside a band: queue-chunk ends | 83.4 [46, 198] |
| splits inside a band: epoch cuts | 70.9 [0, 206] |
| new pieces from the 96 anchor sentinels (x and x+1 boundaries) | 186.0 [179, 191] |
| pieces at Open's band count (B + chunk + epoch + anchor + 2·RLE1 runs) | 3,856.5 [1,576, 6,116] |
| W rank directory (8 B / 32 rows) | 27.2 KiB [15.9, 56.5] |
| DB at Open's count (8 B / piece) / maximal | 30.1 KiB [12.3, 47.8] / 21.6 [8.1, 41.3] |
| δ range | [−230,948, +292,390]: 20-bit signed, packs in i32 |
| piece starts per 32-row granule | max 24; prefix < 2^16 (max 5,287) |
| starts per granule (12 exported blocks, Open count) | 1: 49.2%, 2: 25.0%, 3: 13.6%, > 3: 12.1% |
| queue: used chunks / payload / alloc / touched | 170.4 / 217.7 / 340.8 / 225.4 KiB |
| epochs | 2.24 [1, 4]; bits 16 on 1 TRAIN block (id 27, m 65,112), else 17–18 |

### 2.3 Working-set ledger (KiB per block, TRAIN means; output 878.9; cliff at 2,048)

Formulas are in `ws_ledger.py`. Per block they use exact counts from captures and the cost map (m, ns, N0, B,
Huffman symbols, put_bytes, pages, short bands, RLE1 runs) and ledger means where no per-block count exists (spill
4.0, spelling 35.1, lens 1.7). Open's mean, 1,432.7, reproduces the ledger's 1.43 MiB.

| layout | WS alloc | blocks < 2 MiB | mean excess | WS touched | blocks < 2 MiB | mean excess |
|---|---:|---:|---:|---:|---:|---:|
| Open (0.5.38) | 1,432.7 | 6/117 | 269.7 | 1,293.7 | 41/117 | 152.5 |
| A: links → W + DB | 1,235.7 | 43/117 | 92.3 | 1,096.7 | 98/117 | 39.5 |
| B: A + tape over the dead edges arena | 1,055.1 | 101/117 | 37.3 | 917.4 | 104/117 | 19.1 |
| C: queue and tape share one span | 1,166.2 | 88/117 | 76.9 | 1,068.3 | 98/117 | 54.7 |

### 2.4 Kernel law (E2, reject-only): the composed hop costs ≥ 8.2 i9 cycles

**Bench.** An isolated crate, `bench/` (no dependencies, its own target directory), runs on .qc exports of 12
TRAIN blocks (ids 106, 37, 96, 113, 10, 50, 48, 46, 2, 92, 29, 24). Exports come in two variants: Open's piece
count, padded with random extra splits up to Open's band count, and maximal pieces.

**Kernels.** Every kernel uses the shipped loop shape: quantum 32, stop-code detection, page allocation from the
top, follower check and trace_cycle.
- `open<BITS,12>`: a replica of `run_out_u16_const_bits`. It compiles to 5 instructions a lane-step (mov, shr,
  2 B store, and, load) with no spills.
- `q8`: the composed hop, 20 instructions a lane-step, no spills in the step loop.
- `q12`: the same at 12 lanes. It spills.
- `l8`: a one-line directory with 3 inline entries per granule and overflow. It is slower.

All kernels produced identical tapes and segment orders (asserted), and the directory constructor reproduces W and DB
from the k-order records (asserted).

**Clock.** A 25,000-iteration chain of 4 dependent adds (1 add a cycle on this core family) runs before and after
each timed run. A rep counts only when the two readings agree within 2%. Each timed run follows two warming runs.

**VM.** Intel Xeon (Cascade Lake, family 6 model 85), 4 vCPUs, 1 thread per core, L2 1 MiB, no steal growth. It
was shared with other workers (load 7–12). Rows read at the 3.40 GHz uncontended clock are "calm" (13 rows). Rows at
3.34–3.38 GHz show contention and are excluded.

| cycles/hop, calm (13 block-variants) | min | median | max |
|---|---:|---:|---:|
| open replica (links L2-resident on this VM) | 2.61 | 3.04 | 4.21 |
| **q8 composed** | **9.07** | 9.74 | 11.22 (m-weighted 9.96) |
| q12 composed (spills) | 9.82 | 11.14 | 12.88 |
| l8 one-line directory | 12.21 | 13.24 | 15.81 |
| q8 − open | 6.12 | 6.72 | 7.49 |

Run 0, at load 2.4 (5 blocks, wall-time medians, before calibration was added): open 1.11–1.48 ns/hop, q8
2.92–3.44, q12 3.43–4.18. Assuming the 3.40 GHz clock, that is open 3.8–5.0 and q8 9.9–11.7 cycles, consistent with the calm table.
Turns (lane-steps) a hop: open 12 lanes 1.15–1.47 (mean 1.26), q8 1.07–1.25 (mean 1.13).

**Transfer to the i9 as a lower bound.**
- Both are Skylake-family cores with the same 4-wide rename, the same L1 latency (4–5) and popcnt at 3.
- On the VM the whole composed set (Q16 ~220 KiB + W + DB ~57 KiB + tape pages being written) is L2-resident. On
  the i9's 256 KiB L2 it is not, so i9 latencies can only be higher, except that the client L2 hit costs 12 cycles
  where the server L2 costs 14.
- A lane-step does at most 3 L2 accesses (−6 cycles) in a 64-cycle lane-step period (9.07 × 8 / 1.134). So i9
  cycles ≥ 0.906 × VM cycles ≥ **8.22**.
- Open on the i9 is 1.10 ns/hop × 4.8–4.9 GHz = 5.28–5.39 cycles. The composed hop is therefore ≥ +2.83 i9
  cycles/hop, which is ≥ +15.3 ms x1 over 26.57 M hops.
- Independent µop bound: (20 × 1.134) − (5 × 1.26) = +16.4 fused µops a hop. At 0.0391–0.0513 ns/µop that is
  +17.0–22.3 ms x1.
- The front-end bound alone is 22.7 µops / 4 = 5.7 cycles/hop, already above Open's whole i9 hop.

**Law.** An exact per-hop representation smaller than a self-contained link needs ≥ 2 extra dependent loads a hop:
locate the piece, then translate. With ≤ 15 GPRs, the 8-lane ceiling makes that ≥ 8.2 i9 cycles. Wiring costs
20.42 ms x1 over 26.57 M rows = 0.77 ns = 3.7 i9 cycles a row.
- **Break-even.** A wiring-free per-hop decode that adds more than 3.7 i9 cycles a hop over Open's hop, less its
  constructor (~0.7 cycles a row), loses to the wiring it deletes.
- **Bar.** To clear the 9.80 bar it must add ≤ ~1.3 cycles a hop.
- The composed hop adds ≥ 2.8, and 3.7 centrally: it consumes the entire wiring saving.

## 3. Forecast (FROZEN 2026-12-26, before any HELD read; HELD was never read)

Conventions: x1 ms at 10t_direct prices. i9 4.85 GHz central (4.8–4.9). 26.57 M hops x1. Traffic credit by MODEL.md
s4's frozen rule only: removed structure's cliff misses, full if new WS + 0.88 MiB < 2 MiB, else
min(1, removed / excess) per block, apportioned by size. B/B delta = 2 × credited MB / 838.8. CPU value 3 cycles a
credited line.

### 3.1 Body A: QC-chase, a wiring-free composed chase (verdict **stop**)

1. **Signature.** Front queue Q16 (unchanged) + seal-time piece records → (W rank directory, DB piece table, with
   sentinel slots appended to Q16) → the 12-lane chase reads W, DB and Q16 instead of links → page tape (unchanged)
   → emit (unchanged).
   - New types: `W: [u64]` (prefix << 32 | 32-row bitmap) and `DB: [u64]` (hi32 = code << bits | ε << 16,
     lo32 = δ as u32).
   - Replaces `wire_fwd_edges_aa` (20.42) and the 4 B links in `edges`.
2. **Constructor (priced first).**
   - Per band, inside the seal: queue cursor advance, chunk and epoch split detection, the AaBand read-backs as two
     Q16 reads, and one k-order record [dst, span, δ, hi] per piece. That is wiring's non-store per-band work, at
     3.5–4.0 ns a band × 3,405.9 bands × 233 blocks = 2.8–3.2 ms.
   - Directory: zero W, set bits, prefix pass, rank scatter of the records into DB. VM 3.6–5.1 ns a piece in the
     calm run 0 (4.3–12.8 contended) × 3,856.5 × 233 → 1.0–2.7 ms at i9 clock.
   - Anchors: 96 lookups plus 96 sentinel slots; RLE1 edits as piece splits via a merge rebuild (~4 µs a block).
     Together ≤ 1 ms.
   - **Constructor: 4.0 [2.5, 7.0] ms x1.**
3. **Consumer.** The chase changes from 5.28–5.39 to ≥ 8.22, central 0.906 × 9.96 = 9.02, upper 11.22 i9
   cycles/hop (§2.4). **Delta +20.2 [+15.3, +32.9] ms x1.**
   - edited_length probes go through the composed lookup (a few thousand probes, ~0).
   - Spelling, tape, CRC and first touch are unchanged.
   - The bits-16 block (1/233) keeps Open's wiring and the v2_fast path, at Open's price.
4. **Removed and net.**
   - Removed: wiring 20.42, including its +7.63 cold-Links stall, plus the traffic CPU 0.37 (below) = 20.79.
   - Net = 20.79 − 4.0 − 20.2 = **−3.4 ms x1 [−19.1, +3.0]**.
   - The free ceiling (chase delta 0) is 18.3, which is 14–17% of the 108.8–130.1 gap: not a destination body even
     free.
5. **Traffic.**
   - New WS 1,235.7 KiB alloc / 1,096.7 touched (43/117 and 98/117 blocks < 2 MiB).
   - Removed: links (cliff `wire_fwd_edges_aa` 139.86 + `wire_fwd_slow` 67.06 = 206.92 MB x4). Credited 75.0% =
     155.2 MB x4, which is **−0.370 B/B** (4.121 → 3.751) and 0.37 ms x1.
   - UNKNOWN-transfer, not counted: fault coupling at ~2.6 GB/s less DRAM rate.
6. **Exactness and malformed-input plan.**
   - Exact by §2.1 (identity asserted on 117/117) and by tape equality in the bench.
   - Refusals as Open: capture (m < 96, m > n, n > 900,000, root ≥ m, bits ∉ 1..=20), then the chase's own checks
     (taken > m, len 0, page cap, anchor id, trace_cycle, taken ≠ m).
   - Bounds are proved at construction, not per hop. Every piece's [dst + δ, dst + span − 1 + δ] must lie inside
     Q16 (δ is monotone within a piece). Bit 0 of granule 0 is forced, so rank ≥ 1. Sentinel pieces point at
     appended Q16 slots carrying the stop code.
   - A construction failure takes the shipped fallback (`front_compact` + records route, which re-reads syms;
     contiguous.rs:186), charged at the shipped price (0 on TRAIN; 4/932 blocks take it in the ledger).
7. **Closure rows.** See §1 (link residency, Links → Output, FENCE0, L186/L277, wiring variants, R5). The escape it
   attempted is deleting wiring by moving the composition into the chase. It fails on the per-hop price: law §2.4.
8. **Witness.** §5, items 1, 3 and 4.

### 3.2 Body B: A plus the page tape over the dead edges arena (verdict **stop**)

- **Mechanism.** In A the `edges` Vec dies after the seal. The chase lays its pages forward over it, and the Vec is
  then handed to the Program (ownership transfer; the recycled Program's Vec returns to the worker).
- **Working set.** 1,055.1 KiB, 101/117 blocks < 2 MiB.
- **Traffic.** Credited links + separate tape (memset 129.15 + chase 33.89 = 163.04 MB) at 93.5% / 94.0% =
  346.7 MB x4, which is **−0.827 B/B** (4.121 → 3.294, under the 3.39 destination need). The increment over A2 is
  −0.673 B/B. CPU 0.84 ms x1.
- **Net.** A + 0.47 (traffic CPU) − ownership churn 0.2 [0, 0.5] = **−3.1 [−19.1, +3.5] ms x1**.
- **Why it matters.** B is the only body here that reaches the traffic destination. It cannot be bought, because it
  needs A's per-hop decode.

### 3.3 Body C: QueueTape, rank queue and page tape in one span (verdict **sub-bar**, composition element)

1. **Signature.**
   - The block's Program-owned tape Vec (A2's `Program::tape`, sized like `s.rle`, 1,424,304 B at level 9) becomes
     the front's queue destination. It is allocated lazily zeroed (calloc), never truncated, and recycled with the
     Program.
   - Wiring reads the queue there. The chase lays its pages downward from end = max(roundup₅₁₂(used·2048),
     max_pages·512), so the tape lies over the dead queue span. Emit reads pages relative to the stored `end`.
   - The FlatSlice tape stays in `s.rle`, at `[0..]`.
   - Replaces: the separate tape lines and the queue's region of `s.rle`. No stage is deleted.
2. **Constructor.** None. One max(), one stored field and one pointer source a block: 0 ms.
3. **Consumer.**
   - The chase and emit run the same instructions (page base from the stored end): 0 µops.
   - Faults: each fresh Program first-touches max(q, t) instead of t (+~100 KiB × 43 fresh Programs), while
     `s.rle` stops faulting the queue span (−10 workers × ~0.4 MB). Delta **0 [−0.6, +0.4] ms x1** at 5,308 cycles
     a fault.
4. **Removed and net, as an increment over A2.**
   - Credited tape cliff lines: 81.5 MB x4, which is 0.20 ms x1.
   - **Net +0.2 [−0.4, +0.8] ms x1.** Over 0.5.38 add A2's own (sub-bar, MODEL.md s5) memset removal, which C
     contains; it is not re-priced here.
5. **Traffic.**
   - New WS 1,166.2 KiB alloc / 1,068.3 touched (88/117 and 98/117 blocks < 2 MiB).
   - Removed: the separate tape, min(q_alloc, tape_res) = 266.5 KiB a block. Credit 86.3% × 163.04 = 140.7 MB x4,
     **−0.336 B/B** over 0.5.38. Over A2 (tape cliff less A2's 68.6 MB): 81.5 MB, **−0.194 B/B**.
   - UNKNOWN-transfer upside, not counted:
     - The tape's writes land on queue lines that wiring read moments earlier: reuse distance ≈ links + bands +
       dictionary ≈ 0.5 MiB. So they hit even on the 29 non-fitting blocks, and the tape's 16M-model misses
       (96,322 + 81 lines x1) also go.
     - Fault coupling at −0.194 B/B (~1.36 GB/s less DRAM rate): (65–158) cycles × 1.36 × 218,452 faults x1 =
       4.0–9.7 ms x1, micro only.
   - Counter-cost: the queue's lines become Buffer-lived (rotating among ~43 Programs). In 0.5.38 they miss anyway,
     under the cliff (+192.02 MB), so this costs nothing now. But it **forecloses** crediting those 192 MB to any
     later body that would make the worker set fit. C composes against A-like working-set cuts.
6. **Exactness and malformed-input plan.**
   - Exact because the queue contents have exactly one reader (`wire_fwd_edges_aa`, map §2.5: "the only reader of
     the queue contents"), which finishes before `edited_length` and the chase. Those two read only `edges[..m]`
     and the dictionary. The chase's first page write therefore follows the last queue read, and emit reads only
     pages.
   - Refusals mirror Open's exactly. `in_out = len / 2048` is computed from the same length, so the front's
     `chunks == in_out → None` fires on the same blocks. The FlatSlice limit is computed as
     min(len − used·2048 − 32, 512 KiB), so its `< 4096` refusal fires on the same blocks. `max_pages·512 > n` is
     still refused.
   - Fallback after any refusal is `front_compact` from syms (contiguous.rs:186), which never reads the queue.
   - Changed unsafe: the front's 32 B stores get a new base pointer, under the same slice-length guard. That needs a
     B5 review; no new unsafe pattern.
7. **Closure rows.** The ledger variants (A2, B1–B3) and the output-residency row (§1). Not a chunk shrink; a
   scratch overlay. Credit only by the frozen rule.
8. **Witness.** §5, item 2.

**FROZEN.** The numbers above are not edited after this line. Later notes go below, in "Post-freeze notes".

## 4. Counterevidence and risks (stated before freeze)

- **Contention.** The VM was shared with other workers. Contended rows read 1.6–1.9x higher and are excluded by a
  clock-agreement filter; they could only strengthen the rejection. Hidden host-level hyperthread sharing could
  inflate both kernels. The q8 − open gap (6.1–7.5 cycles) was stable across 13 calm rows and agrees with the µop
  bound (+16.4 µops a hop).
- **Derived Open price.** Open's i9 chase price (1.10 ns/hop) is derived, not measured (MODEL.md s1). If the real
  hop were 1.30 ns (6.3 cycles), A's lower-bound chase delta would fall to 10.4 ms and its upper net would rise to
  +7.9, still below 9.80.
- **Narrow escapes.** A layout that keeps the composed hop to one extra dependent load would be needed. The
  one-line directory (`l8`, W and DB in one 32 B record, 3 inline entries) measured *worse* (12.2–15.8). A per-row
  piece id costs 2 B/row and defeats the residency purpose.
- **C's sizes.** C's fault estimate uses 43 fresh Programs (the ledger's `peak_live_buffers`). Programs that serve
  larger blocks touch more. RSS grows by ~4 MB.

## 5. Files and witness commands

All under `/home/user/mibz2/research/uc-intermediate/waves/W1/compressed-permutations-residency/`:
- `qc_census.py`: per-block census and the asserts of §2.1 → `out/qc_train.tsv`.
- `ws_ledger.py`: the §2.3 ledger and the frozen s4 credits → `out/ws_ledger.tsv`, with credit lines at the end.
- `export.py`: binary .qc exports for the bench. `out/export_open.txt` holds the Open-count padding values.
- `bench/`: the isolated crate (`src/main.rs`) → `out/bench_vm_cycles.tsv` (calibrated) and `out/bench_vm_run1.tsv`
  (contended wall times, not used).

Commands:
1. Census, about 6 minutes, 3 processes:
   ```
   cd /home/user/mibz2/research/uc-intermediate/waves/W1/compressed-permutations-residency && \
     QC_PROCS=3 python3 -B qc_census.py out/qc_train.tsv \
     $(cd ../../.. && python3 -c "import sys; sys.path.insert(0,'tools'); import blocks as B; print(*B.split('x1')[0])")
   ```
   Check: column `exact` is 1 on all 117 rows.
2. Ledger and credits:
   ```
   python3 -B ws_ledger.py out/qc_train.tsv > out/ws_ledger.tsv; grep '^#' out/ws_ledger.tsv
   ```
3. Exports:
   ```
   python3 -B export.py /tmp/claude-0/s/999598212557/scratchpad/qcx 106 37 96 113 10 50 48 46 2 92 29 24
   ```
   For the Open-count variant, also set `QC_EXTRA_<id>=<k>` with the k values in `out/export_open.txt`
   (1068, 1157, 971, 1084, 645, 1379, 1243, 1327, 1104, 428, 685, 614 in that id order).
4. Bench (E2, reject-only):
   ```
   cd bench && RUSTFLAGS="-C target-feature=+avx2,+bmi1,+bmi2,+popcnt,+lzcnt" CARGO_TARGET_DIR=$PWD/target \
     cargo build --release && QC_MODE=cyc ./target/release/qc-bench 31 <dir>/*.qc
   ```
   Columns: cycles/hop min (p25) and accepted reps per kernel, then the clock. Without `QC_MODE` it prints wall
   ns/hop, the directory constructor in ns a piece, and the overflow-hop share; tape equality is asserted in every
   mode.

## 6. Next questions

1. **Cliff attack within the worker.** Can the cliff be attacked with worker-lived overlays only, which do not turn
   lines into rotating ones? For example, FlatSlice into the dead `SymBuf` (both u8, both worker-lived, safe Rust):
   −min(syms, FlatSlice) ≈ −100 KiB a block. Or syms into the dead head of `edges`. This needs the per-structure
   split of the ledger's memcpy (+129 MB) and FlatSlice (+213 MB) cliff lines, and a per-block fit count.
2. **i9 oracle for the chase.** Measure Open's chase on the i9 in cycles/hop (the 1.10 ns is derived), and C's
   within-block tape reuse (Cachegrind of the tape's 2M DLmw under C).
3. **Warm recycling.** Would LIFO Program recycling per worker make the Buffer-lived lines warm? That would lift C's
   counter-cost and give the queue's 192 MB back to fitting stacks.
4. **Hop law boundary.** Is there an exact permutation form with one dependent load a hop below 4 B/row? L186/L277
   says not self-contained at ≤ 24 bits. §2.4 says shared-directory forms cost ≥ 2 extra loads. The remaining gap
   is 3 B with an exceptions side-table taken off the critical path.
