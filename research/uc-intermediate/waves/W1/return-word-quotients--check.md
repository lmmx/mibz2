# W1 check: return-word quotients (adversarial checker)

Angle `return-word-quotients`, wave W1, UC intermediate campaign. Checker for
[return-word-quotients.md](return-word-quotients.md). Build-free. Counts are E0 on the `tools/blocks.py` captures,
computed with my own scripts (rank space, own run/retained computation, own S64 derivation). The gather residency
figure is a deterministic LRU replay of the wiring access stream with named geometry (64 B lines, 256 KiB, 4-way,
1,024 sets, plus a fully associative variant). It is a model, not Cachegrind, and it is labelled as such wherever it
is used. I ran no timings. Prices come from frozen `model/MODEL.md` s2-s4 and the priors it cites. Scripts and raw
outputs are in `waves/W1/return-word-quotients--check/` (the "dir").

**Order.** I reproduced TRAIN (x1 ord < 117) and distinct DEV (ord % 50 == 0) first. My checked forecast was then
frozen in `FROZEN_TRAIN.txt`, with SHA-256 of its inputs in `FROZEN_TRAIN.sha256`. Only after that did I read x1
HELD (ord >= 117) and distinct HELD (ord % 50 == 25). Section 7 reports them.

## 0. Verdict first

| body | inventor | checker | checked central net (x1 ms, 1.3x constructor) | held-out |
|---|---|---|---:|---|
| **b3-nat** | sub-bar, +4.37 [-8.44, +10.94] | **refuted**: as specified it is inexact and memory-unsafe; once corrected it is a **stop** | **-4.76 [-17.39, +5.65]** (raw -0.92 [-11.80, +7.92]) | x1 HELD -5.29; distinct HELD -11.86 |
| b1-tower | stop | stop (confirmed; free ceiling 0.94 < bar) | -18.76 [-23.97, -9.65] | not needed |
| b2-band-edge | stop | stop (confirmed; minting + windows > hi saving) | -47.49 [-79.83, -22.39] | not needed |
| b2f-fanout1 | stop | stop (confirmed; free ceiling 4.83 < bar) | -2.41 [-7.05, +1.20] | not needed |

B3's counts reproduce exactly: |P| = 3,499,053 = 0.2683 m, 0.3722 m candidates, 612/935 pairs, and the same S64.
**Its escape argument is false.** The claim was that because retained ranks are F-sorted, "v already final" is one
compare `v > end(bucket a)`. That compare only certifies **F[v] > a**. Wiring writes `edges[x]` in the pass of byte
**L[next(x)]**, the *last* byte of x's word (`src/open.rs:2266-2281`, one pass per terminating byte). For a literal
v the two coincide. For a non-literal v they do not, and the decoder cannot tell which case it is in before it reads
`edges[v]`. Consequences:

1. **E1, unwritten link slots are read on every block.** In the specified single pass, 53,072 TRAIN candidates
   (0.41% of m, 1.09% of candidates) gather an `edges[v]` that has not been written yet. Every block has them: 117/117
   TRAIN and 116/116 HELD, at least 24 a block. The slot holds whatever the buffer held before: arena, strip or image
   words, the long-dedup table, or a previous block's links.
   - Under a previous-block content model, false patches occur on 114/116 blocks.
   - Their targets reach `>= m` on 31-32 blocks. The chase loads `*links_ptr.add(idx)` unchecked
     (`src/open/out_tail_tour.rs:1645`); its SAFETY note (`:987`) rests on every target coming from OutQ16. So this
     is an out-of-bounds read.
   - The inventor's own acceptance check (`taken + pairs == m` plus one cycle) **accepted a wrong tape** on one TRAIN
     block (27) and one HELD block (149). Only the block CRC would catch those.
2. **E2, anchor alias codes panic `edited_length`.** `cmp2_single_hop` treats every code >= 256 as a word of at least
   2 bytes and reads `w[1]` (`src/open/interval_rle.rs:201`). A literal-alias anchor is a 1-byte word with a code >=
   256, so the safe-Rust index panics. The J(a,2) binary searches probe such an anchor on **39/117 TRAIN blocks** (38/116
   HELD). A panic fails the whole attempt, and production then re-decodes the entire call. `cmp3` reads a garbage slot
   byte (`:246`) on 22/117.
