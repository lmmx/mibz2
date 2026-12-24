# R2 settle-algebra: CRC/RLE1 by word-level combination instead of per byte

Status: **FINAL** (2026-12-24, build-free). Verdict: **CONDITIONAL** on par_fused (net 5.2 ms at the route
model's settle price, below the 8.05 ms bar; 8.9 ms at the H-confidence atlas settle price, above it; break-even
0.088 ns/B); **STOP** on direct (6.5 < 10.58) and **STOP** for the copy-decoder variant (honest net <= 0.02 ms).
Never a 10 GB/s lever: ceiling 11.8 ms gross of the 69.74 ms needed. Scripts and raw outputs:
`rounds/R2/settle-algebra/` (replay at the end).

## Question
Can the settle stage (RLE1 expansion + CRC-32 over the post-RLE1 bytes; fused settle 14.50 ms pf, CRC floor
10.09 ms) be done per dictionary word instead of per byte? The idea: precompute each distinct long word's CRC once,
combine per visit with a carry-less multiply by a position power, handle RLE1 exactly across word seams, and do the
same for a copy decoder (CRC of a copied segment from prefix CRCs). Deliver the exact construction and its net
saving, or a STOP with the decisive count.

**Changed premise vs the prior record** (stops-ledger K; dead-ends DE:124, *code-keyed RLE1/CRC summaries*, STOP:
summary chain 50.3 ms vs PCLMUL fold 13.3 ms on 116 held-out blocks; combines 14.7 ns each, *serial*
clmul+Barrett; 667k short gaps at 0.93 ns/B; per-decode build 6.9 ms over all codes; RLE1 half untested). Here:
(1) the combine is **not a Horner chain**. Each visit's term C(W)·x^(-8e) is independent, accumulated **unreduced**
(<= 96-bit products XOR into 128 bits) and reduced once per tile. That makes it throughput-bound: 2 clmul = 0.59 ns,
not 14.7 ns latency. (2) Gaps are **not folded as separate messages**: aligned 16-B chunks of the same tile
accumulate with per-position constants, with no per-gap setup or reduction. (3) Precompute covers only distinct
LONG words, at dictionary insert (64,073 words, 6.79M B), not all 827,858 codes per decode. (4) The RLE1 half is
derived and tested.

## Mechanism (exact)
**Algebra.** P = x^32 + 0x04C11DB7; a byte string M is the polynomial with the first byte's MSB on top;
C_raw(M) := M(x)·x^32 mod P. bzip2 block CRC(M) = (0xFFFFFFFF·x^(8N) + C_raw(M)) mod P xor 0xFFFFFFFF, and
C_raw(A||B) = C_raw(A)·x^(8|B|) + C_raw(B). x is a unit mod P (P(0) = 1), so x^-1 = (P-1)/x. Let segments
s_1..s_k tile a tile, with e_i = the post-RLE1 end offset of s_i from the tile start. Then
C_raw(tile) = x^(8L)·sum_i C_raw(s_i)·x^(-8 e_i) (Lean `horner_eq_terms`). Reduction mod P is additive, so terms
may be summed unreduced (Lean `red_sum`): deg(C·B·A) <= 93 for 32-bit C, B, A, and deg(64-bit chunk × 32-bit
constant) <= 94, so 128-bit accumulation never overflows.

**Construction W (word-level settle on Open's tour; LAM = 16, 16-B aligned chunks, tiles of >= 8 KiB cut at visit
boundaries):**
1. *Dictionary insert (seal, LONG slot):* for each distinct long word W (|W| > 16), store in the slot C_raw(W);
   `inert` = W has no 4 equal consecutive bytes; the suffix state (last byte, equal-run length <= 3). One fused pass
   over W's bytes.
2. *Spelling (copies unchanged):* for each visit of an inert long word, append the record (e = tile-relative end
   offset, C) and flip the skip-map bits at the first and last fully covered 16-B chunk. A kept|kept seam inside a
   chunk gets one extra flip pair, so that chunk (all kept bytes) is skipped too.
