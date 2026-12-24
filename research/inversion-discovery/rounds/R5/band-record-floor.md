# R5 band-record-floor: a floor on per-band construction handling, and constructions that emit fewer or batched records

Status: FINAL (2026-12-24). Verdict: **CONDITIONAL**, with three scoped parts (see Verdict): no per-band floor
obstructs band-for-band constructions; fewer records is a STOP (at most 0.44 bar); a batched emitter is executable
and priced at 3.0-4.5 ns/band (8.75 pessimistic), below Open's 11.68. It does not move the forward family's cap of
about 1 bar.

## Question
P10, P10.2 and P10.4 found that realised band-for-band constructions are dominated by per-band handling. In the
scalar kernels that means 1-3 mispredicts, a restart scan and a reuse search per band, plus word copies and 5 record
stores. P10.2 measured emission at about 5 ns/band VM and band starts at 15-20 ns VM. P10.4 measured scalar band
control at about 15 ns per non-literal band and about 6 ns per literal band, VM.

The task asks three things:
1. Give a rigorous scoped floor for constructions that emit one record per sealed band (stores, word bytes and
   per-band control at catalogue prices, with and without branch exits). Does it leave room under Strips->Bands
   39.79 (V6-repriced 35.28) for a mechanism whose lookups were free?
2. Can records be emitted per MAXIMAL band or per component, with sealing left to the consumer? What does the
   consumer then pay per visit, and how many visits cross a sealed boundary inside a maximal band?
3. Can band records be produced branch-free in batches (terminal-mask compaction over 8-16 lanes, fixed overlapping
   stores into a slack tape)? What per-band price does that give at catalogue rows?

## Mechanism or bound (exact)

### B1. Floor for constructions that emit one record per sealed band (scope M_rec)
**Scope M_rec.** Any construction whose output is Open's band table:
- 827,858 records (`Band(u64)` = end:20 | dst:20 | code:24, src/open.rs:82-100);
- an inline16 slot plus a lens byte for each of the 262,001 short bands;
- a (start, end) slot plus a lens byte for each of the 106,866 LONG bands;
- LONG bytes in a spelling tape: 10,244,526 B, or 6,850,618 distinct with Open's dedup.

Records may come in any order, because wiring is order-independent: `links[dst+i] = code<<bits | Q_a[I+i]`.

**Rigorous part: bytes that must be stored.**
- Records 6.62 MB, slots and lens 6.27 MB, LONG bytes 6.85-10.24 MB.
- At the stores floor 0.017 ns/B (prices.md §0) that is **0.336-0.393 ms**.
- Priced by copy rows it is 0.442 ms: word_copy_le16 0.52 (i9p:4975), word_copy_le32_avx2 0.72 (i9p:4996-5004)
  and chunk32 bytes 0.017 (i9p:4989).

**Control (allowance).**
- At least 8 uops per record: pack 4, store 1, pointer 1, class select 2.
- That is 0.340 ms at A-uop (R4 M0, 0.0513 ns/uop) and 0.544 ms with the P9.3 x1.6 factor.
- The cheapest catalogue per-element streaming kernel, cmp8_ssse3 at 0.175 ns/elem, gives 0.145 ms.
- **F0 (branch-free) = 0.48-0.99 ms x1 = 0.58-1.19 ns/band.**

**With one data-dependent exit per band.** F1 = F0 + e x 827,858 x branch_miss 3.65 (i9p:5146). The exact lower
bounds on e, for a predictor that sees the last h outcomes (8 blocks, in-sample Bayes error), are:

| exit outcome | e |
|---|---:|
| band class, D order, h8 | 0.142 |
| band class, seal order, h8 | 0.222 |
| exact next length (trip-count exit), h1 | 0.355 |
| R4/P10 convention | 1.0 |

So **F1 = 0.91-4.01 ms**. For comparison:
- a serial band chain at Open's seal hard floor (20 cyc/band, i9f headroom) costs 3.39 ms;
- Open's seal floor is 4.90 ms (5.92 ns/band);
- Open's seal stage is 9.67 ms (11.68 ns/band pf).

