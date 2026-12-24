# R4 feasibility-envelope: the 10 GB/s envelope as a per-component price bound

Status: **FINAL (2026-12-24), build-free.** Verdict: **CONDITIONAL (scoped), with IMPOSSIBILITY sub-results.** Plain
traversal, Rauzy/BWT-derived grammars, Open's events on `direct`, every sub-hole that keeps either half of Open at
stage prices, and every decoder-realisable copy-constructor class are excluded at the cap. Two families remain open. Family 1
(Open's events) needs every stage at <= 1.141x its i9 10T floor on average; today the ratio is 1.809. Family 2 (a copy
parse acquired from runs alone) needs the acquisition at <= 85.07 ms all-in, which is 5.62 ns or 27.4 cycles per
maximal run, and no constructor for it is known. Scripts and raw outputs: `rounds/R4/feasibility-envelope/`.

## Question
The destination needs Runs->Output <= **119.16 ms x1 pf** (map/prices.md s0/s2, a 69.74 ms saving on 188.90). This
round asks four things for each design family (row-identifying with bands as in Open, copy/LZ, grammar, plain
traversal):
1. What is the minimal defensible Runs->Output once every proved lower bound and measured floor from R1-R3 and P9 is
   applied?
2. What per-event time, cycle or instruction budget would each remaining component need for 10 GB/s?
3. Which families are provably excluded (scoped IMPOSSIBILITY)?
4. Which component budgets have slack?

## Mechanism or bound (exact)

**The envelope bound.** A family Phi is a decoder class together with its necessary event classes e. Let
N_e(Phi) be a proved or measured lower bound on the count of e, and p_e the cheapest defensible price of one event.
Then:

    LB_F(Phi) = sum_e N_e(Phi) * p_e  <=  Runs->Output(Phi)
    LB_F(Phi) > 119.16                ==>  scoped IMPOSSIBILITY

For a family that is not excluded, there are two budgets for 10 GB/s:
- **Uniform realisation budget.** Each event gets B_e = p_e * rho, where rho = (119.16 - fixed) / (LB_F - fixed).
- **Single-component maximum.** One component may take B_e^max = p_e + (119.16 - LB_F) / N_e while every other
  component sits at its floor.

Cycles are given at the i9 10T clock of 4.881 GHz (i9-floors.json `ghz_10t`). Instruction budgets are given at issue
width 4 (an upper bound), and at the IPC P9 measured for a dependent step (~30 instructions in ~17 cycles, i.e. 1.76).

