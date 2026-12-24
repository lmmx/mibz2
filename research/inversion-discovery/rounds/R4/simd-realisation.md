# R4 simd-realisation: realistic AVX2 prices for the CONDITIONAL interval-walk constructions

Status: CHECKPOINT 1 (2026-12-24): balancing census done on 8 fresh blocks; kernel uop derivations and pricing in
progress. Build-free; Python 3 + numpy on captures; oracles sa/isa/T not used at all (mechanism inputs L, p only).
Raw outputs and scripts: research/inversion-discovery/rounds/R4/simd-realisation/.

## Question
Three constructions are CONDITIONAL on a per-event price near one MLP hop:
(a) P8 forward band simulation (12,072,613 dependent piece lookups x1; scalar STOP at VM, P9),
(b) R2 cut-orbit-bands (6,040,140 compressed events at 1.33 ns; allowances A1-A4),
(c) R1 orbit-ruling-sets lazy-claim (<= 0.28 ns per walked step).
For each: the minimal AVX2 (no AVX-512) kernel, uops per event, price from map/prices.md rows with explicit
throughput assumptions, P9 realisation evidence applied; for P8 the Nishimoto-Tabei balancing counted in numpy.
Survival = charged body <= hole budget (i.e. saving >= 1 bar = 8.05 ms vs the replaced stages).

## Plan
1. P8 balancing census (done, below). 2. Kernel derivations (P8: gather kernel vs gather-free transpose kernel;
R2: tower event kernel; R1: added uops in the chase). 3. price.py: tiers F (favourable) / R (realistic, P9-calibrated)
/ P (paired-ratio VM projection, reject-only). 4. Lane drain for P8. 5. Verdicts.

## Counts (checkpoint 1)

### C1. P8 balancing on 8 fresh blocks (fit 45 97 122 170; held-out 249 333 383 388); `bal.py`, `agg_bal.py`
None of these blocks was used by P8, R1-R3 screens. Raw: `bal8.jsonl`, `bal8_agg.txt`.
- Bands by the glue law (same ORIGINAL piece at every step) = Open's bands on 8/8 (30,773; long 3,944 = Open).
- Unbalanced interior starts per strip-piece image: 0: 21,347, 1: 3,884, 2: 1,255, 3: 433, 4-7: 471, 8-15: 158,
  16+: 125 (max 204) of 27,673 strip pieces.
- Balancing rule (P9.3): image with k >= K+1 interior starts cut at u_K, u_2K, ...; sub-pieces keep translation,
  byte and ORIGINAL end (bands stay Open's: verified by the window census below, the band list is unchanged).

| K (max interior starts; window K+1) | new pieces | growth | heavy splits | rounds per block |
|---|---:|---:|---:|---|
| 1 (2-window, 1 compare) | 224,529 | 5.82x | 58,262 | 174-836 (mean 445): cascade explodes |
| **3 (4-window, 3 compares)** | **3,260** | **1.070x** | 1,044 | 3,4,3,3,3,3,4,3 (mean 3.25) |
| 7 (8-window, one 8-lane compare) | 896 | 1.019x | 330 | 2-3 (mean 2.38) |

  Independent agreement with the native P9.3 balancer (x1: 1.065x, 3.3 rounds per block).
- K = 3 window position on all 409,498 band-start steps: 0: 66.44%, 1: 20.00%, 2: 12.20%, 3: 1.37%, max 3.
  (P9.3 native: <= 2 for 98.49%; here 98.63%.) Steps through sub-pieces with an empty window (rigid): 47.7%.
- No piece is wider than 65,535 rows on these blocks, so all in-piece offsets fit u16 (0 extra cap splits).
  Table at K = 3: 16-B records 43-139 KB per block (L2-resident on the i9's 256 KiB, not L1); 32-B records 86-278 KB.
- Lookups (word bytes) 440,271; literal bands 16,590 (handled without a lane); lane-steps 423,681; non-literal band
  ends per lane-step 0.0335, so P(some lane of 8 terminates in a group-step) = 0.238.

## Mechanism or bound (exact)
(in progress: kernels K-G, K-T16, V1-T for P8; K-R2 for R2; added-uop kernel for R1)

## Exactness
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation
python3 bal.py 45 97 122 170 249 333 383 388 > bal8.jsonl     # ~7 s
python3 agg_bal.py bal8.jsonl > bal8_agg.txt
```
