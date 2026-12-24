# R7 run-signature-sources: copy sources discovered from Pass-1 run signatures, not from rows

State: FINAL (2026-12-24), round R7, inventor, build-free.

Verdict: **STOP** (cost bound). It holds for every window width W in 1..8, every partner count q in {1, 4, 16}, and both decoder uses (visit copies, band mirroring), on fit and held-out blocks.

It comes with a scoped **IMPOSSIBILITY**. An equality of run-signature windows certifies exactly one byte per row: the byte L[z] that the decoder already holds. This holds even together with the Pass-1 table's pairing and the entire source path.

Scripts, raw outputs and the Lean file are in `rounds/R7/run-signature-sources/`.

## Question

This takes up R1 RANKING-2 S3: "sources come from MTF-record signatures hashed in Pass 1, not from rows; target < 0.3 ns per visit, among non-neighbour cylinder members and copied rows".

Pass 1 sees the records in row order (sorted-context order). Can identical windows of records in two row ranges certify that two context blocks continue identically? The task breaks this into four parts:
- What does such an equality certify exactly?
- How many certified pairs are there, and what do they cover?
- Which work would a decoder remove with them (visits, band constructions, spellings)?
- Does the certified coverage remove at least 8.05 ms after its own full charged cost?

## Mechanism or bound (exact)

### The signature and the partner

The key of a window is the exact (byte, width) sequence of W consecutive maximal runs. Width is the sum of Open's u16 records: byte<<8|len, CAP 127 continuations.

MTF ranks are not in Open's record. R6 mtf-window Law A shows that an MTF rank is the number of distinct bytes since the previous run of the same byte. It is therefore a function of the byte sequence plus 256 words of per-byte state, and an MTF key pairs the same rows. Measured on the 8 blocks:
- W=1: 451,684 MTF-keyed B windows, against 449,257 byte-keyed;
- W=2: 341,970 against 332,896.

Byte keys are used from here on.

The partner of a window is the nearest earlier window of the same class in row order. This takes one table probe and one update per run. Variants: the q nearest (q = 4, 16), or every window covering the run.

### Theorem W1: interval co-travel

Proved in core Lean as `occ_shift` and `lf_offset` (W1.lean). Validated on 816,369 pairs.

Let A = [a, a+w) and B = [b, b+w) be row intervals with L[a+i] = L[b+i] for all i < w. For a byte c, put alpha_c = occ_c(L[0,a)) and beta_c = occ_c(L[0,b)). Then for every i with L[a+i] = c:

    LF(b+i) = LF(a+i) + (beta_c - alpha_c)

So the byte-c members A_c of A map onto one F-interval A^c = [C[c]+alpha_c, C[c]+alpha_c+|A_c|), and B_c maps onto B^c = A^c + (beta_c - alpha_c). The whole interval co-travels one LF step, with one offset per byte. The decoder can obtain these offsets from per-byte prefix counts at the run starts.

### Depth law

Proved in Lean as `agree_succ`. Validated against brute-force common left contexts on 8,444 samples.

Rows x and y agree to depth k+1 (equal left contexts of length k+1) iff L[x] = L[y] and LF x, LF y agree to depth k.

For windows, (A, B) is depth-k equal (every x in A has the same length-k left context as x + (b - a)) iff L[A] = L[B] and every child pair (A^c, B^c) is depth-(k-1) equal. The child pairs are F-intervals at unrelated row positions. Their equality is a fact about L at those rows, separate from the window equality.

### IMPOSSIBILITY (scoped, constructive): fool.py, fool4.out

