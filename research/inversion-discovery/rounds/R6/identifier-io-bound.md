# R6 identifier-io-bound: an I/O floor for the identifier core over any exact decoder and any visit order

Status: **FINAL** (2026-12-24, R6 worker "identifier-io-bound"). Build-free (Python + numpy on the captures; no Lean).
Scripts and raw outputs: `rounds/R6/identifier-io-bound/`. Every number below is printed by `agg.py` into `agg.out`.

**Verdict: STOP (scoped) for W3-1 as a rigorous closure: no I/O-complexity IMPOSSIBILITY exists. Closures 2-3 stay
price-CONDITIONAL. The premise is now the measured any-order ladder below, not P6.**

- **The I/O floor is far too low to close anything.** In the Aggarwal-Vitter / ideal-cache model at i9 parameters, the
  identifier core needs at most 0.008-0.081 line transfers per identifier byte, i.e. **<= 1.24 ms x1**. A rigorous
  closure of Links->Output would need 15.07 ms from it. The cause is structural: each block's identifier
  sub-permutation fits in cache.
  - Its content-minimal 4-bit table (16-79 KiB per block) fits L1 on 202/233 blocks.
  - Its one-probe 2 B successor table fits the 256 KiB L2 on 232/233 blocks.
  - The step itself is random (M1): source and target share a 64 B line at chance level.
- **P6 is not an any-order floor at cited prices either.** P6 charges one L2 MLP hop per identifier byte: 1.33 ns,
  15.25 ms.
  - Chasing all streaks at once (W lanes) over a compact L2-resident table measures 0.908 ns/probe for the oracle
    identifier class and 1.055 for the decidable F-bucket class. That is 10.41 / 12.09 ms x1 warm.
  - Open's own 4 B links measure 1.346 ns warm under the same model, against identifier-core C2's shared-cache
    1.379 (15.44 / 15.81 ms).
- **The floor is attained by random-MLP chasing at cited prices, not by distribution passes.** Distribution passes
  attain only the I/O floor. Their realised price is radix_pass_4b at 2.9 ns per item per pass, 33.3 ms x1 per
  pass: 2.2-3.2x a whole probe.
- **Room left.** Assumptions: identifier core with control charged, and the 15,100,174 other visits at the cheapest
  cited dependent probe (chase_k4 0.450).
  - **Links->Output** is closed for every realisable chain-follower.
    - Decidable class: 15.56 > 15.07 from the core alone.
    - Oracle class: -3.61 ms after the other visits.
    - It is open only at the unrealisable lower envelope: +1.43 ms at cited control prices, -2.93 with P10.2-realised
      control.
  - **ThinQ+Bands->Output** is closed for the decidable class (-3.70). It is a knife-edge for the oracle class:
    +0.08 with bands uncharged, -3.23 with P10.2-realised control. It stays open at the lower envelope, +4.71 / +0.34.
  - **Runs->Output** remains the only frame with clear 10 GB/s room.

## Question
RANKING-2 seed W3-1 asks for a lower bound on producing the 11,467,407 identifier visits. These are literal visits in
tour-order streaks of >= 32 (census-tour 2.2): SHA-1 hashes and statement GUIDs. The bound must hold over **any** visit
order of **any** exact decoder, not Open's.

If it holds at L2 cost, closures 2 and 3 become rigorous:
- closure 2, Links->Output, cap 28.92: the identifier core must exceed 28.92 - D1 13.85 = 15.07 ms, i.e. 1.314 ns/byte;
- closure 3, ThinQ+Bands->Output, cap 37.91.

That would leave only Runs->Output.

The premise changes from R2 identifier-core, which decomposed the work: here the bound is about the permutation itself
(the I/O complexity of permuting and list ranking).

## Mechanism or bound (exact)

### B0. I/O-model floor (rigorous in the model)

**Model.** Ideal cache (Frigo, Leiserson, Prokop and Ramachandran 1999) or external memory (Aggarwal and Vitter 1988):
- a fully associative cache of M bytes, lines B = 64 B, optimal replacement;
- free computation on cached data;
- cost = line transfers.

