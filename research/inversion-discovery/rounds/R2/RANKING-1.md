# R2 RANKING-1: independent ranker (optimistic-rigorous) across R1 and R2

Status: **FINAL** (2026-12-24 ~18:00Z). Build-free: arithmetic only (`RANKING-1/arith.py` -> `RANKING-1/arith.out`);
no capture reads, no builds, no git writes. RANKING-2 was not read (independence). Inputs: BRIEF, map/*,
principal/notes.md P1-P10, every R1 and R2 candidate and check (R1 group-motion-lcp check is still at checkpoint 1).
R3/R4 files and P9-P10 are used only where they bear on an R1/R2 item, and are cited as such.

## Question
Rank every R1 and R2 mechanism by plausible whole-call saving net of paid construction (x1 ms, par_fused pf unless
stated). Credit proved exactness on measured counts even at thin margins; refuse every free oracle. Choose at most
two for the native lane; state the closed routes with their decisive bounds, the untested premises and next-wave seeds.

## Conventions
- Saving = replaced stage-price span minus the charged body (prices.md s2/s3; bar 8.05 pf / 10.58 direct; 10 GB/s
  needs 69.74 ms pf). "Plausible" = my central value after the check's corrections; the range is in brackets.
- Oracle allowances (free parse, oracle selection, free sources, free bands) are refused: such items score 0 until
  the oracle's work is priced.
- VM evidence (P9, P9.3, P10, C6, C.10) only rejects or bounds a risk; it never sizes a saving.
- The per-literal-visit spell price has three readings: the stale split 1.121 ns (prices.md s3, "ranks ideas, does
  not size a saving"), word_copy_le16 0.48/0.52 (i9p:4975), and the C6 VM band 0.466-0.667 (reject-only). Every row
  that depends on it says so; one i9 measurement decides all of them (U3).

## Ranking (both rounds)

| # | slug (round) | verdict after check | plausible saving x1 [range] | paid construction x1 | uncertainty | reason |
|---|---|---|---:|---:|---|---|
| 1 | cut-orbit-bands (R2) | CONDITIONAL, thinner | **9.2** [-3 .. 14.0; +2.4 with Pass-1 emission] | 38.6 (32.8-42.7) | high: event IPC, band emission | Exact (proof, 838,662 exhaustive cases, 233/233); counts exact. Central = check C4 (13-cycle event body): 38.59 vs pf 39.79, margin 1.20. Fails at elim_step_l2 per event (41.2-42.7), at P9.3's realised 2.85 ns per compressed event (43.0), or if band handling realises like P10's prb (25-40 ns/band VM against 4.2 ns charged). Never beats Open's floors (25.01). |
| 2 | streaming-induction (R2), offline-fused member | route STOP; fused member open at ~1.07x bar | **6.0** [3.8 .. 8.6] | 2.3 node creation (0.26-5.1) | medium-high: one unmeasured per-strip price | Exactness is Open's own (same arena, same elimination). Saving = arena 8.82 + strips_raw 0.05 - fused node creation; the bar needs creation <= 0.827 ms = 1.095 ns = 5.35 cyc/strip. Implicit-link store floor 1.7 cyc gives 8.61; R3 pass1-without-arena M3's derived F-piece emission (12 uops + 28 B/strip, 0.73 ms) suggests ~8.1; the candidate's CONDITIONAL 33 cyc gives 3.77. Implicit initial links change the elimination's link reads (unpriced). Online members STOP (<= 7.09 at the hard floor). |
| 3 | literal-streaks (R1) | STOP, parked by price | **4.8** [1.0 .. 11.3] | 7.2 (4.0 CA4 .. 10.36 cited) | high: two prices | Exact (SkipWalk.lean, 233/233 replays); 5,980,130 removed visits measured. Credit per removed row = chase 1.433 + spell share: 2.554 ns at the stale split, 1.90-2.10 in the VM band. Net +4.91 cited / +11.27 CA4 (stale); +1.0..+2.2 cited / +7.4..+8.6 CA4 (VM band). Construction allowed: 7.22 (stale), 3.3-4.5 (VM band). |
| 4 | identifier-core D2 rA_id (R2) | STOP, price-conditional | **3.0** [0 .. 10.1] | body 92.24 opt / 108.25 meas (Links->Output, replaced 98.66) | very high: model-only positive term | Laws proved (subsetTour_bwt, first returns). The whole positive term is -8.98 ms of hop work from a fully associative LRU model (A1); hardware relatives lost 1.289-1.384x; without it D2 loses. Opt saving 6.16 / 8.05 / 10.08 at 0.466 / 0.563 / 0.667 ns per literal visit; meas (branch-free) 1.1-5.1 across the VM band, break-even 0.82 above it. |
| 5 | orbit-ruling-sets lazy claims (R1) | CONDITIONAL complement | **3.0** [<0 .. 13.5] | c_t x 19.6M walked steps (unmeasured) | high | 13.46 at c_t = 0 (hot scratch); bar at c_t 0.276, zero at 0.687 ns per walked step (two counters + ruler-bit test + claim branch inside the 12-lane chase). DE:283's probe screen (11x over) is heavier work, so it does not settle c_t; orphan rate uncounted; counts scaled from 13 blocks. |
| 6 | identifier-core D0 pack8 (R2) | sub-variant | **1.6** [0 .. 3.7] | n/a | medium | Class-free. 0.84 / 0.28 at le16, <= 3.7 at the VM-band top; it clears 8.05 only at >= 0.953 (opt) / 0.972 (meas) ns per literal visit, above the VM band, so that evidence rejects it. |
| 7 | settle-algebra (R2) | STOP (check replaced CONDITIONAL) | **0** [0 .. 7.1] | 7.03 pf / 7.29 atlas added | low (closed) | Exact (Lean laws, 233/233 CRC, adversarial suites; scope LAM >= 15). Corrected net 3.43 pf / 7.08 atlas / 4.69 direct; break-even 0.1019 ns/B above every row; C.10's in-situ marker cost (8.4-16.4 ns/visit against 0.76 charged) rejects. |
| 8 | lyndon-cycle-splitting C-thin (R1) | OPEN-CONDITIONAL with oracle selection | **0** (oracle refused) [~11-12 with oracle; 3-5 without spelling credit] | predictor unpriced (<= ~4 ns/thin run allowed) | high | Selection (~1% of thin groups) is an oracle; R4 lyndon-thin-predictor is testing a run-only predictor. Its 3.38 ns visit credit also uses the stale spell share (U3). |
| 9 | group-motion-lcp V5-D (R1) | CONDITIONAL direct-only under a free parse; check running | **0** (oracle refused) [direct <= 12.39; pf <= 8.02 < 8.05 even free] | parse <= 1.81-2.14 ms (49-83 ns/group) | high | The direct margin is exactly the parse allowance; the check's design items D2 (band-boundary splits inside rigid pieces), D3 and D5 (twin bookkeeping measured 3.213x the chase) are uncharged. |
| 10 | compressed-permutation-ops (R1) | IMPOSSIBILITY + STOP | **0** (pf -6.28; direct 5.86 < 10.58) | | low | T1/T2/L1. |
| 11 | cylinder-copies (R1) | STOP | **0** [lane-safe ceiling 6.79] | | low | Adaptive form room -0.21 to -4.08. |
| 12 | cut-orbit-copy-lengths (R1) | STOP | **0** [floor cell 6.12; nominal -44] | | low | |
| 13 | lex-phrase-starts (R2) | IMPOSSIBILITY (scoped, under A-IND) | **0** | 63.40 (route I at floors; tour bands at the seal floor only) | low on pf; A-IND open | Reduces the R1 window to the toehold, with a price. Route I is excluded on pf by 5.1-5.7, and its tour's first-return construction is uncharged (arena law >= +20.93). |
| 14 | phrase-end-ranks (R1) | IMPOSSIBILITY, scoped | **0** | | low | Reduction: given the chase, (S, Len) <= 20.0 pf / 40.7 direct. |
| 15 | visit-lower-bound (R1) | IMPOSSIBILITY, scoped (a bound) | **0** | | n/a | Supplies floors: decoder >= 13.85 pf / 55.19 direct; inline-only tours >= 0.493 m visits. |
| 16 | oracle-price-list (R1) | CONDITIONAL price list | **0** | allowance A_10 72.0 (check) / 85.07 (R4 F2) | n/a | A target, not a mechanism. |
| 17 | kempa-lz (R1) | STOP | **0** | | low | Best admissible 236.6 pf. |
| 18 | sadic-grammar (R1) | STOP | **0** | | low | |
| 19 | periodicity-cyclic (R1) | Q1 VIABLE contract; Q2 STOP | **0** (contract ~0.001 ms) | | none | Adopt Q1 in every mechanism; Q2 <= 0.975 ms. |

**Composition.** The savings are not additive. Rows 3-6 and 8-9 draw on the same visit pool, and rows 1 and 2 both
claim the arena (the Pass-1 credit counts once). Best composed plausible value: tower 9.2 (+2.4 Pass-1) + literal-streaks
4.8 + lazy claims 3.0, about 19 ms x1, 27% of the 69.74 ms needed. Increment of the tower over "Open + fused arena":
about 11.6 - 6.0 = 5.6 ms.

## Native lane (at most 2)

**Slot A, first: `streaming-induction` (fused arena constructor = Pass-1 arrival-order emission).**
- Harness. Pass 1's thick-strip handler writes the arena's initial lists: D-items in row order (strips_raw) and image
  items into per-byte regions based on counts known before Pass 1 (capacity floor(count_c/17)+1, R3 M3). Initial
  links stay implicit. Open's right-end elimination and seal are unchanged.
- Exactness. Arena node lists and sealed bands equal Open's per block, 233/233 (`lane check`).
- Measure. Per-strip increment over shipped Pass 1, including any slowdown of elimination from implicit links.
  - i9 acceptance: <= 1.095 ns = 5.35 cyc/strip.
  - VM reject (proportional-transfer assumption, labelled): increment > 9.3% of the VM arena stage per strip
    (construct 22.29 ms / 755,021 = 29.5 ns, so 2.75 ns/strip).
- It decides three things:
  - the fused member itself (bar +-0.5);
  - the Pass-1 credit for the tower (2.4-2.6 ms) and for R3 FT;
  - P9.3's own trigger for P8-SIMD ("pieces come free from Pass 1": P8's 5.88 ms table would fall to <= 0.73).
- Why it earns the lane: small, exact by construction, and one number settles three CONDITIONALs.

**Slot B, gated: `cut-orbit-bands` (tower A/B in harness/src/bin/lane.rs).**
- Gates. Build only if all three hold:
  - Slot A gives <= ~1.1 ns/strip;
  - R4 simd-realisation's AVX2 price for a root/search event is <= 7.3 ns all-in;
  - ONE same-hole interval tower has been chosen. R3 forward-band-sim FT has 3.37M events, break-even 6.80 ns/event
    and margin 2.15; it shares Slot A's setup and the band emitter. Pick by charged event-body total and never build both.
- Design. As the check specifies: fused 16 B records; uniform floors; branchless band/child select and root refill;
  a chain-cycle guard (the L = a^17 b counterexample); u16 width checks; bounded or non-temporal output buffers
  (61 blocks exceed 256 KiB with output, carrying 29.3% of events).
- Staged kill, in order:
  1. Walk kernel alone on the 12 map blocks: reject at > 1.3 fsim-step equivalents per root/search event on the VM.
  2. Whole tower paired with C0: reject at > 0.832 x Open's replaced share (171-250 us/block).
  3. Band emission: P10 measured 25-40 ns/band VM for prb; the tower must batch band records branch-free (<= ~10 ns/band all-in).
  4. i9 acceptance: setup <= 12.2 (<= 9.8 with Slot A); walk + bands <= 27.6 ms x1 (<= 7.3 ns per root/search
     event all-in); merge <= 2.9 ns/piece.
- Transfer caveat. The VM L2 is 2 MiB and the i9's is 256 KiB; a VM pass is not an i9 pass (P10 checked transfer only for prb).

**Not chosen.**
- `identifier-core`: its decisive measurement is an i9 price, because the VM band straddles D2's 0.563 break-even.
  It belongs in a workstation recipe: paired spell_settle with literal-visit attribution, D0 pack8 arm on S12. The
  same recipe decides literal-streaks' credit.
- `literal-streaks`: needs the same i9 price plus its J_side pre-pass.
- Lazy claims: a chase microbenchmark worth <= 13.5 ms, low priority.

## Closed routes (decisive bound)
1. **10 GB/s from any R1/R2 survivor, alone or composed.** The additive sum of every non-oracle optimistic ceiling is
   **67.32 < 69.74**, even ignoring visit overlap:

   | item | optimistic ceiling (ms) | basis |
   |---|---:|---|
   | tower Tier B | 13.98 | candidate's charges |
   | Pass-1 credit on the tower | 2.59 | proxy price |
   | literal-streaks | 11.27 | CA4, stale split |
   | lazy claims | 13.46 | c_t = 0 |
   | D2 opt | 18.94 | stale split |
   | settle | 7.08 | atlas |
   | **sum** | **67.32** | |

   At the VM-band literal price the sum is 55.8. R4 feasibility-envelope adds that Family 1 needs every stage at
   <= 1.141x its floor (today 1.809).
2. **Strips->Bands as a 10 GB/s lever.** The whole span is 47.84 < 69.74 even if it were free. As a bar lever, no
   band-for-band constructor beats Open at Open's floors: 25.01 against the tower's >= 32.8 corrected. P10 puts the
   band-for-band floor at ~66 ns/band VM.
3. **Copy routes on pf, in model RS.**
   - Route I costs 63.40 at floors, above 57.67 / 58.27. Its tour bands are charged only at the seal floor; the
     arena law adds >= 20.93 (2.69M strips at 7.79 ns), giving >= 84.33.
   - Inside the window: IET induction >= 112.11 (under A-IND), Kempa >= 4,781, walks 195.6, pair walks 227.1, L8 278.9.
   - R1 bounds: local tours that contain S_A >= 139.5; kempa-lz 236.6; sadic psi LB 199.5 > 180.85; phrase-end-ranks >= 60.4 > 58.10.
4. **Copy routes at the 10 GB/s cap** (R4 F2: A_10 = 85.07 at the optimistic consumer).
   - R4 excluded local tours that contain S_A or S_B, stepping, walks and Kempa sampling (<= 1.90 ns/probe needed).
   - R2's route I (R = H ∪ Tails) is the tour class R4's list misses. It is >= 75.10 (63.40 + Pass-1 front floor
     11.70) before its tour's first return is built. That construction must fit in 9.97 ms (12.90 in the B2
     lower-bound form), i.e. <= 3.7-4.8 ns per strip all-in for 2.69M strips. Open's strip floor alone is 7.79, so
     route I is **excluded under the arena law (>= 96.03)**.
   - Forced crossings: 13.07M x 1.33 = 17.4 > 11.07 (phrase-end-ranks).
5. **Settle.** Word-level CRC/RLE1 is closed at every price basis: corrected <= 7.08 atlas / 3.43 pf / 4.69 direct;
   break-even 0.1019 ns/B > 0.095; C.10 measured 8.4-16.4 ns per marked visit. The copy variant is <= 0.02. The
   family ceiling is 14.5-19.9.
6. **Online induction in the run stream.** Open's right-end order is 0.0000 executable before the stream ends (D1).
   Bucket-front online members reach <= 7.09 at the hard floor after the wake-check correction, below 8.05.
7. **Identifier family.** Ceiling <= 7-14 (Links->Output) / <= 23 (Runs->Output). D1 is STOP. D0 needs >= 0.95 and
   D2-meas >= 0.82 ns per literal visit, both above the VM band 0.466-0.667 (reject-only).
8. **R1 closures confirmed by their checks.**
   - compressed-permutation-ops: no rigid quotient of a single cycle (T1); G2 pf -6.28; direct 5.86 < 10.58.
   - cylinder-copies: <= 6.79.
   - cut-orbit-copy-lengths: <= 6.12 at floors.
   - Structural rulers: ceiling 42.21.
   - sadic-grammar: pir non-step 94.6 > 90.61.
   - lyndon: A, B, C-thick and E2.
   - group-motion: V1-V4, and V5-D on pf (<= 8.02 even with a free parse).
   - periodicity Q2: <= 0.975.
   - literal: K=3 (codes 6.10 ms, overflow on 43 blocks) and w=1 rows (1.56 ns cost against 1.30 saved per event).

## Untested premises
- U1. **Tower body (cut-orbit-bands).**
  - <= 19.8-21.8 non-mispredict cycles per root/search event (about 50 uops at IPC >= 2.3-2.5).
  - A2: merge at 2.9 ns/piece.
  - A3: L1 16-ary levels.
  - A4: uniform floors with 3 mispredicting exits (#282 lost 2.57x on exactly this).
  - A1: L2 residency with bounded output.
  - Band emission <= ~4.2 ns/band beyond the walk (prb measured 25-40 ns VM).
- U2. **Pass-1 arrival-order emission** at <= 1.095 ns/strip (R2 proxy 0.67, R3 M3 derived 0.97). This assumes
  counts are known before the stream and that implicit initial links do not slow right-end elimination.
- U3. **The i9 per-literal-visit spell_settle price.** It decides D2-opt (>= 0.563), literal-streaks' 2.554 ns
  credit and lyndon C-thin's 3.38 ns credit, and it confirms the D0 / D2-meas rejections.
- U4. **identifier-core's -8.98 ms co-travel hop saving** (LRU model A1) on hardware.
- U5. **A-IND.** Partial induction must need, to fix (pi_H, d):
  - >= 0.488 r steps for pf;
  - >= 0.70 r at the cap (A_10 85.07 - front 11.70 - route-I rest 21.39 = 51.98 ms at 4.91 ns);
  - >= 0.827 r for direct.

  Separately, RS's list of acquisition classes must be complete.
- U6. **literal-streaks J_side pre-pass** <= 7.2 ms x1 (stale), or <= 3.3-4.5 if the VM band holds.
- U7. **Lazy claims:** c_t <= 0.276 ns per walked step, and the orphan rate (never counted).
- U8. **group-motion V5-D:** a parse at <= 1.81-2.14 ms after the check's D2/D3/D5 charges.
- U9. **lyndon C-thin:** a run-only predictor at <= ~4 ns per thin run with usable precision (R4 is running this).
- U10. **Copy-route charges not yet made:**
  - decode order of the bidirectional lex parse (35-46% of bytes point forward);
  - construction of route I's tour first return for H ∪ Tails (initial nodes per strip unknown).
- U11. **phrase-end-ranks:** a parse with <= 8.3M forced selects (-36%).
- U12. **Offset rules a0/a1 and bookkeeping-free S_B stepping** (R4 offset-rule-visits).
- U13. **kempa-lz:** an L2-resident entropy-coded Psi^4 at <= 1.76 ns/step (<= 1.90 per probe at the cap).

## Next-wave seeds (changed premises; none duplicates an R3/R4 slug)
- **W1 partial-induction-toehold (the A-IND test).**
  - Changed premise: copy routes need only (pi_H, d), the head text order and stretch lengths, not a completed induction.
  - Method: run right-end and Zorich induction on the r-run exchange of blocks 47, 41, 359 and 387, tracking head
    orbits, and record the step at which (pi_H, d) is fixed.
  - Decision:
    - above 0.827 r, the copy window closes in RS for pf, the cap and direct;
    - at or below 0.488 r, pf reopens;
    - between 0.488 r and 0.70 r, only the cap reopens.
- **W2 min-forced-crossing parse.**
  - Changed premise: choose the copy parse to minimise forced selects (non-local right-end crossings, P5 / Lemma X),
    not the phrase count.
  - Method: a DP over phrase boundaries with min(H_in, T_in) costs on 8 blocks. Analysis oracles are allowed,
    because this is a bound.
  - Decision: <= 8.3M x1 reopens phrase-end-ranks at the cap; otherwise forced crossings close every parse family
    at 11.07.
- **W3 maximal-band emission.**
  - Changed premise: downstream needs only a constant-(translation, word) partition (SameFuncView,
    `listBandMaps_mergeCoherentBands`). So emit the 598,260 maximal bands (P_G) instead of Open's 827,858; there are
    229,598 coalescable boundaries, 213,994 of them literal.
  - Method: count the per-band work removed in Open's seal and dictionary, in the tower, in R3 FT and in prb.
  - Decision: the bar needs >= 35.1 ns of removed work per coalesced boundary. Open's seal has only 11.68 ns/band,
    so W3 can reach the bar only in a constructor whose per-band handling is VM-prb-like. Otherwise it is a
    composable bonus of up to ~2.7 ms. Low priority; it attacks P10's per-band floor directly.
- **W4 implicit-link arena census (sharpens Slot A before it is built).**
  - Method: replay Open's right-end elimination in Python (verify.py mirror) on 8 blocks. Count the initial links
    read or patched out of array order, nodes per strip and per-strip field computations, and derive the uops of
    fused node creation.
  - Decision: <= 5.35 cyc/strip derived sends Slot A to the lane; > 8 cyc closes the fused member.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/RANKING-1 && python3 arith.py > arith.out   # < 1 s
```
Every input in `arith.py` is quoted, with its source, from the candidate, check, principal, R3 or R4 file named in
the row above.