**Room for free lookups.**
- With no setup: 35.8-39.3 ms (stale budget), 31.3-34.8 (V6).
- After R4's P8-SIMD setup lines (piece table, balancing, component starts, seeds, margins, byte log: F 8.86 /
  M 12.12 / R 19.18): **16.6-30.5 ms (stale), 12.1-25.9 (V6)**.
- So no per-band floor can stop a band-for-band construction at Open's per-band cost.
- P10's "floors at about Open's per-band cost" describes how scalar serial control realises, not a floor. P10.2 and
  P10.4 had already re-attributed it to control and walk latency.

### B2. Fewer records: maximal bands, translation pieces, components

**Lemma (exact minimum).** Split the D-ordered retained rows into intervals on which the key (translation I(x) - x,
word W(x)) is constant. Any such split has at least breaks + 1 parts, where breaks counts adjacent unequal keys.
- Lean 4 core: `split_lower_bound`, `breaks_append`, `breaks_const` in `band-record-floor/MaximalMin.lean`. It checks
  with `lean +leanprover/lean4:v4.37.1`.
- The maximal bands attain the bound by definition, so **P_G = 598,260 is the minimum** for constant-(word,
  translation) records.
- At most 229,598 records (27.7%) can go, and 213,994 of them (93.2%) are literal.
- On 8 blocks, 99.2% of the removable boundaries cross an R-component boundary (thick rows lie between them in row
  order; they are adjacent in D rank). None lies inside a final node.

**Consumer.**
- A maximal-band record is a coherent merge (open-structure: SameFuncView, listBandMaps_mergeCoherentBands), so
  wiring writes identical links. **Chase and spell resolve zero visits.**
- Only 62,322 tour steps x1 (0.235% of m; 2,001 = 0.216% on 8 blocks) go between two sealed bands of one maximal
  band. No shipped consumer uses band streaks.

**Ceiling.**
- 229,598 x (seal 11.68 + wiring band_ns 3.76) = **3.55 ms = 0.44 bar**.
- That falls to 2.22 at the seal floor and rises to 4.67 with wire_band 8.65 (i9p:5082).
- Producing the merged records costs either:
  - a D-order post-pass, 0.70 ms (3 x cmp32_avx2 per record); or
  - for the literal 93%, an on-the-fly coalesce in the segment merge: 0.15 ms, saving 0.81 ms of wiring.
- **STOP** (< 1 bar).

**Coarser units need per-visit resolution.**
- **Translation pieces** are only 2.45% fewer than maximal bands (583.6K x1, from the 8-block ratio). They leave 13.76%
  of visits (3.66M x1) to resolve, for a saving of 0.23 ms. Resolution costs at least 0.78 ms at wire_row and 3.74 ms at
  one L1 hop.
- **Per-component records** (546.5K x1) must still carry 27,645 maximal pieces per 18,289 components (8 blocks). The
  split then either moves into wiring as per-piece loops (the same count) or is paid per visit: 38.67% of visits
  (10.27M x1) x at least one L1 hop (1.024, i9p:4905) = 10.52 ms, against a 4.34 ms saving.
- **STOP.**

### B3. Batched band emitter BE (executable; K = 8 or 16 forward lane walk)
**Literal segments in the merge.**
- A segment is an R-component intersected with a first-step F-piece. Segments come from R4's piece-table merge.
- Literal segments are literal bands (law L2 below), so each one is emitted directly: 10 uops (dst, h, I = x + add,
  code = byte, pack, store).
- A branch-free 2-stream split sends literal segments to records and non-literal segments to the lane queue.
- No lane-steps, no mispredicts.

**Lanes own non-literal segments.**
- R4's gather-free K-T8/K-T16 kernel with its byte log is used.
- The next band of a segment starts at e + 1, because bands partition segments. The first band starts at the
  segment start.
- R4's exact left-margin seeding cuts long segments.

**One guarded branch per group-step.**
- `if (t = terminal mask)` guards a tzcnt/blsr loop, and each terminal lane runs a fixed slot of about 62 uops:

