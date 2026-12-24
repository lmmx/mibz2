# R7 RANKING: independent skeptical ranker across R1-R7

Status: FINAL (2026-12-24). Build-free. Script and raw output: `rounds/R7/ranking/arith.py` -> `arith.out`
(arithmetic only, no captures, < 1 s).

Inputs read:
- BRIEF, MANIFEST, principal notes P1-P11.1;
- R4 feasibility-envelope and construction-lower-bound, each with its check;
- R1 RANKING-1/2 and R5 RANKING (the R2-R4 rankers through MANIFEST and the R5 consolidation);
- R6: its five inventor verdicts, their checks, and the R6 RANKING checkpoint with its `frontier.out`, read only;
- R7: all four inventor files and all four checks;
- R5 parse-vs-ranks `out/dp_full.md`;
- map/prices.md s0-s6 and the stops-ledger UNTESTED list.

Rule: an optimistic price is wrong until a check or a native measurement confirms it. The P9/P9.3/P10.2/P10.4/P11.1
realisation evidence applies to every interval-walk event, and every band or record carries its control cost.

## Verdict

- **Native lane: EMPTY.** No R1-R7 mechanism has a checked margin of one bar at realised prices. R7 adds no
  saving-bearing lever:
  - run-signature-sources: best exact -5.26 ms, ceiling +1.88;
  - pair-quotient-induction: -15 to -37 ms;
  - cycle-certificate and segment-stitch-delivery are costs/contracts.

  P11.1 closed the strongest construction lever (P10-SIMD K-T16) at the bar on a measured floor.
- **10 GB/s:** no composition of live levers reaches 69.74 ms. Skeptical central is 9.65 ms (13.8%), after the 0.1641
  haircut; worst defensible is 0.
- **F2 (copy parse from runs alone).** Closed at the campaign's realisation convention in every enumerated class,
  **including the last open window (R5 W6-1 intra-block chains, now R8)**, once the source side is charged (N1 below).
  It is not closed as a theorem. It survives only:
  - at pure-hop (CA) select pricing, with the consumer at <= 34.09 ms: <= +4.5 to +11.6 ms of room;
  - for non-enumerated decoders that compute rows at only ~z positions, which escape B2 but need a non-walk resume
    (ISA-sampling) mechanism that nobody has.

  The binding obstacle is acquisition: B2's run-entry select stream plus its source side, at a realised select price.
  The consumer price K is the swing premise.

## Conventions
- Units are x1 ms par_fused (pf). The bar is 8.05 ms; the haircut bar is 9.63 when two or more top-level stages change.
- 10 GB/s cap: Runs->Output 119.16 ms. F2 allowance A_10 = 119.16 - K = 72.01 at the checked consumer K = 47.15 (R1
  RANKING-2), i.e. 4.76 ns/run.
- "worst" = lowest defensible line; "plausible" = skeptical central with realisation applied; "best" = most favourable
  checked line.
- Levers in one group replace the same span or visits and are not additive: C = Strips->Bands; W = wiring; V-wide /
  V-lit = visits; S = settle; F2 = Runs->Output copy route.

## New results from this ranking (`arith.out`)

**N1. The last F2 window loses its room once the source side is charged (correction to R5 RANKING N1).**
- R5 N1 priced intra-block multi-chain gap arithmetic with only the B2 first-visit **select** stream: 41.2-56.4 ms at
  the MLP mix, a room of 15.6-30.8 ms.
- R5 parse-vs-ranks' own frame-R model charges more:
  - k_c = 2 accesses per crossing (the source row plus the select);
  - one search access and one held-row index insert per copy;
  - (step + insert) per stepped position.
- Each parse's cost is affine in the access price p, so the exact all-parse LB (`dp_full`) is concave in p. Its
  chord between 1.33 (59.68) and 2.85 (88.28; 16 blocks, table 13.02 included) is therefore a rigorous lower bound in
  between.