3. *Settle per tile:* the skip map's prefix-XOR (one clmul by all-ones per u64) gives the folded-chunk set.
   (a) **RLE1 scan** over the folded chunks only. Kept words are black boxes: only their first <= 4 bytes are
   scanned, then the state jumps to the word's suffix state. A kept word that holds a frame's count byte (possible
   only in its first 4 bytes) is **demoted**: its term is XORed out again and its chunks are folded. Non-inert long
   words are never kept.
   (b) **Fold:** each folded aligned chunk, with bytes of kept words masked to 0, is split into hi64/lo64 halves,
   each times K[e] = x^(32-8e) mod P (e = the half's end offset), XORed into a 128-bit accumulator.
   (c) **Terms:** for each record, acc ^= clmul(clmul(C, Bn[e & 255]), An[e >> 8]) with Bn[b] = x^(-8b),
   An[a] = x^(-2048a). At each frame (3,528 of 25,368 tiles have one) the tile is cut into sub-tiles, so that e is
   post-RLE1, and the sub-tiles are Horner-combined.
   (d) **Tile end:** reduce acc once, multiply by x^(8 L_tile), Horner into the block register.
4. *Block end:* the affine term 0xFFFFFFFF·x^(8N); compare with the stored CRC, exactly as today.

**Construction C (copy decoder).** Let R'(j) := sum of the terms before j, normalised by x^(-8j) (a prefix XOR,
with no serial multiply). For a copy t <- s of length l and distance d = t - s, the term is
(R'(s+l) xor R'(s))·x^(-8d). An endpoint j strictly inside stored boundaries needs R'(j) = R'(a) xor
C_raw(out[a..j))·x^(-8j), a partial fold to the nearest stored a, from either side using x^-1.

## Exactness
- **Laws, proved:** `lean/SettleAlgebra.lean` (core Lean 4.37.1, no Mathlib, axioms [propext] only, no sorry). It
  proves `CSR.horner_eq_terms` (the serial register update over (c, len) segments equals a·x^total + sum of
  position-weighted terms, in any commutative semiring) and `CSR.red_sum` (an additive reduction commutes with the
  sum). It also gives a Nat instance and a `decide` example.
- **Laws, numeric:** `crcalg.py` self-test, run on 300 random concatenations: the check value 0xFC891918, the
  concatenation law, the affine part, x^k·x^-k = 1 and unreduced 94/127-bit accumulation all hold. On 3,000
  adversarial strings the RLE1 parse matches a byte-at-a-time reference, including RunUnfinished.
- **Captures:** the bytewise reference reproduces the stored CRC on 233/233 blocks. **Construction W reproduces
  the stored CRC on 233/233** (region mode). The kernel-faithful 16-B chunk mode (per-position constants, masked
  partial chunks, one reduction per tile) does so on 4/4 (47, 41, 387, 359).
- **RLE1, exact:** `rle1_scan.py`. The decoder-side scan, with kept words as black boxes, gives the same frames
  (start, count) as the full greedy parse on 20,000 adversarial word sequences over {a, b} and on blocks 47, 41,
  387, 5, 429 and 425 (block 425 has 187 frames). Demotion happens exactly when a count byte lies in a kept word,
  always within its first 4 bytes, and RunUnfinished is raised identically. *Proof sketch:* an inert word contains
  no quartet, so any frame meeting it has its quartet straddling a seam or ending before it. Its count byte is
  therefore among the word's first 4 bytes. From byte 5 on no frame is in progress, so the greedy state at the
  word's end is its local suffix run (<= 3), a property of W alone.
- **Counterexamples** (`out/counterex.txt`):
  - A *non-inert* word "aaaa\x05bcd..." emits 26 B (C_raw 0xe62ce816) after "zb" and 118 B (0x1590f59f) after
    "za". Its output is not a function of W, so it must take the per-byte path.
  - Two *inert* words "...aa" | "aa xyz...": the quartet straddles the seam and the count byte is Y[2]. Y emits
    140 B, not 21, and must be demoted; X keeps its term.
  - Corpus: 4,334 non-inert long visits, 0 count-byte demotions.
- **Primary, periodic, malformed input:**
  - The tour starts at p (sa[p] = 0), so the first word is at output 0 (asserted 233/233).
  - A periodic block T = u^k never reaches the tour (Open sends it to the generic walk, which keeps the bytewise
    settle, charged as today). The law itself is periodicity-agnostic. The corpus has no periodic block.
  - BadOrigPtr is unaffected. RunUnfinished is identical (it can only arise in scanned bytes: a quartet ending at
    the text end would sit inside an inert word). The CRC value is bit-identical, so BlockCrc behaviour is
    identical, and the settle retries are unchanged.
- **Assurance caveat (for the principal):** the CRC would then certify (dictionary bytes, tour codes, offsets), not
  re-read the bytes written for long visits. A spelling copy bug on a long word would escape the CRC. This changes
  what the end-to-end check covers and would need B5-style scrutiny if built.

