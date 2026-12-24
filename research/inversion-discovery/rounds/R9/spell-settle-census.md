# R9 spell-settle-census (W7-3): a count census and lower bound for the frontier's binding stage

Status: **FINAL (2026-12-24, build-free)**. Verdict: **STOP for the count premise (scoped)**, with a **typed-hole
handoff (Open-internal prices)** and a correction to the R6 frontier's "today" for this stage. Python + numpy on 8
fresh captures (4 fit, 4 held-out), one core-Lean file. Scripts and raw outputs: `rounds/R9/spell-settle-census/`.

## Question
R6 RANKING s3.4: at T2 spell_settle must run at <= 7.45 cyc/visit (1.5259 ns, 40.54 ms x1); at T1 the figure is
6.76 cyc (1.3854 ns, 36.81 ms). Today's figure is 11.10 cyc (the stale pf stage, 2.275 ns, 60.44 ms) and the floor is
5.78 cyc (4.05 spelling incl. LONG + 1.73 settle-CRC). The stage carries 19.9 of the 45.3 ms that T2 still has to cut.
The changed premise is to read the stage's parts as COUNTS, not as a per-visit price. Required:
1. a census on 8 fresh blocks;
2. a structural lower bound on the spelling work of any visit-wise decoder from band words, plus the best
   count-reduced scheme, priced at floor cycles;
3. a decision: does any count lever reach 7.45 (or 6.76) without a parse, and if not, what is the gap?

## Mechanism or bound (exact)

**Model VW (visit-wise word emission).** The output is W(c_1) ... W(c_m): the band words of the tour's visits in tour
order. Each W(c) comes from the band dictionary (literal: the code is the byte; inline: <= 16 B slot; LONG: > 16 B
deduplicated entry). Any lane split, batching, vectorisation or reordering of the writes is allowed. No byte comes from
earlier output, so there is no parse and no LZ copy.

**Bound B (what is forced).** For any VW decoder on the i9 core shape (4-wide issue, 2 loads + 1 store per cycle,
AVX2 32 B stores):
- (V1) CRC over all N post-RLE1 bytes: >= 14 cyc / 64 B on port 5 (the i9f settle-crc floor), i.e. **1.727 cyc/visit**.
  This is fixed. Word-level CRC on the dictionary is R2 settle-algebra, STOP at every price row (check: break-even
  0.1019 ns/B > 0.095).
- (V2) Every output byte is stored: >= ceil(n/32) stores = 0.2467/visit. Bytes of two visits can share a store only if
  they are first assembled in a register. Literal codes assemble for free with one pack per <= 16 consecutive literals;
  any other visit's bytes come from a separate load at a data-dependent offset. Without cross-class assembly, stores >=
  literal packs 0.1191 + inline 0.1200 + LONG ceil(l/32) 0.2283 = **0.4674/visit**.
- (V3) m codes are read and m offsets are formed. The prefix sum e_v = sum of lengths before v costs about 5/16
  uop/visit vectorised.
- (V4) Every non-literal visit reads the dictionary: >= 1 load per inline visit and ceil(l/32) per LONG visit; loads
  >= 0.4108/visit.
- (V5) Class decisions. The tour changes class 0.2144 times per visit (LONG/short 0.0937, literal/non-literal 0.1816).
  At each change the decoder either takes a data-dependent branch (a mispredict risk) or does branch-free class-uniform
  or partition work (>= 1 select uop/visit, +0.25 cyc).
- Nothing else is forced. The dictionary is already one copy (s Counts). RLE1 events are 0.068 quartets per kB, all of
  which become frames. The visit count m is fixed by the retained set, and changing it needs a parse or a different R
  (excluded / dead).

Spelling >= max(stores 0.467, loads/2 0.205, uops/4 0.313) = 0.467 cyc/visit; the store port binds. Adding CRC and
branch-free control gives **VW >= 2.44 cyc/visit = 13.30 ms x1** (absolute byte floor: >= 1.97 cyc/visit). That
leaves **2.77x / 3.05x headroom under T1 / T2**. **There is no count obstruction.** The frontier's 5.78-cycle floor is
the realisation floor of Open's loop shape, not a structural bound. The binding is realisation: per-visit instruction
count and control flow.