3. **E3, the AaBand claim is wrong.** "AaBand rows are never patched (strict order)" holds only for the rows whose
   own pair is `aa`. Other rows of the same literal band are patched. On maximal bands this happens 29 times a block
   on 117/117 blocks, with 0.0332 m patched rows inside. That breaks two things:
   - the wiring read-back `y_first/y_last = edges[dst], edges[dst+span-1]` (`src/open.rs:2283-2284`);
   - `emit_band_range_hits`'s precondition "binary-search sorted `edges[dst..dst+span]` by target"
     (`interval_rle.rs:329`).

**Corrected body.** Each defect has an exact repair:

- E1: a finality certificate. Either wire non-literal and non-S64 bands first and the S64 literal bands afterwards
  in decreasing byte order (two-phase), or keep a literal-row bitset with a bit gather.
- E2: an arithmetic anchor test in place of aliases.
- E3: record the AaBand sub-range from the queue values.

With those repairs the combinatorics are exact. A brute force over 20,000 small inputs, many of them malformed,
shows refusal equivalence and equal output.

The certificate is the cost the prior pull-form patch paid as "B-first order and bitset". It is not deleted, only
moved. My replay also gives 0.0290 L2-missing gather lines per m-row. Priced at MODEL's L3 primitive, whose 4.45 ns
already includes MLP, that is 0.129 ns/row. The inventor charged 0.060, by dividing 4.45 by an MLP of 4 a second
time.

**Corrected central: -0.92 ms x1 raw, -4.76 checked.** Even the most favourable corner, with every cost at its low and
2.17 ns saved per removed visit, gives +7.92 raw: under the 9.80 bar. In the distinct regime the gathers miss L2
2.4x as often, and B3 is clearly negative there (-11.8 checked).

The closed atlas row "literal contraction / pairs / streaks" stays closed. B3 is a duplicate of the closed pull-form
patch (dead-ends row 250) with a total order, and it adds no paid escape.

## 1. Inputs read

- Campaign files: `README.md`, `model/MODEL.md` (s0-s7, Corrections), `map/open-route.md` (s0, s2.4-2.9, s3, s4,
  s7), `model/inputs/pic-vocab_prices.md` (L3 price definition, line 42).
- The inventor's file, `q*.py`, `price.py` and the `agg_*` outputs (read only after my own counts were written).
- Source at the campaign pin:
  - `src/open.rs:2254-2298` (`wire_fwd_edges_aa`);
  - `src/open/outq.rs:753-783`, `:1155` (fill kernel);
  - `src/open/interval_rle.rs:1-710` (all of `edited_length`, cmp2/cmp3, `locate_at`, `emit_band_range_hits`);
  - `src/open/out_tail_tour.rs:967-1060`, `:1606-1725` (chase SAFETY and unchecked load);
  - `src/open/endpoint/out_scratch_flat.rs:742` (`raw_mass` in the seal).
- Priors: `docs/journal/2026-12-22-psi-closure-decay.md` (s2, s3, s6, s7), `frontier/dead-ends.tsv` rows 250-251,
  and the prior campaign's R1 `literal-streaks` check (`ph:research/inversion-discovery/rounds/R1/checks/literal-streaks.md`).

## 2. (a) Independent reproduction on TRAIN

`c1.py` works in rank space. It computes its own maximal runs and retained set, the tour from `sa`, `next` per rank,
the pass byte `L[next]`, and the greedy. `h0.py` re-derives S64 from the TRAIN literal histogram. `spot.py`
re-derives the inventor's invariants.

| quantity (x1 TRAIN, 117 blocks) | inventor | checker |
|---|---:|---:|
| m / literal rows | 13,042,101 / 10,692,603 | 13,042,101 / 10,692,603 |
| S64 (top-64 literal bytes), coverage | 0.99700 | identical set, 0.99700 |
| \|P\| natural order (cut) | 3,499,053 = 0.2683 m [0.2419, 0.2976] | 3,499,053 = 0.2683 m [0.2419, 0.2976] |
| J-chase visits = m - \|P\|, one cycle | 177/177 | 117/117 TRAIN, 60/60 DEV, 116/116 + 59/59 HELD (96-segment chase simulated) |
| compare-form candidates | 0.3722 m | 0.3722 m (0.3726 m including anchor v) |
| distinct pairs a block, mean / max | 612 / 935 | 612 / 935 |
| code space, 2·base + 4,096 + 96 | 0 over, max 0.618 of stop | 0 over, max 0.618 |
| distinct DEV cut / candidates | 0.2392 / 0.3479 | 0.2392 / 0.3479 |
| P1, P2, P2/P1 | 7,241,421, 8,321,446, 1.149 | identical on all 117 blocks |
| fanout-1 visits, coherent visits | 1,254,648, 421,064 | identical |
| band edges, incidences, maximal bands, words | 1,640,125, 1,553,501, 283,568, 98,179 | identical |