| slot part | uops |
|---|---:|
| tzcnt + blsr | 2 |
| spill i, dr vectors once per terminal group-step (2 stores / 1.41 terminals) | 1.4 |
| reload lane j's final i, dr | 2 |
| lane scalars: start x, start step, tape start, segment end | 4 |
| len = step - start step; h = dr + 1; e = x + dr | 3 |
| lens = min(len, 255); LONG flag | 4 |
| code = slot counter++ | 1 |
| record pack (2 shift, 2 or) + store + out pointer | 6 |
| slot (tape offset, len) pack + store | 2 |
| refill: x' = e + 1; cont = x' < segment end | 2 |
| queue head loads (start, end, piece) + qp += !cont | 4 |
| 3 cmov select | 3 |
| sub-piece restart scan: 16-B load, 3 compares, sum (R4 refill step 4) | 5 |
| initial i, o, dr, dl | 4 |
| insert into state vectors: lane-mask LUT + 4 x (vmovd, vpbroadcastd, vpblendd) | 13 |
| store lane scalars | 3 |
| loop test + branch | 2 |
| **total** | **61.4, taken as 62** |

**Words.**
- Per-lane tapes come from the byte log: a transposed qword per group-step, then an 8x8 transpose at 0.5 uop/byte
  (R4).
- A short word gets one fixed 16-B copy into its inline16 slot after the transpose (word_copy_le16).
- A LONG word is referenced in place (slot = tape offset, length), with no copy and no dedup.

**Order.** Records come out in near-D order. Wiring consumes them on the D side, with sequential link writes and one
scattered Q read per band (allowance A-wireD).

**Why not compaction or predication.**
- There are 1.41 (P8) or 2.18 (P10) terminals per terminal group-step. A vpermd-LUT compaction (cmp32_avx2
  0.282/elem x 8 = 2.26 ns per group-step) therefore costs about 10x a tzcnt/blsr extraction (2 uops per terminal).
- Full predication (one unconditional slot per group-step) costs 4.28 slots per P8 non-literal band (13.6 ns static).
  The guarded form costs 5.7-6.7 ns, so it wins while q = P(any terminal) < ~0.4.
- A second unconditional slot saves 0.139 mispredicts (0.51 ns) for 1.45 ns.
- The guard's mispredicts are bounded below by the any-terminal stream's Bayes error: P8 h8 0.512, P10 h8 0.254 per
  non-literal band (ideal queue). At these terminal densities nothing branch-free beats the guarded form.

**Mispredicts per non-literal band** (guard + loop exit when c >= 2):
- P8: 0.717 (ideal queue, h8) to 0.972 (segment-serial, h0).
- P10: 0.516 to 0.771.
- Per band overall, P8 is 0.32-0.43. R4 had estimated "about 0.4".

**Price, x1:**

| workload | static | realised | pessimistic |
|---|---:|---:|---:|
| P8 | 2.51 ms (3.03 ns/band) | 3.70 (4.47) | 7.24 (8.75) |
| P10 | 2.24 (2.71) | 3.43 (4.14) | 6.97 (8.42) |

- Realised applies x1.6 to the uops and uses segment-serial h0 mispredicts.
- Pessimistic uses P10.2's 5 ns/band VM emission as if it were i9 ns.
- For comparison: Open's seal is 9.67 ms (floor 4.90); R4's P8-SIMD per-band lines are F 5.30 / M 6.47 / R 11.09.

## Exactness
**L1 (B2) and the floor.**
- Every sealed band lies in one R-component, which is asserted. The maximal-band merge is exact by the coherent-merge
  lemmas.
- The minimum is the Lean lemma together with the census definition of P_G.
- Maximal and coalescable counts equal census-tour's elim jsonl on all 8 blocks.
- The B1 floor is a bound, valid for every block type.

**L2 (literal law).** A band is literal iff its segment's first-step piece is an R-block (psi lands in R), and then
the band is the whole segment.
- Checked on all 8 blocks: 15,346 literal segments = 15,346 literal bands, no mixed segment, `literal_iff_Rblock_piece`
  true.
