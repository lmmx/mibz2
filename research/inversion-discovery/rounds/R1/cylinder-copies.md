# R1 cylinder-copies: copy repeated k-visit outputs, resume by translation

Status: **FINAL, verdict STOP** (2026-12-24). Worker: inventor "cylinder-copies". Build-free (numpy on the captures,
one core-Lean lemma file). Pins: master 9792490c (read-only), captures/loader of BRIEF.md s5, census-tour map part
(its D-coordinate numbers are reproduced exactly here), prices from map/prices.md.

## Question

Psi_R = Open's retained first-return map on the m = 26,567,581 retained rows. For its k-step power, a **cylinder** is a
maximal interval of rows (in a chosen coordinate) with equal k-visit output on which Psi_R^k is a translation. The first
tour visit to a cylinder is chased; a later visit copies the representative's k-visit output and resumes at
(representative's end row + offset), one table lookup per k-step and no per-visit neighbour probing. Questions: in
which coordinate are cylinders few (D = R-rank order, I = queue/F order, mixed D->I = Open's band coordinates, Open's
link lines)? What fraction is copied at k-aligned steps (k = 2..8) and with adaptive k? Does the fully charged body
beat the chase + spelling it replaces (Links -> Output, par_fused budget 90.61 ms = replaced 98.66 - bar 8.05)?

## Mechanism (exact)

Notation (= census-tour, verified there): D-rank a of R; tour visit j at row x_j (x_0 = p, t_0 = 0), forward word
W(x_j) = T[t_j, t_{j+1}); links[a] = code(a)<<bits | next(a), next(a) = D-rank of Psi_R(a) (open-structure s1.6).
- **Twin bit** of the adjacent pair (a, a+1): twin1(a) := next(a+1) = next(a)+1 and W(a+1) = W(a). The decoder reads
  it off its own links: twin1_dec(a) := links[a+1] = links[a]+1 (same code, consecutive next; one sequential compare
  per row). It is a subset of the content twin (inline codes are fresh per sealed band); every D twin lies inside one
  maximal band (D-adjacent targets with one L byte are queue-adjacent), so the two differ on at most the 15,604
  non-literal sealed boundaries inside maximal bands (census-tour s2.3) = 0.06% of m: all counts below use content twins.
- **k-cylinder (D coordinates)**: a maximal D-interval all of whose adjacent pairs satisfy tw_k(a) := twin1(a) and
  tw_{k-1}(Psi_R(a)) (tw_0 = true). Horizon of a pair: h(a) = max{k : tw_k(a)} = the run length of twin flags along the
  tour from the time of a (Lean `tw_iff`). Rows y < x lie in one k-cylinder iff min h(y..x-1) >= k; cylinders nest.
- **Other coordinates measured**: I->I (queue order, Psi_I = qrank o Psi_R o qrank^-1); mixed D->I (first k-1 steps D
  twins, step k a band/G twin; k = 1 gives the maximal bands; resuming needs one Q access I -> D per copy); LL = D
  cylinders cut at the 16-entry 64-byte lines of the u32 link array (the extent of a piece computable from the line the
  chase already loaded); CLASS = equal k-visit output with no translation (any coordinate's cylinders refine it).
- **Fixed-k body** (per lane): at aligned steps j = 0, k, 2k, ... of its segment, read links[x] as usual; if x's
  k-cylinder has a record r = (rep row y, rep output position t_y, length L_k, rep end row e = Psi_R^k(y)), copy
  T[t_y, t_y+L_k) to the cursor and resume at e + (x - y); otherwise chase k steps (tracking the cylinder extent) and
  write the record for the cylinder. Tail (m mod k) chased normally.
- **Adaptive body** (best in family): at a decision point j the copy length is c(j) = max over earlier sources y
  (time j' < j) of min(min h(y..x), j - j') (source output complete, its end row x_{j'+c} already visited); copy if
  c >= theta, else chase k0 visits. Source sets: ANY (every earlier visit is a findable source: needs per-visit
  registration), SEG (same anchor segment: Open's 96 D-rank anchors, a lane walks one segment in tour order, so this
  is the lane-safe set; copies stop at the segment end), DEC (records only at decision points: one lookup per
  decision), DEC1SEG (one record slot per P_1 piece, lane-safe).
- **Architecture fact that prices the body**: Open's 12 lanes write u16 codes into pages and do not know tour time;
  spelling happens later (Track P finish / Track T behind the cursor). A copy in the chase therefore either copies
  codes (saves hops only) or emits a copy command resolved at spell time, which needs each source's output offset
  (charged: one sequential store per visit) and a source that precedes in tour time.

## Exactness

- **Law** (core Lean, `cylinder-copies/CylinderLaw.lean`, checked with Lean 4.37.1, no sorry, axioms propext /
  Classical.choice / Quot.sound only): for ANY map f : Nat -> Nat and word labelling w, `tw_iff` (tw_k(a) iff the first k
  images of a are twins), `pair_law` / `interval_law` (if every pair of [lo, lo+D] is unbroken for k steps then
  f^[s](lo+d) = f^[s](lo) + d for s <= k), `interval_words` (the k emitted words agree), `copy_exact` (rows lo+dx, lo+dy
  emit identical k words and f^[k](lo+dx) + dy = f^[k](lo+dy) + dx), `tw_mono` (cylinders nest). So a copy plus resume
  reproduces exactly what k chase steps produce; with TwoStepSelection `subsetTour_bwt` (the tour from p spells T),
  the output is T. Because the law holds for arbitrary f, it also holds on malformed input: the copy body emits what
  Open's chase would emit from the same links, so CRC/RLE1 failures are identical.
- **Data checks**: h from run lengths equals the direct composition tw_k for k <= 8 on all 233 blocks (assert in
  cyl2.py); c(j) monotone in k (0 violations, S12); h < m on every block (a pair co-travelling a whole cycle would make
  T periodic). D-coordinate P_k and aligned hits equal census-tour's all233.jsonl exactly (e.g. P_2 16,501,069; k=2
  hits 3,933,168 / 63,145,916 B). DI at k=1 = maximal bands 598,260 = census P_G.
- **Primary row**: the tour starts at p (offset 0), the aligned grid at j = 0; every row is visited once (single cycle),
  so a record is created at the first visit of its cylinder. **Periodic blocks** (T = u^c, c cycles): pairs on
  different cycles can co-travel forever; the body keeps Open's trace_cycle check and fallback (charged as Open's:
  zero here, all 233 blocks single-cycle). **RLE1 seams**: copies emit pre-RLE1 bytes and settle runs unchanged on the
  whole pre-RLE1 stream, so frames straddle copies freely; sources must be read from the pre-RLE1 T (retained up to the
  cursor), never from post-RLE1 output. **CRC**: unchanged in settle (no CRC-combine; for spans < ~200 B it would cost
  more than the 0.048 ns/B fold). **Lanes**: a record is committed only after its k-step completes (single-threaded
  interleaved lanes: program order); byte copies need the source earlier in tour time (SEG guarantees it).
- Counterexamples to the premise "cylinders are few": every coordinate at k >= 2 (table below); the class bound shows
  at k = 4 even output equality alone leaves 0.452 m classes.

## Counts

C233 = all 233 Open blocks (n 209,697,662, m 26,567,581); S12 = fit 47,120,194,85,5,41 / held-out
359,367,305,321,399,387 (census-tour sample; same ratios). Raw outputs in `rounds/R1/cylinder-copies/`.

**Cylinders / m by coordinate (C233, `all233.agg.txt`)**

| coordinate (domain -> range) | k=1 | k=2 | k=3 | k=4 | k=5 | k=6 | k=7 | k=8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| D -> D (R-rank) | 0.5403 | 0.6211 | 0.6557 | 0.6793 | 0.6975 | 0.7120 | 0.7232 | 0.7325 |
| I -> I (queue) | 0.5427 | 0.6218 | 0.6561 | 0.6796 | 0.6978 | 0.7122 | 0.7233 | 0.7326 |
| D -> I (mixed; k=1 = maximal bands) | **0.0225** | 0.5447 | 0.6227 | 0.6566 | 0.6800 | 0.6981 | 0.7125 | 0.7236 |
| LL (D cut at 16-entry link lines) | 0.5690 | 0.6670 | 0.7163 | 0.7522 | 0.7809 | 0.8044 | 0.8238 | 0.8403 |
| CLASS (equal output, no translation) | 0.0078 | 0.0435 | 0.1708 | 0.4519 | 0.5802 | 0.6269 | 0.6579 | 0.6811 |

Laws behind the table: P^{DI}_k >= P^{D}_{k-1} (a mixed k-cylinder is a D (k-1)-cylinder), so the mixed coordinate
buys exactly one step (0.5447 m >= 0.5403 m); any coordinate has >= CLASS_k cylinders. **Cylinders are few only at
k = 1 in mixed coordinates, i.e. Open's bands, already exploited.** For k >= 2 the intermediate queue reorder Q breaks
translation at about every thin run (census-tour s2.3), giving >= 0.54 m cylinders in every coordinate; from k = 4 the
output classes themselves (random identifiers) are >= 0.45 m.

**Copied fraction at k-aligned steps (C233; hits/aligned = copied visits/m; same-segment = lane-safe)**

| k | D visits | D bytes | D same-seg visits / bytes | DI visits / bytes | LL visits | CLASS visits / bytes | CLASS any-earlier |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 0.2961 | 0.3011 | 0.1404 / 0.1356 | 0.3568 / 0.3977 | 0.2410 | 0.9266 / 0.7962 | 0.9565 |
| 3 | 0.2270 | 0.1949 | 0.1039 / 0.0900 | 0.2502 / 0.2300 | 0.1570 | 0.6485 / 0.5463 | 0.8290 |
| 4 | 0.1778 | 0.1426 | 0.0769 / 0.0656 | 0.1907 / 0.1610 | 0.1040 | 0.3087 / 0.3431 | 0.5481 |
| 5 | 0.1458 | 0.1120 | 0.0622 / 0.0518 | 0.1543 / 0.1238 | 0.0729 | 0.2057 / 0.2260 | 0.4197 |
| 6 | 0.1238 | 0.0916 | 0.0516 / 0.0418 | 0.1297 / 0.1004 | 0.0534 | 0.1601 / 0.1584 | 0.3731 |
| 7 | 0.1054 | 0.0759 | 0.0434 / 0.0342 | 0.1097 / 0.0831 | 0.0394 | 0.1291 / 0.1187 | 0.3421 |
| 8 | 0.0927 | 0.0641 | 0.0378 / 0.0286 | 0.0960 / 0.0701 | 0.0306 | 0.1092 / 0.0942 | 0.3189 |

I -> I equals D within 0.001 in visits (bytes 0.245 at k=2). The translation requirement removes 2/3 of the
output-equal copies at k = 2 (0.296 vs 0.927) and 15% at k = 8; lane segments halve every copy count.

**Adaptive, exact and uncapped (C233, `all233_adapt.agg.txt`)**. Pair horizon h: 14,353,130 pairs h = 0; h > 0 log2
histogram [1] 2.15M, [2,4) 1.55M, [4,8) 1.41M, [8,16) 1.42M, [16,32) 2.01M, [32,64) 2.14M, [64,128) 0.62M, [128,256)
0.29M, [256,512) 0.25M, [512,1024) 0.22M, [1024,2048) 0.093M, [2048,4096) 0.050M, [4096,5799] 0.0037M (max 5,799 =
census-tour d=1 max run). The best source's c(j) has the same histogram (the visitor nearly always inherits the whole
horizon of a pair).

| greedy (theta, k0) | decisions/m | copies | copied visits/m | copied bytes/n | mean visits/copy |
|---|---:|---:|---:|---:|---:|
| ANY 2, 1 (decide at every chased visit) | 0.6224 | 918,090 | **0.4121** | **0.4894** | 11.93 |
| ANY 2, 4 | 0.1832 | 590,549 | 0.3561 | 0.3090 | 16.02 |
| ANY 2, 8 | 0.1004 | 394,641 | 0.3154 | 0.2561 | 21.23 |
| SEG 2, 1 (lane-safe) | 0.7993 | 491,521 | 0.2192 | 0.2277 | 11.85 |
| SEG 2, 4 | 0.2154 | 344,974 | 0.1903 | 0.1654 | 14.66 |
| DEC 2, 4 (decision-point records only) | 0.2063 | 339,012 | 0.2257 | 0.1961 | 17.69 |
| DECSEG 2, 4 | 0.2335 | 145,910 | 0.0879 | 0.0825 | 16.01 |
| DEC1SEG 2, 4 (one slot per P_1 piece) | 0.2335 | 144,399 | 0.0876 | 0.0821 | 16.11 |

Comparison with twins (#283, synth-operation-holes README): twins leave 0.712 of link reads (source earlier in the
text, 25.5% of bytes) or 0.760 (source stepped by the lanes, 21.2%); ANY leaves 0.622 link reads / 0.588 spellings
(48.9% of bytes; forward word, any member of the visitor's cylinder, time-ordered); SEG leaves 0.799 / 0.781 (22.8%),
i.e. the lane-safe adaptive parse is the twins' lane figure again. The ANY/twin gap is attributed to the twins'
one-byte-shifted word (census-tour s2.3: >= 2,125,289 extra breaks); not reconciled further. LF powers (#25): the D
counts P_k/m 0.540-0.733 (k = 1..8) are #25's "P_k/m 0.552-0.736 on Open's T" (the same object restricted to R);
first-visit laziness avoids building the power table but not its lookups.

## Charged budget

Hole Links -> Output, par_fused x1 ms on 233 blocks: replaced 98.66, bar 8.05, budget 90.61 (prices.md s2). A body
passes iff its net saving over Open's chase + spell_settle exceeds 8.05; charged = 98.66 - net. Prices (pf/10T ns,
prices.md): chase hop 1.433 and spelled row avoided 1.729 (s7, = holes.py copies()); word_copy_le64_avx2 1.02 per
copy, word_copy_le16 0.52, word_copy_chunk32_byte 0.017/B, branch_miss 3.65, wire_row 0.214 (one sequential per-row
pass or store), rand_hop_mlp_open_l2 1.33 (s4); cmp32_avx2 0.2815 per element (primitive catalogue, 1T only) as the
price of a line-local extent or twin-bitmap check; measured per-visit twin bookkeeping 2.699 ns (#283 screen: 71.7 ms
over m). Every line below is in `price_all.txt` (`price.py`).

**Fixed k.** Saved per hit: k x (1.433 + 1.729). Charged items: per hit the record read 1.433 (a dependent random
access on the critical path; OPTIMISTIC: the record table, e.g. 9.35M records x 16 B at k=2, is larger than links) +
memcpy 1.02 + 0.017/B; DI adds one Q access 1.433 per hit; code copies use 0.52 per copy and save hops only.
- Ceiling (only those per-hit items; FREE: construction, lookups, branches, extents, record writes, byte offsets):
  **14.32 ms** (II k=2; D k=2 14.15, k=3 13.44, k=4 11.53, k=8 6.80) with **time-ordered sources across lanes
  [conditional allowance C1, not available in Open's 96-segment chase]**; lane-safe same-segment: **6.79 ms < bar**
  (II/D k=2); hops-only code copies: **4.72 ms < bar** (D k=3). No fixed-k variant clears the bar without C1, even free.
- Lazy line-local design (spare bit 31 of the link word marks a recorded cylinder, so the lookup is fused: C2; extent
  from the loaded line at 0.2815 per chased first-visit step; record write 0.214 per first visit; mispredicts 3.65 x
  min(hits, misses) on the data-dependent copy/chase branch; byte-offset bookkeeping 0.214 x m = 5.69): best **-5.77**
  (II counts k=4; LL's own counts: best -9.36, lane-safe best -12.39 at k=4 -> charged 111.05 ms).
- Static cylinder ids by composition (twin pass 5.69 + (k-1) levels x m x 1.33 L2 gathers + a side-table lookup per
  aligned step 1.433): best -67.75 (k=2); the first composition level alone (35.3 ms) exceeds every ceiling.

**Adaptive.** Saved per copied visit 3.162; per copy record/log read 1.433 + memcpy 1.02 + 0.017/B.
- Ceiling: **30.63 ms** (ANY 2,1), 27.36 (ANY 2,4); lane-safe SEG 16.39; DEC 17.43; DEC1SEG 6.71.
- ANY/SEG need every visit registered as a source (log its row, overwrite its link word with the log position,
  accumulate its output offset). At optimistic prices (3 x 0.214 per chased visit, 0.2815 per decision probe and per
  copied-visit verification, mispredicts, twin bitmap 5.69): best **+4.50 ms** (ANY 2,4; +3.83 ANY 2,1) **< bar**,
  charged 94.16 ms > 90.61; with C1 and every other item at that floor, the room left for registration is 7.44 ms =
  **0.435 ns per chased visit** (0.372 at k0 = 1) against the measured 2.699 (#283), which gives -28.3 to -35.7 ms.
  Lane-safe SEG at these prices: room for registration **-3.48 ms even at zero registration cost** (cheapest
  conceivable accounting: +0.40 ms, see Sensitivity).
- DEC/DEC1SEG (one lookup per decision, no registration; rep extent profile 0.2815 per chased visit): best -10.00 ms.

| variant | count-based ceiling | best fully charged net | charged (98.66 - net) | vs budget 90.61 |
|---|---:|---:|---:|---|
| fixed k, time-ordered (C1) | 14.32 | -5.77 | 104.43 | fails |
| fixed k, lane-safe line-local (implementable) | 6.79 | -12.39 | 111.05 | fails |
| adaptive ANY (C1, optimistic registration) | 30.63 | +4.50 | 94.16 | fails (bar) |
| adaptive ANY, measured registration | 30.63 | -28.30 | 126.96 | fails |
| adaptive SEG / DEC1SEG (lane-safe) | 16.39 / 6.71 | -9.24 / -22.23 | 107.90 / 120.89 | fails |

Conditional allowances used (all labelled above): C1 time-ordered cross-lane sources (ceilings and ANY rows); C2 fused
lookups (spare bit 31, valid because Open's links keep bit 31 clear, TicketWire.packed_fields); record reads at the
chase-hop price; the 1T catalogue SIMD price used as a 10T price; branchless lanes left unpriced (mispredicts charged
instead). Sensitivity: the lane-safe fixed-k ceiling (6.79) is below the bar with every other charge at zero. The
lane-safe adaptive rows, under the cheapest conceivable accounting, are at the bar. That accounting takes twin bits from
the loaded line, so no bitmap pass is needed, and charges offsets as 4-byte stores at the 0.017 ns/B output
store floor of prices.md s0. SEG 2,4 then reaches 8.45 ms before registration, 0.40 ms over the bar, so registration
would have to cost below 0.019 ns per chased visit, under a tenth of one wire_row store (SEG 2,8: 0.012; SEG 2,1: room
-2.87).

## Verdict

**STOP** (count-based; robust to every optimistic price used). Cylinders are few only at k = 1 in Open's own band
coordinates. For k >= 2 every coordinate has >= 0.54 m cylinders, and from k = 4 output classes alone exceed 0.45 m.
Aligned copies cover 29.6% of visits at k = 2, falling to 9.3% at k = 8, and lane segments halve them. Even with free
construction, lookups and branches, the lane-safe fixed-k ceiling (6.79 ms) and the hops-only ceiling (4.72 ms) are
below the 8.05 ms bar. The adaptive parse is the in-family maximum: 918K translation-resumed copies covering 41.2% of
visits and 48.9% of bytes, with no phrase-end rank needed. It requires per-visit source registration (the twins' cost)
and time-ordered cross-lane sources. Under those two allowances its best optimistic net is +4.50 ms, still below the
bar. Its lane-safe form is negative before registration at the standard prices (room -3.48 ms). Under the cheapest
conceivable accounting it leaves 0.40 ms over the bar, which allows registration of under 0.02 ns per chased visit.

**Single most informative next step**: no build here. Fold the adaptive count into the phrase-end-ranks family as its
"no-rank" upper bound: translation resume supplies the phrase-end state for free, but only for co-travelling strands
(41.2% of visits, mean 11.9 visits / ~112 B per copy). The two obstructions it isolates are source discovery and
tour-time order across lanes; the second is the phrase-end-rank obstruction of BRIEF s4 in another form. Under C1,
source discovery must cost below 0.37-0.44 ns per chased visit at the standard prices, or 0.55-0.66 ns under the
cheapest accounting (`sens.txt`). The twins measured 2.70 ns for comparable bookkeeping. Without C1 the limit is 0.02 ns.
Reopen only on a lane scheme that gives sources in tour-time order, together with a VM-paired registration cost
inside that range.

## Replay

From /home/user/mibz2/research/inversion-discovery (numpy; outputs in `rounds/R1/cylinder-copies/`):
```
D=rounds/R1/cylinder-copies; IDS=$(python3 -c "import sys; sys.path.insert(0,'tools'); import blocks as B; print(','.join(map(str,B.ids())))")
python3 $D/cyl.py 47,120,194,85,5,41,359,367,305,321,399,387 $D/s12.jsonl && python3 $D/agg.py $D/s12.jsonl      # 9 s
python3 $D/cyl.py $IDS $D/all233.jsonl --noadapt && python3 $D/agg.py $D/all233.jsonl                            # 51 s
python3 $D/cyl2.py 47,120,194,85,5,41,359,367,305,321,399,387 $D/s12_adapt.jsonl && python3 $D/agg2.py $D/s12_adapt.jsonl  # 24 s
python3 $D/cyl2.py $IDS $D/all233_adapt.jsonl --slim && python3 $D/agg2.py $D/all233_adapt.jsonl                 # 4.4 min
python3 $D/price.py $D/all233.jsonl $D/all233_adapt.jsonl                                                       # price_all.txt
python3 $D/sens.py $D/all233_adapt.jsonl                                                                        # sens.txt
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 $D/CylinderLaw.lean                           # lean-check.txt: exit 0
```
(cyl.py/cyl2.py append to their output file: delete it first. The C233 adaptive run exceeds the 3-minute guideline;
S12 gives the same ratios within 0.01.)