The counts are right. The defects are in what the decoder can *know* when it applies the rule.

## 3. (d) Exactness and malformed input

### 3.1 What is exact

`bf.py` runs 20,000 small inputs:

- 60% are valid cyclic BWTs, including periodic and sorted adversarial strings;
- 40% are random L arrays with a random primary row, so psi often has several cycles;
- LIMIT is 1-3 and there are 4 anchors.

Results:

- The greedy set is independent (P ∩ next(P) = ∅).
- Open's acceptance (`mass == n`, `taken == m`, one cycle) holds **iff** the J-chase accepts. That is true with
  `taken == m - |P|` and with the inventor's `taken + pairs == m`.
- When accepted, the J output equals the plain output and the true text.
- Counts: 11,573 accepted, 8,427 refused, including 676 valid-but-periodic inputs that both forms refuse.

The J-walk is sound **when every link it composes is the final link of a literal row**. That precondition is what
the specified decoder cannot guarantee.

### 3.2 E1: the bucket-end compare does not certify a written link (decisive)

Wiring runs `for a in 0..256` over the bands of terminating byte a (`src/open.rs:2266-2281`). `edges[x]` is
therefore written in the pass of byte `L[next(x)]`. In the decreasing-order spec, a candidate's `edges[v]` is still
unwritten iff v is non-literal and either:

- its pass byte is below a; or
- its pass byte equals a and `next(v) > v`, which puts it later in the same k sweep.

| split | unwritten candidate reads | blocks with >= 1 | per block min / median / max |
|---|---:|---:|---|
| x1 TRAIN | 53,072 (0.41% m; 1.09% of candidates) | 117/117 | 40 / 464 / 1,543 |
| distinct DEV | 102,778 (0.85% m) | 60/60 | 906 / 1,659 / 2,736 |
| x1 HELD | 59,219 (0.44% m) | 116/116 | 24 / 466 / 1,285 |
| distinct HELD | 99,217 (0.84% m) | 59/59 | 928 / 1,666 / 3,257 |

Where the unwritten slots sit:

- About 4% lie in the construction scratch region (`v < 17·ns + 12`): strips, image, Narrow arena, long table.
  `edges` is zero-filled only on growth (map s2.4 step 2).
- The rest hold the worker's previous block's links.

**Content model.** In the model, the worker's previous block is id-1, B3 also ran on it, and its links sit at
indices `>= 17·ns + 12`. Results:

| outcome | TRAIN (116 blocks) | HELD x1 |
|---|---|---|
| false patches (stale code decodes as an S64 literal) | 27,145, on 114 blocks | 28,975, on 115 blocks |
| stale targets `>= m` | 357, on 32 blocks | 679, on 31 blocks |
| chase result: one-cycle refusal / taken > m / out-of-bounds | 63 / 27 / 23 | 60 / 34 / 20 |
| **accepted by the inventor's check with a wrong tape** | 1 block (27) | 1 block (149) |

The wiring-count form `taken == m - |P|`, with the false patches counted, refused both accepted cases.

The content model is a model. The decisive fact does not depend on it: the specified rule's output depends on
unspecified memory on every block. That fails the exactness and memory-safety rules before any price.

### 3.3 E2: literal-alias anchors break `edited_length`'s single-hop searches

`cmp2_single_hop` (`interval_rle.rs:176-203`) uses `code < 256` to mean "1-byte literal, compare the target's F
bucket". It uses `code >= 256` to mean "a word of at least 2 bytes, read `w[1]`".

- Pair codes (length 2) fit that assumption, so the inventor's "code < 256 ⇔ literal row" unknown resolves in their
  favour.
- Alias codes (>= 256, length 1) do not: `w[1]` on a 1-byte slice panics in safe Rust.

I simulated the two J(a,2) searches and the J(a,3) searches over every byte with AaBands. Probes landing on an
unpatched literal anchor:

| split | cmp2: panic, whole call falls back | cmp3: garbage byte, wrong J(a,3) bounds |
|---|---|---|
| TRAIN | 47 probes on **39/117** blocks | 25 probes on 22 blocks |
| HELD x1 | 38/116 blocks | 18 blocks |
| distinct DEV | 11/60 blocks | |
| distinct HELD | 14/59 blocks | |

