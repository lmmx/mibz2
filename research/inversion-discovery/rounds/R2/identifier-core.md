# R2 identifier-core: a separate exact path for the identifier core (43% of visits)

Status: SKELETON (R2 inventor "identifier-core"), started 2026-12-24. Build-free.

## Question

census-tour 2.2: 43.2% of Open's visits (11.47M) are 1-byte visits inside random identifiers (SHA-1
"hash", statement GUIDs), 5.5% of bytes, 65.7% of their rows in width-1 L runs. Open charges each such
visit pass1 + wiring + chase + spelling (~5 ns). Changed premise vs BRIEF s4 / R1: split the retained set
by a CONTEXT CLASS decided locally in Pass 1 (byte and F-bucket in the identifier alphabet, width-1 runs),
give that class a compact representation (L2-resident link table, literal bytes fused into the chase
output, entry/exit stitching to Open's tour), keep Open for the rest.

Deliverables: an exact local class rule; on captured blocks: coverage of identifier visits, false
inclusions, entries/exits (stitch events) per block, class table size vs 256 KiB L2, fraction of class
steps whose successor stays in class; priced body (floor and measured prices) against ThinQ+Bands->Output
99.60 and Links->Output 90.61 (pf), incl. class test, stitching and CRC; ceiling at zero cost for the
rest.

## Plan
1. Define candidate local class rules computable from (L runs, F buckets) only.
2. Measure on the 12 map blocks (fit 47,120,194,85,5,41; held 359,367,305,321,399,387).
3. Cost-bound first: what Open charges the class today (par_fused prices) vs floor for a class path.
4. Verdict.

## Mechanism (exact)
(pending)

## Exactness
(pending)

## Counts

### C1. Class census, whole corpus (233 blocks, `census.py all out_all233.jsonl; agg.py out_all233.jsonl`, 37 s)
n 209,697,662; m 26,567,581; literal visits 21,672,913 (0.816 m); **I** (census-tour reference: literal visits in
maximal literal streaks >= 32, tour order) = **11,467,407 = 0.4316 m** (reproduces census-tour 2.2 exactly).
A_id = [0-9a-fA-F$-]; rules exclude p. "stretch" = maximal run of consecutive K visits in tour order (cyclic);
entries = exits = stretches; succ-in-K = 1 - stretches/K.

| rule (decided at) | K | K/m | cov of I | K \ I | stretches | /block | mean stretch | succ in K | K in str>=32 | non-literal K | K table @4 B KiB mean/max | blocks > 256 KiB @4 B / @3 B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| lit (seal) | 21,672,885 | 0.816 | 1.000 | 10,205,483 | 2,459,410 | 10,555 | 8.81 | 0.887 | 0.529 | 0 | 363/751 | 229/79 |
| litA_id (seal) | 18,633,050 | 0.701 | 0.982 | 7,368,427 | 2,594,099 | 11,133 | 7.18 | 0.861 | 0.598 | 0 | 312/682 | 206/48 |
| litAA_id (seal + L byte) | 17,114,918 | 0.644 | 0.971 | 5,974,987 | 1,896,306 | 8,139 | 9.03 | 0.889 | 0.646 | 0 | 287/650 | 112/40 |
| **p1AA_id (Pass 1)** | **17,409,699** | 0.655 | **0.971** | 6,269,768 | **1,812,226** | **7,778** | **9.61** | **0.896** | 0.759 | 294,781 | **292/650** | **141/42** |
| p1AA1_id (Pass 1, w = 1) | 8,801,880 | 0.331 | 0.661 | 1,218,157 | 1,803,356 | 7,740 | 4.88 | 0.795 | 0.012 | 34,875 | 148/559 | 16/1 |
| p1AA_hex (Pass 1) | 15,028,162 | 0.566 | 0.781 | 6,069,234 | 2,932,133 | 12,584 | 5.13 | 0.805 | 0.298 | 265,626 | 252/576 | 58/31 |
| p1AA_lhex (Pass 1) | 11,670,164 | 0.439 | 0.496 | 5,977,551 | 2,949,893 | 12,660 | 3.96 | 0.747 | 0.384 | 252,704 | 196/457 | 34/10 |

Readings: (1) the best Pass-1-local rule (thin run, F byte and L byte both in A_id) covers 97.1% of I but is
1.52x larger than I (36% of K lies outside long identifier streaks: dates, Q-numbers, coordinates, short ids);
(2) the identifier core is NOT a closed sub-walk: 1.81M stitch pairs (7,778 per block), mean stretch 9.6
visits, 10.4% of K steps leave the class; restricting to width-1 runs (the "65.7%" population) halves K but
shatters stretches to 4.9 visits; dropping $ and - (pure hex) shatters GUIDs at every dash (5.1 visits);
(3) the K link table is **not** L2-sized: 292 KiB mean at 4 B/entry, 141/233 blocks over 256 KiB (42 at 3 B),
and it shares L2 with the rest of the tour.

### C2. Does a separate K table make the chase cheaper? (`cachesim.py`, `cacheagg.py`; calibrated cache model)
Model: one link load per visit in Open's lane order (96 anchors at D-ranks root + i*m//96, 12 round-robin lanes
taking segments in anchor order), fully associative LRU 32 KiB / 256 KiB / 1 MiB on 64 B lines (the projector's
own machine, research/distillate/README.md step 2). Conversion to the cost map's per-row decomposition
ns/row = (1-a32) 0.67 + (a32-a256) 1.33 + a256 4.45 (rand_hop_mlp_open_l1/l2/l3 10T, prices.md s4 i9p:4954-4968)
with a = load misses / (line accesses per row from footprint-233.tsv, 2.316 C233; the code store into the dead
link slot and the lane stack hit L1). **Calibration, Open layout, 233 blocks: access miss 0.380 / 0.142 vs the
projector's 0.376 / 0.150 (= cost-map chase_miss32/256, i9f:56-57); 1.364 vs 1.386 ns/hop vs chase stage 1.390.**