- Native evidence on all 233 blocks: P10.4's prb3 literal fast path fires on exactly 458,991 bands, 233/233 + CRC.
- Proof sketch: if psi(x) is in R, the walk ends at step 1 at x's thin slot. Within bucket c, psi is increasing and no
  L = c row lies between psi(x) and psi(x+1). The slots of D-adjacent rows of one R-block piece are therefore
  consecutive.

**L3 (bands partition segments).** Every band lies in one segment (asserted), so starts are segment starts and e + 1.
- Non-literal bands follow P8's forward band law (exact 233/233, P9 native).
- Seeding is exact by the glue law (R4).
- BE's table equals Open's as a set of (dst, h, I, word); only the order and the LONG storage differ.
- Every visit's return length equals its band's word length (asserted on the oracle tour).

**Edge cases.**
- **Primary row.** Open's piece split keeps p as a width-1 retained piece, an ordinary R row. Chase termination is
  unchanged.
- **Periodic blocks (R1 contract).** The band table is identical, so the downstream handling is unchanged. The forward
  law holds on all 233 blocks.
- **RLE1 seams and CRC.** Words are pre-RLE1 bytes, and settle is unchanged.
- **Malformed input.** A global lane-step budget (<= n), queue bounds and record count (<= m) exit to Open's error
  path. This is one compare per group-step, inside the loop uops.

**Counterexamples searched for.** An internal boundary inside a final node: 0. A band spanning two segments: none
(assert). Any mismatch with block-costs or census: none.

## Counts (exact; 8 fresh blocks, 4 fit + 4 held-out)
Blocks 196 141 118 52 (fit) and 257 417 311 272 (held-out). None of them was used by the P8, S12 or R1-R4 screens.

Raw outputs:
- `band-record-floor/counts8.jsonl` (per block);
- `agg8.txt` (pooled);
- `price.txt` (price sheet).

`open_bands` is a verbatim copy of R3 fsim.py. It equals block-costs.tsv bands/short/long/final_nodes/steps/m on all 8
blocks, and census-tour's maximal and coalescable counts on all 8.

Pooled over the 8 blocks:
- m 926,919;
- sealed bands 27,704 (literal 15,346, short 8,696, LONG 3,662);
- final nodes 27,294; R-components 18,289;
- word bytes 427,772.

| quantity | 8 blocks | ratio | x1 (exact where known) |
|---|---:|---:|---:|
| maximal bands P_G | 20,078 | 0.7247 of sealed | 598,260 |
| sealed boundaries inside maximal bands | 7,626 | 0.2753 | 229,598 |
| ... literal-literal | 7,119 | 0.9335 | 213,994 |
| ... crossing an R-component boundary | 7,567 | 0.9923 | |
| ... inside one final node | 0 | 0 | |
| tour steps in same sealed / same maximal band | 4,971 / 6,972 | 0.536% / 0.752% of m | 117,632 / 179,954 |
| **tour steps crossing a sealed boundary inside a maximal band** | **2,001** | **0.216% of m** | **62,322** |
| rows in maximal bands holding >= 2 sealed bands (no resolution needed) | 509,567 | 55.0% of m | |
| translation pieces | 19,587 | 0.9755 of maximal | ~583.6K |
| rows needing word resolution under tau records | 127,578 | 13.76% of m | ~3.66M |
| maximal pieces per component (sum) / rows needing resolution | 27,645 / 358,445 | 1.377 of maximal / 38.67% of m | ~10.27M rows |
| literal / non-literal segments | 15,346 / 6,455 | literal = literal bands | |
| non-literal bands per non-literal segment 1/2/3/4-7/8-15/16+ | 4,626/963/328/386/98/54 | | |

Branch statistics. Each entry is the in-sample Bayes error: the minimum mispredicts of any predictor that sees only
the last h outcomes. Being in-sample it is optimistic, so it is a lower bound for that predictor class.