A Wikidata ×4 call has 932 blocks, so the call would essentially always fall back.

**Repair.** Drop the aliases and test `v` arithmetically against the 96 anchor ranks (`(root + i·m/96) % m`) in
the patch kernel. That is about the inventor's alias cost (0.016 [0.005, 0.035] ns/row).

### 3.4 E3: AaBands contain patched rows

A literal band of byte a is an AaBand when some of its targets lie in J(a,1). Its targets are sorted, so the rows
with `F[v] > a` follow the `aa` rows, and those rows *are* patched. On maximal literal bands:

| split | conflict bands | patched rows inside | bands with a patched first or last row |
|---|---|---|---|
| TRAIN | 29.0 a block, on 117/117 blocks | 0.0332 m | 2,619 |
| HELD x1 | 30.1 a block | 0.0321 m | |

Open's bands are finer than maximal bands (about 1,970 against 991 literal bands a block), so these counts are upper
bounds. Any nonzero case still breaks two things:

- the AaBand read-back, which reads a patched next² as `y_first`/`y_last`;
- `emit_band_range_hits`, which binary-searches `edges[dst..dst+span]` assuming sorted targets.

Either can miss or invent an RLE1 count byte, giving a wrong length that only the CRC catches.

**Repair.** Take `y_first`/`y_last` from the queue values in registers. Record only the sub-range of rows whose
targets lie in J(a,1); those are `aa` rows, never patched. Cost 0.003 [0.001, 0.008] ns/row, with no cut lost.

### 3.5 What survives in the exactness argument

- `raw_mass` is summed in the seal (`out_scratch_flat.rs:742`), so B3 does not touch it.
- `locate_at` and `next_bytes_eq` read words generically, and pair words read correct text.
- Hits land only on visited rows:
  - suffix bands and interior bands are non-literal, so they are never patched and never dead;
  - AaBand targets in J(a,1) have unpatched predecessors.
- `taken == m - |P|`, with |P| popcounted at wiring, is exact. `bf.py` confirms it, and it is cheaper than the
  per-quantum pair popcount.
- Code space fits: 0 blocks over `stop` on all four splits; worst case 0.777 of `stop` with 2·base + 4,192.
- With the certificate, every composed target is a final OutQ16 target `< m`, so the chase SAFETY argument extends.
  The gather kernel needs B5.

## 4. (b) Uncharged costs and re-price (MODEL s2-s3; ns per m-row; x1 ms = x 26.57)