| select/access price p (i9 ns) | basis | text-order LB (dp chord) | + h >= 0.33 ns/phrase + D0 floor 1.90: room vs 72.01 | + realised D0 7.77 + in-walk control: room |
|---|---|---:|---:|---:|
| 1.33 | L2 hit, CA, contradicted by N1 residency | 59.68 | +8.51 | +1.40 |
| **1.86** | **MLP mix, 4 B/run table owning L2 (R5 N1)** | **>= 69.65** | **-1.46** | **-8.58** |
| 2.60-2.69 | VM kt16 lookup floor 2.07-2.16 + i9 miss 0.169 x 3.12 | >= 83.5-85.2 | -15.3 / -17.0 | -22.5 / -24.1 |
| 3.38 | P9.3 2.85 + miss | >= 98.2 | -30.0 | -37.1 |

**Order-free form.** The dp is text-order. For a K-chain schedule, an order-free form applies:
- B2 x p, with B2 = r - 233 = 15,141,369 run entries (Lean FirstVisit, any order);
- the table, 13.02;
- held-row index inserts, 20.14 (R5's favourable IDX 1.33);
- a materialised time->row log, 10.69 (3 B/position at the 0.017 ns/B stores floor, reads free);
- one source search per copy at 0.15 r (dp-optimum copy share, a labelled favourable stand-in);
- per-phrase handling h and D0.

That form gives 80.1 ms at the MLP mix with D0 at its floor (room -8.1) and 87.2 with realised D0 (room -15.2). At
kt16 it gives 92.9-101.6.

| consumer K | dp chord, MLP mix (D0 floor / realised) | order-free, MLP mix | dp chord, kt16 + miss | all-in break-even select (dp / order-free) |
|---|---|---|---|---|
| 47.15 (OPL check) | -1.46 / -8.58 | -8.05 / -15.17 | -15.3 / -22.5 | 1.40 / 0.99 ns |
| 34.09 (OPL, fused settle) | +11.60 / +4.48 | +5.01 / -2.11 | -2.3 / -9.4 | 2.10 / 1.74 ns |
| 29.71 (floor, no RLE1) | +15.98 / +8.86 | +9.39 / +2.27 | +2.1 / -5.0 | 2.33 / 1.99 ns |

Consequences:
- At the checked consumer the window is closed at every residency-consistent price, even the unrealised pure-hop MLP
  mix.
- It opens only when the consumer is at <= 34 ms **and** the select is priced as a pure hop with no compute. The
  measured gather-free SIMD lookup floor (kt16, 2.07-2.16 VM-ns, P11.1) sits above every break-even before i9 misses
  and control.
- Omitted, all favourable to the mechanism:
  - crossing detection and Len determination;
  - parse decisions;
  - the multi-chain source restriction (R8's census);
  - the VM->i9 transfer of kt16.
- R8 intra-block-chains should start from this ledger, not from N1's 15.6-30.8.

**N2. Forward band family after P11.1, in ms.**
- All-in 0.47-0.53 C0 against Open's replaced 0.549 C0 is a saving of 1.50-6.24 ms at V6 (43.33), i.e. 0.19-0.77 bar,
  or 1.66-6.88 at the stage pf (47.84).
- It is VM-projected from a measured floor plus measured components; no body was built.
- It is below one bar at both anchors. Reopen line (P11.1): band control <= ~6 ns/band all-in **and** a K16 schedule
  factor <= 1.15 (measured recount 1.350).

**N3. Composition.** The groups' skeptical centrals:

| group | item | ms |
|---|---|---:|
| C | forward family | 3.87 |
| W | qfree A2, composed with the forward family after the (c, isucc) reorder (R5 N5) | 2.10 |
| V-wide | C-thin forest DP | 3.40 |
| V-lit | identifier-core D2 | 2.18 |
| S | settle-algebra (STOP at every price row, R2 check; R5 counted 1.28) | 0 |
| | **sum** | **11.55** |

After the haircut that is **9.65 ms, 13.8% of 69.74**. R5's optimistic upper ends (37.2 after the haircut) fall by
about 4 ms with the P11.1 cap on group C.

**N4. What R7 changes in the F2 allowance.**
- The per-copy bounds check (R7 ssd check) moves 0.95 ms into the consumer: A_10 is 71.06 when D0 is not used.
- Non-orbit-local constructors must pay a class-H certificate. The A_10 left:

| certificate | A_10 left | ns/run |
|---|---:|---:|
| H floor 6.81 (premise: at least one dependent access per operation) | 65.20 | 4.31 |
| full-t check, stream floor 7.55 (R7 cc check) | 64.46 | |
| Open's split at floors 55.51 | 16.50 | 1.09 |

- Orbit-local constructors (gap arithmetic, walk lanes) get exactness free (Lean `chain_delivers`), so the certificate
  is not binding for them.

## Ranking (all live mechanisms R1-R7; x1 ms pf; "paid" = construction or body the mechanism pays)

| # | slug (round) | group | worst | plausible | best (checked) | paid | uncertainty | lane |
|---:|---|---|---:|---:|---:|---|---|---|
| 1 | forward band family, P10-SIMD K-T16 (P8-P11.1; R3 FT; R4 word-dag; R5 i9) | C | <= 0 (i9 unmeasured; schedule 1.35 vs <= 1.15) | +3.9 | +6.2..+6.9 (0.77-0.85 bar) | 37-42 (0.47-0.53 C0) | medium: measured VM floor, unbuilt body | no (P11.1 STOP at the bar) |
| 2 | offline arena-into-Pass-1 fusion (R2 streaming-induction) | C, Open-internal | 0 | +3.8 | 8.6 | node creation <= 5.3 cyc/strip | medium | no (haircut-closed; typed-hole handoff) |
| 3 | C-thin forest DP (R1 lyndon -> R4; R5 i9) | V-wide | -1.7 | +3.4 | +7.30 | ~6 | medium: lambda >= 0.82 | no |
| 4 | two-coordinate hybrid towers (R5) | V-wide | -10.5..-12.3 | +3.0 (mid 4.0-6.4 before read-back/placement) | +11.6 (all free) | body 94.4-96.9 + extent + registration >= 3.6-5.8 | high: output registration (N3 of R5) | no |
| 5 | identifier-core D2 / non-chain identifier step (R2; R6 identifier-io-bound) | V-lit | -9.6 | +2.2 | +6.4 | body 92-108 | high: needs <= 0.72 ns/identifier byte all-in; no cited row (sel64 + L1 = 1.415) | no |
| 6 | qfree A2 inverse-G wiring (R5) | W, Open-internal | -4.6 (body at 1.8x realisation, u = 3) | +2.0 (u 3-8 uops at 1.0-1.32x, stage anchor: -1.3..+7.2) | 8.85 (u = 0) / 12.7 (i9p wire_band) | body (13.0 + 0.565 u) x realisation | high: U5 (Open wiring 3.76 vs 8.65 ns/band) | no (W6-2 handoff) |
| 7 | literal-streaks skip-wiring (R1; R5 i9) | V-thin | -2.3 (13.30 floor x 1.32 realisation vs credit 15.27) | +1.0 (credit 14.30-15.27 minus floor 13.30) | +4.4 | construction floor 13.30 (L3 stream prices) | low (STOP robust; reopen 7.22 fails) | no |
| 8 | lazy claims (R1 orbit-ruling-sets) | V-wide | -1.3 | +1.0 | +10.2 (c_t = 0, hot scratch) | claims + c_t x 19.6M | high: c_t <= 0.03 ns (haircut) | no |
| 9 | L2-resident compact links / chase residency (R5 i9; R6 frontier) | chase, Open-internal | <= 0 (decode uops) | +1.0 | 3.7 gross (0.365 m fit at +4 code bits) .. 10.02 (all m) | link re-encode | high: R8 link-decoder-residency pending | no |
| 10 | construction d_SS order lever (R4 CLB + check; R7 PQ) | C | 0 | 0 (no attained order: census best 2.37 at floors before 831 ns/step VM selection) | 9.2-9.6 at floors, zero overhead | selection <= +4.9 ns/step needed | low: bound; no mechanism | no |
| 11 | F2 copy parse from runs (R1 OPL; R4; R5 pvr; R7 cc/ssd/rss) | F2 | 0 | 0 (no constructor) | 69.7 if it reached the cap; last window <= +4.5..+11.6 only at CA select with K <= 34 (N1) | acquisition >= 69.65 (dp chord, MLP mix) of 72.01 | very high (existence); prices now low | no |
| 12 | band-record-floor BE / RIF static6 / group-motion V5-D (R5; R4; R1) | C / V-wide / copy | 0 | 0 | +-0.1 bar / events <= 0.84 ns / direct -0.31..+0.40 | - | low | no |
| 13 | settle-algebra (R2) | S | 0 | 0 | 0 (break-even 0.1019 > 0.095 ns/B) | - | low | no |
| 14 | hybrid-regions routing (R6) | V | 0 | 0 (realised best assignment 0.00) | +6.42 unrealised; +8.53 contradicted corner | seams | low | no |
| 15 | RLSLP / grammar decoders (R6 completeness-audit + check) | F2-contained | <0 | 0 | memo decoder 103.44 with free acquisition -> A 15.72 (1.04 ns/run) | - | low | no |
| 16 | a-ind-census route I (R6) | F2/F1 | <0 | 0 | pf margin -1.5 (1T L2 floors, stop-early variant) | positions >= 54.8 realised | low | no |
| 17 | adaptive-retained-set M2 (R3) | V-wide | -3.3 | -2 | +1.2 | ~18 | low | no |
| 18 | S_B bookkeeping-free stepping (R1 VLB; R4; R7 ssd check) | F2 | << 0 (realised body ~218.8, R1 RANKING-2) | << 0 | -1.9..-4.5 at additive hard floors with FREE sources; UNDECIDED only fused | front + R(L) build | low | no |
| 19 | run-signature-sources (R7) | V-wide | -5.26 | -5.26 | +1.88 (free registration + reverse); 14.36 gross | table 4.27, reverse 3.24, registration 3.91 | low | no |
| 20 | pair-quotient-induction (R7) | C | -36.7 | -15.0 (steps alone, v6) | +2.2..+5.5 (T5 pairing cap) | Q1 2.22-2.27x Open's steps | low (T1/T2 proved in scope) | no |
| - | enablers: cycle-certificate contract C (R7), D0 delivery (R7 ssd), Q1 periodicity contract (R1) | | | cost 0-1.02 / 7.77-11.12 / 0.001 | | | | contracts, not savings |
| - | F1 Open's events near i9 floors (R4 envelope + check; R6 frontier T0-T4) | all | | constant-factor | needs <= 1.41x mispredict-free floors (T2 with every exact count lever: rho 1.29) | | | programme, not a mechanism |

## Native lane: EMPTY

No item has a checked margin of one bar. Standby rules, for the principal only:
1. **Forward band family.** Admit a decision micro-kernel only if a measurement shows band control <= ~6 ns/band
   all-in with a K16 schedule <= 1.15 (P11.1).
   - Minimal experiment: R5's standby rule, i.e. the gather-free kt16 walk with scatter-free staircase reuse, scalar
     refill per band, and flat-q records.
   - Exactness: `lane check` 233/233 + CRC.
   - Kill: sub-span > 108 us/blk or all-in > 0.405 C0 (V6 earn line).
   - Expected value: below one bar. It cannot serve 10 GB/s.
2. **F2 last window.** Admit only if R8 intra-block-chains returns a constructor whose ledger, with N1's source side
   charged, leaves >= 8 ms of room at a select price >= the kt16 floor.
   - Minimal experiment, two kernels, both VM-paired and reject-only:
     - an 8-16-chain gap-arithmetic select kernel: per-byte F-order 4 B/run table, crossing test, gap update,
       held-row bitmap insert;
     - the F2 consumer K: oracle LZ77 records in text order, absolute sources, copy loop with fused RLE1+CRC, paired
       with Open's spell_settle.
   - Kill if the i9-equivalent select exceeds the break-even (1.40 / 1.74-2.33 ns, by consumer basis) or if K >= 38.6
     ms. The K line closes the window at the most favourable select price with realised delivery; K >= 45.7 closes it
     with D0 at its floor.
   - The consumer measurement alone decides most of the window, and it needs no constructor. It is the cheapest
     decision the principal could buy if the lane is idle. It is not an admission.

## F2 status by obstacle (copy parse acquired from runs + p alone; 10 GB/s; A_10 = 72.01)

| obstacle | best priced mechanism | best bound | binds? |
|---|---|---|---|
| acquisition of phrase boundaries, sources and literal rows | **none exists.** Last window: intra-block >= 8 gap-arithmetic chains on a 4 B/run L2-owning table (R5 W6-1 -> R8) | B2 (Lean, any order): >= r - 233 run-entry selects for every one-sided gap-arithmetic parse; dp_full exact LB (text order) >= 69.65 at the MLP mix, 83.5-85.2 at kt16 + miss; order-free with inserts + row log 80.1-87.2. Other classes excluded: tours >= 139.5; stepping (S_A; S_B at every additive hard-floor corner, R7); walks (F4); fixed-power sampling; single chain >= 72.22; multi-block interleave 70.1-74.0 + >= 0.33 ns/phrase; RLSLP memo A 15.72; run signatures depth-1 only, no length (R7); a-ind route I | **YES** |
| forced selects at phrase ends | none below the floor | R1 13.07M x 1.33 = 17.4 > 11.07 (frame L); R5 W1 floor 10.85M (14.43 ms) forbids R1's 0.55 r; select-minimising parse rules 0.7125 r. Superseded by B2: actual selects >= r - 1, so "forced" is the wrong objective and the binding count is B2 | absorbed into acquisition |
| text-order delivery | fused (0) for single text-order chains; D0 7.77-11.12 realised for walk-shaped lanes (lane step = record) | R7 ssd M3 IMPOSSIBILITY: successor = resume row; a segment-local order is a rank, so delivery is ISA sampling in linked form. M5 STOP: segment-local parse 1.9-5.2 z. D-rows 41.0-68.1 (approximately radix + G 46.0-49.5); D-stitch index links 30.4-38.6, no producer | no (collapses into acquisition) |
| walk-free exactness certificate | contract C: orbit-local facts + chained or stitch-checked delivery are exact by construction (Lean `chain_delivers`), 0-1.02 ms; covers gap arithmetic and walk lanes | non-orbit-local constructors: class H >= r - 1 events, >= 6.81 ms (premise: one dependent access per operation); full-t check >= 7.55 (stream floor; ~28 at floors) and needs a time assignment; cheapest exact 55.51 at floors, leaving 16.5 ms. The stitch test accepts the row-covering route on 395/395 crafted columns. 1-3 ms standalone certificate: IMPOSSIBILITY in classes A/E/S/V/H | no for orbit-local; **practically closes** non-orbit-local constructors |
| copy-loop consumer | K_class 34.09 (OPL) / 47.15 (check; 38.0-54.1) / 29.71 (floor, no RLE1); + 0.95 bounds check; sources must be absolute or record-relative times; G 11.2-14.8 ms own pass for (record, offset) sources | floor 29.71; never measured on any machine | **swing**: +-13-17 ms on A |

**Is F2 closed?** In scope it is closed at the campaign's realisation convention: every enumerated decoder-realisable
class, Runs->Output at 10 GB/s, pf x1, i9 10T, with select or interval events at >= the measured kt16 floor (P11.1)
or P9.3.

It is not closed:
- (i) at pure-hop CA select pricing with consumer K <= 34.09, where N1 leaves <= +4.5..+11.6 ms. That is at most
  ~1.4 bars of slack at 10 GB/s scale, on prices that P9.3 and P11.1 contradict;
- (ii) for row-sparse decoders, which compute BWT rows only at ~z phrase starts and literals and so escape B2. They
  need z_A = 6.0M non-walk resume acquisitions at <= ~10 ns each (A_10 minus D0 and h, divided by z_A). The
  stops-ledger UNTESTED 1 obstacle stands: P5 (one non-local rank per copy) is argued, not proved, and no mechanism
  is known.

## Closed routes (decisive bound, scope)

R7 additions:
1. **Walk-free standalone cycle certificates at 1-3 ms** (R7 cc + check): IMPOSSIBILITY in classes A/E/S/V/H.
   - Rigorous parts:
     - M1: every run boundary is essential, so O(bands) certificates are impossible;
     - parity identity; elimination alone accepts 38/38 multi-cycle variants;
     - the Myhill-Nerode finite count;
     - H >= r - 1 operations.
   - The H price rests on "at least one data-dependent access per operation" (labelled premise).
   - The full-t check exists but costs >= 7.55 ms.
2. **Run-signature copy sources** (R7 rss + check): STOP for W 1..8, q in {1, 4, 16}, visit copies and band mirroring.
   - Scoped IMPOSSIBILITY: window equality is depth-1 information (Lean `agree_succ`; 24 valid fooling columns).
   - Pass-1 signatures supply no copy length.
   - Best exact variant: -5.26; ceiling +1.88 with free registration.
3. **Segment-local delivery** (R7 ssd + check): M3, successor = resume row, so no segment order is cheaper than a rank.
   Also closed:
   - M5 segment-independent parsing;
   - D-rows, which equals the reorder;
   - S_B at every additive hard-floor corner.
4. **Pair-quotient induction** (R7 pq + check):
   - T1: an exact pair quotient takes Open's trace step for step (no merges under positive cycle-invariant weights;
     Lean for uniform pairing, right-end comparisons in general);
   - T2: every exception-keeping form refines the arena, so right-end elimination takes >= Open's steps;
   - Q1 takes 2.22-2.27x Open's steps; the T5 pairing cap is 2.2-5.5 ms < bar.
5. **Intra-block chains at the checked consumer** (this file, N1): the dp chord gives >= 69.65 at the MLP mix, which
   is -1.46 or worse once h and D0 are charged. Scope: one-sided gap arithmetic, K = 47.15.

R6 additions (with their checks):
6. **completeness-audit.** No uncovered exact route has a priced saving. BWT-derived RLSLPs are F2-contained: the
   counted memo decoder is 103.44 ms with free acquisition.
7. **a-ind-census.** Interval orders need >= 0.9979 r. pf is closed for composition constructions, with a margin
   narrowed to ~1.5 ms by the stop-early variant. Cap and direct are closed by realisation (positions >= 54.8).
8. **hybrid-regions.** Run-level routing saves 0.00 at realised prices.
9. **identifier-io-bound.** There is no ideal-cache closure (core I/O <= 1.24 ms), but Links->Output is closed for
   every realisable chain follower.
10. **mtf-window.** Bounded-window Pass-1 decisions are IMPOSSIBILITY for W up to 8,192 runs.

Carried, unchanged (R1-R5, P-notes):
11. **Forward band family at the bar** (P9, P10, P10.4, P11.1).
12. **Tower** (P10.3; 2.26x compositions).
13. **10 GB/s through Strips->Bands**, any constructor (no cap).
14. **Q-free chase** (P_1 wall 0.5436 m).
15. **Two-coordinate induction** (>= 152.7 ms LB).
16. **parse-vs-ranks frames L and R**: one chain per block >= 72.22; multi-block interleave.
17. **Visit lower bound:**
    - D1 13.85;
    - A1 >= 0.493 m;
    - local tours >= 139.5.
18. **Others:**
    - sadic-grammar 94.6 > 90.61;
    - kempa-lz;
    - compressed-permutation-ops;
    - phrase-end-ranks;
    - cylinder-copies (registration);
    - cut-orbit-copy-lengths;
    - lex-phrase-starts 63.40 > 57.67;
    - periodicity Q2 <= 0.975;
    - online streaming induction;
    - adaptive retained set;
    - lambda-threshold STOPs for identifier-core, C-thin and RIF;
    - settle-algebra;
    - construction-lower-bound (>= d_SS ~0.91M; simulations 1.57-4.21x);
    - P4 LIMIT knee;
    - P7 twins v2;
    - R4 robust exclusions: plain traversal F4, induction-derived grammars by the L3 arena step, F1 on direct, per-run
      local tours, stepping with bookkeeping, S_A bookkeeping-free stepping.

## Untested premises (each with the number that decides it)
- **U1. F2 consumer K, realised.**
  - 29.71 (floor), 34.09 (OPL) or 47.15 (check). Never measured.
  - K >= 38.6 closes F2's last window at the most favourable select price with realised delivery; K >= 45.7 closes it
    with D0 at its floor.
- **U2. i9 realised select / interval lane-step.**
  - Measured so far: VM kt16 2.07-2.16 and P9.3 2.85, both VM-ns.
  - Unknown: the VM->i9 cycle transfer and the i9's 256 KiB residency.
  - Break-even all-in: 0.99-2.33 ns, by form and K.
- **U3. Additive vs fused accounting** (R4 check s6). This decides:
  - S_B (fused only);
  - D0's emission control;
  - the F1 sub-holes ThinQ+Bands->Output (feasible at fused-plausible by 0.57) and Links->Output (at fused-hard).
- **U4. The class-H premise that every operation makes a dependent access.** A streaming H operation at 0.175 ns would
  give 2.65 ms. This matters only for non-orbit-local constructors.
- **U5. Open's wiring per-band price:** 3.76 (stage anchor) or 8.65 ns (i9p). Decides qfree A2: 0.33-0.54 bar or ~1 bar.
- **U6. Forward family:** K16 schedule <= 1.15 (measured 1.350) and band control <= ~6 ns/band all-in (P11.1).
- **U7. lambda in situ:** C-thin needs >= 0.82, RIF >= 0.83, identifier-core >= 0.563/0.82.
- **U8. P5 and P6 are argued, not proved** (R6 completeness-audit H7). P6 is now replaced by identifier-io-bound's
  0.908-1.055 ns per identifier byte.
- **U9. Multi-chain source restriction.** Sources must already be visited under the K-chain schedule. M5's own-segment
  z_seg of 1.9-5.2 z is the pessimistic end (R8 census pending).
- **U10. N1's source-side terms.** IDX 1.33 at L2 for held-row inserts is favourable; the 10.69 ms row log is at the
  stores floor; copies are at the dp optimum 0.15 r. All are labelled.
- **U11. Haircut bar applicability** (9.63 vs 8.05) and stale pass1 (33.41 vs bottom-up 21.86): these size every
  Pass-1-touching and composed lever.
- **U12. R8 link-decoder-residency** (R5 W6-3): a residency bound for link arrays, pending.

## Wave-8 seeds (changed premises that escape the closures; none duplicates R8)
- **W8-1. Resume-acquisition lower bound (P5 as a theorem; rigorous closure).**
  - Changed premise: P5 goes from argued to proved.
  - Combine R6 mtf-window's and R7 run-signature's swap-and-repair fooling pairs (valid single-cycle columns, depth-1
    agreement) with the piece-count growth of psi powers (#25: P_k 0.064 n at k = 1 to 0.25 n at k = 32).
  - Target statement: determining isa[t+l] from known rows needs >= f(l) dependent run probes, or tables of >= P_k
    pieces. With B2 this would close row-sparse F2 decoders, the last formal F2 residual.
  - Constructive side, same seed: any run-local rule that fixes the right-end rank is a counterexample and reopens F2.
  - Kill: the fooling construction fails for some resume rule at l <= 64.
- **W8-2. Realised consumer floor for F2 (pricing; build-free census, then the native K measurement as the decision).**
  - Changed premise: OPL's class-average K becomes a per-record realised floor from the actual LZ77 stream. Charge:
    - exit and mispredict entropy of copy lengths (the P10.2 per-band-control analog);
    - source-distance residency against 32 KiB / 256 KiB with 10 threads;
    - fused settle (settle_l1_byte 0.095 against 14.50);
    - the bounds check.
  - Kill lines from N1: K >= 38.6 closes the last window; K <= 34 keeps it alive at CA select prices.
- **W8-3. Decoder-generic first-visit law** (fold with R8 W6-3 after it lands).
  - Changed premise: extend B2 from gap arithmetic to every decoder that produces rows by psi/LF arithmetic from runs
    (walks, gap copies, link arrays, towers, stepping): >= r - #blocks data-dependent run entries, with an L2
    residency statement.
  - It turns stops-ledger UNTESTED 14 into a decoder-class theorem. Together with U2 it decides every row-computing
    family at 10 GB/s.
- **W8-4. Overlap-aware pricing rule (low priority; mainly constant-factor).**
  - Changed premise: additive becomes fused, with an explicit LFB/issue-slot model of a memory-bound walk (chase floor
    5.60 ns serial over 6 LFB lanes) that bounds how many per-visit uops hide.
  - Decides U3, and with it S_B's last corner and two F1 sub-holes.
- **W8-5. Model-free certificate bound (optional rigorous closure of R7 cc's open class).**
  - Changed premise: class model becomes a communication/streaming bound.
  - Within 3 ms a certificate can afford ~1.13 r streaming run touches at cmp8 0.175 (one pass + 13%), or <= 0.05 r
    addressed probes after one pass.
  - Prove that deciding single-cycle for an r-piece IET with p passes and s bits needs p s = Omega(r), as for
    connectivity.
  - Only non-orbit-local F2 constructors need it, so it is low value unless W8-1 reopens F2.

## Corrections the MANIFEST should carry (data for the principal)
- **R5 RANKING N1.** The intra-block room of 15.6-30.8 ms omits the source side that R5 parse-vs-ranks charges. With
  it, the room is -1.46 ms or worse at the MLP mix and K 47.15 (dp chord), and it is open only at K <= 34 with
  pure-hop selects. R8 intra-block-chains should start from this ledger.
- **MANIFEST R7 row.** It still says "2 checks + ranker pending". All four checks are in:
  - cycle-certificate: upheld, with the class-V full-t check and the "dependent" premise labelled;
  - segment-stitch-delivery: CONDITIONAL narrowed (D-rows 41.0-68.1, S_B closed under additive accounting);
  - run-signature-sources: best exact -5.26, ceiling 14.36, Model F ~+8.4 (unsound);
  - pair-quotient-induction: scope "right-end / uniform scaling"; Q1' 1.88-2.08x.
- **F2 allowance.** 72.01, or 71.06 with the R7 per-copy bounds check when D0 (which carries it) is not used.
- **R6 RANKING** is still a checkpoint. This file ranks R6's items itself and uses `frontier.out` read-only.

## Overlaps (named)
- **R8 intra-block-chains** (R5 W6-1). N1 is the ledger it must beat. I did not compute its source-restriction
  census (U9).
- **R8 link-decoder-residency** (R5 W6-3). W8-3 depends on it.
- **R6 RANKING** (frontier T0-T4). It is used read-only for F1 tiers and the chase residency.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R7/ranking
timeout 60 python3 -B arith.py > arith.out   # arithmetic only; dp_full values copied from R5 parse-vs-ranks out/dp_full.md
```