| stream | n | h0 | h1 | h2 | h4 | h8 |
|---|---:|---:|---:|---:|---:|---:|
| band class, seal (I) order, per band | 27,704 | 0.446 | 0.431 | 0.391 | 0.360 | 0.222 |
| band class, D order, per band | 27,704 | 0.446 | 0.237 | 0.192 | 0.183 | 0.142 |
| exact next length (cap 65), D order | 27,704 | 0.446 | 0.355 | | | |

K = 8 lockstep lanes, non-literal bands only (literals go through the merge). These are counting models: an ideal
D-order queue, and lanes that each own a whole segment.

| workload | lane-steps / nl band | group-steps / nl band | q | c=1/2/3/>=4 | guard err h0 / h8 / h16 per nl band |
|---|---:|---:|---:|---|---|
| P8 (word bytes) | 33.37 | 4.28 | 0.165 | 6,202/1,723/603/207 | 0.707 / 0.512 / 0.230 |
| P10 own lookups | 12.28 | 1.65 | 0.277 | 2,421/1,536/860/844 | 0.458 / 0.254 / 0.089 |
| P8 segment-serial | 33.37 | 7.11 | 0.117 | 8,575/1,446/221/53 | 0.833 / 0.676 / - |
| P10 segment-serial | 12.28 | 2.47 | 0.208 | 3,167/1,654/857/669 | 0.514 / 0.316 / - |

Segment-serial lanes without seeding idle 41% (P8) and 38% (P10) of lane-steps. This is R4's obstruction C2, which
R4's seeding addresses.

On P10's reuse:
- 18.5% of reused lookups sit at segment-first bands, which reuse from the D-previous segment. A lane that owns a
  segment may lose them: up to +31% own lane-steps.
- This script's full-reuse rule flags 31% of non-literal bands; P10's x1 count is 14.4%. Both are used as a range.

## Charged budget
x1, pf/10T. Prices come from map/prices.md rows (cited above).

Labelled allowances:
- **A-uop:** 0.0513 ns/uop (R4 M0, unmeasured).
- **REAL:** the P9.3 x1.6 realisation factor, applied to every uop count.
- **Exact-count mispredicts:** priced at branch_miss 3.65.
- **A-wireD:** wiring's per-band term is unchanged under D-order consumption.
- **A-tape:** LONG words are read from lane tapes with no extra indirection.
- **P10.2 emission:** 5 ns/band VM, used only as a pessimistic bound.

P9 and P10 are applied as follows:
- No band record is priced at a store alone. The realised and pessimistic columns carry P9.3's factor and P10.2's
  measured emission.
- No interval-walk event is priced at one MLP hop. Lane-steps use R4's tiers.

| item | ms x1 |
|---|---:|
| B1 floor F0 branch-free / F1 with one exit per band | 0.48-0.99 / 0.91-4.01 |
| B2 ceiling for maximal records (Open prices) | 3.55 (0.44 bar) |
| B2 tau / component net | < 0 (resolution 0.78-3.74 vs 0.23; 2.20-10.52 vs 4.34) |
| **BE, P8: static / realised / pessimistic** | **2.51 / 3.70 / 7.24** |
| ... of which (realised) non-literal slot uops 1.88, guard+loop mispredicts 1.31, literal records 0.38, inline copies 0.14 | |
| BE, P10: static / realised / pessimistic | 2.24 / 3.43 / 6.97 |

Family substitution: BE replaces R4's per-band lines (records, refill logic, refill mispredicts).

| body | static | realised | pessimistic | vs 39.79 / 35.28 |
|---|---:|---:|---:|---|
| P8-SIMD tier F (non-band 24.55) | 27.06 | 28.25 | 31.79 | passes both |
| P8-SIMD tier M (non-band 33.68) | 36.19 | **37.38** | 40.92 | stale: passes at static and realised only; V6: fails at all three |
| P8-SIMD tier R (non-band 46.32) | 48.83 | 50.02 | 53.56 | fails (the non-band terms alone exceed the budget) |

Per-band allowance h*, i.e. (budget - non-band) / 827,858:
- P8-SIMD F: 18.4 / 13.0 ns (stale / V6);
- P8-SIMD M: 7.38 / 1.93 ns, the latter below BE static 3.03 but above the floor 0.58-1.19;
- P8-SIMD R: negative.