**Best count-reduced scheme S\*** (all of it inside Open's spell/settle kernels):
- **L1 grid-8 literal packing.** One "all 8 literal?" test per 8 codes. An all-literal group is one 16 B code load +
  pack + 8 B store; any other group takes the per-code path.
- **L2 deferred, page-sorted LONG copies.**
  - The main loop treats a LONG code like a short one: a blind 16 B store and an advance by the true length, using a
    u16 length table. It never branches on LONG.
  - A bitmask pre-pass over the u16 codes puts LONG codes in a separate code range, which is a free relabel at seal.
  - Per page, the LONG visits (their dst recovered by re-walking at most 15 code lengths) are sorted by length class
    and copied afterwards.
- **L5 RLE1 by exception.**
  - The per-byte settle work becomes CRC only.
  - Frames are found from seal-time word flags (an interior quartet, prefix/suffix runs) plus one test per seam: 16
    per vector compare for literal|literal seams, one table compare otherwise, and a run-length follow-up at
    equal-byte seams.
  - L5 pays only against a fused settle above 0.0709 ns/B.
- **L3 one-copy dictionary.** Already in Open.
- **L4 settle algebra.** Excluded (R2 STOP).

## Exactness
- **L1.** A literal band's word is [a] and its code is a (seal, out_scratch_flat.rs:741). Packing G literal codes
  writes exactly their concatenation, and code segmentation is free (ChaseSpelling `spellTape_merge_two`). Groups that
  are not all literal take today's path.
- **L2: proved in `lean/DeferredSpell.lean`** (core Lean 4.37.1, no Mathlib, axioms [propext, Quot.sound], no sorry).
  - `last_writer` says the value at x is the value of the last write covering x.
  - `deferred_short` says a visit's own blind store wins at x when every later blind store starts after x and no LONG
    copy covers x.
  - `deferred_long` says a LONG copy wins at x when no later LONG copy covers x.
  - The side conditions are facts of the tour:
    - e_{v+1} = e_v + l_v > x;
    - LONG copies write exactly their own regions, which are disjoint;
    - a LONG code's blind 16 B store lies inside its own region (l > 16).
  - Counterexample (in the file, by `decide`): with the LONG copy first, a short word's junk tail overwrites it
    ([1,2,9,9] instead of [1,2,3,4]). The deferred loop must run after the page's short pass.
  - The u16 length table holds every LONG word: the maximum is 2,364 B on the 8 blocks. A length >= 65,536 takes the
    shipped path. Open's page/tile limit checks (`ChunkHit::Long`) are unchanged.
- **L5.**
  - A frame starts only at a quartet start, and the greedy parse turns every quartet into a frame (493 = 493 on the 8
    blocks).
  - A quartet lies either inside one word (the seal-time interior-quartet flag) or across a seam, and a seam inside a
    quartet has equal bytes on both sides. Testing every seam therefore finds every candidate.
  - Taking the candidates in order is R2's exact black-box scan (`rle1_scan.py`). RunUnfinished is a quartet at the end
    of the text, so it is caught too.
  - Unlike R2 settle-algebra, the CRC still folds every output byte, so the assurance does not change.
  - Counterexample: testing only literal|literal seams misses "xa|aa|a" across inline/LONG words, which is why every
    seam is tested and priced.
- **Primary, periodic, multi-cycle, malformed input.**
  - Primary: the tour starts at p, asserted on 8/8 (row p at time 0).
  - Periodic and multi-cycle: no lever skips any part of the walk. Delivery is Open's chained, accepted tour (taken ==
    m and one 96-cycle), so the R7 cycle-certificate contract holds trivially with no class-H certificate. Periodic
    blocks go first through the R1 Q1 gcd contract, then Open's generic walk (charged as today).
  - Malformed input: bad origPtr, RunUnfinished and BlockCrc behave as today, because the output bytes and the CRC
    input are identical.
- **Replay check.** The Python seal and code assignment, including the 1024-entry direct-mapped long_hash dedup, match
  block-costs.tsv exactly on all 8 blocks (m, bands, bands_short, bands_long, long_spells, out_bytes, steps). Every
  LONG visit's bytes equal T at its time (oracle). RLE1 + CRC-32 equal the stored CRC on 8/8.

