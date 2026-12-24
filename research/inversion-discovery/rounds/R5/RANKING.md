# R5 RANKING (independent skeptical ranker across R1-R5)

Status: FINAL (2026-12-24). Build-free. Scripts and raw outputs: `rounds/R5/RANKING/` (arith.py -> arith.out;
sim_b2.py -> sim_b2.jsonl). Inputs: BRIEF, MANIFEST, principal P1-P11, map/prices.md (+ stops-ledger UNTESTED list),
all five R5 inventor files and their five checks, R2-R4 RANKING-* (R4 RANKING-2 ledger.txt), R4 check headers.
Rule applied: an optimistic price is wrong until a check or a native measurement confirms it; P9/P9.3/P10.x
realisation is applied to every interval-walk event (>= 2.85 ns) and every band record (>= ~5 ns + control).

## Verdict

- **Native lane: EMPTY.** No R1-R5 mechanism has a checked margin of one bar at realised prices. The strongest
  construction lever (P10-SIMD K-T, forward band family) is 0.08-0.95 bar at V6 with measured band handling and
  STOP once the P9.3 walk price is applied; the strongest wiring lever (qfree A2) is 0.33-0.54 bar at the wiring
  stage anchor. A standby admission rule with exact kill lines is given below for P10-SIMD K-T only.