**P10-SIMD projection (indicative, not a body price).** It combines R4's setup, R4's lane-step tiers on 4.50M own
lookups (up to x1.31 for reuse lost at segment starts), a branch-free reuse search (5 L1 or L2 probes per
non-literal band) and P10 extras (path-log state 0.18, 64-B prefix copy 0.12, long-prefix exits 0.10, full-reuse
exits 0.19-0.42):

| tier | lo | mid | hi |
|---|---:|---:|---:|
| F | 19.9 | 24.8 | 32.1 |
| M | 25.5 | 30.7 | 38.3 |
| R | 34.7 | 40.3 | 48.2 |

Break-even lane-step price at M setup, against R4's tiers 1.33 / 1.77 / 1.99 ns:
- P8: 1.96 ns stale / 1.59 V6 (BE realised).
- P10: 4.54 stale / 3.59 V6 (BE realised, L1 search), or 2.00 / 1.28 (pessimistic, L2 search, reuse loss).

**Reality check from P10.4 (VM).**
- Scalar prb3 band control is about 15 ns per non-literal band plus about 6 ns per literal band, about 36 us/blk.
  That is already below Open's seal on the VM (19.84 ms x1, about 24 ns/band).
- With the P9.3 2.84 ns SIMD lookup in place of the 6 ns serial lookups, P10.4's decomposition gives 175-196 us/blk
  against Open's 236. That is 0.74-0.83, about 35.6-39.6 ms pf-equivalent.
- This VM bracket does not reject, but it puts P10-SIMD at about 1 bar, and BE plus a branch-free reuse search is
  not shown to be cheaper per band than prb3's measured scalar control.

## Verdict
**CONDITIONAL** (scoped). It has three parts.

**1. No per-band floor obstruction (an impossibility result for the per-band obstruction; scope M_rec, Open's table
format).**
- Branch-free per-band handling floors at 0.58-1.19 ns/band (0.48-0.99 ms). With one exit per band it is 1.1-4.8
  ns/band.
- With lookups free, 12.1-39.3 ms of room remains under either budget at any of R4's setup tiers.
- Per-band handling cannot be what holds band-for-band constructions at Open's cost.

**2. STOP: fewer records.**
- Maximal-band records are exact and need zero per-visit resolution: 62,322 tour steps cross a sealed boundary
  inside a maximal band, and none of them needs resolving.
- They remove at most 229,598 records, worth 3.55 ms = 0.44 bar at Open's prices.
- Translation-piece and component records lose to per-visit resolution, at 13.8% and 38.7% of visits.

**3. CONDITIONAL: batched emission BE.**
- BE is an executable construction priced below Open's per-band cost in all three pricings: 3.03 / 4.47 / 8.75
  ns/band against 11.68.
- Its allowances are A-uop, x1.6, exact-count guard mispredicts, A-wireD and A-tape.
- Terminal-mask SIMD compaction and full predication are both worse than one guarded branch per group-step plus a
  fixed per-terminal slot, because terminals are sparse (q 0.12-0.28).
- Against R4's P8-SIMD M per-band lines, BE saves 2.77 ms realised (3.96 static, -0.77 pessimistic), which is at
  most 0.5 bar.
- BE is not shown to beat P10.4's measured scalar control. The forward family stays decided by the lane-step price
  and the fixed costs, at about 1 bar (P10.4).
- The P8-SIMD M body with BE is 37.38 (realised) against 39.79: it fails the V6 budget at all three pricings.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/band-record-floor
python3 brf_counts.py 196 141 118 52 257 417 311 272 > counts8.jsonl   # ~1 s; asserts Open replay = block-costs
python3 brf_agg.py counts8.jsonl > agg8.txt                             # pooled counts and ratios
python3 brf_price.py counts8.jsonl > price.txt                          # price sheet (Q1, Q2, Q3, families)
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 MaximalMin.lean   # maximal-band minimality
```