## Counts
Blocks: 13 63 130 200 (fit), 237 299 346 413 (held-out). Command: `census.py census8.jsonl $(cat ids8.txt)`, then
`agg.py`. Raw data: `census8.jsonl`, `census8_totals.json`, `agg8.txt`. The sample has n/m 9.36 and a long share of
0.0707, against x1 7.89 and 0.0643. Per-long-visit ratios are applied to x1 LONG; literal shares are scaled by the
greedy-pack ratio x1/8-block (0.973-0.990) [LABEL].

| census item | 8 blocks (fit / held-out agree) | per unit |
|---|---:|---|
| visits m / literal / inline / long | 769,200 / 627,268 / 87,554 / 54,378 | 0.8155 / 0.1138 / 0.0707 m |
| long bytes | 6,094,300 (0.846 n), mean 112.1 B | x1 170.46M B, 99.8 B |
| long bands / Open dictionary entries / distinct long words | 3,455 / 2,197 / 2,195 | 15.74 visits/band, **24.75 visits/entry** |
| dictionary bytes | 264,168 (32.2 KiB/block) | long bytes / dict bytes = 23.1 |
| long words' LRU source reuse within 16 / 32 KiB; first use | 0.868 / 0.959; 0.040 | already one L1/L2 copy |
| same code as previous LONG visit; within last 2 / 4 / 16 LONG visits | 0.0020; 0.0049 / 0.052 / 0.477 | no register-reuse lever |
| LONG runs (mean length) / LONG-short transitions | 36,043 (1.51; 60% singletons) / 72,079 | **1.326 per long visit**, 0.0937 per visit |
| len <= 64 share; flips; > 64 trip changes | 0.553; 0.410/long; 0.359/long | |
| mispredicts, shipped loop's 3 branches: bimodal / gshare-12 model | 2.141 / **1.260 per long visit** | i9 PMU 0.5.35: 1.10; R4 counters (older build): 1.92 |
| same, deferred LONG loop / page-sorted | 0.447 / 0.309 per long visit | -64.5% / -75.5% vs shipped model |
| literal streaks (mean) | 69,852 (8.98) | x1 2,459,412 |
| greedy pack8 / pack16 (D0) | 0.5796 m / 0.4300 m | x1 0.5737 / 0.4186 |
| grid-aligned all-literal visits G=4/8/16; transitions; gshare-12 mispredicts | 0.606 / 0.454 / 0.294 m; 58,575 / 31,035 / 19,884; 43,698 / 25,201 / 15,306 | |
| stores: shipped kernel / ceil(n/32) | 1.321 / 0.293 per visit | |
| RLE1 quartets (inside one word / across a seam) = frames | 493 (374 / 119) | 0.068 per kB |
| seams with equal bytes across (literal pairs) | 33,958 (29,225) | 0.0441/visit |
| CRC bytes N | 7,199,587 | fixed (x1 209,691,304) |

Answers to the seed's sub-questions:
- **Repeated long words.** A band's word is emitted once per row (15.7 visits per long band), and equal-content bands
  share one entry (1.57 bands per word). There are about 25 visits per distinct word, and Open already emits all of
  them from one L1/L2-resident copy.
  - A register copy would serve at most 0.2-0.5% of LONG visits.
  - The measured locality term (PMU real - hot, 1.58 cyc per long visit) caps any residency lever at **0.55 ms x1**.
- **LONG mispredicts.** They are a count: 1.326 class transitions per long visit. The i9 rate of 1.92 belongs to the
  older kernel; 0.5.35 measures 1.10, and the gshare-12 model gives 1.26.

