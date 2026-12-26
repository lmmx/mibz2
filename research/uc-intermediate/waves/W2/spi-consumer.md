# W2 / spi-consumer: an adversarial check of the SPI(',') consumer ceiling, measured in E1

Angle: check the consumer side of the separator-parse inversion (SPI) for the class c = ','. Rebuild its removed
ledger, measure an exact consumer kernel in E1 against an Open consumer port measured the same way, price the
composition variant, and deliver the constructor budget. Inventor scope: TRAIN only (x1 ord < 117 in steps of 5;
distinct DEV ord % 50 == 0). No HELD block was read.

## 0. Result

- **Checked consumer: 23.57 ms x1, range [18.29, 35.55].** W1 had 31.50 [26.51, 39.05]. The central uses MODEL s3 rule 4
  (spelling saves 0.557 ns per removed visit). On the s1 cost-map basis (31.5 ms of per-event spelling) it is 28.23.
- **Checked free-constructor ceiling: +52.62 ms x1, range [+41.10, +74.14].** W1 had +61.4. On the cost-map basis it is
  +64.66. It equals removed 110.42, minus the consumer, minus W1's fixed constructor terms of 34.2. **The kill line
  (~30) is not reached.** The ceiling is 40-48% of the 108.8-130.1 destination gap.
- **Constructor budget to clear 9.80, by the SPI(',') constructor:**
  - all-in: **77.05 ms x1 [65.53, 98.57]** (cost-map basis 89.09). W1's pass condition said 85.8.
  - cells + trie + dictionary, if the fixed terms stay at 34.2: **42.82 [31.30, 64.34]** (cost-map basis 54.86). W1
    said 51.6.
  - per event, at the forward constructor's 28.58 M events x1: **<= 1.50 ns a cell all-in** (cost-map basis 1.92),
    with trie and dictionary included.
  - only ',' was checked.
- **The composition variant is a STOP.** It keeps Open's constructor and induces Psi_X from Psi_R.
  - Only 2.87% of X rows are Open-retained.
  - One induction walk per SPI piece crosses 14.13 Open visits, i.e. 0.826 m Open steps x1.
  - At the floor prices, the net ceiling is -5.9 / -5.3 ms (rule 4) and +6.1 / +6.8 (cost map). The floors are the
    wired-link hop at 1.10 ns with wiring kept, or the K-T16 lookup at 2.0 ns.
- **Verdicts.** Body `SPI-consumer` is a **candidate** (ceiling >= 30 with every consumer cost charged). Body
  `SPI-composition` is a **stop**.

## 1. Inputs, closure rows and prior STOPs, with their exact assumptions