## Counts (233 Open blocks, exact; `out/all233_totals.txt`)
| quantity | count |
|---|---:|
| n / out_bytes N / m | 209,697,662 / 209,691,304 / 26,567,581 |
| long visits (> 16 B) / bytes | 1,708,133 / 170,461,048 (0.8129 n) |
| kept (inert, no count byte) / bytes / mean | 1,703,799 / 168,936,857 (0.8056 N) / 99.2 B |
| demoted: non-inert / count byte in word | 4,334 / 0 |
| distinct kept words (per block, summed) / bytes | 64,073 / 6,788,630 (4.0% of kept bytes; 26.6 visits each) |
| gaps (per-byte regions) / bytes / mean | 1,176,966 / 40,754,447 / 34.6 B |
| seams kept|kept / all kept seams | 526,899 / 2,880,699 |
| 16-B chunks: total / skippable (union) / per-region / folded / partial | 13,105,799 / 9,455,841 (72.15% N) / 8,962,304 / 3,649,958 / 1,962,735 |
| 8-B chunks: skippable / folded | 20,087,019 (76.63% N) / 6,124,479 |
| RLE1 frames / tiles (8 KiB) / tiles with a frame | 12,026 / 25,368 / 3,528 |
| long visits by length 17-32 / 33-64 / 65-128 / 129-512 / >512 | 466,392 / 580,356 / 262,655 / 375,317 / 23,413 |
| copy variant, LZ77 copies >= 64 B / bytes | 582,013 / 177,935,977 (0.8485 n) |
| endpoints on a stored boundary: all phrase boundaries / own boundaries only | 38.1% / 28.6% |
| partial-fold bytes: all phrase boundaries / own boundaries only | 33.50M (18.8%) / 63.70M (35.8%) |

Fit vs held-out (`out/split_net.txt`): skippable 73.09% / 71.20% of N; net (pf model) 2.74 / 2.46 ms per half.

## Charged budget (x1 core ms; `price.py`, `out/price.txt`)
Prices (map/prices.md rows):
- fused settle pf = 0.24 × spell_settle 60.43 (s0, s3) = 0.06916 ns/B;
- settle_l1_byte 10T 0.095 (i9p:5220 H);
- settle-crc floor 14 cyc/64 B (i9f) at 4.881 GHz (first-touch row) = 0.0448;
- direct rle1 0.0173 + crc 0.0608 (s3);
- crc 10T 0.0608 (i9p:5234);
- CLMUL = pxor_clmul 0.273 (s5) × 1.0846 clock (i9p:5244) = 0.296;
- MISS 3.65 (i9p:5146);
- L1B = word_copy_chunk32_byte 0.017/B (i9p:4989);
- RANK = rank512 5.07 × 1.0846;
- MULMOD = 3 CLMUL.

**OP = cmp8_ssse3 0.175 × 1.0846 = 0.19 is a LABELLED PROXY** for one branch-free flip, mask or compare.

| item (LAM 16, g 16, pf) | count | ns | ms |
|---|---:|---:|---:|
| term: 2 clmul (two-level x^-8e) | 1,703,799 | 0.592 | 1.009 |
| record (e, C) write + read 16 B | 1,703,799 | 0.272 | 0.463 |
| skip-map flips (2 per kept + seam fixes) | 4,394,672 | 0.190 | 0.834 |
| skip-map words: prefix-XOR + loop-exit miss | 204,778 | 3.946 | 0.808 |
| folded-chunk iteration + mask | 3,649,958 | 0.190 | 0.693 |
| seam RLE1 tests | 2,880,699 | 0.190 | 0.547 |
| precompute: distinct-word bytes (settle basis) | 6,788,630 | 0.069 | 0.470 |
| precompute: per word reduction + miss | 64,073 | 4.538 | 0.291 |
| tiles: reduce, x^(8L), Horner (12 clmul) | 25,368 | 3.553 | 0.090 |
| frames: sub-tile Horner + miss | 12,026 | 4.538 | 0.055 |
| **added** | | 3.09/kept visit | **5.259** |
| **saved** = skippable 151,293,456 B × 0.06916 | | | **10.464** |
| **net (pf model)** vs bar 8.05 | | | **5.205** |

| basis (LAM 16, g 16) | net ms | bar | | sweep best (LAM, g) |
|---|---:|---:|---|---|
| pf model 0.0692 | 5.20 | 8.05 | below | 5.56 (32, 16) |
| atlas settle_l1 0.095 | 8.94 | 8.05 | above by 0.89 | 9.12 (24/32, 16) |
| floor 0.0448 | 1.69 | 8.05 | below | 2.55 (64, 32) |
| direct 0.0781 | 6.50 | 10.58 | below | 6.79 (32, 16) |
| idealised core (1 clmul/term, 1 op/seam, 1 miss/u64, precompute bytes), pf model | 8.20 | 8.05 | at the bar | |