**Two pricing bases, kept apart.**
- **Basis F (floor).** Open's stages are priced at the i9 10T headroom floors (`research/cost-map/results/
  i9-floors.json` `headroom`; map/prices.md s3 floor column). New operations are priced at the cheapest cited
  primitive (prices.md s4/s5). No realisation factor is applied. Exclusions are drawn only on this basis.
- **Basis R (realised).** Open's stages are priced at their pf stage prices (s3; stale, they rank rather than size).
  New operations are priced at cited primitives. The **P9 realisation** is applied to every interval-walk event that an
  allowance priced at one MLP hop. P9 supports it in two forms:
  - (i) the campaign convention, 5-15x the allowance's hop: for the L2 MLP hop of 1.33 ns (10T, i9p:4961) that is
    6.65-19.95 ns;
  - (ii) a cycle-portable optimistic floor. The best bookkeeping-free dependent step measured takes ~17 cycles (7.9 ns
    at the VM's nominal 2.1 GHz; floor2), i.e. **>= 3.48 ns** at 4.881 GHz. The VM's core is wider than the i9's
    Skylake core, so this is optimistic for the i9.

**What the floors are.**
- The chase floor 0.9326 ns is memory-level: serial 5.60 ns/row over 6 effective LFB lanes at Open's miss rates
  (37.6% @32K, 15.0% @256K).
- pass1 (5.2 cyc), elimination (llvm-mca 13 + ~13 mispredict = 26 cyc), seal (28.9), arena (38), wiring (1.05) and
  spell_settle (5.78, which includes the settle-crc p5 floor of 14 cyc/64 B) are port/llvm-mca floors of the shipped
  instruction mix (i9-floors.json `basis` strings).
- **None is a theorem for every implementation.** A floor bounds a kernel that has Open's event shape. That is why
  Family 1 is defined by Open's events.

### The envelope (x1 ms, par_fused unless marked; `envelope.out`)

| family (scope) | event floor used | LB_F | best realised known | verdict at the 119.16 cap |
|---|---|---:|---:|---|
| **F0 any decoder** (D1, VLB) | writes + CRC n' = 209,691,304 B, reads 16.32M records | 13.85 (direct 55.19) | - | floor of every family; the CRC part has one escape (settle-algebra, <= 11.8 gross, dictionary words only) |
| **F1 row-identifying, bands as Open** (Open's events: 16.32M records, 0.755M strips, 2.67M steps, 0.828M bands, m = 26.57M visits) | i9 10T stage floors | **104.50** | 188.90 (Open) | **CONDITIONAL**: slack 14.66 at floors; needs realised/floor <= **1.1406** on average (now 1.809), i.e. 82.6% of all stage-to-floor headroom |
| F1 with another retained set (LIMIT sweep, adaptive R) | same floors, P4 / R3 counts | LIMIT 4: +7.83, LIMIT 2: +27.76 vs LIMIT 16 | oracle adaptive R -9.2 (P8 prices) | LIMIT 16 stays optimal at floors; no retained-set rule moves the envelope by more than about a bar |
| F1, any sub-hole keeping part of Open at stage prices | the remaining stages at floors | 48.10-87.11 | - | **IMPOSSIBILITY** for all five sub-holes (table C below) |
| F1 on direct | + first touch 41.34 | 145.84 | 271.57 | **IMPOSSIBILITY** (direct cap 90.72) |
| **F2 copy/LZ, full left-to-right parse from runs alone** (no Open stage kept) | consumer K_class (OPL): copies 19.43 + CRC; >= z_A = 6.0M rank acquisitions (C2) | **33.31** (one L1-priced access per rank), 38.3 with P6's identifier floor, 54.01 at an L3-priced access | none below the cap: every decoder-realisable constructor class (local-R tours, stepping, walks) is >= 127.86; block-tailored offset-rule oracles 102.7-114.8 without the arena law (undecided) | **CONDITIONAL**: acquisition <= **85.07 ms** = 14.61 ns/phrase = 14.18 ns per phrase-start rank = **5.62 ns (27.4 cyc) per run** = 0.406 ns/B |
| F2, copies in Open's frame (pass1..wire kept) | Open's construction + K_class | 82.19 + A (floors) | 124.32 + A (stage) | **IMPOSSIBILITY at stage prices even with a free oracle** (A_10 = -5.16; OPL -5.17); at floors A <= 36.97 |
| F2 on direct | K_class direct 77.15 | - | - | CONDITIONAL only at A <= 13.57 ms = 0.90 ns/run, below one L2 MLP hop per run |
| **F3 grammar (SLP/RLSLP)**, general | g >= z (Rytter 2003, z <= g; an RLSLP also yields a self-referential parse of <= g_rl phrases), 3.155 ns per rule visit (OPL row 12) | 56.3 at g = z | none | CONDITIONAL, contained in F2: g <= **26.96M** (4.63 z, 1.78 r) even with free acquisition; A <= 66.69 ms at g = z |
| F3, BWT-derived RLSLP (O(r log(n/r)) = 0.274 n = 57.46M rules) | the same consumer | 215.4 with free acquisition | - | **IMPOSSIBILITY** |
| F3, induction-derived (Rauzy-Veech-Zorich over psi's r pieces) | steps >= P0 - P_K = r - 1 (Cost.lean:350); one rule per loser (SG), so g >= r - 1 | 134.60 at the P9 17-cycle floor; 150.00 at l2_v6 4.50; 162.52 at the elimination floor | - | **IMPOSSIBILITY**: needs <= 2.46 ns (12.0 cyc) per step all-in |
| F3 on direct | g cap 4.30M < z = 5.82M | - | - | **IMPOSSIBILITY** (z <= g) |
| **F4 plain traversal** (>= 1 table-dependent random load per output byte) | n loads; every block's psi/LF table has >= 47,936 pieces: >= 187 KiB even at 4 B/piece (> 32 KiB L1), 374 KiB at the 8 B of a balanced move structure (> 256 KiB L2) | 230.3 at the L3 LFB limit (1T 10.32 ns / 10 lanes); 255.0 at the L2 MLP price; 139.7 even at the L1 MLP price | 168.2 (move directory M, 0.736 ns/B) | **IMPOSSIBILITY**: needs <= 0.502 ns (2.45 cyc) per step with free construction; the cheapest table fill alone (runs_fill) is 122.7 |

## Exactness

**Proved laws and bounds used.**
- **D1** (definitional): it charges the stores and the CRC on post-RLE1 bytes and the record reads.
- **A1**: an inline-only tour has V >= n/16 (Lean `visits_ge_of_cap`).
- **C1/C2** (Lean `acquisitions_ge_resumes` plus the greedy lemmas): a left-to-right copy decoder needs >= z_A
  rank acquisitions in the pure-copy regime.
- **Cost.lean:350**: a Rauzy induction step removes at most one piece, so steps >= P0 - P_K.
- **z <= g** for SLPs (Rytter 2003; z here is the self-referential parse, z <= z_noSR <= g), and z <= g_rl for
  run-length SLPs (Gagie, Navarro and Prezza, LATIN 2018). These are used only for the general-grammar LB and for
  F3 on direct. The RLSLP and induction exclusions do not need them.
- **settle laws**: `horner_eq_terms` and `red_sum` (SettleAlgebra.lean).
- **subsetTour_bwt**, as used by identifier-core.

The two family-independent "random-access" floors are **argued, not proved**, and are labelled where they are used:
- **P5**: one non-local rank acquisition per copied repeat.
- **P6**: at least one random access per identifier byte, because the cycle order of a random string is a random list.

**Measured, not proved.**
- Stage floors (i9f), primitive prices (i9p, H/M confidence), the stale pf stage prices and the P9 realisation.
- The measured psi induction counts (SG): right-end 1.812 r steps, the monodromy order 1.279 r, Zorich 1.56 steps
  per batch. These are not needed for the F3 exclusion: the proved r - 1 already excludes it.

**What "IMPOSSIBILITY (scoped)" means here.** LB_F > 119.16 holds with every event of the scoped class priced at the
cheapest applicable cited floor or primitive, the free allowances as labelled, and the proved count. Each exclusion
names its scope. It is not a word-RAM theorem. A kernel that changes the event shape is a different family, and it
needs its own count.

**Checks.**
- envelope.py reproduces the stage sum 188.90 (holes.json) and the Open-frame A_10 of -5.16 (OPL: -5.17).
- The per-class ledger (agg.out) re-adds to 104.49 (floor) and 188.88 (stage), and its needed cut to 69.73.

**Periodic blocks, primary row, RLE1, CRC.**
- **Periodic blocks:** the R1 Q1 contract (gcd reduction) costs ~0.001 ms and is in every family's constant term;
  none of the 233 blocks is periodic.
- **Primary row:** p is retained in every F1 set and starts every tour; copy decoders check origPtr before
  acquisition (OPL).
- **RLE1:** all counts are pre-RLE1 except D1, which uses n' (12,026 frames). This is immaterial to the envelope:
  it sits inside the 0.159 ms rle1/crc rows and the fused settle.
- **CRC:** D1's 10.09 ms is the only floor that is not strictly per byte. Settle-algebra W is exact (233/233) and
  can recover at most 11.8 ms gross, only on dictionary words. Its copy-decoder variant is a STOP (honest net
  <= 0.02 ms). So in F2/F3 the CRC floor stands.
- **Malformed input:** every family keeps Open's exits (BadOrigPtr, RunUnfinished, CRC mismatch). The envelope does
  not move them.

## Counts

**Fresh blocks (none used by P8, census S12, R1 visit-lower-bound, sadic, R3 post-p8, R3 adaptive, phrase-end-ranks,
literature or settle-algebra).** Fit: 9, 59, 106, 171. Held-out: 252, 309, 371, 407. Totals: n 7,200,000,
r 507,159, m 940,708 (3.54% of x1 m), z 197,238.

Command: `python3 counts.py 9 59 106 171 252 309 371 407 > counts.jsonl`; `python3 agg.py counts.jsonl > agg.out`
(~4 s in total).

**C1. Open's events (exactness of the counted shape).**
- On 8/8 blocks: r equals the manifest, the 127-cut record count equals the manifest, m equals the cost map and the
  p-split strips equal the cost map. Long visits equal long_spells except on block 371 (+10, the known census-tour
  discrepancy).
- Visit-class shares: identifier-literal 41.4%, other literal 39.9%, inline 12.2%, long 6.4%. C233 gives 43.2 /
  38.4 / 12.0 / 6.4, so the sample is representative.
- Thin-run records per visit by class: 0.730 / 0.343 / 0.317 / 0.526.

**C2. LZ77 (census-text `ct.lpf` + `ct.greedy`, the exact linear self-referential parse).**
- z per block equals census-text `lz_corpus` on 8/8 (e.g. 20,988 for block 9, 44,830 for block 171). n/z = 36.5.
- Length classes (<= 16 / 17-32 / 33-64 / > 64 B): 83.0 / 2.8 / 4.4 / 9.8%; the corpus has 82.3 / 3.2 / 4.2 / 10.0.
- My source-distance column uses the nearest-in-rank source (34 / 41 / 25%), not OPL's most recent occurrence
  (54 / 35 / 11%). It is not used. K_class stays OPL's exact 233-block value.
- **New decision count: 52.4% of all LZ77 phrases start inside identifier-streak bytes** (49.3-58.6% per block).
  - Those bytes are 5.41% of the text: 3.77 identifier bytes per such phrase, and 95.1% of these phrases are
    <= 16 B. In total 56.3% of phrases meet identifier bytes.
  - Only 24.0% of identifier bytes lie in phrases >= 8 B (census-tour S12: 21.5%).
  - x1 estimate (share x exact z): **~3.05M identifier phrases and ~2.77M other phrases**.
  - Consequence: in the copy family, half of the parse that must be acquired lies in random text. There a copy buys
    3.8 B per non-local rank, against Open's 1 B per visit. The acquisition must therefore list-rank the identifier
    core like a tour (P6) and find structure only in the other ~2.77M phrases.

**C3. Table sizes (manifest, all 233).**
- r per block is 47,936-179,972 and n per block >= 899,809.
- A psi/LF table is >= 187 KiB even at 4 B per piece, beyond the 32 KiB L1, on every block. At the 8 B a balanced
  move structure needs (destination row and destination piece) it is >= 374 KiB, beyond the i9's 256 KiB L2. A full
  4 B/row table is >= 3.4 MiB.
- The only sub-0.502 ns random-access price on the sheet, the catalogue's L1-hot 4-lane chase_k4 at 0.450 (s5), would
  need a <= 32 KiB table (it would give 108.2 ms). It is therefore inapplicable. Even the L1 MLP price excludes F4
  (139.7), and so does the applicable L2/L3 price (255 / 947).

**C4. Sub-results reused at their pinned counts.**
- n, r, records, m, strips, steps, bands, long: prices.md s1.
- z = 5,824,154: OPL.
- z_A = 6.00M: VLB.
- I = 11,467,407: census-tour 2.2.
- Thin runs 14,386,587: identifier-core.
- P8 steps 11,244,755: P9.
- cut-orbit-bands events 6,040,140: R2.

## Charged budget

### A. F1: per-stage envelope with Open's events (x1; `envelope.out`)

Price/floor sources: pf ns from s3; 10T floor from i9f (s3 floor column); plausible floor cycles from the i9f
`basis` strings.

| stage | count | pf ns -> ms | 10T floor ns -> ms | now / floor | uniform budget ns (cyc; uops @4 / @1.76) vs plausible-floor cyc | max if all others at floor ns (cyc) | keep at pf, rest at floors | cut needed (uniform) |
|---|---:|---|---|---:|---|---|---|---:|
| pass1 | 16,320,934 | 2.046 -> 33.39 | 1.0654 -> 17.39 | 1.92 | 1.215 (5.9; 24 / 10) vs 5.2 | 1.964 (9.6) | **NO** (120.50) | 13.56 |
| arena | 755,021 | 11.69 -> 8.83 | 7.785 -> 5.88 | 1.50 | 8.88 (43.3; 173 / 76) vs 38 | 27.2 (132.8) | yes (107.44) | 2.12 |
| elimination | 2,668,970 | 11.00 -> 29.36 | 5.327 -> 14.22 | 2.07 | 6.075 (29.7; 119 / 52) vs 26 | 10.82 (52.8) | **NO** (119.64) | 13.14 |
| seal | 827,858 | 11.68 -> 9.67 | 5.921 -> 4.90 | 1.97 | 6.753 (33.0; 132 / 58) vs 28.9 | 23.6 (115.4) | yes (109.26) | 4.08 |
| wiring | 26,567,581 | 0.338 -> 8.98 | 0.2151 -> 5.72 | 1.57 | 0.245 (1.2; 5 / 2) vs 1.05 | 0.767 (3.7) | yes (107.76) | 2.46 |
| chase | 26,567,581 | 1.433 -> 38.07 | 0.9326 -> 24.78 | 1.54 | 1.064 (5.2; 21 / 9) vs 4.55 | 1.485 (7.2) | yes (117.79) | 9.81 |
| spell_settle | 26,567,581 | 2.275 -> 60.44 | 1.1842 -> 31.46 | 1.92 | 1.351 (6.6; 26 / 12) vs 5.78 | 1.736 (8.5) | **NO** (133.48) | 24.56 |
| rle1/crc rows | | 0.159 | 0.159 | | | | | |
| **total** | | **188.90** | **104.50** | **1.809** | rho = **1.1406** | slack **14.66** | | **69.74** |

Whole-call scale:
- The cap is 7.870 ns = 38.4 cyc per maximal run (0.568 ns = 2.77 cyc per byte). D1 takes 4.5 of those cycles, which
  leaves 33.9 cyc/run for identification, construction and expansion. That is <= 135 uops at issue width 4, or ~60
  instructions at P9's IPC.
- Open spends 60.9 cyc/run, and 33.7 at floors.

### B. F1 by visit class (x1, `agg.out`)

Inputs:
- Class counts are exact C233. The thin-run record split comes from the 8 fresh blocks.
- Spell_settle follows the s3 count-weight split (0.4935 m + 0.2665 long + 0.24 B), and its floor scales by
  1.1842/2.275. That scaling is a labelled estimate.
- Construction is not split by class. R3 post-p8 places ~90% of the band-path steps in long bands.

| class | visits | floor ms (ns/visit) | stage ms (ns/visit) | budget @1.1406 | cut needed |
|---|---:|---:|---:|---:|---:|
| identifier literal | 11,467,407 | 29.33 (2.557) | 51.36 (4.479) | 33.45 | **17.91** |
| other literal | 10,205,506 | 22.14 (2.170) | 38.11 (3.734) | 25.26 | 12.85 |
| inline 2-16 B | 3,186,535 | 7.31 (2.295) | 12.66 (3.974) | 8.34 | 4.32 |
| long > 16 B | 1,708,133 | 18.49 (10.83) | 34.78 (20.36) | 21.09 | 13.69 |
| thick records + arena + elimination + seal | - | 27.06 | 51.81 | 30.86 | **20.95** |
| total | 26,567,581 | 104.49 | 188.88 | 119.16 | 69.73 |

The identifier class's own floor (IC: one L2 hop per byte, store, CRC, wire_row, pass1_thin_run) is 26.00 ms, which
is only 3.3 ms below Open's kernels at their floors (29.33). The class's realised excess is 22.0 ms, so a separate
identifier path is a constant-factor lever, as IC concluded.

### C. F1 sub-holes at the cap

Caps are from s2. In each row the kept part is at stage prices and the rest at floors.

| hole (kept at stage price) | cap | body at floors | result |
|---|---:|---:|---|
| ThinQ+Strips->Output (pass1 kept, 33.41 stale) | 85.76 | 87.11 | **excluded by 1.35** (on the bottom-up pass1 of 21.86 it would not be: R3) |
| ThinQ+Bands->Output (pass1..seal kept) | 37.91 | 62.11 | **excluded** |
| Links->Output (pass1..wire kept) | 28.92 | 56.40 | **excluded** (even D1 + chase floor = 38.6) |
| Runs->Tour (spell kept) | 58.58 | 72.88 | **excluded** |
| Runs->Links (chase + spell kept) | 20.51 | 48.10 | **excluded** |

With Open's events, 10 GB/s is a whole-Runs->Output problem:
- Construction and consumption must both move.
- Pass1, elimination and spell_settle each block the cap when left at their current prices, even with every other
  stage at its floor.
- The arena, seal, wiring and chase could each individually stay where they are.

### D. P9 realisation applied to the construction alternatives

| allowance (source) | as priced | realised floor (17 cyc, 3.48 ns) | P9 convention (5x) | against Open's arena + elimination + seal (stage 47.84 / floor 25.00) |
|---|---:|---:|---:|---|
| P8 forward band simulation (P8; 11.24M steps) | 16.9-21.1 (steps) | VM-paired B 1.35-1.8x Open | - | **above Open's realised**; the SIMD-gather form is CONDITIONAL, ceiling ~13 ms at 1.33 ns/step and ~0-8 ms at 2-3 ns (P9) |
| cut-orbit-bands Tier B (R2; A1 = 6,040,140 events at 1.33) | 33.86 | 46.85 | 66.0 | **at or above Open's stage price**; it cannot lower F1's construction envelope below Open's floors (Tier A at floors 23.77 against 25.00) |
| lazy claims (orbit-ruling-sets, c_t <= 0.28 ns per walked step) | <= 13.5 gross | - | - | not an interval-walk event (ALU inside the chase), so P9 does not apply; still unmeasured |

**F1's construction envelope is therefore Open's own: 25.00 ms at floors and 47.84 realised.**

### E. F2: the copy family's acquisition budget at the cap (x1)

- Consumer: K_class = 34.09 ms (OPL row 1: copies by length class at 10T, sources by distance, settle 14.66).
  Pessimistic consumer 70.00; direct 77.15.
- Acquisition budget A_10 = 119.16 - K:

| consumer | A_10 ms | per LZ77 phrase | per phrase-start rank | per maximal run | per byte |
|---|---:|---|---:|---|---:|
| optimistic | **85.07** | 14.61 ns (71.3 cyc; <= 285 / 125 uops) | 14.18 | **5.62 ns (27.4 cyc; <= 110 / 48 uops)** | 0.406 |
| pessimistic | 49.16 | 8.44 | 8.19 | 3.25 (15.8 cyc) | 0.234 |
| direct | 13.57 | 2.33 | 2.26 | 0.90 (4.4 cyc) | 0.065 |

**Realised interval-walk events the acquisition may spend (P9)**, at the optimistic consumer:
- **<= 1.61 per run** (4.19 per phrase) at the 17-cycle floor;
- <= 0.85 per run at 5x;
- <= 0.28 per run (0.73 per phrase) at 15x.

The pessimistic consumer reduces these limits to 0.58x.

**Every known constructor class at the cap.**
- Navigation is at floors (VLB table), plus K_class, plus a tour front of pass1_thin_run 0.86 x 14.39M thin runs
  = 12.37 ms. The front is i9p:5167 per thin run, a lower bound for any tour that needs LF ranks of its retained rows.
- Results:
  - tour of a per-run local R ⊇ S_A: 173.6. Excluded.
  - per-run local R ⊇ S_B: 140.3. Excluded.
  - stepping with bookkeeping: 147.4 (S_A) / 138.6 (S_B). Excluded.
  - **bookkeeping-free stepping (free sources): 134.5 (S_A) / 127.9 (S_B). Excluded.** The R1 check had left S_B
    UNDECIDED at the bar. At the cap it is excluded by 8.7 ms.
- **Floor-priced variant, so that exclusions do not rest on the consumer's price.** The consumer is set to copies 19.43
  + CRC floor 10.09 + reads = 29.71, and the front to the pass1 hard floor of 3.97 cyc/run = 11.70.
  - Every class above stays excluded. The margins are 50.1 (S_A tour), 16.8 (S_B tour), 23.2 / 14.4 (stepping with
    bookkeeping), 10.3 (S_A free sources) and **3.7 (S_B free sources)**.
  - The S_B margin is thin, and it already assumes free sources. The R(L) tour's own band construction (B2: >= k(R)
    components at the seal floor) is also uncharged, so the bound is conservative. The copy-loop primitives
    (word_copy_le16, long visit) are the cheapest on the sheet; no floor below them is cited.
  - Offset-rule oracle classes a0 / a1 (block-tailored, not decoders) are excluded under the arena law (143.8 /
    136.1; floor-priced 138.7 / 131.0). Without it they are not excluded (114.8 / 104.9; a1 without bookkeeping
    102.7; floor-priced 97.6-109.7), so they remain UNDECIDED.
  - Walks: excluded by F4. This covers every published RLBWT->LZ77 route, which is Theta(n) LF/Phi steps.
  - Kempa fixed-power sampling: needs <= 1.90 ns per probe (kempa-lz). Excluded at measured probe prices.

**The open window at the cap, stated exactly.** A constructor that is neither a local-R tour, nor a walk, nor fixed-power
sampling must deliver the left-to-right parse at <= 85.07 ms all-in, i.e. <= 5.62 ns per maximal run. About
3.05M of its phrases lie in random identifiers, where P6 forces about one random access per identifier byte
(11.47M x 1.15 = 13.2 ms at the L2 MLP price). That leaves <= ~72 ms for the ~2.77M structured phrases, i.e. <= 26 ns
per structured phrase.

### F. F3 and F4 budgets
- **Grammar.**
  - The cap allows g <= 26.96M even with free acquisition.
  - At g = z the acquisition may cost 66.69 ms (11.45 ns per rule, 4.40 ns/run); at g = 2z, 48.32 ms.
  - Induction-derived grammars need <= 2.46 ns (12.0 cyc, <= 48 / 21 uops) per Rauzy step including its rule.
    Measured kernels: elimination V3 at 36.4 cyc; the llvm-mca floor is 26 cyc. Even the V6 kernel's mispredict-free
    llvm-mca RThroughput (13 cyc = 2.66 ns) is above the budget, and that kernel's arena is L2-sized, while psi's is
    not.
- **Plain traversal.**
  - With free construction, <= 0.502 ns (2.45 cyc, <= 10 / 4 uops) per step.
  - The cheapest applicable random-load price is the L3 MLP hop at 4.45 (10T), because the tables exceed L2 on every
    block. Even the physical LFB limit at 1T (1.03 ns) is 2.1x over.

### G. Where the slack is
- **Realised basis: no component has slack.**
  - Every stage is above its uniform budget (cuts in table A).
  - The sum of every surviving CONDITIONAL lever's upper end is ~55.3 ms, and these levers overlap. The sum is settle W
    at 8.9 (atlas net), P8-SIMD <= 13, lazy claims <= 13.5, adaptive R <= 9.2 (oracle, at P8 prices) and D0 pack8
    <= 10.6 (stale split). It is below the 69.74 needed.
- **Floor basis: 14.66 ms of slack in F1.**
  - It is concentrated nowhere: it is the residue of all seven stages at 1.14x their floors.
  - In F2 the slack is large: 85.07 ms for an acquisition that has no constructor. Even the proved-count LB_F of
    33.31 leaves 85.85 ms of slack.
- **Stale-price caveat.** R3 pass1-without-arena prices the shipped Pass 1 bottom-up at 21.86 ms, against the stale
  33.41.
  - If that holds, the needed cut becomes ~58.2 ms and pass1 stops being a blocking stage.
  - Elimination, chase and spelling are also stale, in unknown directions.

## Verdict

**CONDITIONAL (scoped), with these IMPOSSIBILITY sub-results at the 119.16 ms pf cap.** Each uses proved counts and the
cheapest applicable floors, and the free allowances are labelled.
1. **Plain traversal**, meaning at least one table-dependent random load per output byte. It needs <= 0.502 ns per
   step with free construction, and every psi/LF table exceeds L2 on all 233 blocks. This covers every published
   RLBWT->LZ77 conversion.
2. **Grammars derived by induction over psi.** By Cost.lean and one rule per loser, g >= steps >= r - 1, which needs
   <= 2.46 ns per step against >= 3.48 ns realised. **BWT-derived RLSLPs** (0.274 n rules) are excluded even with
   free acquisition. **Every grammar on direct** is excluded, because the cap allows g <= 4.30M < z.
3. **Open's event shape on direct** (145.84 at floors against 90.72), and **every sub-hole that keeps pass1..seal,
   pass1..wire, pass1, spell or chase+spell at stage prices**. So 10 GB/s needs pass1, elimination and spell_settle
   all to improve; the pass1 part rests on the stale price.
4. **Copies in Open's frame at stage prices**, even with a free oracle (A_10 = -5.16). **Every decoder-realisable
   copy-constructor class** is also excluded: per-run local tours, stepping with or without bookkeeping, walks and
   fixed-power sampling. That includes bookkeeping-free S_B stepping, which was undecided at the bar. Its margin is
   8.7 ms at cited prices and 3.7 ms with a floor-priced consumer and front, so it is the weakest exclusion here.
   Block-tailored offset-rule oracles remain undecided without the arena law.

**Not excluded, with exact conditions:**
- **F1, Open's events.** The whole Runs->Output must run at <= 1.1406x the i9 10T floors on the floor-weighted
  average (today 1.809), which is 82.6% of all headroom. In cycles: pass1 <= 5.9 cyc/record, elimination <= 29.7 cyc/step, chase <= 5.2 cyc/visit,
  spell_settle <= 6.6 cyc/visit, seal <= 33.0, arena <= 43.3, wiring <= 1.2. This is a constant-factor programme. No
  structural lever in R1-R3/P9 is worth more than ~13.5 ms realised (lazy claims, conditional).
- **F2, a copy parse acquired from runs alone.** Acquisition <= 85.07 ms all-in, i.e. <= 5.62 ns (27.4 cycles) per
  maximal run.
  - At the P9 realisation that is <= 1.61, 0.85 or 0.28 interval-walk events per run (17-cycle floor, 5x, 15x).
  - About half its phrases (3.05M) lie in random identifiers, where the acquisition must act like a tour.
  - No constructor exists. Offset-rule oracle classes stay undecided without the arena law.
- **F3, a general grammar not derived by induction.** It is contained in F2, with g <= 26.96M.

## Replay
```sh
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/feasibility-envelope
python3 envelope.py > envelope.out          # all family bounds, budgets, sub-holes (arithmetic, < 1 s; writes envelope.json)
python3 counts.py 9 59 106 171 252 309 371 407 > counts.jsonl   # fresh-block counts C1/C2 (~4 s; oracles for counting only)
python3 agg.py counts.jsonl > agg.out       # totals, LZ77 identifier share, F1 per-class ledger
```
Inputs:
- shared captures via `tools/blocks.py`;
- `map/census-text/ct.py` (LPF, greedy);
- `research/cost-map/results/{block-costs.tsv,i9-floors.json}`;
- prices as cited (map/prices.md s0-s6, holes-output.txt);
- round sources: R1 visit-lower-bound (+check), oracle-price-list, sadic-grammar, kempa-lz, orbit-ruling-sets;
  R2 identifier-core, settle-algebra, cut-orbit-bands; R3 post-p8-residual, pass1-without-arena,
  adaptive-retained-set; principal P4-P9.

Pins: master 9792490c, cost map 0.5.35, corpus SHA-256 82f65ace...