Setting: certified pairs (z, z') whose true depth is between 2 and 549.
- Blocks: fit 11 and 93, held-out 223 and 297.
- Window widths: W = 1, 2, 4.
- Instances built: 24, from 66 candidates tried. The others failed one of the script's checks: the swap row was protected or not at a run boundary, or no repair among the 40 tried kept the pairing, the protected rows and RLE1 validity.

For each pair the script builds a second **valid** column L3. It has one LF cycle, the same byte counts, the same n and primary row, and output that passes the RLE1 parse (src/rle.rs:28-46). In L3 the following are unchanged:
- windows A and B, plus one run of margin on each side of each;
- the table's pairing B → A, recomputed on L3;
- every row LF^j(z'), j ≤ min(k, 64), of the source path;
- the row LF(z) itself.

Yet L3[LF z] differs from L1[LF z]. The depth drops from k to exactly 1 (asserted).

The construction uses R6's swap law: an adjacent swap of distinct bytes composes LF with a transposition. One swap is made at LF(z), and one repair swap merges the two cycles.

Consequences:
- A decoder that emits a second byte from the certificate plus the source is wrong on L1 or on L3.
- If the stored CRC is set to match that output, the error cannot be detected, so the CRC cannot be the certificate.
- Every further byte needs target-side information at that level.
- No Pass-1 signature supplies copy length. That makes these copies an F2 parse whose lengths cannot be acquired from runs.

### How a decoder could use the pairs (P5 locality duality)

**1. Backward (LF) tour copies.**
- A window pair is exactly the non-local right-end relation a backward decoder needs at a copy start. It copies the bytes before the source's output position for as long as the left contexts agree.
- Certifying each copied visit needs target-side information for that visit. Under Open's representation the cheapest such information is the target's band record, i.e. the chase hop; the tower is not admitted (P10.3).
- So the exact form (Model C) keeps the chase and compares band ids, and removes only spelling: 1.729 per copied visit.
- The chase also gives the resume row LF^l(z). Without the chase, the resume needs l levels of the offset law, which is per-level rank work (R5 parse-vs-ranks' forced-select obstruction).
- Model F (free certification and resume, 3.162 per copied visit) is a bound used only to reject.

**2. Forward copies.**
- The source is a rank neighbour: R1 cylinder-copies.
- A window pair could serve only as the resume, and only when the agreement depth reaches the copy length. At W=1, only 6.8% of retained rows have depth ≥ 16.
- R1 already found the implementable forward form negative even at zero registration.

**3. Band mirroring (construction).**
- Suppose a non-literal maximal band X has a return row y whose partner y' lies in another band X' and agrees for the whole word length l. Then X's word equals X''s word.
- Certifying this, and locating X's band row a = LF^l(y), takes l target-side steps. That is the target band's own simulation (P9).
- In a per-band pipeline the source therefore supplies only the emitted word, about 5 ns per band (P10.2).
- Open's global right-end elimination cannot skip a band on its own. The count therefore grants skipping for free (a zero-cost ceiling) and charges only the certification walks.

## Exactness

**Proofs.** W1.lean is checked by `lean` (toolchain v4.37.1; axioms propext, Classical.choice and Quot.sound only).

**Data checks.**
- validate.py checks the offset law on 816,369 pairs (W = 1, 2, 4, 8) using only decoder-side per-byte prefix counts.
- The oracle depth agrees with a brute-force common left context on all 8,444 sampled pairs.
- wincount.py asserts L[z] = L[z-D] on every pair.

**Model C (the exact variant).** Every copied visit is certified by the target's own band record, produced by Open's exact chase from the primary row and compared with the source's logged band id. The source bytes are earlier output of the same walk. So the output equals the reference walk byte for byte.

**Model F is not exact.** It is unsound even on valid inputs (the fooling pairs), and CRC-verified speculation is excluded: a crafted stream whose CRC matches the speculative output would differ from the walk.

**Primary row.** p is in R. The walk starts at p as in Open. The chase stops at n bytes, so a copy never runs past T[0] (no rotation wrap).

**Multi-cycle crafted L.** A partner that lies on another psi cycle is never decoded. It is therefore never registered, never pushed and never used. The output is the walk from p, exactly as in Open.

**Periodic blocks.** Copies use only registered output of the same walk. Open applies the R1 Q1 gcd contract unchanged.

**RLE1 and CRC.**
- Copies act on the pre-RLE1 inverse-BWT stream, and the RLE1 parse and settle run unchanged afterwards, so seams are not affected.
- The CRC runs on the final output as in Open (0.0481/B). Its cost does not change, so it is not charged as a delta.

## Counts

Blocks (B.split()):
- fit: 11, 43, 93, 118;
- held-out: 223, 257, 297, 327.

Sample totals: n 7,199,903; r 469,012; m 845,401 (Open's retained set: maximal runs of width ≤ 16, plus p). Corpus scaling: by m for visits and bands (x31.43), by r for runs (x32.28). Depth is an analysis oracle computed by LF iteration (`depth_pairs`, cap 4096).

### Certified pairs

wincount8.jsonl, aggregated in agg1.out. A "B window" is a window with an earlier equal window.

| W | classes/windows | B windows | retained rows certified / m | depth-1-only share | depth ≥ 2 / m | depth ≥ 16 / m |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 0.042 | 449,257 (95.8% of runs) | 0.946 | 0.790 | 0.199 | 0.068 |
| 2 | 0.290 | 332,896 | 0.493 | 0.821 | 0.088 | 0.037 |
| 3 | 0.601 | 187,027 | 0.239 | 0.836 | 0.039 | 0.016 |
| 4 | 0.930 | 32,945 | 0.045 | 0.670 | 0.015 | 0.008 |
| 6 | 0.995 | 2,513 | 0.0054 | 0.041 | 0.0052 | 0.0035 |
| 8 | 0.997 | 1,271 | 0.0031 | 0.005 | 0.0031 | 0.0023 |

Partner distance |D| at W=1:

| \|D\| | < 16 | 16-255 | 256-4095 | 4096-65535 | ≥ 65536 |
|---|---:|---:|---:|---:|---:|
| share of pairs | 34% | 38% | 16% | 9% | 3% |

So two thirds of the pairs are non-neighbour.

Fit and held-out agree at W=1:

| measure | fit | held-out |
|---|---:|---:|
| certified share | 0.947 | 0.944 |
| depth-1-only share | 0.782 | 0.799 |
| free skip / m | 0.157 | 0.172 |

### Visit coverage

greedy8.jsonl, robust8.jsonl. Setup:
- the tour is the backward first-return tour on R, which is psi_R reversed;
- copies are chosen greedily, using the longest certified skip;
- "strict" means the source was chased, i.e. registered.

| variant | free skip / m | strict skip / m | visits/copy | bytes per copied visit |
|---|---:|---:|---:|---:|
| W=1 nearest | 0.1643 | 0.1578 | 3.67 | 12.9 |
| W=1 best of 4 | 0.2709 | 0.2517 | 2.94 | 12.7 |
| W=1 best of 16 | 0.3715 | 0.3332 | 2.31 | 11.6 |
| W=2 ending window, nearest | 0.0735 | 0.0710 | 3.13 | 17.3 |
| W=2 covering windows | 0.1191 | 0.1143 | 2.99 | 15.5 |
| W=3 covering | 0.0694 | 0.0672 | 2.60 | 18.0 |
| W=4 covering | 0.0277 | 0.0270 | 3.45 | 24.6 |
| W=8 covering | 0.0043 | 0.0043 | 4.46 | 33.5 |

Copied rows as sources add only 4% (strict/free = 0.96 at W=1 nearest).

### Construction

construct8.jsonl / .out (W=1 nearest). Maximal bands are defined as in census-tour s1.

**Bands and rows.**
- 20,243 maximal bands, of which 11,891 are non-literal (word-length sum 416,400).
- Non-literal rows: 160,284 (0.190 m), carrying 90.5% of n.

**Whole-word certified non-literal rows:** 75,217 (0.089 m, 42.6% of n). They split by where the partner lies:
- 48,539 rows (33.6% of n) have their partner in the same maximal band, where Open already composes the word once;
- 26,678 rows (0.032 m, 8.95% of n) have it in a different band.

**Bands that could be mirrored.**
- Touched (at least one row certified across bands): 3,961 bands, 33.3% of non-literal bands by count and 27.0% by word length.
- Fully mirrorable: 1,482 bands (12.5%, 7.2% by word length).

**Certification walks.** There are 91,588 candidate rows in 11,106 bands.

| strategy | walk steps (sample) | walk steps (corpus) | bands certified |
|---|---:|---:|---|
| try candidates until the first success | 308,393 | 9.69M | 3,961 |
| first candidate only | 118,977 | 3.74M | 3,170 (26.7%) |

**Strips** (validate8.jsonl), out of 26,128:

| W | strips in B windows | strip rows in B windows | certified strips | depth ≥ 2 | depth ≥ 16 |
|---|---:|---:|---:|---:|---:|
| 1 | 48.75% | 16.2% | 12,737 | 3,658 | 489 |
| 2 | 6.1% | 0.9% | 924 | 482 | 110 |
| 4 | 0.5% | 0.07% | 81 | 80 | 13 |
| 8 | 0.2% | 0.02% | 28 | 28 | 0 |

## Charged budget (x1 pf, ms, corpus-scaled; price.py → price.out)

### Prices

| item | price | source |
|---|---|---|
| chase hop avoided | 1.433 | map/prices.md s7, holes.py copies() |
| spelled row avoided | 1.729 | map/prices.md s7, holes.py copies() |
| memcpy per copy | 1.02 | word_copy_le64_avx2, i9p:5004 |
| memcpy per byte | 0.017 | word_copy_chunk32_byte, i9p:4989 |
| decision probe or verification | 0.2815 | R1 cylinder-copies optimistic accounting (s5 cmp32_avx2 0.282) |
| log read | 4 B x 0.006 | seq_read_l1l2_byte, i9p:4874 |
| registration or push store | 0.214 | wire_row, i9p:5075 |
| Pass-1 table, per run, by per-block table size | L1 0.67 / L2 1.33 / L3 4.45 | rand_hop_mlp_open_l1/l2/l3, i9p:4954 / 4961 / 4968 |
| partner store, per run | q x 4 B x 0.017 | word_copy_chunk32_byte |

**CONDITIONAL-A.** The W=1 nearest table (16 KiB) is fused into Pass 1 at 0.282 per run (cmp32_avx2, s5): 4.27 ms instead of 10.14 ms at the L1 MLP price. The floor accounting below grants the same fused price for every q.

**Walk step.** Three prices are used:
- 1.33 (L2 MLP, unrealised);
- 4.45 (L3: the per-block run index, about 470 KB, exceeds the 256 KiB L2);
- 2.85 (exact AVX2 interval-walk event, principal P9, VM; used only to reject).

These follow the P9/P10 rule: a walk event is not priced at an MLP hop unless that is labelled as unrealised.

### Models

**Model F** (free certification and resume; R1 adaptive accounting; an upper bound only). Gross = skipped visits x 3.162. Charged:
- per copy: 1.433 + 1.02, plus 0.017 per byte;
- verification: 0.2815 per copied visit;
- decision: q x 0.2815 per chased visit with candidates;
- registration: 0.214 per chased visit;
- the table and the partner store.

**Model C** (exact: certified by the target's band record, chase kept). Gross = strict skipped visits x 1.729. Charged:
- compare and log read: 0.2815 + 0.024 per copied visit;
- per copy: 1.02, plus 0.017 per byte;
- push: q x 0.214 per chased visit with candidates;
- reverse partner pointers: r x 0.214;
- the table and the partner store.

**Floor (Model F)** keeps only the items no variant can drop:
- copies plus the source read;
- one registration store per chased visit;
- the table at the fused price;
- the partner store.

Certification, resume, selection and verification are all granted free.

### Results

| variant | table | ceiling F | net F | floor F | ceiling C | net C |
|---|---|---:|---:|---:|---:|---:|
| W=1 nearest | 16 KiB, 0.282 (COND-A) | 13.80 | -7.27 | -0.13 | 7.25 | **-9.16** |
| W=1 best of 4 | 64 KiB, L2 | 22.76 | -35.86 | **+2.66** | 11.56 | -37.78 |
| W=1 best of 16 | 256 KiB, L2 | 31.20 | -95.33 | -5.56 | 15.31 | -90.21 |
| W=2 ending, nearest | 161 KiB, L2 | 6.17 | -26.33 | -6.50 | 3.26 | -25.49 |
| W=2 best of 4 | 644 KiB, L3 | 10.48 | -84.15 | -7.19 | 5.43 | -82.35 |
| W=2 best of 16 | 2.5 MiB, L3 | 14.98 | -130.58 | -17.66 | 7.48 | -121.83 |
| W=2 covering | L2 | 10.00 | -24.32 | -3.73 | 5.25 | -24.82 |
| W=3 / 4 / 6 / 8 covering | L3 | 5.83 / 2.33 / 0.73 / 0.36 | ≤ -73.18 | ≤ -7.07 | ≤ 3.09 | ≤ -71.55 |

**Itemised best exact variant** (W=1 nearest, Model C):

| item | ms |
|---|---:|
| gross | 7.25 (< 8.05 before any cost) |
| compare | -1.28 |
| copies | -2.06 |
| push | -4.53 |
| reverse | -3.24 |
| table (COND-A) | -4.27 |
| store | -1.03 |
| **net** | **-9.16** |

Even with registration free, Model C is still at -1.39. On the Links->Output convention the charge is 98.66 + 9.16 = **107.82 ms**, against a budget of 90.61.

**Model F, W=1 nearest:**

| item | ms |
|---|---:|
| gross | 13.80 |
| copies | -3.88 |
| verify | -1.23 |
| decide | -5.91 |
| register | -4.75 |
| table | -4.27 |
| store | -1.03 |
| **net** | **-7.27** |

Without registration it is still -2.52: negative at zero registration, like R1's lane-safe SEG.

**S3's per-visit target.** Discovery itself meets it: (4.27 + 1.03) / m = 0.20 ns per visit (CONDITIONAL-A), or 0.42 at the L1 price. But what it discovers is a depth-1 certificate (79% of pairs have depth 1 only), and certification costs a chase hop per copied visit.

### Construction

The zero-cost ceiling grants the skipping of touched bands, which Open's elimination cannot do. It is computed against Strips->Bands replaced = 47.84. Every net below includes the table at COND-A (4.27) and the word copies (0.19).

| strategy | zero-cost ceiling | walk steps | net @ 1.33 (L2, unrealised) | net @ 2.85 (P9) | net @ 4.45 (L3) |
|---|---:|---:|---:|---:|---:|
| until first success | 0.333 x 47.84 = 15.94 | 9.69M | -1.41 | -16.14 | -31.65 |
| first candidate only | 0.267 x 47.84 = 12.75 | 3.74M | +3.32 | -2.36 | -8.34 |

In a P9 per-band pipeline, where skipping is possible, the source removes only emission: 124.5K bands x about 5 ns = 0.62 ms (P10.2).

### Combinations

Visit and construction can share one table.

| combination | net |
|---|---:|
| Model C + construction (first candidate only, L2 price) | -9.16 + 7.59 = **-1.57 ms** |
| Model F floor (W=1 best of 4) + construction | +10.25 ms |

The second line is above the bar only under free certification, which the IMPOSSIBILITY excludes, combined with an unrealised walk price and unrealisable band skipping. It is not a mechanism.

## Verdict

**STOP (cost bound)** for run-signature copy sources: W 1..8, q in {1, 4, 16}, MTF or byte keys, visit copies in either tour direction and band mirroring, on fit and held-out blocks.

| quantity | ms |
|---|---:|
| best exact visit net (W=1 nearest, Model C) | -9.16 |
| certified (chase-kept) visit ceiling | 7.25, below 8.05 before any cost |
| best construction net (unrealised L2 walk price, unrealisable per-band skipping) | ≤ +3.32 |
| best construction net, realised | ≤ -2.36 |
| exact visit + construction combination | ≤ -1.57 |

The free-certification ceilings (13.8-31.2 ms) leave at most +2.66 ms even when only the mandatory items are charged. They are unreachable in any case.

**Scoped IMPOSSIBILITY.**
- An equality of run-signature windows (any W, MTF- or byte-keyed), together with the table pairing and the whole source path, certifies exactly one byte per row.
- No Pass-1 signature supplies copy length.
- Every further byte or visit needs a target-side read at that level: under Open's representation the chase hop, otherwise a walk step, which costs at least P9's per-band simulation.

**Changed premise named.** Sources come from Pass-1 signatures (S3), and discovery is cheap (0.20-0.42 ns per visit). The obstruction moves from R1's discovery/registration to certification and resume. Even with zero registration it stays negative.

**Overlaps.**
- R6 mtf-window: reuses Law A (MTF keys equal byte keys) and the swap-and-repair construction (functions imported from mw_fool.py). The fooling pairs here specialise R6's no-bounded-window result to copy depth.
- R1 cylinder-copies: Model F is R1's adaptive accounting. The registration obstruction is unchanged (strict about 0.96 of free; negative at zero registration).
- R5 parse-vs-ranks: a chase-free resume needs per-level rank work.
- R4 construction-lower-bound: window translation lies outside model M, so it is priced here by P9/P10 realisation instead.
- R7 segment-stitch-delivery: orthogonal (delivery order). These copies are not an F2 parse acquired from runs alone.

**Reopen** only with a representation that certifies several levels of left context per target-side access more cheaply than Open's band record (the tower, not admitted per P10.3), together with a construction pipeline that can skip bands individually at below 1.33 ns per certification step.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources
python3 wincount.py 11,43,93,118,223,257,297,327 1,2,3,4,6,8 > wincount8.jsonl
python3 greedy.py   11,43,93,118,223,257,297,327 1,2,3,4,6,8 > greedy8.jsonl
python3 validate.py 11,43,93,118,223,257,297,327 1,2,4,8     > validate8.jsonl
python3 agg1.py > agg1.out
python3 robust.py    11,43,93,118,223,257,297,327 > robust8.jsonl     # aggregate: robust8.out
python3 construct.py 11,43,93,118,223,257,297,327 > construct8.jsonl  # aggregate: construct8.out
for b in 11 93 223 297; do for W in 1 2 4; do python3 fool.py $b $W 2; done; done > fool4.out
~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean W1.lean > W1.lean.out
python3 price.py > price.out
```

Each script stays well inside the 2-minute limit on 8 blocks (robust.py about 8 s). The aggregation one-liners for robust8.out and construct8.out are the inline `python3 -c` blocks of this round. They sum the jsonl rows; price.py repeats all the aggregations it needs.