Levels: M = 32 KiB (L1d), 256 KiB (L2), 2 MiB (L3 share at 10T). An identifier item is the row's table entry of
s in {0.5, 2, 3, 4} bytes.

**Theorems used.**
- Permuting indivisible records costs Theta(min(N, (N/B') log_{M/B'}(N/B'))) for all but a vanishing fraction of
  permutations (AV 1988; B' = 64/s records per line).
- List ranking, i.e. following the psi chain, is Omega(perm(N)) and O(sort(N)) (Chiang, Goodrich, Grove, Tamassia,
  Vengroff and Vitter 1995).
- Without indivisibility, no unconditional bound above compulsory transfers is known. Farhadi, Hajiaghayi, Larsen and
  Shi (STOC 2019) obtain the sorting bound only under the network-coding conjecture.

**Why every exact decoder must perform this permutation (adversary over contents).**
- Fix the text outside the identifier bodies and let the free characters of each body range over their alphabet.
- (BWT, p) is a bijection, so the decoder must place every body byte at its text position.
- The input presents those bytes in row order, i.e. sorted by right context. For random bodies, the rows of
  consecutive positions are unrelated at line and page scale: M1 measures chance-level co-location.
- The only surviving structure is psi's monotonicity on each F-bucket: 100% monotone, Lean
  `psi_m_strictMono_on_literal_bucket`. It is worth about 1.8 bits per step at 64-bin resolution.
- Copies do not remove the permutation. Every copy needs one non-local rank acquisition to resume (P5; R4 C1/C2). Only
  24.6% of identifier bytes have a repeated 8-byte context at all (M1).

**Instantiation, all 233 blocks** (per-block identifier counts from census-tour `all233.jsonl`). The cost is
compulsory transfers when N·s <= M, otherwise F·log_{M/64}F with F = ceil(N·s/64). The log term is at most 1.5.

| item | level | transfers x1 | per identifier byte | blocks over M | ms at 1.33 ns/line | ms at seq 0.384 ns/line |
|---:|---|---:|---:|---:|---:|---:|
| 0.5 B (4-bit content minimum) | L1 32 KiB | 90,796 | 0.0079 | 31 | 0.12 | 0.03 |
| 2 B (one-probe minimum) | L1 32 KiB | 424,742 | 0.0370 | 233 | 0.57 | 0.16 |
| 2 B | L2 256 KiB | 358,594 | 0.0313 | 1 | 0.48 | 0.14 |
| 4 B (Open's entry width) | L1 32 KiB | 928,982 | 0.0810 | 233 | 1.24 | 0.36 |
| 4 B | L2 256 KiB | 723,355 | 0.0631 | 31 | 0.96 | 0.28 |

**Counting bound for the actual content family.**
- There are <= 4 bits of freedom per unique identifier byte: 8,646,180 bytes x1, i.e. 34.6 Mbit.
- One L1 transfer resolves at most log2(N/B') + B'·log2(eM/B') bits of order: 178 / 345 / 678 bits for 4 / 2 / 1 B
  records.
- So counting forces only >= 51,032-193,797 transfers, **0.07-0.26 ms**.

**B0 conclusion.** Any I/O-model floor for the identifier core is 0.07-1.24 ms x1. It is attained by in-cache or
sorted-sweep permutation. Closing Links->Output needs 15.07 ms; closing ThinQ+Bands->Output needs 21.59. The I/O
complexity of permuting therefore cannot close either route. The binding cost is per-element latency and compute,
which is a price-sheet question, not a theorem.

### B1. Chain-following decoders: any-order floors measured at cited prices

**Class.** Each identifier successor comes from a table read at the predecessor's row. The class allows:
- any row-ordered table:
  - **R@4B**: Open's links, R-rank addressed;
  - **K@3B**: the decidable F-bucket class rA_id, dense;
  - **I@2B** and **I@0.5B**: the oracle identifier set, dense;
- any interleaving of streaks and any deferral;
- LRU (online) or Belady OPT (offline minimum) replacement.

The cache is dedicated to identifier probes, which is generous. Orders:
- **tour**: 1 lane;
- **lanes12**: Open-like;
- **lockstep**: every streak in flight, each round sorted by line;
- **lockstep_unsorted**: W lanes;
- illegal references: **sorted** (compulsory misses only) and **random**.

**Price per probe.** ns = (1-f1)·0.67 + (f1-f2)·1.33 + f2·4.45, where f1 / f2 are the 512-line / 4096-line miss
fractions. The prices are rand_hop_mlp_open_l1/l2/l3 at 10T (prices.md s4, i9p:4954/4961/4968). This is
identifier-core C2's model, calibrated on Open's C233 chase: misses 0.380 / 0.142 against the projector's
0.376 / 0.150 (i9f:56-57), and 1.364 ns/hop against the chase stage's 1.390.

**Cross-check.** This round's dedicated-cache "warm" values reproduce C2:
- Open R@4B lanes12: 1.346 against C2's K hop 1.379;
- K@3B lanes12: 1.227 against C2's split3 K hop 1.208.

A chase hop is exactly what the rand_hop_mlp rows measure, so the probe term needs no realisation factor. P9/P10
realisation is applied instead to the per-streak and per-stretch control (Charged budget).

**Random-target lemma** (true under its premise, but not applicable here).
- **Statement.** Suppose each probe's line is uniform over F and independent of the cache and the pending probes. Then
  an online decoder with frontier W and cache C has E[misses] >= N(1 - (C+W-1)/F).
- **Proof.** A probe hits only if its line is resident at reveal time: <= C/F. An interval family with clique number
  W has <= N(W-1) co-pending pairs; charge each pair to its later start.
- **Values.** At W = 12 the bound is 0.52-0.90 (I@2B) and 0.86-0.95 (R@4B).
- **Why it fails here.** Measured unique-probe LRU misses in lane order are 0.50-0.90 and 0.78-0.95: below the bound
  on 11/12 blocks for both tables. The premise fails through 8-byte repeats and residual temporal locality. The
  illegal random order reproduces C/F.
- At W = #streaks the bound is vacuous for compact tables, because C + W > F.
- So the order floors in B1 are measured, not proved.

### B2. Non-probe strategies (cited rows)
- **Distribution passes / sorting.** I/O-optimal: at sequential rows one pass would be 0.55 ms, but no measured
  kernel attains that. The realised pass is radix_pass_4b at 2.9 ns per item (10T) or 2.1 (1T) (i9p:5111): 33.26 /
  24.08 ms per pass. Atlas sort-based list ranking is 12.19 ns per element (VM, reject-only), 139.8 ms.
- **L1-resident succinct step over I@0.5B** (nibble L_I plus select): it misses only compulsorily (0.8%). The compute
  is priced at sel64_ref 0.745 plus an L1 probe 0.67, i.e. 16.23 ms, or rank512 5.07, i.e. 58.14 ms. UNCOVERED below
  those rows, and it needs the exact identifier class (see Verdict).

**Which strategy attains the floor.**
- In the I/O model, sorted sweeps / distribution attain it.
- At cited CPU prices, **random-MLP chasing with all streaks in flight over a compact L2-resident table** attains it.
- Distribution never wins, because one realised pass already costs more than a whole probe.

## Exactness
- **Population.** I is reproduced exactly per block against census-tour `all233.jsonl`, e.g. 26 → 43,823,
  56 → 109,731 and 270 → 161,015 (the corpus maximum).
- **Steps.** Identifier steps are consecutive visits inside one streak, i.e. consecutive text positions with
  x_{t+1} = psi(x_t).
- **Oracles** were used only to place visits in time, classify repeats and compute LZ77 coverage
  (`map/census-text/ct.py`, the exact self-referential parse). sa, lcp, T and isa are used for counting only. Nothing
  here is a decoder.
- **Primary row.** p is in no >= 32 streak on 12/12 blocks: the tour starts at p with t = 0.
- **Periodic blocks.** The corpus has 0 periodic blocks (R1 compressed-permutation-ops), and the R1 gcd contract
  precedes any decoder.
- **RLE1 seams and CRC.** The bound concerns pre-RLE1 identifier bytes. The seams and the CRC are inside D1
  (13.85 ms), which every comparison adds unchanged.
- **Malformed input.** Not touched: this is a bound, not a decoder.
- **Counterexamples to P6 as an any-order floor.** Legal orders reach 0.908-1.055 ns/probe warm on compact tables
  (12/12 blocks contribute), below closure 2's 1.314.
- **Counterexample to the random-target lemma's premise on this corpus.** See B1.

## Counts

**Blocks**, fit / held-out, by stratum of identifier visits per block (corpus shares from `all233.jsonl`):

| stratum | fit | held-out | corpus blocks | share of I |
|---|---|---|---:|---:|
| <= 60K | 26, 85, 145 | 237, 291, 342 | 194 | 71.7% |
| 60-100K | 162, 53 | 268, 388 | 33 | 22.4% |
| > 100K | 56 | 270 | 6 | 5.9% |

- The sample covers 828,749 identifier visits, 7.23% of x1.
- x1 values are NI-weighted within each stratum and weighted by the corpus shares across strata.
- Every script ran in < 20 s on <= 8 blocks.

**M1. Randomness** (`idrand*.jsonl`). Fraction of unique-source steps whose source and target share a unit,
observed / null (null = targets shuffled), NI-weighted over the 12 blocks:

| table (entry) | 64 B line | 4 KiB page | 32 KiB | 256 KiB |
|---|---:|---:|---:|---:|
| L column (row, 1 B) | 0.0006 / 0.0009 | 0.031 / 0.030 | 0.133 / 0.117 | 0.504 / 0.512 |
| Open links (R-rank, 4 B) | 0.0001 / 0.0003 | 0.012 / 0.012 | 0.088 / 0.081 | 0.462 / 0.447 |
| K = rA_id (3 B) | 0.0002 / 0.0003 | 0.016 / 0.016 | 0.120 / 0.112 | 0.723 / 0.711 |
| I only (2 B) | 0.0005 / 0.0006 | 0.035 / 0.032 | 0.252 / 0.237 | 0.955 / 0.941 |
| I only (0.5 B) | 0.0023 / 0.0020 | 0.134 / 0.123 | 0.759 / 0.736 | 1.000 / 1.000 |

- **Chance-level co-location.** With all steps included the picture is the same, except pages run a little above null
  (I@2B 0.042 / 0.030).
- **Step entropy.** Mean log2|Delta| in I-rank is 12.8-15.0, against a null of 12.9-15.1.
- **Mutual information** (excess over null):

  | bins | MI | of H |
  |---:|---:|---:|
  | 16 | 0.17-0.26 bits | 4 |
  | 64 | 1.71-1.93 bits | 6 |
  | 1024 | 1.6-3.0 bits | ~10 |

- **Monotone within F-buckets** on 12/12 blocks. The median target gap between consecutive same-bucket sources is
  5-12 I-ranks.
- **Probe footprints per block.**

  | table | footprint per block | blocks over 32 KiB | blocks over 256 KiB |
  |---|---|---:|---:|
  | I@0.5B | 17-79 KiB | 6/12 | |
  | I@2B | 69-315 KiB | | 1/12 |
  | K@3B | 168-495 KiB | | 6/12 |
  | Open's links | 228-660 KiB | | 8/12 |

- **Repeats.**
  - x1, 75.4% of identifier bytes are unique at 8 bytes (8,646,180), and LZ77 phrases of >= 8 B cover 21.6%.
  - The bytes are hex at 95.5-99.9%.
  - On the 8 first blocks, the composition is 56-59% digits, 9-28% upper-case hex (GUIDs) and 5-10% dashes.

**M2. Miss fractions per probe** (`idcache*.jsonl`; x1-stratified; dedicated cache; f1 = 512 lines, f2 = 4096 lines):

| table | lanes12 LRU / OPT | lockstep LRU / OPT | lockstep_unsorted LRU | sorted (compulsory) | random LRU | f2 lanes12 LRU |
|---|---|---|---:|---:|---:|---:|
| Open links R@4B | 0.722 / 0.458 | 0.546 / 0.323 | 0.535 | 0.097 | 0.872 | 0.161 |
| K@3B (decidable) | 0.676 / 0.402 | 0.502 / 0.276 | 0.485 | 0.075 | 0.831 | 0.111 |
| I@2B (oracle) | 0.530 / 0.262 | 0.368 / 0.165 | 0.349 | 0.031 | 0.669 | 0.037 |
| I@0.5B (oracle) | 0.053 / 0.024 | 0.037 / 0.015 | 0.035 | 0.008 | 0.075 | 0.008 |

- **Strata differ.** For R@4B lanes12 LRU, f1 / f2 is 0.700 / 0.101 in the <= 60K stratum and 0.779 / 0.312 in the
  heavier strata.
- **Unique probes miss 12-17% more (relative)** than all probes for R@4B, K@3B and I@2B, because repeats hit lines
  that the twin occurrence brought in.

## Charged budget

Prices:
- prices.md s4 (10T): rand_hop_mlp_open_l1/l2/l3 0.67 / 1.33 / 4.45 (i9p:4954/4961/4968); branch_miss 3.65
  (i9p:5146); wire_row 0.214 (i9p:5075); radix_pass_4b 2.9 / 2.1 (i9p:5111); seq_read_l1l2_byte 0.006 (i9p:4874).
- prices.md s3: wiring 10T floor 0.2151 per row.
- prices.md s5: chase_k4 0.450 (1T, L1-hot), sel64_ref 0.745, rank512 5.07.
- D1 13.85 (R1 visit-lower-bound); caps 28.92 / 37.91 (s2).
- identifier-core D2 line items: phase-1 lane refill 19.25M hops x ESTIMATE 0.10 / 2,613,914 stretches x
  branch_miss; stitch-list append 7,320,228 x ESTIMATE 0.10/0.15; per-band F-bucket offset 827,858 x hop_l1
  0.60/0.67.
- P10.2 (principal, VM-measured, rejection direction only): 15-20 ns per band start of data-dependent control.

**Identifier-core probe term** (x1 over 11,467,407 probes; warm = compulsory L2 misses removed, cold = charged at L3):

| strategy | ns/probe warm (cold) | ms warm (cold) |
|---|---:|---:|
| AV I/O floor, any decoder (B0) | 0.011-0.108 | 0.12-1.24 |
| P6 as used by RANKING-2 | 1.330 | 15.25 |
| Open's links R@4B lanes12 LRU (C2 shared cache: 1.379) | 1.346 (1.648) | 15.44 (18.90); C2 15.81 |
| decidable K@3B lockstep_unsorted LRU | 1.055 (1.290) | 12.09 (14.79) |
| oracle I@2B lockstep_unsorted LRU | 0.908 (1.005) | 10.41 (11.53) |
| lower envelope: I@2B lockstep OPT, L1 hits at chase_k4 (unrealisable) | 0.597 | 6.84 |
| I@0.5B probe at L1 price, select compute free | 0.705 | 8.08 |
| one distribution pass at radix_pass_4b, 10T | 2.9 | 33.26 |

**Control and layout.** All in ms x1, cited price / P10.2-realised.

| class | item | cited | P10.2-realised |
|---|---|---:|---:|
| oracle | 291,251 streak exits x branch_miss | 1.06 | 4.37-5.83 |
| oracle | re-layout from links: ESTIMATE seq 6 B/row, or wire_row (Links frame only) | 0.41 / 2.45 | |
| decidable | lane refill, 19.25M x ESTIMATE 0.10 / 2.61M x branch_miss | 1.92 / 9.54 | 39.21-52.28 |
| decidable | re-layout: ESTIMATE 7 B/row seq (pointer translation free), or wire_row (Links only) | 0.81 / 4.12 | |
| decidable | stitch list | 0.73 / 1.10 | |
| decidable | per-band F-bucket offset when wiring writes the table (ThinQ+Bands only) | 0.50 / 0.55 | |

**Cap comparison** (`agg.out`, "Cap comparison"):
- Links room = 28.92 - 13.85 = 15.07.
- ThinQ+Bands room = 37.91 - 13.85 - 26,567,581 x 0.2151 wiring = 18.35. Bands are uncharged, which is generous.
- "Others" = the 15,100,174 non-identifier visits x chase_k4 0.450 = 6.80 ms. This is the cheapest cited dependent
  probe; the L1 MLP hop is 0.67 and Open's chase is 1.39.

| frame | identifier-core strategy (incl. control) | core ms lo / hi | room - core | per other visit ns | room - core - others |
|---|---|---|---:|---:|---:|
| Links | AV I/O floor | 0.12 / 1.24 | +14.95 | 0.990 | **+8.15** |
| Links | lower envelope (unrealisable) | 6.84 / 7.90 | +8.23 | 0.545 | +1.43 |
| Links | lower envelope + P10.2 control | 11.21 / 12.67 | +3.86 | 0.256 | **-2.93** |
| Links | oracle I@2B, exits + re-layout | 11.88 / 13.93 | +3.19 | 0.211 | **-3.61** |
| Links | oracle I@2B, P10.2 control | 15.19 / 18.69 | -0.12 | < 0 | -6.91 |
| Links | Open's links, warm / C2 | 15.44 / 15.81 | -0.37 | < 0 | -7.16 |
| Links | decidable K@3B, refill + re-layout + stitch | 15.56 / 26.85 | **-0.49** | < 0 | -7.28 |
| ThinQ+Bands | AV I/O floor | 0.12 / 1.24 | +18.22 | 1.207 | **+11.43** |
| ThinQ+Bands | lower envelope | 6.84 / 7.90 | +11.50 | 0.762 | +4.71 |
| ThinQ+Bands | lower envelope + P10.2 control | 11.21 / 12.67 | +7.14 | 0.473 | +0.34 |
| ThinQ+Bands | oracle I@2B, exits | 11.47 | +6.87 | 0.455 | **+0.08** |
| ThinQ+Bands | oracle I@2B, P10.2 control | 14.78 / 16.23 | +3.57 | 0.236 | -3.23 |
| ThinQ+Bands | Open's links, warm / C2 | 15.44 / 15.81 | +2.91 | 0.193 | -3.89 |
| ThinQ+Bands | decidable K@3B, refill + stitch + per-band offset | 15.25 / 23.29 | +3.10 | 0.205 | **-3.70** |
| ThinQ+Bands | decidable, P10.2 refills | 52.53 / 66.02 | -34.18 | < 0 | -40.98 |

**Conditional allowances (labelled).**
- **A1. Dedicated cache.** The probe cache is dedicated, fully associative LRU or OPT. This is generous: real decoders
  share L1/L2 with other visits, output tiles and CRC. OPT is not realisable online; it bounds every replacement
  policy for a fixed order.
- **A2. ESTIMATE rows** with no catalogue entry (from identifier-core D2):
  - seq re-layout at 0.006 ns/B;
  - branch-free lane refill at 0.10 ns/hop;
  - stitch append at 0.10-0.15.

  The decidable re-layout does not charge the successor pointer translation (R-rank to K-rank), which is generous.
- **A3. Warm.** A just-written compact table is L2-resident. Cold values are the dedicated upper bound.
- **A4. chase_k4 0.450** is a 1T catalogue price on a small L1-hot working set. It is used for the 15.1M other visits
  and the lower envelope, and is generous to the decoder.
- **A5. Lockstep frontier.** The lockstep frontier uses the oracle streak structure for every table. A decidable
  decoder would use K-stretches (2.61M, 7.4 visits each), and their control is charged separately.
- **A6. Sampling.** x1 values come from 3 strata over 12 blocks. The > 100K stratum (5.9% of I) is represented by
  blocks 56 and 270, the corpus maximum. That is pessimistic for every layout.
- **A7. P10.2 realisation.** The VM measurement of 15-20 ns per band start is applied only to make routes costlier
  (rejection direction). The probe term itself needs no realisation factor (see B1).
- No VM timing is used as a price.

## Verdict

**STOP (scoped). W3-1's rigorous I/O-complexity closure of routes 2-3 does not exist. Closures 2-3 remain
price-CONDITIONAL on chain-following decoders at cited rows, with the exact rooms above.**

1. **Rigorous negative.** In the AV / ideal-cache model at 32 KiB / 256 KiB / 2 MiB, the identifier core's I/O
   complexity is <= 1.24 ms x1 (<= 0.26 ms by counting the actual content family). The routes need 15.07 / 21.59 ms
   from it. Its permutation fits L2 in every compact form, and L1 in the 4-bit form on 202/233 blocks. A
   general-computation (non-indivisible) bound would additionally need the network-coding conjecture, and would
   still be capped by the same compulsory-transfer algorithm.
2. **P6 is replaced.** The measured any-order chain-following probe term is 0.908 ns (oracle) and 1.055 ns
   (decidable) warm per identifier byte, not 1.33. Open's own layout pays 1.346-1.379.
3. **Strategy attaining the floor at cited prices.** Random-MLP chasing with all streaks in flight over an
   L2-resident compact table. Distribution passes attain only the I/O floor, and their realised pass costs 2.9 ns
   per item.
4. **Exact room left.**
   - **Links->Output.** Closed for every realisable chain-follower:
     - decidable: -0.49 ms from the core alone (A2-dependent), -7.28 with the other visits;
     - oracle: -3.61 after the other visits; -0.12 from the core alone with P10.2 control.
     - Open only at the unrealisable lower envelope, +1.43 (-2.93 with P10.2 control), and in the I/O model, +8.15.
   - **ThinQ+Bands->Output.**
     - Closed for decidable classes: -3.70.
     - Oracle class: +0.08 knife-edge, with bands uncharged and other visits at the 1T chase_k4 price; -3.23 with
       P10.2 control.
     - Lower envelope: +4.71 / +0.34.
   - **Runs->Output** remains the only frame with clear room.
5. **Copy hybrids** are outside this class. Every copy needs a non-local resume acquisition (P5), and R4 F2 puts
   every decoder-realisable constructor class above the cap.

**Uncovered, with exact break-even.** A non-chain identifier step, e.g. an L1-resident AVX2 nibble-select over L_I,
reopens:
- Links->Output only at <= (15.07 - 6.80) / 11.47M = **0.72 ns per identifier byte all-in, control included**;
- ThinQ+Bands->Output at <= (18.35 - 6.80) / 11.47M = **1.01 ns**.

It also needs the exact identifier class. No local rule decides that class: the best decidable classes are 1.5-1.7x I
(identifier-core C1), and their 4-bit tables do not fit L1. No cited row supports such a step: sel64_ref + an L1
probe = 1.415 ns.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/identifier-io-bound
python3 idrand.py idrand.jsonl 26 85 145 56 237 291 342 270      # M1: randomness, footprints, repeats, LZ77 (~5 s)
python3 idrand.py idrand_mid.jsonl 162 53 268 388                 # M1 for the 60-100K stratum (~3 s)
python3 idcache.py idcache.jsonl 26 85 145 56 237 291 342 270    # M2: LRU/OPT, 6 orders x 4 tables (~20 s)
python3 idcache.py idcache_mid.jsonl 162 53 268 388               # M2 for the 60-100K stratum (~12 s)
python3 agg.py idrand.jsonl,idrand_mid.jsonl idcache.jsonl,idcache_mid.jsonl > agg.out
# agg.out: strata, M1/M2 tables, AV on 233, counting bound, ladder, control, cap comparison, P10.2 variants
```

**Inputs.**
- The captures, via `tools/blocks.py`.
- `map/census-text/ct.py` (lpf, greedy).
- `map/census-tour/out/all233.jsonl` (per-block identifier counts).
- `map/prices.md` rows as cited (pins: master 9792490c, cost map 0.5.35).
- identifier-core C1/C2/D2 counts.