**Inputs read.**
- README.md rules 1-9 and model/MODEL.md (s1-s7 and the Corrections).
- model/CLOSURES.md and waves/W1/RANKING.md (S1; the critique "SPI consumer price ... most consequential unchecked
  number").
- waves/W1/interval-maps.md and its scripts `interval-maps/{spi_build.py, fwd_build.py, pricing.py}`. Pooled counts
  come from `interval-maps/out/spi-x1-train.agg.txt`: V/m 0.2723, V x1 7.234 M, pieces x1 1.553 M, D 3,619 a block,
  Lambda 153.1 KiB a block, visit classes x1 <= 16 B 1.160 M / 17-32 4.140 / 33-64 1.548 / > 64 0.386.
- map/open-route.md s0 items 2, 6-10 and s2.7-2.9.
- model/inputs/pic-vocab_prices.md.
- waves/W1/compressed-permutations-residency.md (the hop law).
- The prior inversion-discovery notes (P9.3, P10.2, P11.1 and P11.2 floors).
- The shipped source, read-only: `src/open/out_tail_tour.rs` (chase_pages, run_out_u16_const_bits,
  spell_inline_long_body, copy_long_avx2_bl64, trace_cycle), `src/open/out_tail_tour/program.rs` (record, emit),
  `src/open/outq.rs` (fill_fwd_*, ReaderOf::wire), and `src/open.rs` (wire_fwd_edges_aa).

**Rows and STOPs this angle touches.** Each is listed with its exact assumption and what changes here.

| row / STOP | exact assumption | effect of this angle |
|---|---|---|
| CLOSURES W1 "SPI built by induction" | constructor events >= max(r, N_frag) (forward 1.838 r = 28.58 M x1) priced at P9.3 random access 2.85-3.5 ns; dictionary 5.0x Open's; WS 2.2-2.5 MiB. "The consumer side (+61.4) stays a composition target" | **not reopened** (this angle prices no constructor). The consumer side is checked: +52.62 [41.10, 74.14]. The reopen condition becomes <= 1.50 ns a cell all-in |
| CLOSURES W1 "X subset of R, or Psi_X induced from Psi_R" | >= 0.942 fragments per thin run, 15.53 M x1; the arithmetic 85.12 - 31.50 - 15.53 M x c - 25.63 >= 9.80 gives c <= 1.15 ns | with the checked consumer: **c <= 0.607 ns (rule 4) / <= 1.382 ns (cost map)**. New E0: X in R 2.87%, a walk of 0.826 m. Closed below the K-T16 floor (s8.2) |
| MODEL s6 link entropy / residency | Open has 0.59 L2-missing events a run | the SPI chase has **0.000** L2(256 KiB)-missing loads per hop (links 124 KB). That follows from cutting visits, not from a residency trick; nothing reopens |
| MODEL s6 merge unsplit runs / fanout-1 welding (moonshot 4, M2c) | m -55% but unique words 7.65x (dict 198.8 KiB + inline16 129.6 KiB spilling L1d 4x), hot_walk 399 KiB, whole pipeline 1.09-1.92x slower | the analogous consumer cost (a 5x dictionary) is **measured**: +2.05 ms x1 [1.03, 3.64] of extra random dictionary misses (s5.4). The STOP's binding (constructor strips/steps multiplied) is constructor-side and untouched |
| MODEL s6 per-byte traversal | n hops x >= 1.3 ns | the consumer is V-proportional (V = 0.0345 n) |
| prior P9.3 gather 2.70-2.85 ns, P11.1 K-T16 1.99-2.08 ns a lookup, P10.2 serial walk 6 ns a step | they bind every interval-walk or select schedule | the consumer does **no lookup**. Wiring is a sequential iota fill. The chase is Open's operation (one dependent load into a wired link table, hop law applies). Spelling is a sequential tape read plus a direct-indexed dictionary. The composition induction **is** a lookup schedule, so K-T16 is applied there |
| MODEL s3 rule 4 + Correction "1.956 when links stay wired" | visit cuts save 2.17 ns a visit (chase 1.10 + visit work 0.557 + wire_row 0.214 + record 0.22), not the whole spelling share | the central removal basis for spelling (14.8 = 0.557 x 26.57 M); the cost-map 31.5 is the hi |

## 2. Signature (what the consumer does)

**Input.** Per block, the exact Psi_X of c = ',' in X-rank coordinates (X = {x : L[x] = ','} plus p; Q' = id). It is
given as maximal pieces (dom, img, w, code) in domain order plus the word dictionary (raw arena, meta = offset |
len << 32, raw lengths).

**Consumer, in order (kernel/src/main.rs, mode `spi-b`).**

1. **`spi_rle1_scan` + `g1_star` + `spi_edit`: dictionary-level RLE1.**
   - An AVX2 four-equal-bytes mask runs over the arena, and each candidate word gets a word-local parse (s3.1).
   - Guard G1* (s3.1) refuses the block.
   - Each word holding count bytes is re-spelled once, appended to the arena, and its meta entry repointed.
2. **`spi_wire_fast`: wiring.** Per piece:
   - guards: dom tiles [0, V); w > 0; img <= V - w; code < D;
   - `final_n += w * len`, and the psi-cover guard `raw_n += w * rawlen` (s3.2);
   - an unconditional 8-entry iota store `(code << bits) | (img + i)` (overshoot overwritten by the next piece; 8
     slack entries), with a loop for w > 8.
   - Refuse unless expect == V and raw_n == n.
3. **`chase::<BITS>`: a port of `chase_pages` + `run_out_u16_const_bits::<BITS, 12>`.**
   - 96 anchors at (root + i·V/96) % V in X-rank space, with sentinel self-loops and the stop code;
   - 12 lanes and 32-hop quanta;
   - a u16 page tape of (V/256 + 98) x 512 B laid backwards;
   - the shipped refusals (taken > V, len == 0, page overflow, non-anchor stop) and `trace_cycle`.
   - No text positions or byte offsets are formed.
4. **`emit_b` / `spell_page_b` / `spell_b_avx2`: speller B.**
   - Segments are walked in path order.
   - Per code: a u16 tape load, a u64 meta load, an unconditional 64 B copy (two 32 B AVX2 loads and stores) when
     len <= 64, else a 64 B loop plus an overlapped 64 B tail.
   - Page guard `cnt·64 <= remaining`; exact copies near the block end; a fresh output buffer.

**Replaces.** Open's wiring (`wire_fwd_edges_aa` + `edited_length`), the page-tape record, the chase and the
per-event spelling. It is fed by an SPI constructor (not priced here) that replaces arena, eliminate and seal.

## 3. Invariants (E0, exact)

### 3.1 RLE1 word-local law and guard G1*

**Law.** Words end at their first ','. Let T contain no run of >= 4 commas. Then every RLE1 quartet and its count
byte lie inside one SPI word. A sequential parse of each word from the reset state is exact for every occurrence of
the word, so RLE1 is a dictionary edit (per distinct word), not a per-visit patch.

**Proof sketch.**
- A quartet of a letter a != ',' cannot contain a word boundary. Its count byte is the next byte. If that byte is ','
  (count 44), it ends the word and stays inside it.
- After a count byte the decoder state resets. At a word start the previous byte is ',', so a first byte other than
  ',' yields state (byte, 1), which is the reset state.
- A word starting with ',' is the one-byte word ","; consecutive "," words are a comma run.
- So only a comma run of >= 4 carries state across words. Three consecutive "," visits is equivalent to a comma run
  >= 4, apart from conservative false refusals for 3 commas at T[0] or across the cyclic wrap.
- A sequential parse handles count == letter, so Open's Guard B is not needed.

**G1* check.** Implemented on pieces as an interval test: for comma-word pieces a, b, c, refuse iff img(a) ∩ dom(b)
maps under b into dom(c). The cost is O(pieces of the comma word) after one filter pass. Unit tests are in
`spi-consumer-kernel selftest`.

**Census** (`tools/g1_census.py`):

| set | blocks | comma run >= 4 (G1* refusals) | one-byte word ',' present (the stricter G1 would refuse) |
|---|---:|---:|---:|
| x1 TRAIN | 117 | **0** | 2 (ords 9, 70) |
| distinct DEV | 60 | **0** | 4 (1000, 1150, 1750, 2100) |

**Checks.**
- The exporter verifies the law on all 30 exported blocks.
- The kernel checks that its ROI scan equals a full scalar parse of every word (`ref_hits`), and that output == unrle(T)
  and CRC == manifest CRC.
- Quartets: 956 on 24 TRAIN blocks (39.8 a block, Open's per-visit patches), 438 on 6 DEV. Distinct edited words per
  block: 19 on x1 block 0, against Open's 34 per-visit patches.
- The alternative, a separate unrle pass at 0.33-0.37 cycles/B (P11.2), would cost 14.2-15.9 ms x1. The word edit
  costs 3.02.

### 3.2 Psi-cover guard

A psi cycle with no X row is invisible to Psi_X. A malformed L whose psi has such an extra cycle would therefore
spell a wrong text, not refuse.

- **Exact refusal.** Refuse unless Σ_pieces w x rawlen(code) == n. Together with the chase's single-cycle check
  (`trace_cycle` over 96 segments, taken == V) this is equivalent to "psi is one cycle".
- If psi has >= 2 cycles, either one misses X (the sum is below n) or both meet X (Psi_X is not one cycle).
- It costs one extra table read and multiply-add per piece, included in E1 wiring.

### 3.3 Other E0 facts used in pricing

Measured on 24 TRAIN blocks (ord 0, 5, ..., 115) and 6 DEV blocks (`out/export-*.jsonl`, `out/compose-*.txt`):

| quantity | x1 TRAIN sample | distinct DEV | note |
|---|---:|---:|---|
| V/m | 0.2756 | 0.1561 | pooled TRAIN 0.2723 |
| pieces / V | 0.2160 | 0.4163 | pooled 1.553/7.234 = 0.2147 |
| D a block | 3,711 | 6,849 | |
| Lambda KiB a block | 154.4 | 271.3 | |
| visits > 64 B | 5.28% | | pooled 5.34% |
| maximal (epoch-split) Open bands a block | ~2,510 | | real Open bands 3,553 (MODEL); SPI pieces 6,594 a block |
| X rows that are Open-retained | 2.87% | 12.8% | composition variant |
| Open visits walked per SPI piece | 14.13 | 13.58 | 0.826 m (x1); per distinct word 22.0 |

**Exactness of the exporter.** Pieces and word partitions equal W1's run-only forward constructor (`fwd_build.py`)
on all 30 blocks (`xcheck_pieces`, `xcheck_words` true).

## 4. The E1 kernel

### 4.1 Crate and build

**Crate.** `waves/W2/spi-consumer/kernel/`, isolated (`[workspace]`).
- Release profile: codegen-units 1, lto fat, opt-level 3, line-tables-only.
- AVX2 only through runtime-detected intrinsics; no target-cpu, no PGO.
- `.cargo/config.toml` links with the system linker (`-Clinker-features=-lld`), because Valgrind 3.22 could not read
  the symbols of one rust-lld layout. Code generation is unchanged.
- Unchecked loads are used only where the shipped kernels use raw pointers (chase hop, spelling copies), after
  validating every invariant they rely on.
- The `checked` feature build (`target/checked`) uses safe indexing everywhere and exact copies only.

**Exporter** (`export.py`, from the captures).
- **SPI.** Pieces and dictionary as above (format `SPI1`).
- **Open (`OPN1`).** The same block's Open consumer input:
  - retained set R = runs <= 16 plus p, with per-byte queues in row order;
  - maximal bands split at epoch (rank >> 16) changes;
  - an Open-shaped dictionary: literals 0..255, a fresh inline code per short band (2-16 B), deduplicated LONG (>= 17
    B) slots;
  - a fresh RLE1 patch code per visit holding a count byte (Open's per-row edit).

**Open port measured the same way** (mode `open`).
- Wiring is `wire_fwd_edges_aa`-shaped: chunked u16 queues with epoch cuts, the branch-minimised `fill_fwd_8/4` and
  `fill_fwd_overlap_branchless`, the Reader fast and slow paths, AaBand pushes, and RLE1 patch wiring.
- The chase is the same port.
- Spelling is the shipped `spell_inline_long_body` shape: a u16 code, widths[w], an unconditional 16 B inline copy,
  LONG through `copy_long_avx2_bl64`, and exact copies near the end.
- Mode `spi-a` runs SPI words through the shipped speller (inline <= 16 / LONG) with the first guarded wiring, for
  comparison.

### 4.2 Exactness

All 30 exported blocks (24 TRAIN, 6 DEV) are exact in all three modes and both builds. Output bytes equal unrle(T),
and the block CRC (MSB-first 0x04C11DB7) equals the manifest CRC. Witness: `out/run-target{,-checked}-{open,spi-a,spi-b}.jsonl`,
30/30 `"exact":true` each.

### 4.3 Method

- **Cachegrind** at `--I1=32768,8,64 --D1=32768,8,64 --cache-sim=yes --branch-sim=yes`, with `--LL=262144,4,64` (i9
  L2) and `--LL=2097152,16,64` (ten-worker L3 share).
- **Run regimes.** Warm runs (structures as the previous stage left them) and cold runs (`--cold`: a 16 MiB sweep
  between chase and emit, the finish-later regime).
- **ROI only.** Stage totals are summed per function (`tools/cgsum.py`); setup, checks, allocation and libc helpers
  are excluded. The edit uses a byte loop, so it is attributed to the stage rather than to libc.
- **Fixed environment.** `MALLOC_MMAP_THRESHOLD_=131072`, so every output buffer is fresh mmap memory.
- **Line-level attribution.** `tools/cglines.py` splits emit read misses into the sequential tape stream (the u16 code
  read) and random dictionary reads.

### 4.4 Conversion formula

ns = Ir/4 x 0.2048 (4-wide issue peak at the MODEL's 5 cycles = 1.024 ns) + (D1 misses that hit L2) x 1.33 + (L2-geometry
LL misses) x 4.45 (MLP-inclusive, not divided again) + mispredicts x 3.65. The per-stage choices and their biases are
in s5.

## 5. E1 measurements and per-stage prices

**Per unit** (Open: per retained visit m; SPI: per X visit V). TRAIN 24 blocks: Open m = 2,658,176, SPI V = 732,693,
21,599,381 output bytes.

| stage, mode | Ir | D1 rd miss | D1 wr miss | LL256K rd | LL256K wr | LL2M rd (warm/cold) | mispredict | Ir per piece/band |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| wire Open | 3.77 | 0.040 | 0.071 | 0.037 | 0.066 | 0.000 / 0.000 | 0.039 | 166.2 |
| wire SPI-B | 10.83 | 0.077 | 0.063 | 0.058 | 0.063 | 0.006 / 0.006 | 0.024 | 50.1 |
| wire SPI-A (first guarded form) | 13.58 | 0.062 | 0.063 | 0.054 | 0.063 | 0.009 | 0.034 | 62.9 |
| chase Open | 8.89 | 0.893 | 0.047 | **0.337** | 0.033 | 0.000 | 0.016 | |
| chase SPI | 9.61 | 0.662 | 0.048 | **0.000** | 0.034 | 0.000 | 0.025 | |
| emit Open (shipped speller) | 15.60 | 0.126 | 0.127 | 0.047 | 0.127 | 0.001 / 0.040 | 0.111 | |
| emit SPI-B | 18.88 | 0.390 | 0.455 | 0.160 | 0.455 | 0.000 / 0.120 | 0.073 | |
| emit SPI-A (shipped speller on SPI words) | **50.06** | 0.438 | 0.461 | 0.192 | 0.461 | 0.022 / 0.140 | **0.248** | |
| rle1 scan + edit SPI | 3.94 | 0.086 | 0.001 | 0.085 | 0.001 | 0.000 | 0.007 | 18.2 |

**DEV** (6 blocks; Open m = 1,181,482, SPI V = 184,452):

| stage | Open Ir | Open mispredicts | SPI Ir | SPI mispredicts | other |
|---|---:|---:|---:|---:|---|
| wire | 3.77 | 0.039 | 18.59 | 0.027 | 44.7 Ir per piece |
| chase | 8.97 | 0.015 | 9.68 | 0.026 | LL256K misses 0.565 (Open) vs 0.000 (SPI) |
| emit | 14.77 | 0.073 | 18.62 | 0.062 | SPI D1 miss 0.737, LL 0.326 |
| rle1 | | | 7.84 | 0.017 | |

**Per output byte** (TRAIN, the whole consumer):
- Open: **3.476 Ir/B**, 20.43 mispredicts and 51.8 LL256K read misses per kB.
- SPI-B: **1.467 Ir/B**, 4.38 mispredicts and 10.3 LL256K read misses per kB.
- Emit alone: Open 1.919 Ir/B, SPI-B 0.640.

### 5.1 Chase

**Calibration.** The additive formula on Open's E1 counts gives 2.752 ns a hop against the MODEL's 1.10, an overprice
of 2.50x. Cachegrind models no 12-lane MLP, so the additive form is invalid for the chase.

**SPI estimates by three methods.**
- (a) issue + mispredict: 0.582 ns. This holds because the loop is issue-bound: an L2 hit latency of ~14 cycles over
  12 lanes is about 1.2 cycles, under the 2.4 issue cycles.
- (b) Open-calibrated ratio: 1.462/2.752 x 1.10 = 0.584 ns.
- (c) W1 hop law: an L2-resident Open replica costs 2.61-4.21 cycles, i.e. 0.53-0.86 ns.

**Used: 0.60 [0.53, 0.86] ns a hop x 7.234 M = 4.34 [3.83, 6.22] ms x1.** W1 had 6.15 at 0.85.

### 5.2 Wiring

**Calibration.** The additive formula with links write misses at 4.45 (Open's cold Links tail) reproduces Open's
measured wiring: 21.22 against 20.42 ms x1, k = 0.962.

**SPI.** 1.159 ns a V-row x k gives **8.38 [6.41, 10.45] ms x1**. W1 had 14.98.
- lo drops the sequential piece-stream read misses (the constructor has just written the pieces).
- hi is uncalibrated x 1.2, for unknown piece formats.

**The binding unit is the piece**, at 50.1 Ir. The guard line, `expect` and the iota store dominate (line
attribution). SPI has 6,594 pieces a block against ~2,510 maximal Open bands.

### 5.3 RLE1 scan and edit

0.418 [0.229, 0.607] ns a visit gives **3.02 [1.66, 4.39] ms x1**.
- The central exposes half of the sequential arena line misses at 4.45. The E2 VM split, below, rejected a lower
  central.
- lo: issue + mispredict.
- hi: every arena line at 4.45.

### 5.4 Spelling

**Calibration.** Open's E1 issue + mispredict is 1.204 ns a code x 26.57 M = **31.94 ms x1**, against the cost map's
31.5. The conversion reproduces the cost map on Open.

**SPI-B issue + mispredict:** 1.233 ns a visit x 7.234 M = 8.91 ms. That is **8.79** on the cost-map basis (k 0.986)
and **4.13** on the rule-4/PMU basis (k = 14.8/31.94 = 0.463).

**Dictionary residency** (line attribution, per block):

| reads | Open D1 | Open LL256K | SPI D1 | SPI LL256K |
|---|---:|---:|---:|---:|
| random (dictionary) | 10,062 | 1,376 | 10,835 | 3,895 |
| sequential tape | 3,898 | 3,779 | 1,086 | 987 |

- Random-miss term: Open 4.24, SPI 6.29, **delta +2.05 ms x1**.
- Cold finish: the Buffer is spelled at its in-order finish, possibly on another worker. Random lines missing the 2 MiB
  share: SPI 2,646 against Open 884 a block, i.e. +0.415 M x1 lines. At DRAM 87.83 ns over ~10 independent visits in
  flight that is +3.64.
- **Used: +2.05 [1.03, 3.64].**
- Sequential tape misses are not charged on either side. SPI has 2,792 fewer a block, so this omits a credit.

**The shipped speller is unsuitable for SPI words.** 84% of the visits are LONG, giving 50.06 Ir and 0.248
mispredicts a visit. Speller B (one 64 B unconditional copy) is required. This answers the le32/le64 question: no
per-class price is needed, and E1 includes the > 64 B class (5.3% of visits, one mispredict each).

### 5.5 Tape

The SPI page count is 0.409 of Open's ((V/256 + 98) against (m/256 + 98)). The whole s1 "edited_length + tape" line
(4 [3, 5]) is charged as tape and scaled, which is conservative: **1.64 [1.23, 2.05]**.

### 5.6 Per-block spread

The SPI/Open consumer ratio is computed per block at issue level, cost-map basis (`out/price.json` spread):
- x1: min 0.179, median 0.305, max 0.382.
- distinct DEV: 0.185-0.231.
- No TRAIN block inverts.

### 5.7 E2 (VM, may only reject; 4 shared cores, load ~3)

Best of 3, µs a block on 24 TRAIN blocks:

| stage | Open | SPI | SPI/Open |
|---|---:|---:|---:|
| wire | 166 | 44-51 | 0.28 |
| chase | 361 | 81 | 0.22 |
| spell, with identical first-touch faults | 668 | 449 | |
| rle1 (scan + edit) | | 28-30 | |

- The VM has a 1 MiB L2, so Open's links are L2-resident there and the VM understates Open's i9 chase cost.
- No E1 price is rejected, except that rle1 at 28-30 VM µs (~15 µs a block i9-equivalent at the Open wiring factor
  1.89) rejects the first central of 2.33 ms. The central was raised to 3.02.

## 6. Removed ledger, stage by stage (map/open-route.md, MODEL s1)

| stage (MODEL s1) | x1 ms | does SPI remove it? | what SPI adds instead (charged where) |
|---|---:|---|---|
| arena (elim_construct) | 9.8 | yes: no Open arena (map s0.3-4) | SPI constructor (budget) |
| eliminate | 21.4 [18.2, 24.6] | yes | SPI constructor (budget) |
| seal (bands, dictionary, inline16, long) | 10.8 | yes (map s0.5) | piece seal 20.19 and final piece sort 5.44, in the 34.2 fixed terms; arena + meta written by the constructor |
| wiring `wire_fwd_edges_aa` | 20.42 | yes: all m links are replaced by V links (map s0.6) | SPI wiring 8.38 (E1, guards and cover guard included) |
| edited_length + tape record | 4 [3, 5] | yes: the binary-search RLE1 on retained rows (map s0.7) and the (m/256 + 98) x 512 tape | RLE1 scan + edit 3.02; tape 1.64 |
| chase | 29.2 | yes: same operation over V (map s0.8) | chase 4.34 |
| spelling per event | **14.8 (rule 4)** [14.8, 31.5] | partly: the per-event part (MODEL s3 rule 4) | speller B 4.13 (8.79 cost-map basis) + dictionary residency 2.05 |
| queue pushes (front) | ~8-12 | **no** (not counted) | the front writes run records instead (s7.1); constructor term |
| first touch, CRC + RLE1 + stores, byte-proportional writes | 70.2 + 19.9 | no: identical bytes in identical order; CRC per 32 KiB tile unchanged (map s2.9) | 0 |
| **total removed** | **110.42** [106.22, 131.32] | cost-map central 127.12 | consumer 23.57 [18.29, 35.55] |

**Checked against the source.**
- Anchors need no text positions. They are X-ranks (root + i·V/96) % V. The chase emits codes only, `trace_cycle`
  orders the segments, and emit accumulates offsets sequentially, exactly as in map s2.7.
- No per-segment output offsets are needed. Emit is sequential per block, as in Open.

**Charged consumer terms W1 omitted.**
- RLE1 scan + edit: +3.02 instead of a share of 1.09.
- The dictionary residency term: +2.05.
- The psi-cover guard.
- G1*.
- The tape at 0.409 instead of V/m 0.272.

**Terms W1 over-charged.**
- Wiring per piece: 8.65 ns is Open's band price with Reader and AaBand machinery; the SPI piece costs 50 Ir.
- The chase hop: 0.85 against 0.60.
- The > 64 B class: 9.6 ns, now inside the E1 average.

## 7. Questions the angle had to answer

### 7.1 Front run records

Map s0.2: per maximal run the #3940 front does one 32 B AVX2 store of 16 iota ranks (thin) or three u32 stores
(strip).
- **Store count.** A run record is one store per run, the same as a thin run and fewer than a strip.
- **Bytes.**
  - OutQ16 payload: 2 B x m + 12 B x ns ≈ 216-261 KB a block (ledger: 211 KiB payload, 344 KiB allocated).
  - Packed records (4 B thin: start 20 bits + len 4 bits; 8 B strip): ≈ 4 B x r ≈ 261 KB a block (r ≈ 65.2 K), about
    equal.
  - Unpacked 8 B records double it, to 522 KB (+0.26 MiB of WS, a cliff risk).
- **Verdict.** Equal price with packed records: 0 [-4, +4], as W1 had. It is a constructor term.

### 7.2 RLE1

s3.1: word-level edits are exact under G1* (0/117 TRAIN and 0/60 DEV refusals). They cost 3.02 ms against 14.2-15.9
for a separate unrle pass. Edits are per distinct word (~19-40 a block) and need no Guard B.

### 7.3 Long words > 64 B

0.386 M x1 visits, measured inside speller B at one mispredict plus about one 64 B loop iteration (about 4 ns a visit,
≈ 1.6 ms x1, inside the E1 average). W1 had 3.7 at 9.6 ns.

### 7.4 Refusal and fallback paths

| refusal | behaviour | TRAIN / DEV count |
|---|---|---|
| G1* | refuse, fall back to Open | 0/117, 0/60 |
| pieces malformed (tiling, w = 0, img out of range, code >= D) | refuse (E1 guards) | 0 |
| psi-cover sum != n | refuse | 0 |
| chase refusals (taken != V, non-anchor stop, page overflow, not one cycle) | refuse, as Open | 0 |
| D > stop = min(u32::MAX >> bits, 65,535) | refuse; observed max D 7,895 | 0 |
| V < 256 | refuse | 0 |

- An Open-style cap on RLE1 hits is not needed: edits are bounded by D and by the arena reserve, and overflowing the
  reserve falls back.
- Fallback costs Open's route on the refused block, plus run records converted to OutQ16 ranks, or a re-run of the
  front as in map s7. That is 0 ms on TRAIN.

## 8. Forecasts (MODEL s7 form) — FROZEN

Frozen 2026-12-26 on TRAIN (24 x1 blocks for E1 per-unit prices, the pooled 117-block counts for scale) and DEV.
No HELD block was read.

### 8.1 Body `SPI-consumer` (ceiling body, constructor_ms = 0)

1. **Signature.** (L, p) → [SPI(',') constructor, not priced] → pieces (dom, img, w, code) in domain order + arena +
   meta + raw lengths → RLE1 word edit → iota wiring of V links → 12-lane chase over X-ranks → speller B → fresh output.
   It replaces arena, eliminate, seal, wiring, edited_length/tape, chase and per-event spelling.
2. **Constructor price.** 0 for the variable constructor (this is a ceiling). The fixed constructor terms from W1, all
   still unchecked (`interval-maps/out/pricing.txt`), are subtracted inside the ceiling:
   - row → run index: 8.6;
   - final piece sort: 5.44;
   - piece seal: 1.553 M x 13.0 = 20.19;
   - total 34.2.
3. **Consumer.** **23.57 [18.29, 35.55] ms x1.**

   | part | central | lo | hi |
   |---|---:|---:|---:|
   | wiring | 8.38 | 6.41 | 10.45 |
   | RLE1 | 3.02 | 1.66 | 4.39 |
   | tape | 1.64 | 1.23 | 2.05 |
   | chase | 4.34 | 3.83 | 6.22 |
   | spelling, rule-4 basis | 4.13 | 4.13 | 8.79 (cost-map basis) |
   | dictionary residency | 2.05 | 1.03 | 3.64 |

   CRC and first touch: 0 delta.
4. **Removed and net.**
   - Removed: 110.42 [106.22, 131.32].
   - removed - consumer: 86.85 [75.32, 108.37].
   - **Net ceiling (minus the 34.2 fixed terms): +52.62 [+41.10, +74.14] ms x1.** Cost-map basis: +64.66 [53.14, 74.14].
   - Constructor budget to clear 9.80: **all-in 77.05 [65.53, 98.57]**; cells + trie + dictionary **42.82 [31.30,
     64.34]**, i.e. <= 1.50 ns a forward cell at 28.58 M x1.
5. **Traffic.**
   - Consumer-side per-block WS ≈ 532 KiB, against 803 KiB for the Open structures it removes:

     | SPI structure | size | Open structure removed | size |
     |---|---:|---|---:|
     | links | 124 KB | edges | 442 KiB |
     | pieces | 107 KB | bands | 28 KiB |
     | tape | 112 KB | inline16 | 27 KiB |
     | arena | 158 KB | long | 35 KiB |
     | meta | 29 KB | page tape | 271 KiB |
     | raw lengths | 15 KB | | |

     Consumer WS + 0.88 MiB = 1.40 MiB, under the 2 MiB share.
   - Live Buffer (J life): tape + dictionary ≈ 298 KB, against Open's ≈ 344 KB.
   - Credit under the s4 rule: the consumer-side cliff structures (wiring edges +140, tape memset +129, wire_fwd_slow
     +67 MB x4 = -0.40 B/B of write misses, about 0.8 ms x1 of CPU at 3 cycles a line) are creditable **only if the
     constructor's own WS keeps the block total under 2 MiB**. That is unknown, so it is credited 0 and not counted.
6. **Exactness and malformed input.**
   - Word-local RLE1 under G1* (s3.1).
   - Exact pieces: the exporter cross-checks against the independent forward constructor.
   - Guards: tiling, range, code, the psi-cover sum (s3.2), and the shipped chase refusals.
   - Page-level speller guard; no write past the block's output end.
   - Checked build exact; 30/30 blocks byte- and CRC-exact.
   - Fallback to Open on any refusal (s7.4).
7. **Closure rows.** The CLOSURES W1 SPI row's consumer side (checked here; the family is not reopened), MODEL s6 link
   residency and merge-unsplit rows (s1 table). Escape: no lookups in the consumer, and the dictionary spill is
   measured and charged.
8. **Witness.** s10.

**Verdict: candidate.** The ceiling is >= 30 with every consumer cost charged. The binding cost is the constructor,
at <= 1.50 ns a cell all-in.

### 8.2 Body `SPI-composition` (keep Open's constructor, induce Psi_X from Psi_R)

1. **Signature.** Open front, arena, eliminate and seal → bands over R → induce SPI pieces and dictionary → the
   SPI consumer (s8.1).
2. **Constructor (induction) floor.**
   - E0: one walk per SPI piece representative crosses **14.13 Open visits**, giving 21.94 M steps x1 (0.826 m). 97.1%
     of X rows are not retained, so each piece also needs a start and an end rank conversion (2 x 1.553 M at the K-T16
     floor of 2.0 ns = 6.21 ms).
   - Walking costs 1.10 ns a step only on wired links, which means keeping Open's wiring: floor 24.13 + 6.21 =
     **30.35**.
   - Without links, at K-T16 2.0 ns: **50.10**.
   - Not yet charged: dictionary byte copies (37.4 MB x1), piece coalescing, and the offset-in-word handling of the
     97% non-retained X rows.
3. **Consumer.** 23.57 (cost-map basis 28.23).
4. **Removed and net.**

   | variant | removed | net ceiling |
   |---|---:|---:|
   | wiring kept, rule 4 | 4 + 29.2 + 14.8 = 48.00 | **-5.92** |
   | wiring kept, cost map | 64.70 | +6.12 |
   | no links, rule 4 | 68.42 | **-5.25** |
   | no links, cost map | 85.12 | +6.79 |

   - Induction budget: 35.05 [26.73, 41.33] (rule 4), against floors of 30.35-50.10.
   - The W1 closure arithmetic with the checked consumer requires c <= 0.607 ns an event (rule 4) or <= 1.382 ns
     (cost map) at 15.53 M events. Both are below the K-T16 floor, and the first is below Open's own chase hop.
5. **Traffic.** Open's WS plus the SPI structures, so it is above Open's 1.43 MiB and credits nothing.
6. **Exactness.** As s8.1. The induction would be exact by construction, but it was not built.
7. **Closure.** CLOSURES W1 "X subset of R, or Psi_X induced from Psi_R". The new evidence closes it below the lookup
   floors.
8. **Witness.** `python3 tools/compose_census.py x1 $(seq 0 5 115)`; `python3 tools/price.py --composition`.

**Verdict: stop.** Reopen only for an induction that shares Open-band paths across pieces, with <= ~0.35 m steps at
<= 1.10 ns, or <= 0.61 ns an event without links.

## 9. Distinct (DEV) regime, priced separately (MODEL s3 rule 6)

**Inputs.** V/m 0.1561, pieces/V 0.4163, D 6,849, Lambda 271 KiB a block.

**Consumer cost per Open visit (rule-4 basis): 0.781 ns**, against Open's removed consumer of 2.575 ns, giving a
**consumer net of 1.794 ns per Open visit**. On TRAIN that figure is (68.42 - 23.57)/26.57 = 1.688. Parts:

| part | ns per Open visit |
|---|---:|
| wiring | 0.286 |
| RLE1 | 0.131 |
| chase | 0.094 |
| tape | 0.038 |
| spelling | 0.085 |
| dictionary residency | 0.148 |

The cost-map basis gives 2.327.

**The consumer side does not invert on distinct**, even though the dictionary is 1.8x larger (dictionary term 0.148
ns per Open visit, against 0.077 on TRAIN). Distinct's constructor regime (W1: Lambda 258-271 KiB) is not priced
here.

## 10. Reproduction (witness commands)

```
cd /home/user/mibz2/research/uc-intermediate/waves/W2/spi-consumer
E=/tmp/claude-0/s/999598212557/scratchpad/spi-consumer/export      # binary exports stay out of the repo
python3 export.py $E x1 $(seq 0 5 115) --crosscheck > out/export-x1.jsonl
python3 export.py $E distinct 0 500 1000 1500 2000 2500 --crosscheck > out/export-distinct.jsonl
(cd kernel && CARGO_TARGET_DIR=$PWD/target cargo build --release \
           && CARGO_TARGET_DIR=$PWD/target/checked cargo build --release --features checked)
kernel/target/release/spi-consumer-kernel selftest
for b in target target/checked; do for m in open spi-a spi-b; do ext=spi; [ $m = open ] && ext=opn;
  MALLOC_MMAP_THRESHOLD_=131072 kernel/$b/release/spi-consumer-kernel $m $(ls $E/*.$ext) | grep -c '"exact":true'; done; done
python3 tools/run_cg.py --jobs 2          # 24 Cachegrind runs -> out/cg/*.json (raw .out in the scratchpad)
python3 tools/run_cg_blocks.py            # per-block warm 256 KiB runs -> out/cg-blocks.jsonl
python3 tools/table.py > out/table.txt    # per-unit tables (s5)
python3 tools/price.py > out/price.txt && python3 tools/price.py --composition >> out/price.txt
python3 tools/cglines.py <scratch>/cg/spi-b-warm-L2-train.out spell_b_avx2 emit_b spell_page_b   # s5.4 attribution
python3 tools/g1_census.py x1 train; python3 tools/g1_census.py distinct dev                     # s3.1
python3 tools/compose_census.py x1 $(seq 0 5 115) > out/compose-x1.txt                            # s3.3, s8.2
```

Run time: exports ~9 s, grid ~1.5 min, per-block ~1 min, all at 2 processes.

## 11. Counterevidence, biases, unknowns

**Cachegrind biases.**
- No prefetch, so sequential misses are over-priced. This applies to the SPI wiring piece stream (central), the RLE1
  arena (half) and the emit tape (not charged on either side). The bias is up on the SPI consumer, i.e. conservative.
- No MLP, so the additive chase is invalid. It was replaced by issue-bound, ratio and hop-law estimates, which agree
  at 0.58-0.60.
- The 4-wide issue peak under-prices if the speller is port-bound on stores. The bias is down for both sides.
  Calibration on Open (31.94 against 31.5) suggests it is small.

**The spelling basis is the largest unknown.** Rule 4 (14.8) and the cost map (31.5) move the ceiling by 12 ms.
Even the rule-4 lo keeps the ceiling at 41.

**The fixed constructor terms (34.2) are borrowed and unchecked.** The 13.0 ns-a-band seal price is Open's. A piece
record costs ~50 Ir to consume, so a seal near 3-5 ns would return ~12-15 ms to the budget, but that is unverified.

**The E1 Open port is not the shipped binary.** Its band count is lower (epoch-split maximal bands, ~2,510 a block,
against the real 3,553), so E1 Open wiring is if anything cheaper than shipped. The calibration factor k = 0.962
absorbs it.

**Dictionary residency at finish depends on Buffer age.** The cold-L3 band ([1.03, 3.64]) covers L3- to DRAM-resident
dictionaries. An i9 PMU reading is needed.

## 12. Decisions

1. The consumer ceiling survives the check. Body `SPI-consumer` is a **candidate**: +52.62 [41.10, 74.14] after the
   fixed terms and every consumer cost. The kill line of ~30 is not reached on any basis.
2. The SPI constructor must cost **<= 77.05 ms x1 all-in**, or **<= 42.82** for cells + trie + dictionary with the
   fixed terms at 34.2 (<= 1.50 ns a cell all-in). W1's 85.8 / 51.6 were optimistic by 8.8 ms.
3. The composition variant is **closed** (stop): 0.826 m induction steps and 97.1% non-retained X rows.
4. Speller B (one unconditional 64 B copy, u64 meta) and dictionary-level RLE1 under G1* are required parts of any
   SPI consumer. The shipped speller costs 2.65x speller B on SPI words.
5. No HELD data was read. The forecast in s8 is FROZEN.

## 13. Next questions

1. **SPI constructor (S1).** Does a sorted-batch forward induction reach <= 1.50 ns a cell all-in, trie and
   dictionary included, at a WS that keeps the consumer's 532 KiB + constructor + 0.88 MiB <= 2 MiB?
2. **Fixed terms.** Re-price the piece seal (20.19) and the row → run index (8.6) with an E1 writer of the exact piece
   records this consumer reads. They are the cheapest budget lever (~12-15 ms) if the seal is ~3-5 ns.
3. **Spelling basis.** An i9 PMU reading of Open's emit stage would collapse the 14.8/31.5 band, which is ±12 ms on
   the ceiling.
4. **Other separator classes.** ':' has V/m 0.3905 and 1.684 M pieces, and ',:' has 17.6 M visits with short words.
   Their consumers have not been checked. The per-visit E1 prices here apply only to SPI(',') word lengths.
5. **Composition reopen.** Is there an induction that shares Open-band paths across SPI pieces (trie on Open codes)
   with <= ~0.35 m steps?