## Charged budget
Prices (map/prices.md rows):
- branch_miss 3.65 ns 10T (i9p:5146 H);
- word_copy_le16 0.52 (i9p:4975 H);
- long visit 9.43 (release-prices:43 H, measured #3877);
- word_copy_chunk32_byte 0.017/B (i9p:4989 M; = the s0 store floor);
- cmp8_ssse3 0.175 x 1.0846 = 0.19 per vector test (s5) [LABEL proxy];
- settle bases:
  - p5 floor 14 cyc/64 B = 0.0448 ns/B (i9f basis);
  - crc_unfused 0.0608 (i9p:5234 H);
  - pf model 0.0692 (0.24 x spell_settle, s0/s3);
  - settle_l1_byte 0.095 (i9p:5220 H, the fused RLE1+CRC that pf runs);
- frontier floor A: 2.05 cyc short, 6.385 ns long extra (R6 frontier.out).

[LABEL] The decomposition of the long-visit row is taken from its own source record (#3877 PMU round 4,
dead-ends.tsv:257): 46.8 cyc = 19.4 floor + 20.5 ordering (0.83 mispredicts at about 25 cyc) + 6.9 bytes, with a short
code at 2.98 cyc in situ. It is used as a second spelling basis, "PMU cycles", at 4.881 GHz.

**Today, re-priced (x1).**

| basis | spelling | evacuation | settle | spell_settle |
|---|---:|---:|---:|---:|
| H rows (cyc/visit) | 29.03 ms (5.33) | 0.28 ms (Track T, 8.14M codes x 2 B) | 9.40 / 12.75 / 14.50 / 19.92 ms (floor / crc10t / pf model / atlas) | **7.11-9.04 cyc/visit (38.7-49.2 ms)** |
| PMU cycles | 31.55 ms (5.80) | same | same | **7.57-9.51 cyc/visit** |

- The frontier's 11.10 cyc/visit is the stale stage model. Its 0.493 m x 1.121 ns per-visit weight is twice the H
  short-code row.
- **Frontier correction.** At T2 with the rest at floors, spell_settle at H rows (49.23 ms with the atlas settle) gives
  110.28 <= 119.16 ms, so it **no longer blocks**: there is 8.9 ms of room, not -2.33. The uniform-ratio requirement
  (7.45 cyc) remains unmet.

**Count levers (x1 ms saved at H rows; realisation evidence applied)**

| lever | gross | charged overheads | net central | at floor cycles | ceiling | realisation evidence (VM, reject-only) |
|---|---:|---:|---:|---:|---:|---|
| L1 grid-8 literal pack | 6.21 (11.94M visits x 0.52) | pack 0.41, tests 0.63, 861,667 mispredicts 3.15 | **+2.03** (+0.76 at 25-cyc misses) | +1.39 | 10.53 | SWAR4 4-code fast-skip regressed (+156k mispredicts); LLP16 15-cyc serial chain regressed. G=4 nets +0.99 H, -1.17 at 25-cyc |
| L1 grid-16 / grid-4 | | | +1.50 / +0.99 | +1.13 / +0.07 | | |
| L2 deferred LONG (S2) / page-sorted (S3) | 4.63 / 5.41 (20.5 cyc x 64.5% / 75.5%) | main-loop iteration 0.89, bitmask 0.32, records + re-walk 2.90, sort 0.65 | +0.53 / **+0.67** (per-visit record-store form: -0.33 / -0.20) | | 7.17 | PB2-PB4 two-pass branchless dispatch incl. size-bucketed KILL 1.29-2.03x; uniform-64 equal warm |
| L3 one-copy long words | - | - | 0 (already Open) | | 0.55 | PMU real - hot 1.58 cyc/long |
| L4 settle algebra | - | - | excluded | | | R2 check STOP |
| L5 RLE1 by exception | atlas settle 19.92 -> crc10t 12.75 + 2.13 | seams 0.23 + 1.40, equal-byte seams 0.22, 17,028 exceptions 0.16, seal flags 0.12 | **+5.04 vs atlas**, -0.37 vs pf model | 0 (the floor is CRC-only) | 7.17 | Track P already takes RLE1 off the per-byte path (interval_rle::edited_length) |

- Best composition: L1 + L2 central = **+2.69 ms (0.495 cyc/visit)**, plus L5 where the settle row exceeds 0.0709.
- Ceiling of all count levers (L1 + L2 + L3, with nothing charged): 18.26 ms (3.35 cyc/visit).

**Decision: spell_settle with L1 + L2 central and L5 where it pays, against the budgets (x1 ms gap; + = over).**

| spelling basis | settle row | settle_eff ns/B | cyc/visit | T2 7.45 | T1 6.76 |
|---|---|---:|---:|---:|---:|
| H rows | p5 floor | 0.0448 | 6.62 | -4.53 | -0.79 |
| H rows | crc_unfused (RLE1 free) | 0.0608 | 7.23 | -1.18 | +2.56 |
| H rows | pf model | 0.0692 | 7.55 | **+0.58** | +4.31 |
| H rows | atlas fused (with L5) | 0.0709 | 7.62 | **+0.95** | +4.68 |
| PMU cycles | p5 floor | 0.0448 | 7.08 | -2.01 | +1.73 |
| PMU cycles | pf model | 0.0692 | 8.02 | **+3.10** | +6.83 |
| PMU cycles | atlas fused (with L5) | 0.0709 | 8.09 | **+3.47** | +7.21 |

- From the frontier's stale 11.10 cyc the levers close 2.69 of 19.90 ms (T2) and of 23.63 ms (T1).
- Threshold settle price, with central L1 + L2 (without them in parentheses):
  - T2: <= 0.0664 ns/B (0.0536) at H rows, <= 0.0544 (0.0415) at PMU cycles. If RLE1 rides by exception at 0.0102
    ns/B, the CRC itself must be <= 0.0562 / 0.0442, i.e. 1.25x / 0.99x the p5 floor.
  - T1: <= 0.0486 (H) and <= 0.0366 (PMU). The second is below the p5 floor, so T1 is unreachable at in-situ spelling
    cycles with these levers.

## Verdict
**STOP (count premise; scope: visit-wise emission from band words, no parse, at cited rows).**
- No count lever, alone or composed, brings spell_settle to T2's 7.45 cyc/visit with today's settle kernel.
  - Best composition: 7.55-7.62 cyc at H rows (+0.58 to +0.95 ms) and 8.02-8.09 at in-situ PMU cycles (+3.1 to +3.5
    ms).
  - T1's 6.76 is missed by 4.3-7.2 ms.
  - Central lever values are optimistic: every measured spelling-control restructure so far has regressed on the VM.
- **No IMPOSSIBILITY.** The forced work of any VW decoder is <= 2.44 cyc/visit (13.30 ms). The stage is
  realisation-bound, not count-bound, and the 5.78-cycle floor is Open's loop shape.
- **Typed-hole handoff (Open-internal kernel prices; exact lines):**
  - (a) Per-byte settle at <= 0.0664 ns/B (T2, H spelling) or <= 0.0486 (T1). Today: fused 0.095 / model 0.0692. The
    largest item is RLE1 off the per-byte path, as on Track P; L5 counts 0.068 quartets/kB and costs 2.13 ms.
  - (b) In-situ short code at <= 0.52 ns (H row). PMU 2.98 cyc = 0.61 ns at 10T clock, worth 2.52 ms.
  - (c) L1 grid-8 at >= 0.76-2.03 ms net and L2 page-sorted at >= 0.67 ms net, with no serial-chain or per-visit-store
    form.
  - Each is native-kernel work against the R6 T2 spell budget of 40.54 ms. Clearing T2 at H rows needs (a) at the pf
    model plus about 22% (0.58 of 2.69 ms) more from (b) or (c).
- **Frontier correction for the principal.** At current H rows spell_settle does not block T2 with the rest at floors
  (110.28 vs 119.16 ms), and its T2 cut is 3.3-8.7 ms, not 19.9. The 45.3 ms T2 programme falls by 11.2-16.6 ms on
  re-pricing alone. That is a price correction, not a lever.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R9/spell-settle-census
python3 -B census.py census8.jsonl $(cat ids8.txt) 2> census8.log   # ~4 s, 8 blocks; asserts replay + CRC
python3 -B agg.py census8.jsonl > agg8.txt                         # totals, fit/held-out halves, census8_totals.json
python3 -B price.py > price.out                                    # bound, levers, decision; writes price.json
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 lean/DeferredSpell.lean   # no output = checked
```
Inputs (read-only): captures via tools/blocks.py; research/cost-map/results/block-costs.tsv; map/prices.md rows;
rounds/R6/RANKING/frontier.out (budgets); R2 identifier-core spell_all233.txt (x1 literal streaks and greedy packs);
R2 settle-algebra all233 totals (x1 long bytes); docs/journal/2026-12-22-long-visit-residual.md Round 4 (PMU
decomposition of the long-visit row, labelled).