- **10 GB/s:** no composition of live levers reaches the 69.74 ms need: skeptical central 10.8 ms (15%), optimistic
  upper ends 37.2 ms (53%) after the overlap haircut. Only Runs->Output routes have arithmetic room: F2 (a copy parse
  acquired from runs; no constructor exists) and F1 (Open's events near i9 floors, a constant-factor envelope).
- **New this round (N1):** the parse-vs-ranks check's residency rescue overstates. A simulated L2 on the B2
  first-visit select stream (8 fresh blocks) gives miss shares 0.78-0.87 with 8 blocks per core, not 1.0, so B2 +
  table is 70.1-74.0 ms against 72.0 (not 80.4). Frame R at 10 GB/s still closes, but only with >= 0.33 ns per
  phrase of necessary parse handling, and it stays OPEN for intra-block multi-chain decoders (41.2-56.4 ms at the MLP
  mix, 64.2-79.4 at the P9.3-realised select). That is the one wave-6 seed on the copy route.

## Conventions
x1 ms pf. Bar 8.05 (haircut bar 9.63 when >= 2 top-level stages change). Strips->Bands at V6: replaced 43.33,
budget 35.28 (R2 RANKING-2 K2). "Plausible" = skeptical central at checked prices with realisation applied;
"worst" = lowest defensible; "best" = most favourable checked line. Levers on the same visits or the same hole are
not additive (groups noted).

## New results from this ranking (arith.out, sim_b2.jsonl)

**N1. Residency of the B2 select stream (frame R, Runs->Output 10 GB/s allowance 72.0 ms = 4.76 ns/run).**
B2 (R5 parse-vs-ranks, Lean core; check-confirmed fv = r - 1): min over sides of c_sigma(q) = 1 exactly at first
visits, so the time-ordered first-visit stream is the minimal select stream of every one-sided gap-arithmetic
parse. sim_b2.py simulates a 64 B-line 4-way LRU on that stream only (favourable: no output, source-text, parse or
source-entry traffic). Blocks 9 26 43 56 (fit) | 365 386 403 423 (held-out), none used by the R5 inventors/checks.
Calibration: Open's link stream gives miss@256K 0.289, equal to the qfree-consumer LRU model's 0.290.

| select table (F-order, byte-major) | cache share | miss share | MLP-mix price | B2 + table (13.02) | vs 72.0 |
|---|---|---:|---:|---:|---:|
| 4 B/run | one block owns 256 KiB (>= 8 chains inside a block) | 0.169 | 1.86 | 41.16 | +30.84 |
| 8 B/run | one block owns 256 KiB | 0.491 | 2.86 | 56.37 | +15.63 |
| 4 B/run | 8 blocks interleaved per core (32 KiB each) | 0.782 | 3.77 | 70.11 | +1.89 |
| 8 B/run | 8 blocks interleaved per core | 0.865 | 4.03 | 74.04 | -2.04 |
| 4 / 8 B/run, P9.3-realised window select 2.85 + miss x 3.12 | one block owns L2 | | 3.38 / 4.38 | 64.18 / 79.39 | +7.82 / -7.39 |
| any, one chain per block (dependent rand_hop_l2_128k 3.91 even on hits, i9p:4912) | | | >= 3.91 | >= 72.22 | <= -0.22 |

MLP mix = (1 - s) x mlp_open_l2 1.33 + s x mlp_open_l3 4.45 (i9p:4961/4968). Consequences:
- The check's "every select at L3 4.45 -> 80.4 ms" is too strong; with 8 blocks per core the B2 + table floor
  straddles 72.0. The exclusion survives because any real parse handling costs more than 0.33 ns per LZ77 phrase
  (z = 5.82M; one mispredict per phrase is 21.3 ms, i9p:5146), not because of B2 alone.
- Single chain per block is excluded at any table size (dependent L2 latency on every select).
- **Open escape:** >= 8 independent chains inside one block over a 4-8 B/run select table that owns the L2. Room
  15.6-30.8 ms (2.7-5.3 ns per phrase) at the MLP mix; +7.8 to -7.4 ms at the P9.3-realised select. Chain starts at
  known text offsets are needed (a walk-free anchor certificate, R7 cycle-certificate's question). Table bytes:
  256 KiB / r_b = 4.6 B/run at median r_b, 2.7 at p90, 1.5 at the largest block (arith R0), so the largest blocks
  cannot own L2 even alone.

**N2. qfree-consumer (A): the check's reopen premise is too loose.** With the branchless cursor (check sens.py) the
body is 13.01 + u x 0.565 ms for u extra uops per store segment (14.44M segments x DERIVED 0.0391 ns/uop; that price
is consistent with 4-wide fused issue: pass-1.md 22 unfused uops in 4.28 cycles).
- Stage anchor (wiring 0.2212/row + 3.76/band, s3 provisional): replaced 21.86; saving 8.85 / 7.16 / 4.33 / 2.64 ms
  at u = 0 / 3 / 8 / 11. **One bar needs u <= 1.41**, i.e. no second vector store and no code OR. The check's
  "<= 3 uops" reopen line gives 7.16 < 8.05.
- i9p primitives (wire_row 0.214 + wire_band 8.65, i9p:5075-5082, H): replaced 25.72; saving 12.71 / 11.01 / 8.19 /
  6.49; one bar at u <= 8.24.
- The whole sign hinges on a 43% inconsistency inside Open's own wiring price (12.85 ms by primitives vs 8.99 ms
  stage anchor). That is an Open-internal measurement question, not this campaign's lane.

**N3. two-coordinate hybrid residual omits output registration.** Tower-covered rows are distinct text positions;
their bytes go to distinct output offsets that the walk does not know (P7 time[]; DE:283 bookkeeping 3.2x the
chase; R1 cylinder-copies: registration is the obstruction). The LP prices tiles and flat bytes but no address per
tower-covered row. At the check's fused-extent links tile (1.75 ns), charging the extent field (1.69 ms fused into
wiring segments .. 8.98 ms own pass), identification (0 .. 8.98) and a CONDITIONAL >= 0.5 ns scattered store per
tower-covered row (P7's price; read-back and placement still uncharged):

| natural set | body | gross | best (all free) | mid (+ fused extent + registration store) | worst |
|---|---:|---:|---:|---:|---:|
| T_4 (P5.92) | 94.4 | +13.25 | +11.56 | +5.76 (0.71 bar) | -10.51 |
| T_8 (P15) | 96.9 | +10.75 | +9.06 | +3.96 (0.49 bar) | -12.31 |
| T_8 (P5.92) | 94.5 | +13.15 | +11.46 | +6.36 (0.79 bar) | -9.91 |
| T_32 (P5.92) | 96.9 | +10.75 | +9.06 | +5.49 (0.68 bar) | -10.78 |

Below the bar at mid before read-back/placement and identification; same visits as the V-wide levers. It is the
copy/twins class (P7 REJECTED net <= -1.4), as the inventor and check say.

**N4. Forward band family at V6, consolidated (arith R3).** P10-SIMD K-T: R4 static tiers +1.49..+1.35 bar; with
realised records and P10.4 control +0.95..+0.80; with R5-A3 control +0.86..+0.08; with the P9.3 walk +0.20..-0.66;
band-record-floor check (BE control) at 2.85: lo/mid/hi +1.41/+0.49/-0.30. word-dag FT checked central +0.57
(-0.07..+1.16). P8-SIMD M + BE +0.31..-1.59. Tower +0.59..+0.04. The 2.85 ns walk is a VM gather figure; the i9's
gathers are GDS-microcoded (R4: walk16 port 1.08-5.71 ns/lane-step), and the gather-free K-T form is measured on no
machine. The family is decided by one unmeasured pair (K-T lane-step, SIMD band control), not by derivation.

**N5. Composition (arith R5).** Skeptical central: forward family 3.92 + qfree A2 composed with forward bands
(head[isucc] 2.20 CONDITIONAL MLP, 7.7 at P9.3 realisation) 2.10 + V-wide max 3.40 + identifier-core 2.18 + settle
1.28 = 12.88, x0.836 = **10.77 ms (15.4% of 69.74)**. Optimistic upper ends 44.45 -> 37.16 (53.3%).

## Ranking (plausible whole-call saving net of paid construction; x1 ms pf)

| # | mechanism (round) | checked state | plausible [worst .. best] | paid construction | group | decisive uncertainty |
|---|---|---|---:|---:|---|---|
| 1 | word-dag FT / R3 FT (R3, R4) | CONDITIONAL thin; exact (838,662 cases) | **+4.6** [-0.6 .. +9.3] | 34.0-43.9 | C (forward family) | event at 2.85 realised; per-band control; fixed costs (P10.4 cap ~1 bar) |
| 2 | P10-SIMD K-T (R5 i9-residency; R3 post-p8-residual; P10/P11) | exact; 0.08-0.95 bar (V6, measured band handling); STOP with P9.3 walk | **+3.9** [-5.4 .. +11.4] | 32.0-48.7 | C | K-T lane-step (1.33-2.85, unmeasured); SIMD control <= 9.6 ns/band; scatter-free cache (P11.1); A-wireD +-3.7 |
| 3 | qfree-consumer A2, inverse-G wiring (R5) | price-hinged STOP | **+3.5** [-9.0 .. +8.2] | body 17.5-21.6 | W (Pass 1 + wiring; Open-internal) | wiring band price 3.76 vs 8.65 (U5); u extra uops/segment (<= 1.41 at stage anchor); MTF snapshot allowance |
| 4 | streaming-induction offline fusion (R2) | online IMPOSSIBILITY; offline ceiling 8.6 | +3.8 [0 .. +8.6] | node creation | C (Open-internal) | <= 5.3 cyc/strip; haircut bar 9.63 > ceiling: closed under the haircut |
| 5 | lyndon C-thin forest DP (R1 -> R4) | STOP, lambda-hinged | +3.4 [-1.7 .. +7.3] | ~6 | V-wide | lambda >= 0.82; i9 L3 tables (R5: 7.30 most favourable) |
| 6 | identifier-core D2 (R2) | price-conditional STOP | +2.2 [-9.6 .. +6.4] | body 92-108 | V-lit | lambda >= 0.563/0.82; model-only LRU credit |
| 7 | two-coordinate hybrid towers (R5) | 10 GB/s-scoped STOP; ~1 bar unproven | +2 [-12.3 .. +11.6] | body 94.4-96.9 + extent 1.7-9.0 + registration >= 3.6-5.8 | V-wide | output registration per tower-covered row (N3); T_c identification 0-9 ms |
| 8 | orbit-ruling-sets lazy claims (R1) | STOP-leaning (R5 i9) | +2 [-1.3 .. +10.2] | claims + exposed c_t 3.5-7.0 | V-wide | L2-windowed scratch unpriced; c_t <= 0.24 ns; DRAM scratch void (129.4 ms x4 wall) |
| 9 | R2 cut-orbit-bands tower (R2) | not admitted (P10.3) | +2 [+0.3 .. +4.7] | 38.6-43.0 | C | 2.26x Open compositions; fails V6 |
| 10 | literal-streaks skip-wiring (R1) | STOP robust (R5 i9) | +1.5 [+1.5 .. +4.4] | construction floor 13.30 | V-thin | reopen test 7.22 fails at L3 stream prices |
| 11 | settle-algebra (R2) | STOP | +1.3 [0 .. +7.4] | - | S | fused settle >= 0.102 ns/B vs 0.095 |
| 12 | band-record-floor BE (R5) | exact; saving +-0.1 bar vs R4 M lines | 0 [-0.9 .. +0.5] | 5.97-7.33 (realised) | C (component of #1/#2) | slot uops, refill latency, A-wireD |
| 13 | P8-SIMD K-T (R4) | STOP at realistic prices | 0 [-12.8 .. +2.5] | 40.9-56.2 (M + BE) | C | lane-step <= 1.23-1.33 ns at V6 |
| 14 | RIF static6 (R4 offset-rule-visits) | STOP as specified | 0 [<0 .. +7.4 free events] | 14.5-16.5 | V-wide | events <= 0.84 ns at lambda 0.52 |
| 15 | group-motion-lcp V5-D (R1) | pf STOP; direct UNDECIDED (-0.31..+0.40) | 0 | free parse A1 | copy | needs a free parse |
| 16 | adaptive-retained-set M2 (R3) | STOP | -2 [-3.3 .. +1.2] | ~18 | V-wide | link <= 6 ns + fused width test |
| 17 | F2 copy parse from runs (R1 oracle-price-list, R4 envelope, R5 parse-vs-ranks) | allowance; no constructor; gap-arithmetic class closed at 10 GB/s except intra-block chains (N1) | 0 now; the only 10 GB/s-scale room | allowance 72.0 (10 GB/s) / 133.7 (break-even) | copy | parse acquisition (central obstruction); anchors; per-phrase handling |
| 18 | i9 chase L3 premium "reversal channel" (R5 i9) | observation | 0 [.. <= 12.1 gross, 10T] | - | V | links <= 2.3 B/row or tour locality (P5, DE:20 exclude) |
| 19 | construction-lower-bound d_SS count lever (R4) | bound | 0 [.. <= 9.2-9.6 at floors] | - | C | gap tagging free, zero selection overhead |
| 20 | F1 Open events near i9 floors (R4 envelope) | CONDITIONAL envelope | constant-factor | - | all | <= 1.14x plausible floors (today 1.81x); R6 structure x floors frontier |

Members of group C (#1, #2, #4, #9, #12, #13, #19) replace the same Strips->Bands span: take the maximum. V-wide
(#5, #7, #8, #14, #16) act on the same visits: take the maximum. #3 composes with Open's construction freely and with
the forward family only after the (c, isucc) reorder (2.2-7.7 ms).

## Native lane: EMPTY

No item reaches one bar at its checked central with realised prices, and the user rule is "only with a checked
margin". Two notes for the principal:

**Standby admission rule for P10-SIMD K-T (the principal's P11.1/P11.4).** Admit only a decision micro-kernel, and
only if the principal wants a ~1-bar constant-factor construction gain (it cannot serve 10 GB/s: Strips->Bands has
no cap). Minimal harness experiment: in lane.rs, a gather-free K-T16 walk (2 x 8 lanes, transposed 16 B SoA loads
over the existing balanced pieces `bal1`), P10 prefix reuse with a scatter-free per-lane cache, scalar refill per
band, records emitted as today (flat q). Exactness `lane check CORPUS <cand>` 233/233 + CRC; counters: own lookups
4,961,365 x1, bands 827,858, paid lane-steps vs the R5 c1 recount (K16 W2 1.228x native), mispredicts per band.
Paired with Open C0 (~430 us/blk VM): **kill if walk + band control + records > 108 us/blk (0.252 C0)** with today's
fixed costs (Mv32 ~30 + pieces ~39 + balancing 15-35 us/blk), or all-in > 0.447 C0 (= exactly 1 bar at V6); a pass
is only CONDITIONAL (VM rejects only) and must also show cachegrind LL = 256 KiB L2 misses <= Open's elimination +
seal (65,603 on the P10 12-block set). Measured scalar prb3 is ~170 us/blk for that sub-span, so the SIMD kernel
must reach <= 0.64x of scalar. Expected value is under one bar.

**qfree A2 is a handoff, not a lane item:** it rewrites Open's Pass 1 thin path and wiring (Open-internal, as P10.3
ruled for the arena fusion). It belongs with split-flatq and the offline arena fusion in the typed-hole campaign
(seed W6-2), after U5 is decided.

## Closed routes (decisive bound, scope)

1. **10 GB/s through Strips->Bands, any constructor:** replaced 43.33-47.84 < 69.74 (no cap).
2. **Scalar forward simulation / scalar prefix reuse** (native): P9 1.35-1.8x Open's arena + elimination + seal;
   P10 prb 1.32-1.40x VM, 1.39-1.77x at i9 residency (R5). Family capped ~1 bar (P10.4). Scope: band-for-band
   constructions of Open's LIMIT-16 sealed bands.
3. **P8-SIMD K-T:** STOP at realistic prices (M + BE 40.9-56.2 vs V6 35.28; R4 check, R5 brf check).
4. **P10-SIMD K-T at >= 1 bar on measured prices:** needs control <= 9.6 ns/band at a 1.77 ns lane-step, or <= 2.3 ns
   at 2.85 (R5 i9 check); neither measured. Not a closure of the mechanism, a closure of the lane case.
5. **Fewer band records** (maximal bands, translation pieces, components): <= 3.55 ms (0.44 bar), <= 5.09 with
   skipped walks; piece/component records need per-visit resolution on 14.5% / 38.6% of m (R5 brf + check).
6. **Q-free chase (B):** -15.4 ms even with zero LRU penalty (75.34 vs 59.94); any row-coordinate representation of
   Q o G has >= (band n thin run) = 0.5436 m entries (P_1 wall, census-tour). Scope: LIMIT-16 retained set.
7. **Inverse-G wiring (A):** <= 4.3 ms at the stage anchor; reopen needs <= 1.41 extra uops/segment (N2) or the i9p
   wire_band price. Scope as 6.
8. **Two-coordinate induction:** Rauzy alternation in DI/ID/CH4/CH64 >= 152.7 ms LB (0.549 m steps just to reach
   links: 14.6 ms at 1 ns/step vs wiring 8.99); depth coordinates net <= -28.4; harvested composed maps <= 3.02 ms;
   pure itinerary-built tours closed only for interval-lookup tiles >= 2.65 ns (CONDITIONAL bound); hybrid residual
   ceiling 29.8-33.8 ms < 69.74 (10 GB/s scope) and sub-bar at mid once registration is charged (N3).
9. **Parse-vs-ranks:** frame L at 10 GB/s robust (B2 x 2.85 = 43.2 > 28.92; at L2 33.8 > 28.92); forced-select
   objective dead (W1 floor 14.43 > 11.07); frame R at 10 GB/s closed for one chain per block (>= 72.22 + parse) and
   for multi-block interleave (70.1-74.0 + >= 0.33 ns/phrase; N1). Scope: one-sided gap-arithmetic decoders.
   Break-even (133.7) CONDITIONAL.
10. **i9 chase-region CONDITIONALs** (R5 i9 + check): C-thin <= 7.30; skip-wiring margin -3.7..-6.6; V5-D pf STOP;
    lazy-claims DRAM scratch void by wall bandwidth (129.4 ms x4 > 107.15).
11. **Carried from R1-R4** (each with its own scope): visit-lower-bound (D1 13.85; A1 >= 0.493 m; local tours >=
    139.5); sadic-grammar 94.6 > 90.61; kempa-lz 236.6; compressed-permutation-ops (P_1 = 0.540 m); phrase-end-ranks
    17.4 > 11.07; cylinder-copies (registration); cut-orbit-copy-lengths; lex-phrase-starts 63.40 > 57.67;
    periodicity Q2 <= 0.975; streaming-induction online IMPOSSIBILITY; adaptive-retained-set; identifier-core and
    C-thin and RIF (lambda thresholds 0.563-0.83 vs 0.52); settle-algebra 0.1019 > 0.095 ns/B;
    construction-lower-bound (>= d_SS ~0.9M compositions); P4 LIMIT knee; P7 twins v2; tower (P10.3).

## Untested premises (each with the number that decides it)

- **U1. K-T16 gather-free lane-step, realised (i9).** >= 1 bar at V6 needs <= 1.77 ns with control <= 9.6 ns, or <=
  1.33 with <= 12.5. Decides #1, #2, #13 together.
- **U2. SIMD band control/refill** incl. reuse search, seeds and refill latency: <= 9.6 ns/band all-in (BE realised
  model 7.21-8.85; P10.4 scalar 10.1 before lane overhead).
- **U3. Scatter-free per-lane path cache** (P11.1): <= 0.10-0.50 ns per own lookup (R5-A2 allowance).
- **U4. A-wireD:** wiring fed lane-order band records: +-3.7 ms (827,858 x 4.45); no forward-family measurement
  covers it (the lane wires from a flat q).
- **U5. Open's wiring per-band price:** stage anchor 3.76 ns (8.99 ms, provisional VM) vs i9p wire_band 8.65 (12.85
  ms, H). Decides qfree A2 (0.54 vs 1.02 bar) and Open's per-band reference for every band-for-band comparison.
- **U6. Intra-block chains for copy decoders:** anchors at known text offsets without a walk, a select <= ~2.5 ns
  realised on a 4-8 B/run L2-owning table, per-phrase handling <= 1.3-5.3 ns (N1).
- **U7. Per-phrase handling of any copy decoder** (P10 analog): one mispredict per copy straddles 4.76 ns/run (R5
  check V5); 25 ns per copy excludes (V6).
- **U8. Hybrid tower output registration** (>= 0.5 ns store per tower-covered row, read-back unpriced) and T_c
  identification (0-9 ms).
- **U9. Lazy claims:** an L2-windowed scratch design with c_t <= 0.24 ns.
- **U10. lambda in situ** (literal-visit spell price): C-thin >= 0.82, RIF >= 0.83, identifier-core >= 0.563/0.82;
  lazy claims move 6.97 ms per ns.
- **U11. Stops-ledger item 14 beyond gap arithmetic:** B2 proves >= 1 select per maximal run for gap-arithmetic
  decoders; no bound yet for link-array (Open-class) or tower decoders.
- **U12. Pass-1 price:** stale 33.41 vs bottom-up 21.86 (P11.3) sizes every Pass-1-touching lever (#3, #4).

## Wave-6 seeds (changed premises that escape the closures; none duplicates an R6/R7 slug)

- **W6-1 intra-block-chain-consumer (copy route).** Changed premise: parse-vs-ranks Claim D (one chain per block)
  replaced by >= 8 independent gap-arithmetic chains inside one block sharing one L2-owning select table. Budget from
  N1: B2 + table 41.2-56.4 ms (MLP mix) or 64.2-79.4 (P9.3-realised select) against 72.0, so 2.7-5.3 ns per LZ77
  phrase (or +1.3..-1.3) for parse use, copies, chain stitching and per-phrase handling. Build-free first step: a
  <= 5 B/run select structure, its window-step census on the B2 stream, and the phrase-count penalty when sources
  must lie in finished chains. Depends on R7 cycle-certificate for chain anchors; the distinct question here is the
  table bytes, the realised select and the source restriction. Kill: realised select > 2.5 ns, table > 5 B/run at
  median r_b, or source restriction > +15% phrases.
- **W6-2 open-replumbing-bundle (handoff to the typed-hole campaign).** Changed premise: gate three Open-internal
  re-plumbings jointly instead of one by one: split-flatq (#3800, measured +0.87% wall ~ 2.3 ms x1) + inverse-G wiring
  A2 (2.6-4.3 ms at the stage anchor, 6.5-8.2 at i9p) + offline arena-into-Pass-1 fusion (<= 8.6). Against the
  haircut bar 9.63; A2 and split-flatq overlap on Q. First: decide U5 by an i9 split of wiring into rows and bands.
- **W6-3 B2-type bound for link-array decoders (theory).** Changed premise: extend B2 from gap arithmetic to decoders
  that build per-row links from runs (Open's class), as a residency bound on the i9 L2 (Open's link stream misses
  0.289 at 256K, sim_b2). If it holds at >= 1 L3-class event per maximal run, Links->Output is closed at 10 GB/s by
  residency, not price. Check overlap with R6 identifier-io-bound before launching.
- No new construction-family seed: that family is now decided by U1/U2 measurements, not derivation.

## Corrections the MANIFEST should carry (data for the principal)

- R5 qfree-consumer: (A) price-hinged STOP, realistic <= 4.3 ms pf at the stage anchor; ~1 bar only at i9p wire_band
  8.65; reopen line <= 1.41 extra uops/segment at the stage anchor (the check's "<= 3 uops" gives 7.16 < 8.05).
- R5 parse-vs-ranks: frame-R residency rescue is B2 + table 70.1-74.0 ms at 8 blocks/core (simulated miss
  0.78-0.87), not 80.4; it closes with >= 0.33 ns/phrase of parse handling; intra-block chains remain open (N1).
- R5 two-coordinate: the hybrid residual omits per-row output registration; mid 0.49-0.79 bar after a 0.5 ns store
  (N3).
- R5 i9-residency: P10-SIMD K-T not lane-admissible (agrees with its check).
- R5 band-record-floor: BE saves +-0.1 bar; A-wireD +-3.7 ms unpriced (agrees with its check).

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/RANKING
timeout 170 python3 -B sim_b2.py 9 26 43 56 365 386 403 423 > sim_b2.jsonl   # ~1 s; oracle isa for visit order only
timeout 170 python3 -B arith.py > arith.out                                  # ~1 s; reads sim_b2.jsonl, block-costs.tsv
```