- **Decisive count (pf):** at the route's price a kept visit is worth 6.14 ns of avoidable settle (99.2 B minus
  10.4 B lost to partial chunks, × 0.0692). Clearing the bar needs net >= 8.05 ms, which allows only
  **1.42 ns of added work per kept visit**. The priced construction needs 3.09 ns. Even the irreducible core
  (1 term clmul 0.30 + seam tests 0.32 + skip-control misses 0.44 + precompute bytes 0.28) needs 1.33 ns, which
  leaves 8.20 ms: at the bar, before any skip-map construction or chunk iteration.
- **Break-even:** fused settle >= **0.0880 ns/B**. The pf model gives 0.0692, the atlas primitive 0.095.
- **Ceilings:**
  - all long-visit bytes free: 11.79 ms pf (16.19 atlas, 13.31 direct);
  - the whole settle is 14.50 ms.
- **Copy variant (C):**
  - *Honest* storage (R' at its own copies' boundaries; charged rank location and an inertness rank per copy): net
    -26.3 (LAM 8) ... **+0.02 (LAM 256)** ... -4.8 (LAM 1024) ms.
  - *Conditional best* (ALLOWANCES: R' free at every phrase boundary; location and inertness free): <= 6.45 ms
    (LAM 256). Charging R' at every phrase boundary costs 11.14 ms (5,824,154 × (2 MULMOD + store)).

## Verdict
**CONDITIONAL (par_fused); STOP (direct); STOP (copy variant).**

Construction W is exact (233/233 CRC, exact RLE1 seams, Lean laws). It removes the CRC "floor" as a sequential
per-byte cost: a CRC becomes an order-free sum of word terms. Its value is capped by the settle itself:
- **net 5.2 ms pf at the route model's price, below the 8.05 bar**;
- **8.9 ms at the measured atlas fused-settle price, above the bar by 0.9 ms**;
- break-even 0.088 ns/B;
- at most 11.8 ms gross, about 17% of the 69.74 ms needed for 10 GB/s.

It composes with any word-emitting decoder: it rides on Open's LONG dictionary and needs no new acquisition.

The copy variant dies on range CRCs. Only 29-38% of source endpoints fall on a stored boundary, and the partial
folds cost 19-36% of the copied bytes plus about 30 ns of fixed work per copy. So **the algebra pays only where
the emitted unit is a precomputable dictionary entry, not an arbitrary earlier substring**, and the R1 F1
consumer's settle charge stands for parse decoders.

**Single most informative next step:** one paired native screen of the shipped fused settle against a skip-settle
kernel (steps 1-3 above) on the same captured tiles. Clearing the bar needs a ratio (skip-settle / shipped settle)
of at most **0.445** at the route-model price (settle <= 14.50 - 8.05 ms), or at most **0.596** at the atlas price
(19.92 - 8.05). The construction as priced predicts 0.641 and 0.551 respectively. Reject rule (VM-valid, since it
only rejects): a paired VM ratio above 0.60 means STOP. Otherwise it stays CONDITIONAL until the i9 settle price is
known: it clears the bar only if that price is >= 0.088 ns/B, and then it is a ~9 ms settle replacement, not a
route.

## Replay (from `research/inversion-discovery/rounds/R2/settle-algebra/`)
```sh
python3 crcalg.py                                    # algebra + RLE1 self-test (0.3 s)
CHUNKVERIFY=1 python3 count.py out/chunkverify.jsonl 47 41 387 359    # kernel-faithful chunk mode, 4 blocks
python3 count.py out/all233.jsonl $(cat out/ids.txt) > out/all233.log  # counts + region-mode CRC, 233 blocks, ~50 s
python3 agg.py out/all233.jsonl > out/all233_totals.txt
python3 rle1_scan.py 47 41 387 5 429 425             # decoder-side RLE1 scan exactness (2.5 s)
ids=($(cat out/ids.txt)); python3 copy_crc.py out/copy233.jsonl ${ids[@]:0:116}; python3 copy_crc.py out/copy233.jsonl ${ids[@]:116}  # ~70 s each
python3 agg_copy.py out/copy233.jsonl > out/copy233_totals.txt
python3 price.py > out/price.txt; python3 split_net.py | tail -3; python3 counterex.py
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 lean/SettleAlgebra.lean   # no output = checked
```