| layout (C233, rule p1AA_id) | K hop ns | non-K hop ns | all visits ns | delta vs Open, x1 ms |
|---|---:|---:|---:|---:|
| open: one D-indexed table, 4 B | 1.379 | 1.334 | 1.364 | 0 |
| split4: dense K table + dense non-K table, 4 B each | 1.378 | 1.334 | 1.362 | **-0.03** |
| split3: K entries 3 B (18-bit next + tag + 5-bit byte) | 1.208 | 1.278 | 1.232 | -3.49 |
| open3 control (S12): every link 3 B, NO class | 1.220 | 1.200 | 1.213 | -4.67 (S12 scaled) |

K visits cost only 3% more than other visits in Open's chase (1.379 vs 1.334 ns): identifiers are not the
chase's expensive part (everything is random at this table size). A separate table at equal entry width is
worth -0.03 ms. All of split3's gain is entry width: narrowing every link with no class (open3) gains more
(-0.176 vs -0.116 ns/visit, S12). Narrow-link encodings are an existing STOP (stops-ledger J: DE:277, DE:186,
rebuild +0.37-0.82 ns/hop against <= 0.18 ns/hop here). The broader class `lit` (all literal rows): split4
+0.0005 ns/visit (S12).

### C3. Two-phase contracted variant D2 (`cachesim2.py`, `cacheagg2.py`; same calibrated machine)
D2 (changed premise, below in Mechanism): phase 1 walks every K stretch from its entry in a dense K table,
writing bytes to a stretch buffer and patching the entry's non-K predecessor z with (stretch id, exit
successor y); phase 2 chases only the non-K rows on the contracted links. Hop count is unchanged (m); only
order and table size change. C233, K = p1AA_id, 12 lanes, cache carried from phase 1 into phase 2:

| stretch order in phase 1 | K entry | K hop ns | patch ns | non-K hop ns | hop work ms (Open model 36.23) | delta x1 ms |
|---|---:|---:|---:|---:|---:|---:|
| I order of entry x (= wiring discovery order, honest) | 4 B | 0.983 | 0.821 | 0.943 | 27.24 | **-8.99** |
| I order of entry x | 3 B | 0.907 | 0.815 | 0.939 | 25.86 | -10.37 |
| D order of z (needs a sort) | 4 B | 0.955 | 0.805 | 0.938 | 26.68 | -9.55 |
| S12 controls, 4 B: random order / tour order | | 1.323 / 1.122 | | 0.964 | | -2.45 / -6.57 (S12-scaled) |

Mechanism of the gain (both parts measured separately): (i) the non-K table is 154 KiB mean (19/233 blocks
over 256 KiB), so phase-2 hops are L2 hits (0.94 ns vs Open's modelled 1.364); (ii) phase-1 lanes walk
stretches whose entries are queue-adjacent; those strands co-travel (census-tour 2.8: twins) and share
lines, so K hops cost 0.98 ns although the K table (292 KiB mean) exceeds L2. In random order the K hops
cost 1.32 ns: table size alone is worth little. The model's Open chase is 1.364 ns vs the pf stage 1.433,
so x1 deltas here are scaled conservatively (no pf uplift applied).

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