| item | inventor | checker central [lo, hi] | basis |
|---|---:|---:|---|
| order reversal | 0.010 | 0.010 [0, 0.030] | kept |
| bucket-end compare | 0.005 | 0.005 [0.003, 0.010] | kept |
| gather `edges[v]`, cls, pair code, blend | 0.182 | 0.182 [0.145, 0.238] | kept. A per-vector check (0.102 m vectors of S64 literal rows at the prior's ~8.7 cycles a candidate vector, 4.6 GHz) gives 0.19 |
| **gather L2 misses** | 0.060 (0.3722 × 14.6% × 4.45 / MLP 4) | **0.129 [0.041, 0.161]** | replay: 0.0290 misses/m-row (16-18% of gathered lines) × MODEL `rand_hop_mlp_open_l3` 4.45, which already includes ~3.15 MLP lanes (pic-vocab_prices.md:42). Inventor divided by MLP again. lo = MLP 10 (1.40), hi = 1.25 × 4.45 |
| **finality certificate** (E1) | 0 ("deleted") | **0.122 [0.082, 0.190]** | two-phase: per Open literal band (0.0177/row), 3.5-4.0 ns marginal band overhead (MODEL s2) + 0.5-2.0 ns descriptor + literal/non-literal branch at 10-40% × 3.65 ns × 1.8 bands per literal band. hi = bitset form (build ~0.05 + bit gather 0.102 m vectors × ~6 cycles) |
| two-phase extra stream misses | - | 0.002 [0.001, 0.004] | replay: +0.0031 queue/store lines/row, at 0.4-1.33 ns |
| anchor test (E2) | 0.016 (alias) | 0.016 [0.005, 0.035] | arithmetic test replaces aliases |
| AaBand sub-range (E3) | - | 0.003 [0.001, 0.008] | ~30-40 AaBands a block |
| popcount, pair-region template fill | 0.013 | 0.013 [0.006, 0.025] | kept (68 KB a block) |
| **constructor** | **0.287** (7.62 ms x1) | **0.482 [0.284, 0.701]** = 12.81 [7.55, 18.64] ms x1; ×1.3 = 16.65 | |
| removed (\|P\| × 1.71 [1.10, 2.17]) | 12.19 [7.84, 15.47] | 12.19 [7.84, 15.47] | 1.71 = MODEL chase hop + short-code spell. It is supported by the prior replica's 0.54 ns spell saving per removed literal code. MODEL's 2.17 average includes LONG shares a literal cut cannot remove and is used as hi |
| consumer | +0.2 [-0.5, +1.0] | +0.3 [0, +1.0] | exact count check is free (`m - \|P\|`); pair slots (~32 KB touched) push inline16 past L1. No extra tape credit: the tape is inside the per-visit price |
| **net raw** | +4.37 [-8.44, +10.94] | **-0.92 [-11.80, +7.92]** | |
| **net checked (1.3x)** | +2.08 | **-4.76 [-17.39, +5.65]** = -1.83 ms wall | MODEL s0: a check must reach 9.80 at its own central |

Sensitivities (TRAIN, checked; `price_check_train.txt`):

| change | checked | raw |
|---|---:|---:|
| inventor's L2 term, certificate kept | -2.40 | |
| all misses at MLP 10 | -1.71 | +1.43 |
| inventor's spec without a certificate (inexact, shown only to split the effects) | -0.38 | +2.45 |
| A/B control with its own replayed L2 misses (0.029/row) at the same price | -4.12 | -1.17 |

B3 corrected and the closed A/B patch land in the same place.

Points I agree with: A1 (an AVX2 sub-kernel for S64 literal bands with no plain-fill loss) is plausible, because
the shipped filler is safe 8-wide code (`fill_fwd_8`, `outq.rs:753`). It remains an assumption. Traffic is neutral:

- +68 KB pair region against -60 KB of page tape a block;
- WS + 0.88 MiB stays above 2 MiB, so nothing is credited;
- B/B delta about 0.

**Distinct regime** (DEV, priced separately per MODEL s3 rule 6):

- gather L2 misses are 0.0709/row (44% of gathered lines), because m is larger and links are 2x the bytes;
- L2 term 0.315 ns/row; constructor 0.647 ns/row against a saving of 0.409;
- net raw -6.63, checked -11.79 (x1-ms per-row equivalent).

## 5. (c) Closure atlas and prior STOPs

- **MODEL s6 row "literal contraction / pairs / streaks", 1.5-1.9 ms net, no reopen condition.** The binding prior
  is psi-closure-decay s6 (dead-ends row 250). Its reopen conditions are: a producer that already knows the B-band
  extents (bitset free), a code-scaling spell loop, or a chase measured to scale with hops.
- **B3's escape is a claim of the first kind, and it fails (E1).** The extents a decreasing-byte wiring knows "for
  free" are F-bucket extents. Link finality follows the *terminating* byte, and for non-literal v nothing the
  producer holds says whether `edges[v]` is written. The prior's isB bitset was exactly that certificate, so its
  0.088 "order and bitset" cost returns, as 0.08-0.19 for B3's larger candidate set.
- **Against #3869** (drop composition, stopped): B3's "v still plain" is a dynamic-state read of `edges[v]` on every
  candidate, as in #3869. That is cheaper per removal (1.39 candidates a removal, not 3.04) and needs no minting. The
  finality state #3869 tested is the one B3 omitted.
- **Closure-decay rule 2** (at most one composition, only across a forward-literal factor): B3 complies. That is why
  its cut is real and why it stays below the bar.
- **packed-pair-walk-l3 / R1 literal-streaks:** not reopened. B3 is K=2 over literal pairs only, fused, and no
  separate doubling pass is claimed. The two-phase certificate is a literal-band-only second sweep, priced above.
- **Verdict on the row:** stays closed. B3 is a duplicate of the closed pull-form patch with a total byte order. It
  raises the cut 19.79% -> 26.83% but adds no paid escape.

## 6. Other bodies (stop, confirmed)

- **B1, tower quotient.** Coherent visits are 0.0323 (421,064, reproduced exactly). The free ceiling is 0.0323 ×
  26.57 × 1.10 ≤ 0.94 ms x1, far below the bar, so the stop holds at any constructor price. Checked net with the
  inventor's prices and the 1.3x constructor: -18.76 [-23.97, -9.65].
- **B2, band-edge doubling.**
  - Inputs reproduced exactly: band edges 0.1258 m and incidences 0.1191 m.
  - Even at put_inline 5.55 ns for 0.1039 m short16 minting (15.3 ms) plus 4.0 ns windows (12.7 ms), the constructor
    exceeds the hi saving of 26.07.
  - The in-place hazard (0.2-0.5 ns/row) and code-space overflow on 13/117 TRAIN and 59/60 DEV blocks come on top.
  - Checked: -47.49 [-79.83, -22.39].
- **B2f, fanout-1.** Fanout-1 visits are 0.0962 (reproduced). The J cut is 0.0837 and the free ceiling 4.83 at 2.17
  ns, under the bar. Checked: -2.41 [-7.05, +1.20].
- The quotient-walk decisions (no quotient fixes successor rows for more than 3.23% of visits; P2/P1 = 1.149) rest on
  invariants I reproduced exactly on all 117 TRAIN blocks.

## 7. (e) Held-out (read only after `FROZEN_TRAIN.txt`)

The frozen prediction was: x1 HELD checked central within ±2 of -4.76, and distinct HELD within ±3 of -11.79.
**Both held.**

| split | blocks | cut | gather L2 misses/row | constructor ns/row | net raw | net checked (1.3x) |
|---|---:|---:|---:|---:|---:|---:|
| x1 TRAIN | 117 | 0.2683 | 0.0290 | 0.482 | -0.92 [-11.80, +7.92] | **-4.76** [-17.39, +5.65] |
| distinct DEV | 60 | 0.2392 | 0.0709 | 0.647 | -6.63 | -11.79 |
| **x1 HELD** | 116 | 0.2641 | 0.0297 | 0.492 | -1.37 [-11.95, +7.54] | **-5.29** [-17.55, +5.23] |
| **distinct HELD** | 59 | 0.2406 | 0.0720 | 0.651 | -6.67 [-18.56, +5.16] | **-11.86** [-25.94, +2.54] |

E1, E2 and E3 reproduce on HELD at the same rates (section 3).

## 8. New invariants from this check

- **Finality gap of the bucket-end compare.** 1.09-1.19% of compare-form candidates on x1, 2.4% on distinct, read a
  link slot that the specified pass has not yet written. Every block is affected. Any exact pull-form pair patch
  needs a finality certificate, priced at 0.08-0.19 ns per m-row.
- **Gather residency of a decreasing-byte literal patch.** The replay gives 0.029-0.030 L2-missing lines per m-row
  on x1 (16-19% of gathered lines) and 0.071-0.072 on distinct (44%). That is half of what the inventor assumed on
  x1, but priced at the frozen L3 primitive it is twice the inventor's charge.
- **Alias codes are incompatible with `edited_length`.** Any design that gives a 1-byte word a code >= 256 panics
  `cmp2_single_hop` on about one block in three on x1 (39/117, 38/116) and on 18-24% of distinct blocks.
- **AaBands mix `aa` rows and higher-byte rows.** There are about 29-37 such maximal literal bands a block. Any
  literal patch must record the J(a,1) sub-range and not the band.

## 9. Files and witness commands (dir `waves/W1/return-word-quotients--check/`)

| file | role |
|---|---|
| `bf.py` -> `bf_out.txt` | brute-force J-walk exactness and refusal equivalence (20,000 inputs, malformed included) |
| `h0.py` -> `h0_part*.json`, `s64_check.json` | independent S64 (TRAIN literal histogram) |
| `c1.py`, `par.sh` -> `c1_{train,dev,held_x1,held_distinct}.jsonl` | per-block counts: greedy, candidates, unwritten reads, stale model, AaBand conflicts, alias probes, pairs, code space, LRU replay (base / two-phase / bitset) |
| `agg.py` -> `agg_{train,dev,held_x1,held_distinct}.txt` | aggregates |
| `spot.py` -> `spot_train.txt` | the inventor's invariants re-derived on all 117 TRAIN blocks (identical) |
| `price_check.py` -> `price_check_train.txt`, `price_check_held_full.txt`, `price_check_out*.json` | re-price with sensitivities and the A/B control |
| `FROZEN_TRAIN.txt`, `FROZEN_TRAIN.sha256` | the checked forecast, frozen before HELD |
| `run_check.sh` | full reproduction in the frozen order (TRAIN/DEV, freeze check, then HELD), ~6 min on 3 cores |

Witness: `cd research/uc-intermediate/waves/W1/return-word-quotients--check && ./run_check.sh`.
