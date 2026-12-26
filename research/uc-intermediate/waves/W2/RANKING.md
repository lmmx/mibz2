# W2 ranking, native-lane admission, closures, closure status, W3 seeds and completeness critique

Ranker and completeness critic for wave W2 of `uc-intermediate`, 2026-12-26. Units are x1 ms (MODEL s0). The
destination gap is 108.8-130.1 ms x1 (single 0.385 / composed 0.322 wall per x1 ms), the bar 9.80 ms x1 net, the
traffic need <= 3.39 B/B (2.88 at 85% of peak; 0.5.35 measured 4.121, the baseline every B/B delta below is taken
against). **The ranker read no HELD block**: the one E0 spot-check asserts TRAIN ids.

Inputs read:
- `README.md` (rules 1-9);
- `model/MODEL.md` s0-s7 and its Corrections (1.956 ns removed-visit credit with links kept; L3 4.45 ns already
  MLP-inclusive; LZ77 K units);
- `model/CLOSURES.md` (W1 rows);
- `waves/W1/RANKING.md`;
- W2 files: `spi--check.md` (whole), `RESCUE.md` (whole), `cables-multi-offset--check.md` s0-s2,
  `destination-ledger.md` s0, s4-s8, s10.5-s13, `w1-held-verify.md` s0, `retained-set-frontier.md` RSF-1 and s9-s11,
  `literal-construction-share.md` s6 (LBM), `distinct-residency.md` s6.0-s6.3, s8 and s9, `overlay-traffic-stack.md`
  s4.1, `spi-consumer.md` s8.1, `STATE.md`;
- the worker summaries and checker verdicts handed to the ranker (counts and prices quoted below come from them and
  from the named sections);
- `model/inputs/pic-map_stops-c.md` L244, L245 and L257 (to verify the rescue's N7 attribution).

Not read in full: the remaining sections of the inventor files, their kernels and scripts, `map/open-route.md`,
`census/out/`, the rest of `model/inputs/`, and the prior campaign's `principal/notes.md` and R10 file. Every quote from
these comes through a W2 file that cites it; s7 lists this as a gap.

## Ranker spot-checks (E0 TRAIN plus arithmetic; script in the appendix)

1. **Anchored parse, implemented independently of `destination-ledger/anchored.py`.** The greedy parse takes its
   sources only from the parse's own earlier phrase starts. Here the best source is the nearer held rank on either
   side, the LCP comes from a sparse-table range-min over the cyclic `lcp`, and each match is capped at n - i.
   - TRAIN blocks 0 and 37: z_anchor 23,268 / 26,847, literal phrases 89 / 88, phrases >= 64 B 2,200 / 2,529.
   - These are identical to the inventor's `out/anchored-train.jsonl`, whose ratios to greedy z (20,083 / 23,451)
     are 1.1586 / 1.1448.
   - The `lcp[k]` = LCP(rotation sa[k-1], rotation sa[k]) convention was verified on 50 random rows per block.
2. **Destination ledger.** `python3 -B ledger.py` (0.09 s) reproduces `destination-ledger/out/ledger.txt` byte for
   byte.
3. **spi--check arithmetic.**
   - Checked central = 110.42 - 1.3 x (23.57 + 386.54) = **-422.72**; guarded: 110.42 - 1.3 x (23.57 + 393.16) =
     -431.33.
   - Consumer ceiling = 110.42 - 1.3 x 23.57 = **79.78**.
   - Admission line = (110.42 - 9.80) / 1.3 - 23.57 = **53.83**.
   - `out/FROZEN-forecast.txt` hashes to `1cfae921...5e63`, as recorded.
4. **Rescue N7 attribution, checked against the source rows.** L245 (uniform-64 one-pass dispatch) is a KILL, binding
   XFER: the one-thread fresh gain does not transfer to four threads. L257 puts LONG-visit work at about 14.5-14.8 ms
   x1, of which control flow is 6.3-7.1. L257's "all visit work" means the 6.83 M LONG visits on x4 (1.708 M x1), not
   all visits. The rescue's conclusion stands: Open cannot claim the 8.99 ms x1 wide-slot credit.

## 0. Verdict

- **Native lane: empty.** No W2 body was independently checked at a central net of 9.80 or more. The best checked
  body is TBC-L32 (co-travel cables), at **+4.63** on TRAIN and +5.06 on x1 HELD. That is tau = 0, the most favourable
  value of its unmeasured term, and it is checked as a STOP.
- **SPI closes as built, checked.**
  - The integrated checker reproduced the forest kernel and the cell kernel bit for bit under E1. It composed the
    best constructor with the checked consumer, exact on 233/233 x1 and 119/119 distinct blocks, HELD included.
  - It froze a forecast before reading HELD, and HELD agreed: x1 -418.9 against TRAIN -422.72.
  - It found a memory-safety defect in the best constructor on valid input and repaired it, at +6.62 ms.
  - The best malformed-safe constructor costs **393.16 ms x1, 7.3x the 53.83 admission line**. Measured instruction
    issue alone is 153.4 ms.
  - The consumer stays a component. Its ceiling at a free constructor is 79.78 (checked convention) or 52.62 (rule-4,
    with W1's fixed constructor terms). It is not a body.
- **Every other W2 body is sub-bar or a STOP**, and 23 of the 35 are unchecked. The positive centrals are:

  | body | central | status | note |
  |---|---:|---|---|
  | R4 2 MiB scratch pages | +3.8 | unchecked | owner lever; -2.0 on distinct |
  | literal-share ceiling | +6.71 | unchecked | an instrument, not buildable |
  | overlay stacks S1-S4 | +0.41 to +0.72 | unchecked | traffic elements |
  | Body A, re-signed | +0.19 | unchecked | |

  In-scope positive elements compose to **at most ~6.5 ms x1** (TBC 4.63 + FWA 1.60 + S4 0.72 + Body A ~0.4, at
  c = 0.88, tau = 0), and to ~2.4 without TBC. That is 2-6% of the gap.
- **Traffic.** W2 has the first zero-decode compositions under the cap, both unchecked:
  - S3 = A2 + O1 + O2 + O3 + QueueTape: 3.354 B/B, cap 83.0 ms wall;
  - S4: 3.147 B/B.

  Layout alone (worker-lived overlays) is floored at 3.416 / 3.606 B/B. If the fault-traffic coupling transfers, a
  coupling-neutral destination needs 2.55-2.73 B/B, and no in-scope layout reaches that.
- **Destination.** On the frozen arithmetic, the in-scope destination is closed in every corner except one. The
  exception needs every non-lane family at its overlapping paper ceiling at the same time, which W2 refutes as
  realistic, and a copy-phrase length acquisition of at most about 0.1-1.9 ns a phrase (s5). The copy-phrase lane
  (F2) is formally open **at the bar**: its rule-4 window is 14.1 ns a phrase, about 6.4-7.7 ns for the copy length
  after R10's resume floor and one or two source probes. No wave has examined a length mechanism.
- **Coverage.** 35 W2 bodies and ceilings across 8 body-bearing angles (`w1-held-verify` and `destination-ledger`
  price none).
  - Checked by reproduction: 8 (B1, K-iii, the SPI consumer's exactness, TBC-L32, MOC-32, MOC-16, MOC-4, TBC-S).
  - Accepted by the checker on the inventor's floors: 4 (K-ii, K-floor, B2, B3).
  - Unchecked: 23.
  - The rescue critic found no strong or plausible escape in any of them.

## 1. Ranking by checked net

"Ranked net" is min(worker central, checker central) for checked bodies, and the worker central for unchecked ones.
Gap share is the share of 108.8-130.1 closed by the ranked net (0 when it is negative), with the free ceiling in
brackets. Traffic is B/B against 4.121, credited by the frozen MODEL s4 rule; negative is better.

### 1a. Ceilings and instruments (not bodies; listed so they are not mistaken for bodies)

| key | angle | worker [lo, hi] | checker [lo, hi] | ranked | status | gap share | traffic; WS KiB/blk | note |
|---|---|---|---|---:|---|---|---|---|
| SPI-consumer (constructor free) | spi-consumer | +52.62 [41.10, 74.14], with W1's 34.2 fixed terms | +79.78 [60.00, 113.03] (fixed terms absorbed by the forest kernel; 1.3x on the consumer) | **+52.62** | ceiling; exactness and refusals checked | 40.4-48.4% (79.78: 61.3-73.3%) | -0.40 write misses uncredited (needs constructor WS); 532 | needs a constructor <= 53.83 ms x1 checked (77.05 at 1.0x). None exists: the best is 393.16. As a destination route it leaves 84.5 ms of lane and fits no corner |
| CEIL (free literal pre-merge) | literal-construction-share | +6.71 [6.16, 7.27]; 9.02 uncalibrated | - | +6.71 | ceiling, unchecked | 5.2-6.2% (uncalibrated 6.9-8.3%) | 0; -43 | the literal share of arena + eliminate + seal + wire. It closes the family below the bar |
| R2 (cliff overlay) | distinct-residency | +0.91 [0, 0.91] | - | +0.91 | ceiling, unchecked | 0.7-0.8% | ~0 | frozen s4 value of 3 cycles a line. Premise correction: rescue s5.2 (the queue liveness premise is stale; the binding obstruction is wiring's write order) |

### 1b. Bodies

| # | key | angle | worker net [lo, hi] | checker net [lo, hi] | ranked | status | gap share: net (free ceiling) | traffic B/B; WS | note |
|---:|---|---|---|---|---:|---|---|---|---|
| 1 | TBC-L32 | cables-multi-offset | +5.72 [-3.07, +10.00] | **+4.63** [-4.54, +10.36]; HELD +5.06 | **+4.63** | **checked; stop** | 3.6-4.3% (free-event pool 15.9: 12.2-14.6%) | +0.01; 79 | tau = 0 is the most favourable value. Charges the checker added: U1-U4 and the RLE1 clear. At tau 0.30 the net is -3.29 |
| 2 | R4 hugepage scratch | distinct-residency | +3.8 [0.4, 5.0] | - | +3.8 | unchecked; sub-bar; **owner lever** | 2.9-3.5% | ~0 | distinct -2.03 x1-eq. Needs B5 for the madvise FFI. THP mode on the i9 unknown |
| 3 | MOC-32 | cables-multi-offset | +4.83 [-5.52, +10.33] | **+3.72** [-6.99, +10.75]; HELD +3.98 | +3.72 | checked; stop | 2.9-3.4% (15.9) | +0.01; 79 | offsets grow at 99.99% of probes |
| 4 | MOC-16 | cables-multi-offset | +4.17 [-8.39, +10.70] | **+2.75** [-10.25, +11.22]; HELD +2.69 | +2.75 | checked; stop | 2.1-2.5% | +0.01; 79 | |
| 5 | TBC-S | cables-multi-offset | +2.95 [-4.47, +6.12] | ~+2.3; bound <= 5.15 for any quanta | +2.3 | checked (quanta not re-simulated); stop | 1.8-2.1% | +0.01 | the sentinel loses 71% of the chase saving |
| 6 | S4 (S2 + QueueTape) | overlay-traffic-stack | +0.72 [-0.32, +1.62] | - | +0.72 | unchecked; sub-bar (traffic element) | 0.6-0.7% | **-0.974 (3.147)**; 882 | carries both the O4 recompute hazard and QueueTape's +0.13 B/B counter-cost once the worker set fits |
| 7 | S3 (S1 + QueueTape) | overlay-traffic-stack | +0.67 [0.18, 1.39] | - | +0.67 | unchecked; sub-bar (traffic element) | 0.5-0.6% | **-0.767 (3.354)**; 983 | under 3.39 on every attribution; cap 83.0 ms wall. 100/117 TRAIN fit; distinct 0/60 (mean f 0.591) |
| 8 | S2 (S1 + symbols in edges) | overlay-traffic-stack | +0.45 [-0.19, +0.74] | - | +0.45 | unchecked; sub-bar | 0.3-0.4% | -0.705 (3.416); 1,149 | recompute fallback; late-refusal rate off Wikidata unknown |
| 9 | F-worker-lived (family bound) | overlay-traffic-stack | +0.45 [-0.19, +0.74] | - | +0.45 | unchecked; stop | 0.3-0.4% | floor 3.416 / 3.606 | interval-graph floor; the wiring-stage live set binds on 99/117 blocks |
| 10 | S1 (O1 + O2 + O3) | overlay-traffic-stack | +0.41 [0.33, 0.53] | - | +0.41 | unchecked; sub-bar | 0.3-0.4% | -0.512 (3.609); 1,249 | hazard-free. B5 for the strip and bitmap views |
| 11 | O1 FlatEdges | overlay-traffic-stack | +0.20 [0.10, 0.25] | - | +0.20 | unchecked; sub-bar | 0.2% | -0.358 (3.763, A2 included); 1,313 | demand-zero growth, not `resize` (L83) |
| 12 | W1-A re-signed (LIMIT 24) | distinct-residency | +0.19 [-0.54, +0.71] | - | +0.19 | unchecked; sub-bar | 0.1-0.2% | ~0 | distinct +1.71 x1-eq; flips at p* 1.741 |
| 13 | RSF-6 per-block class choice | retained-set-frontier | <= +0.10 [0, 0.44] | - | +0.10 | unchecked; stop | 0.1% | - | a selection ceiling, even with a free oracle |
| 14 | O5 LUT in edges | overlay-traffic-stack | +0.05 | - | +0.05 | unchecked; sub-bar | 0 | -0.047, not frozen-admissible | MODEL WS-list question |
| 15 | FS-SymBuf | overlay-traffic-stack | 0.0 [-0.5, +0.17] | - | 0.0 | unchecked; stop | 0 | - | dominated by O1 |
| 16 | LBM literal pre-merge | literal-construction-share | -0.81 [-8.18, +4.51] | - | -0.81 | unchecked; sub-bar (killed constructor-first) | 0 (6.71) | 0; +90.6 | constructor 12.50 raw, structural floor 2.76 |
| 17 | SPI-composition | spi-consumer | -5.92 [-5.92, +6.79] | - | -5.92 | unchecked; stop | 0 (RSF induction-free B 18.2: 14.0-16.7%) | - | closed twice: 0.826 m unshared here, 0.73 m shared in RSF-2 |
| 18 | R1 packed links | distinct-residency | -8.4 [-12.4, -4.7] | - | -8.4 | unchecked; stop | 0 (2.09) | -0.0005; -34 | meets W1's one-load < 4 B reopen shape and still loses |
| 19 | MOC-4 | cables-multi-offset | -6.24 [-28.21, +6.12] | **-8.93** [-31.73, +7.13]; HELD -9.59 | -8.93 | checked; stop | 0 | +0.01 | probes exceed the coverage they buy |
| 20 | R3 sliced chase, re-priced | distinct-residency | -10.3 [-59.3, +7.6] | - | -10.3 | unchecked; stop | 0 (perfect residency 18.2: 14.0-16.7%; free park at in-slice central 8.0) | 0; 8 | break-even park <= 0.86-0.88 ns against 2.0 [1.0, 5.7] |
| 21 | RSF-1 SPI(',[') | retained-set-frontier | -28.15 [-183.7, +20.4] | - (ranker arithmetic below: about -277 / -404) | -28.15 | unchecked; worker said sub-bar, **now a stop** | 0 (+61 class) | ~+1.3-2 estimate; ~2,690 | its 2.85 ns a cell sits under the checked 11.07 ns an event |
| 22 | RSF-4 depth cap ,/64 | retained-set-frontier | -29.02 [-183.57, +20.13] | - | -29.02 | unchecked; stop | 0 | no credit | its gain is only >64 B spelling, which a format change captures |
| 23 | RSF-2 composition on R' = R u X_c | retained-set-frontier | -38.65 [-227.99, -3.85] | - | -38.65 | unchecked; stop | 0 (18.2) | no credit | exact count 1.310 per thin run = 19.36 M x1 |
| 24 | RSF-3 hybrid (w>=8; S u R) | retained-set-frontier | -53.98 [-202.03, +0.20] | - | -53.98 | unchecked; stop | 0 | no credit | N3 exchange rate >= 2.07 ns a saved event |
| 25 | K-floor (idealised lean K-iii) | spi-cell-kernel | -86.1 [-259.7, -22.9] | inventor floor accepted | -86.1 | stop (argument accepted) | 0 | no credit | unbuilt; a lean 40 Ir a cell is an enumeration, not a measurement |
| 26 | K-i level-synchronous sorted batches | spi-cell-kernel | <= -86.1 | - | <= -86.1 | unchecked (argued); stop | 0 | - | ordering alone costs >= 81.5 ms |
| 27 | B3 level-sync frontier | spi-forest-kernel | -181.4 [-400, -45.2] | inventor floor accepted | -181.4 | stop | 0 | - | the rescue replay shows level order raises misses (0.356 against 0.315 an event) |
| 28 | B2 chain compression | spi-forest-kernel | -264.2 [-760, -26.59] | inventor floor accepted | -264.2 | stop | 0 | - | chain sharing 1.162 |
| 29 | RSF-5 run heads | retained-set-frontier | -329.29 [-659.38, -199.10] | - | -329.29 | unchecked; stop | 0 | no credit | 5.67 r events |
| 30 | B1 run-forest DFS (as shipped) | spi-forest-kernel | -259.41 [-644.84, -26.59] | **-422.72** [-652.41, -105.79]; HELD -418.9 | -422.72 | **checked; stop; not malformed-safe** | 0 (79.78) | >= +2.37 (lower bound); 1,591 | arena overflow on valid comma-dense blocks (checked build panics, unchecked segfaults) |
| 30g | B1 guarded (fk2) | spi--check | - | **-431.33** [-665.32, -106.62]; HELD -427.5 | -431.33 | checked; stop; malformed-safe | 0 | >= +2.37 | guard +6.62 ms. All 27 adversarial cases controlled |
| 31 | K-iii cell DFS | spi-cell-kernel | -520.2 [-733.4, -248.8] | **-638.8** [-1072.5, -172.2] | -638.8 | checked; stop | 0 | no credit; 1,428 | 12.66 ns a cell. Cell issue alone is 224.8 ms |
| 32 | K-ii bucket worklist | spi-cell-kernel | -681.7 [-943.3, -320.0] | inventor measurement accepted | -681.7 | stop | 0 | no credit; 1,801 | the frontier is thin: 33 cells a drain |

**Ranker arithmetic (not a check) for RSF-1.** Price its 27.29 M x1 cells at the checked SPI event price (11.07 ns,
spi--check s3.3) and take the forest kernel's measured terms in place of the 2.85 ns cell and the W1 fixed terms:
- merge 15.549 M runs x 4.10 = 63.8;
- front 3.10;
- path-buffer dictionary 0.57;
- word meta 0.86;
- roots 0.42;
- composition 1.05.

The constructor is then about **371.9 ms**:
- net 127.12 - 31.93 - 371.9 = **-276.7** at 1.0x on RSF's own basis;
- 110.42 - 1.3 x (23.57 + 371.9) = **-403.6** in the checker's convention, borrowing the ',' consumer.

RSF-1's own verdict, "sub-bar, E1 open", depended on that E1. The E1 now exists and fails by 6x, so RSF-1 is a STOP.

### 1c. W1 survivors whose standing W2 changed

| W1 key | W1 ranked | W2 evidence | standing now |
|---|---:|---|---|
| A, short-context LIMIT 24 | +0.52 | x1 HELD +0.61 [-0.23, +1.04], 0 refusals (w1-held-verify); re-signed with the I7 premium +0.19 (distinct-residency); distinct HELD +1.18 x1-eq with 3 cap refusals, against frozen +5.49 | sub-bar on x1. Fragile on distinct: needs a cap-safe pre-front predicate (w1-held-verify NQ3) |
| C QueueTape | +0.2 | HELD -0.324 B/B over 0.5.38, 74/116 under the cliff (TRAIN 88/117); now inside S3 | a traffic element of S3/S4. Counter-cost +0.13 B/B once the worker set fits (overlay s3.5) |
| TBC-8 | -0.32 | exact x1 +0.09 [-16.89, +9.35], tau 0 5.90; W2 family check best 4.63 / HELD 5.06 | the family is closed (checked) |
| B1 / B2 SPI(',') | -98.94 / -63.63 | exact 233-block x1 -96.84 / -60.78 at W1 prices; measured W2 constructors -422.7 to -638.8 | closed (checked), now by measured kernels |
| B-qc-tape-over-arena | -3.1 (3.294 B/B) | S3 reaches 3.354 at +0.67 with zero decode | dominated as a traffic route |
| B1 phase-partitioned chase | -35.0 (32 KiB), -17.1 (256 KiB) | re-priced at the measured residency value (0.68 ns a row, against W1's 0.15): -10.3 [-59.3, +7.6] | still a stop; free-park ceiling 8.0 at the in-slice central |
| interval-maps I6 (literal-band law) | fact | exact on HELD 116/116 and 59/59; its construction share is 6.71 (CEIL) | a composition fact; the S2 family is closed |
| FWA | +1.60 | not re-examined in W2 | unchanged and still unchecked. With TBC it is the largest in-scope CPU element. Compatibility with O2 (strips written directly by the front) is unexamined |

## 2. Cross-angle findings

1. **Every W2 binding term is of one of three kinds** (rescue s0):
   1. a per-event floor at the cheapest measured exact operation;
   2. a removable pool whose free ceiling is under the bar;
   3. a frozen accounting rule.

   | binding term | family |
   |---|---|
   | SPI forward walk: 11.07 [6.06, 15.34] ns an event (73.6 Ir, 0.59 mispredicts, 0.39 L2 misses), checked | kind 1 |
   | cables: >= 3 data-dependent branches an event, 12.1-12.4 ns | kind 1 |
   | literal share 6.71; perfect link residency 0.68-1.05 ns a row, below one 2.9 ns radix pass | kind 2 |
   | overlay CPU at the s4 rule of 3 cycles a line | kind 3 |

   No escape changes any of them: order, layout, coordinate and division of labour were each priced, and the
   decisive ones were measured. That is the common shape of W2.
2. **A per-run access law now holds across every frame examined.** Every exact lane built or priced spends at
   least one data-dependent L2-or-worse access per run or cell:
   - Open: 0.59 L2-missing events a run;
   - SPI: 1.11-2.35 L2-missing accesses a run (cell kernels K-iii, K-ii), or 0.39 L2 misses an event at 1.84
     events a run (forest, checked);
   - F2: at least 0.38 resumes a run at >= 1.643 probes each.

   The rescue replay adds that, for the SPI walk, no order (depth-first or level) and no layout (K or F) goes below
   0.229 L2 misses an event on any block, and that level order raises misses by 4-13%. Destination corners B-D need
   a lane at or under about one such access a run, all in (destination-ledger s10.6).
3. **One question was closed twice from different sides.** Inducing Psi_X from Open's Psi_R was closed by the
   spi-consumer census (0.826 m unshared steps) and by RSF-2 N6 (0.73 m shared, exact). Neither file cites the
   other; CLOSURES should.
4. **For copy phrases the source has become the cheap part, and the length the unexamined one.**
   - The anchored parse (1.154 z, reproduced here independently) turns source discovery into a held-anchor
     predecessor query.
   - The rescue's structural-length analysis (s4.6) shows that a precomputed co-travel depth costs >= 0.90 r
     dependent accesses (>= 15.3 ms x1).
   - So any length mechanism must touch only the boundaries copies actually cross, 0.38 resumes a run.
5. **Checkers found the malformed-input and exactness defects; inventors did not.**
   - The B1 arena overflows on valid comma-dense blocks inside Open's own r/n admission band. The checked build
     panics and the unchecked build segfaults.
   - The cables exactness argument omits W1's RLE1 clear: 289 of 2,041 synthetic copies are wrong without it.
   - The SPI consumer's E1 port aborts on valid blocks with 256 <= V <= 8,192 (chase dispatch only for 14-18 bits).
   - Lesson: constructor checks need comma-dense valid text that maximises fan-out (spi--check cases 30-36). Copy
     bodies need RLE1-edited ranks in their exactness argument.
6. **The regime inverts again for every family, and residency follows m, not the corpus.**
   - On distinct, SPI is 2.44x worse a block, the cables' best is 2.11-2.25 x1-eq, and the overlays fit 0/60.
   - x1's 12 highest-m blocks carry +0.094 ns/B of residency excess against +0.121 on distinct at equal m.
   - W1's distinct residual was 37% a unit mismatch. Like for like it is 0.278-0.345 ns/B, with 0.083-0.099 ns/B
     (0.37-0.44 ns a retained row, 17-21 x1-eq ms) still unattributed.
7. **The spelling-basis dispute is the largest modelled uncertainty, and E1 cannot settle it.**
   - The two bases are MODEL rule 4 at 14.8 ms of removable spelling against the cost map's 31.5. The choice moves
     the SPI ceiling by about 12 ms and the F2 destination window by about 2.9 ns a phrase (rule-4 against s1).
   - spi-consumer's E1 reproduces Open's spelling issue plus mispredict cost at 31.94 ms. The dispute is therefore
     about DRAM-write hiding, which Cachegrind does not model: it needs an E3 PMU reading.
8. **Attributions and premises corrected (rescue s5).**
   - N7's 8.99 ms x1 wide-slot spelling credit is not available to Open (L245, L257, CSP), so it must not be
     deducted from SPI budgets.
   - The "aliased Links refuted by fallback liveness" premise is stale for the queue in 0.5.38: the queue's only
     reader is wiring. The binding obstruction is wiring's write order.
   - Spare link bits exist on all 233 x1 and 119 distinct blocks (cables check s8): N10 is refuted, in the
     family-favourable direction.
9. **Held-out discipline worked.** spi--check and the cables check froze their forecasts before HELD, and every HELD
   result landed inside them. W1's 43 held-out predictions came back 39 confirmed and 4 out of band, with no verdict
   change (s4.3).

## 3. Native-lane admission

**Empty.** Admission (README rule 8; MODEL s0) needs an independent check at central >= 9.80, exactness, malformed
safety and worthwhile whole-call potential.
- **TBC-L32** is checked, exact (with the RLE1 clear) and malformed-safe, at 4.63 (HELD 5.06). That is about half
  the bar, at the most favourable tau.
- **SPI bodies are exact; the guarded B1 is malformed-safe.** They are checked at -431 to -639.
- **The SPI consumer** is the only W2 object above 9.80, and only as a ceiling with no admissible constructor.
- **No unchecked body is check-worthy.** None has a worker central of 5.9 or more except the literal ceiling, which
  is an unbuildable instrument (its body LBM is -0.81), and R4 is an owner-reserved page-size lever at +3.8.
- **The traffic elements S3/S4 are not bar-admissible on CPU** (+0.67 / +0.72). They are candidates for a later
  native traffic A/B, a hardware and owner handoff with B5 obligations, not the native lane.

## 4. Closures

### 4.1 New rows for the closure atlas (CLOSURES.md format; the principal owns the file)

"checked" means an independent checker reproduced the counts and the verdict. "inventor-only" means the STOP rests on
the inventor's exact counts, priced with MODEL, unchecked.

| family | binding cost | scope | status | reopen only if |
|---|---|---|---|---|
| SPI constructors that walk the run graph forward (cell DFS K-iii, bucket worklist K-ii, level-synchronous K-i/B3, run-forest DFS B1, chain compression and fast-forward B2; supersedes the W1 SPI row's status) | events >= 1.838 r (28.58 M x1 TRAIN; 28.648 M exact over 233 x1 blocks; 1.947 r x1 HELD; 2.17 r distinct HELD) x a measured **11.07 [6.06, 15.34] ns an event** (73.6 Ir + 0.59 mispredicts + 0.39 L2 misses, 0.20 of them on a dependent chain), plus merge 4.10 ns a run. Issue alone 153.4 ms x1 against the 53.83 admission line (77.05 at 1.0x). Any order or layout gives >= 0.229 L2 misses an event (rescue replay; level order +4-13%). WS 1,591 KiB > Open's, no s4 credit, >= +2.37 B/B | c = ',' (two kernels E1-reproduced) and ',[' (RSF, priced); x1 TRAIN + HELD, distinct DEV + HELD; exact 233/233 + 119/119 composed | **checked** (B1, K-iii; K-ii, K-floor, B2, B3 on accepted inventor floors; K-i inventor-only; residency law inventor-only) | E1 on TRAIN, malformed-safe, of: (1) <= ~20 Ir an event, ~0 mispredicts, L1-resident per-event state (records <= ~4 B a run), merge <= 22 Ir a run; or (2) work per distinct word <= ~62 ns (0.863 M x1) or per piece <= ~34 ns (1.577 M); or (3) events <= ~0.13 r at 11.3 ns. Order or layout alone cannot (it needs <= 0.10 L2 misses and <= 8 Ir an event together). Per-trie-node work (1.235 r, 1.49x fewer events) cannot at the measured event price. Distinct also needs <= 1.79 ns per Open visit (measured 22.65). Checks must include comma-dense valid text (spi--check cases 30-36) |
| SPI composition: Psi_X induced from Psi_R, or from Psi_R' with R' = R u X_c (amends the W1 "X subset of R" row) | 97.1% of comma rows lie in thick runs (2.87% Open-retained); exact shared induction 1.310 events per thin run = 19.36 M x1 = 0.73 m (unshared 0.826 m, 14.13 Open visits a piece). Budget <= **0.94 ns an event** before any dictionary, 0.35 with copy-on-branch: below K-T16 (1.99-2.08) and the chase hop (1.10) | x1 TRAIN; DEV 12.8% retained | inventor-only (two independent inventors agree) | an exact induction with <= ~0.35 m events at <= 1.10 ns, or an event price <= 0.94 ns all-in |
| Retained-set frontier between X_c and R: byte classes (greedy multi-byte search included), hybrids with thin rows by width, byte or bucket, S u R, depth caps, run heads, per-block class choice | N1: E_fwd >= r for every X (each psi piece holds a forward cell). N2: branchings <= B_LR = 0.219 r (measured 0.086-0.126 r), so ~94% of events are dependent chain steps. N3: retaining thin rows costs >= 2.07 ns of budget per saved event. The frontier peaks at ',[' with a break-even of 1.867 ns a cell all-in, against the checked 11.07 an event. Per-block oracle <= +0.10 ms x1 | x1 TRAIN 117 (gen_fwd exact 468/468), DEV 12 | inventor-only | a cell <= 1.87 ns all-in (the SPI row's conditions), or an exact per-prefix-trie-node constructor at <= ~2.7 ns a node all-in |
| Literal-attributable construction share (I6 literal pre-merge into arena / eliminate / seal / wire) | free-ceiling 6.71 [6.16, 7.27] ms x1 (9.02 uncalibrated) < 9.80. Literal steps are 16.8% of steps at 94% of an average step's cost. Arena nodes fall 35.6% but arena cost only 11.3%. LBM constructor 12.50 raw / 2.76 floor. Joint construction + literal-visit ceiling <= 6.72 net (rescue: + CSP 3.6) | x1 TRAIN 117/117 (E0 C1-C5, E1 per-rank equality) | inventor-only | none in-family. A representation that also removes literal rows' wiring (>= 4.66 ms) re-enters retained-set width |
| Distinct residual read as residency (W1 I4; W1 seed S3) | residency explains 22-25% of the residual as stated (5-31% across price ends), under the 30% line. Against the corrected residual it is 35-43%, the largest single mechanism. W1's 0.48-0.54 ns/B was about 37% a unit mismatch (user-only ratio x user+sys model); like for like 0.278-0.345. Unattributed 0.083-0.099 ns/B | bundle 4cc6dcbb (E3) + LRU replay of 36 blocks (x1, x1-dense, distinct) | inventor-only | an i9 per-stage counter split, or an E1 per-function split at matched m (W3-S4), that puts >= 50% of the unattributed rest on one lane mechanism |
| Link and queue residency bodies (packed links, cliff overlay / aliasing, sliced chase re-priced, 2 MiB scratch pages) | perfect link residency <= 0.684 ns a row x1 (18.2 ms) / 1.047 distinct (49.4 x1-eq), both below one radix pass over the links (2.9 ns a record). Chase L2 misses = 0.766 m - 42,548 a block (capacity law; independent of the L3 share). Packed links: the 29-30 bit information floor leaves 2-3 bits, worth 0.05-0.08 ns a row, against 0.256 ns of RMW wiring. Cliff overlay <= 0.91 ms x1 under s4. Sliced chase break-even park <= 0.86-0.88 ns (x1) against 2.0 [1.0, 5.7]; a branchless park costs 1.18 ns a row against 1.10 | x1 TRAIN, 12 x1-dense, distinct DEV; replay validated against the film-block chase schedule and L261 | inventor-only | a residency body with no ordering pass and a positive per-hop gain at 12 lanes; a measured park <= 0.86 ns with near-zero in-slice L2 misses beside the page tape; an owner page-size decision (R4 +3.8 x1 gross, -2.0 distinct) |
| Co-travel cables in Open's frame, single- and multi-offset (TBC lanes and text order, MOC hp 4-32, sentinel flag, structural copy length, merged registration; supersedes the W1 TBC row) | >= 3 data-dependent branches an event (copier flag, walker registration, escape; +1 on R2 reversed) = 12.1-12.4 ns, above the all-in break-even (TRAIN max 8.06 at theta 8; HELD 12.04; distinct 3.5). The bar needs a removed-visit credit >= 2.78 ns (TRAIN) / 2.64 (HELD) against 1.956 [1.71, 2.386]. Offsets grow at 99.99% of probes and 44-60% leave the ±15 window at once (MO adds <= +0.0126 m at equal events). Free-event pool 15.9 ms x1. A structural length costs >= 0.90 r dependent accesses (>= 15.3 ms). Best TBC-L32 4.63 / HELD 5.06 at tau 0 | x1 TRAIN + HELD, distinct DEV + HELD; 177 blocks with every copy asserted | **checked** (counts reproduced to the visit on 13/15 variants; branch unpredictability priced at 3.65 ns, not measured) | an exact co-travel length source at <= 0.30 ns a run all-in; or a measured removed-visit credit >= 2.78 ns with wiring kept; or a measured event <= 8 ns all-in. Obligations: clear RLE1-edited ranks after edited_length; a non-destructive R2 MARK |
| Worker-lived overlay stacks against the traffic cap (disjoint-lifetime overlays of FlatSlice, strips, lit/one, symbols, LUT) | wiring-stage co-liveness (queue + links + bands + spill) binds on 99/117 TRAIN blocks: frozen B/B at the floor >= **3.416** (symbol recompute) / **3.606** (strict) > 3.39. Distinct floor 1,899 KiB, 0/60 fit. CPU is fixed by s4 (+0.2 to +0.72 ms x1). Symbol overlays hit fallback liveness (symbols live until the plan returns; `front_compact` at `src/placed/contiguous.rs:172`) | x1 TRAIN, distinct DEV | inventor-only | a change in the size of the wiring live set (packed links under S2: 3.38-3.41, rescue weak), or a Buffer-lived element (QueueTape: S3 3.354, S4 3.147, unchecked). This row does not close traffic |
| F2 copy-phrase lane as an in-scope **destination** route on the rule-4 spelling basis (disjoint, hard-floor or realistic non-lane), and on either basis with realistic non-lane | acquisition window (length + source + resume) on rule-4: Ad 1.91 ns a phrase (anchored 0.63), Ah 2.54 (1.18), Bd/Bh <= 0. Realistic non-lane: negative at every corner on rule-4, and 0.69 ns at A on s1. All are below R10's proved resume floor of 2.19 ns (1.643 probes, length and source given free). Ag and Bg survive R10 only; anchored Ag leaves 0.10 ns after one source probe, and is negative after the two-probe predecessor query | `destination-ledger/ledger.py` on frozen MODEL prices + R10 (ref `ph`); the ranker re-ran it byte-identically | inventor-only (arithmetic) | a measured acquisition under 1.91 ns a phrase (Ad, greedy with a one-probe source) or under 3.62 / 5.37 (Ag anchored / greedy); a measured c >= 1.0 on 10t_direct; an E3 reading that puts the spelling pool on the s1 basis. **F2 at the bar is not closed** (14.1 ns a phrase rule-4; 17.0 s1) |
| Run-head (toehold) macro scheme as a single-pass copy parse | 7,632,792 segments = 2.617 z; 49.96% of sources point forward (per block 0.473-0.536); its r SA/PLCP samples are not free | x1 TRAIN 117 | inventor-only | - |

### 4.2 Amendments to existing rows (for the principal)

- **W1 SPI row.**
  - Status becomes checked, with the binding cost of the first row above.
  - W1's "per-run events <= ~0.9-1.8 ns" reopen is replaced by the three spi--check conditions above.
  - "No class below 1.3 r" is false: block 145 reads 1.238 (w1-held-verify).
  - The consumer note becomes: checked 23.57 [18.29, 35.55] ms x1; ceiling 79.78 (checked convention) / 52.62
    (rule-4 with W1's fixed terms); spelling B is required (the shipped speller costs 50.06 Ir a visit on SPI words).
  - Psi-cover guard: sum of w x rawlen == n.
- **W1 "X subset of R" row.** Count: 15.53 M bound -> **19.36 M exact**. Reopen: <= 1.15 ns -> **<= 0.94** before any
  dictionary (0.35 with copy-on-branch). Cross-cite spi-consumer and RSF-2.
- **W1 TBC row.** Superseded by the cables row above. The native-A/B reopen is void: its best possible outcome,
  tau = 0, is already priced at 4.63 / 5.06.
- **W1 residency-scheduled chase row.**
  - Residency value 0.684 ns a row on x1 (W1: 0.15): free ceiling 18.2 ms at perfect residency, 8.0 at the in-slice
    central with a free park.
  - Break-even park <= 0.86-0.88 ns (x1), <= 1.21-1.22 (distinct).
  - A branchless park loses (1.18 against 1.10 ns a row).
- **W1 compressed-permutation row.** Packed links meet the one-dependent-load, < 4 B a row shape (3.69-3.75 B a row)
  and still lose (-8.4 ms x1). Add to the reopen: "and the bytes removed are worth more than the per-row RMW
  constructor (0.256 ns)".
- **W1 retained-set width row.**
  - The I7 premium, 1.20 [0.38, 1.77] ns per added wired row on blocks with m > 150K (0.72 below), applies to bodies
    that change the size of the wired table.
  - Body A on distinct HELD: 3/40 cap refusals (0.3-2.3% over the cap); x1 HELD +0.61.
- **MODEL s6 wiring variants (and pic-DECISION's "aliased Links refuted: fallback liveness").** Stale for the queue in
  0.5.38. The binding obstruction is wiring's write order: sequential byte-major queue reads against random-dst band
  writes. In-place aliasing needs dst-ordered wiring (closed) or a radix reorder (>= 75.7 ms).
- **MODEL s6 F2 row.**
  - The anchored parse costs 1.154 z (TRAIN 3,367,101 against 2,916,970) and makes the source a held-anchor
    predecessor query.
  - The length is unexamined.
  - The bar window is 14.1 ns a phrase on rule-4, about 11.2 for the anchored parse.
- **SPI budgets.** Do not deduct RSF N7's 8.99 ms x1 (rescue s4.2).

### 4.3 Held-out forecast outcomes

**W1's frozen held-out forecasts**, tested by `w1-held-verify` after it reproduced TRAIN exactly:
- **43 predictions: 39 confirmed, 4 out of band, no W1 verdict changed.**
- The four misses:
  1. P6: x1 forward events/r ',' 1.947 against 1.838 ±5% (+5.9%). This is file-position drift on a contiguous split
     (corr(ord, fwd/r) 0.41). The exact 233-block total, 28.648 M, is +0.2% over the TRAIN-scaled figure.
  2. P8: x1 non-jumped forward/r ',' 0.635 against 0.601 ±5% (+5.6%), adverse to SPI.
  3. P33: text-order theta-8 skip/m 0.336 against a 0.33 ceiling. It is favourable to TBC, and inside the band on all
     233 blocks (0.3193).
  4. P38: short-context Body A on distinct HELD +1.18 x1-eq against +5.49, caused by 3 cap refusals (-3.98). The
     accepted blocks reproduce DEV (+5.16).
- Confirmed, among others:
  - I6 literal-band law (116/116 x1 HELD, 59/59 distinct);
  - SPI exactness (580/580 + 348/348; T' == T 116/116);
  - the alternate-factorizations floors (0.8278 x1, 0.8916 distinct);
  - text-order recurrence failures 0 over 207,144,824 steps;
  - front-fused I1/I3;
  - the compressed-permutations identity (116/116);
  - QueueTape sub-bar (-0.324 B/B, 74/116 fit against TRAIN 88/117).
- Unframed TRAIN statements that miss on HELD, with no verdict impact:
  - the per-block minimum SPI counts (block 145, r/n 0.200);
  - V/m punctuation -5.2%;
  - several per-class ratios at +5-6.5%.

**W2's own frozen forecasts.**

| forecast | frozen | outcome |
|---|---|---|
| spi--check (sha `1cfae921...5e63`) | TRAIN -422.72 | x1 HELD -418.9 (guarded -427.5), distinct HELD -689.0; exact 116/116 and 59/59, 0 refusals. **Confirmed** |
| cables check | TBC-L32 4.6 ± 1.0, MOC-32 3.7 ± 1.0, family best <= 6, distinct best 2.2 ± 1.5 | 5.06, 3.98, 5.06, 2.11. **All inside** |
| destination-ledger H3(a): spi--check will not reproduce a constructor <= 77.05 and will check below 0 | | **confirmed** (386.54; -422.72) |
| destination-ledger H3(b): no W2 body checked at >= 9.80 | | **confirmed** |
| destination-ledger H3(c): a ranker recomputation of the rule-4 copy-phrase free ceiling lands in 83-101 | | **confirmed** at 92.2 (ledger re-run identical) |
| destination-ledger H1 (HELD counts: z/r, z_anchor/z, identifier-core shares, run-head forward share, resume and source rows) | | **untested** (no checker ran) |
| destination-ledger H2 (destination verdicts) | | consistent with every W2 check |
| destination-ledger H4 | | needs hardware |
| RSF s9 HELD predictions (c*_allin, E_fwd/r, branchings, B_LR, exchange rates, E_comp 1.31 ± 0.05) | | **untested**. The SPI verdict no longer depends on them |
| literal-construction-share, distinct-residency, overlay-traffic-stack | TRAIN forecasts only, no HELD bands | each asks a checker to reproduce on HELD. **Untested** |

## 5. Closure status against the destination ledger

**Criterion** (destination-ledger s7, adopted here):
- A family is closed when a proved or exact-census minimum count, times the cheapest measured exact-kernel price at
  the right residency, leaves its net under the bar, or under its destination need with every other family at its
  overlapping paper ceiling.
- The count must be reproduced on HELD by an independent checker, and the scope and reopen condition must be stated.
- The closure is *convincing* when the free ceiling is also under the line, and *provisional* when it rests on a
  modelled price, a VM timing or an unchecked count.

| frame class | status after W2 | type | what keeps it from convincing |
|---|---|---|---|
| per-byte traversal | n hops x >= 1.3 ns | convincing (MODEL s6) | - |
| separator words (SPI) | Destination: the free ceiling misses every corner (84.5 ms of lane left against the most generous 76.2). Bar: measured constructors 393-553 ms against 53.83, HELD-reproduced by an independent checker | **convincing as a destination route; checked closed at the bar** (its free ceiling 79.78 is above the bar, so the bar closure rests on measured constructor prices, not on the ceiling) | only reopen clauses that need a 7-11x change in per-event price or count |
| interval pieces / move structures (P8, P10, K-T16) | native 1.35-1.8x Open; 1.99-2.08 ns a lookup | convincing at the bar (prior) | - |
| grammars / induction | F2-contained; per-band construction | convincing (prior) | - |
| Open-type retained rows | at every modelled stage floor at once the lane residual is 82.7, against 76.2 at the most generous corner. Every W2 Open-frame element is sub-bar: cables checked at 4.63, the others inventor-only | provisional, conservative in direction: the i9 floors are issue floors, so measured stages can only cost more | T4 (c on 10t_direct), T5 (visit value: rule-4 against the cost map), T6 (chase hop derived, not measured on direct): all E3 |
| copy phrases (F2) | destination: see below. Bar: formally open | **open at the bar; destination essentially closed** | T1 (length acquisition) unexamined; T2 (consumer K) VM-only |

**How close the in-scope destination is to a convincing closure.** Reading destination-ledger s4.3 (re-run
identically here) with the anchored-source observation:

| non-lane assumption | spelling basis | where F2 stands |
|---|---|---|
| realistic (2.6-5.5 ms; the only non-lane savings any campaign has evidence for) | rule-4 | no corner has a non-negative acquisition budget |
| realistic | s1 | 0.69 ns a phrase at corner A, under R10's proved 2.19: **closed** |
| disjoint or hard-floor | rule-4 | greedy Ad 1.91 is under R10. Greedy Ah 2.54 leaves 0.35 ns above R10 for source and length, less than one L2 probe; besides, 62.7% of greedy sources are not held positions, and the only measured discovery costs 276 ns. With an anchored source, Ad is 0.63 and Ah 1.18, under R10. **Closed** |
| generous (every non-lane family at its overlapping paper ceiling at once; T3 refuted as realistic) | rule-4 | anchored Ag 3.62, i.e. **0.10 ns** for the length after R10 + one source probe, and -1.23 after the two-probe predecessor query the ledger itself describes. Greedy Ag 5.37 leaves 1.85 ns only if a greedy source cost one probe, and no mechanism provides that |
| generous | s1 | anchored Ag 6.11, i.e. **1.26 ns** for the length after R10 + two probes |

So an in-scope route to 83.88 ms would need all of:
1. every non-lane family at paper ceiling simultaneously;
2. probably the s1 spelling basis (an E3 question);
3. an exact copy length for about 0.1-1.3 ns a phrase, less than one L2 gather, by a mechanism no wave has
   proposed;
4. c >= 0.88 composition holding on 10t_direct;
5. traffic <= 3.39 B/B (S3/S4, unchecked), or <= 2.55-2.73 if the fault-traffic coupling transfers, which no in-scope
   layout reaches.

Each condition is individually unlikely, and (1) is refuted as realistic. **The campaign is one honest step from a
convincing in-scope destination closure.** Either the principal accepts T3's refutation, under which the in-scope
destination is closed now on both spelling bases. Or a length lower bound (W3-S1, part b) closes the remaining Ag
window formally.

**What remains genuinely open.**
1. **F2 at the bar.** The window is 14.1 ns a phrase on rule-4. That is about 11.2 for the anchored parse after its
   +15% records, and about 6.4-7.7 ns for the length after R10's 2.19 and one or two 1.33 ns source probes. No
   mechanism exists, but no bound closes it either. This is the only in-scope family that could still clear the
   bar.
2. **Hardware-only modelled terms.** T4 (c on direct), T5 (visit value / spelling basis), T6 (chase hop on direct),
   T8 (fault-traffic coupling) and the traffic elements S3/S4 on hardware. These belong to the principal and the
   owner: rule 1 forbids hardware runs in discovery.
3. **Owner levers**, which move the destination more than any in-scope family:
   - reused output: 70.2 ms x1;
   - SMT first-touch helpers: priced 42.0-53.5;
   - 16-64 KiB folios: priced 27.9-47.9;
   - 2 MiB scratch pages: +3.8.

   With reused output, every lane frame reaches at least corners A-B. This needs a `needs_louis` record on whether
   the fresh-contiguous-output contract may change. The destination ledger recommended one and did not write it; the
   ranker does not write shared state either.
4. **Unchecked W2 closures.** RSF, literal share, residency, overlay floor and the destination-ledger HELD counts.
   They make the closures above inventor-only, although no verdict in them is near its line except CEIL's
   uncalibrated 9.02.

## 6. W3 seeds

No rescue escape was rated strong or plausible. The two weak ones are not seeded:
- packed links under S2 straddle the cap at about -8 ms x1 of CPU, dominated by S3;
- the SPI depth-first walk fits only at the unfrozen 1.0x margin, with an independence no known mechanism delivers.

**W3-S1. Copy-length acquisition for anchored copies (the only formally open frame).**
- *Question.* The anchored parse holds 1.154 z phrases, each sourced at an earlier phrase start, so the source is a
  held-anchor predecessor query. Can each copy's length l = LCP(target, anchor) be learned exactly from facts a
  row-sparse decoder holds?
  - Budget at the bar: <= ~6.4-7.7 ns a phrase (14.1 ns rule-4 window; about 11.2 anchored after the +15% records;
    minus R10's 2.19 and one or two 1.33 ns probes).
  - Budget at the destination's last corner: <= ~0.1-1.3 ns.
  - Constraint (rescue s4.6): touch only the run boundaries that copies actually cross, 0.38 resumes a run.
- *Why new.*
  - R10 proves a resume floor with length and source given free.
  - The F2 row's reopen ("row-sparse decoders with <= ~10 ns non-walk resume acquisition") never had a length
    mechanism examined.
  - W2 made the source cheap (anchored parse, reproduced independently here).
  - W2 excluded the obvious structural lengths: a co-travel depth over the boundary forest costs >= 0.90 r accesses,
    15.3 ms; the offset recurrence costs 196.6 M source steps.
  - It is not the cables family: cables skip visits inside Open's frame, and keep its constructor and wiring.
- *Decisive test.*
  - **(0) Price the consumer in E1.** A wild-copy LZ77 consumer on the anchored records, Cachegrind at i9 geometry,
    gives an E1 K in place of P11.2's VM-only 7.2-8.1 ns. Each 1 ns a record moves the window by about 1 ns a phrase.
  - **(a) E0 census on TRAIN** (`destination-ledger/anchored.py` plus the captures):
    - for each anchored copy, the number of L-run and F-bucket boundaries the co-travelling pair (isa[target],
      isa[anchor]) crosses under psi before divergence;
    - the share of copies whose l is fixed by <= 1 or <= 2 facts held at the resume row (distance to the pair's next
      run boundary, run-head PLCP-type facts);
    - the F2 working set (run table + anchored records + anchor bit vector) against the 1,147 KiB credit line.
  - **(b) An R10-style cell-probe bound with l not given.**
  - **Verdicts.**
    - Close F2 at the bar if the minimum facts a phrase, at >= 1.33 ns each, plus R10 and the source probes exceed
      14.1 ns (greedy) / 11.2 (anchored).
    - Close the destination's last corner formally if they exceed 0.10-1.26 ns.
    - Advance to a constructor-first body only if >= 90% of phrases have a length fixed by <= 2 held facts, and the
      working set fits.

**W3-S2. Independent check of the zero-decode traffic compositions (S3, S4), and the coupling-neutral target.**
- *Question.* Is S3 (A2 + O1 + O2 + O3 + QueueTape, 3.354 B/B) exact and malformed-equal by source-level liveness
  proofs? Does it stay <= 3.39 B/B on x1 HELD under an independent replay that includes the ten-worker finish
  footprint (about 0.31 MiB a block, cold, outside the frozen WS)? Can any zero-decode layout reach the
  coupling-neutral 2.55-2.73 B/B (S4 reaches 3.147)?
- *Why new.*
  - It is the first composition under the cap without per-hop decode (W1's QC-B needed the decode, at -3.1 ms).
  - The interval-graph floor shows worker-lived layouts cannot get there alone (3.416).
  - Every overlay claim is inventor-only.
  - It does not reopen the output-residency row: it moves worker structures, not output.
- *Decisive test.*
  1. Reproduce `overlay-traffic-stack/ledger.py`, `floor.py` and `extras.py bb` on TRAIN. Freeze. Then run x1 HELD fits
     and B/B.
  2. Run an independent LRU replay at 10 workers with the finish footprint.
  3. Check each liveness claim against `src/`, citing lines:
     - queue sole reader `wire_fwd_edges_aa`;
     - `front_compact` at `src/placed/contiguous.rs:172` never reading the queue;
     - arena <= 17ns + 12 words (`endpoint.rs:633`, `out_scratch_flat.rs:513-516`);
     - the strip-cap refusal against `open.rs:752`.
  4. List the malformed-input equality obligations (error kind, block, bit) and the B5 items.
  - Kill if S3 exceeds 3.39 under any attribution, or any liveness proof fails. Otherwise it is the traffic element
    for a later native A/B: a hardware and owner handoff, not the native lane.

**W3-S3. Turn W2's inventor-only closures into convincing ones (independent HELD reproduction).**
- *Question.* Do the counts that carry W2's unchecked closures hold out of sample under an independent
  implementation?
  - RSF N1 (E_fwd >= r), N2 (branchings <= B_LR, 0.219 r), N3 (>= 2.07 ns a saved event) and N6 (E_comp 1.31 per thin
    run);
  - the literal share (L1-L5 and CEIL 6.71) on x1 HELD and distinct;
  - distinct-residency I3 (capacity law) and I5/I6;
  - destination-ledger H1;
  - the overlay floor (3.416 / 3.606).
- *Why new.* The closure criterion requires HELD reproduction by an independent checker. The SPI and cables closures
  meet it; these do not. CEIL's uncalibrated 9.02 is W2's nearest-to-bar unchecked number.
- *Decisive test.* RSF (s9) and destination-ledger (H1) have frozen HELD bands. For the others, freeze ±5% bands on a
  TRAIN reproduction first, then read HELD.
  - A count out of band by >= 10% in a body's favour reopens that row's verdict.
  - CEIL >= 9.80 at its calibrated central on HELD or distinct reopens the literal-share family.
  - Otherwise each row becomes "checked".

**W3-S4. Attribute the distinct residual's unexplained rest by E1 per-function simulation at matched m.**
- *Question.* Where do the unattributed 0.083-0.099 ns/B (0.37-0.44 ns a retained row, 17-21 x1-eq ms) sit? The test
  compares x1-dense blocks (12 TRAIN blocks, mean m 200,124) with distinct DEV blocks of equal m, on elimination,
  seal and spelling mispredicts per event (the candidate the residency replay cannot see), Huffman symbols per lookup
  (3.73 -> 4.04 bits a symbol, formula +0.015 ns/B) and dTLB.
- *Why new.*
  - W2 I4 shows residency follows m, not the corpus, so the corpus-specific remainder is not residency.
  - The count model embeds x1's mispredict rates.
  - The campaign question asks about blocks with many short contexts, and no priced mechanism for that regime is
    left.
- *Decisive test.*
  - Callgrind and Cachegrind (branch-sim, i9 geometry) of the shipped decode through the campaign harness (an
    isolated local build; not a benchmark), per function, on matched-m blocks.
  - If one lane stage carries >= 50% of the rest with a structural cause, frame a distinct-regime body (constructor
    first).
  - Otherwise close the regime question in CLOSURES.
  - State the bias: Cachegrind's branch predictor is not the i9's.
  - Relevance cap: distinct is not the destination corpus, and the whole term is at most about 21 x1-eq ms.

## 7. Completeness critique

**Not examined.**
- **Copy-length acquisition (T1).** No wave has examined it. It is the only in-scope frame still open (W3-S1).
- **Step the identifier core, copy the rest.** Destination-ledger NQ5; no body.
  - Ranker arithmetic in Open's frame, with links kept wired because the core needs them:
    - removing the 14.94 M x1 non-core visits saves at most 14.94 M x 1.956 = 29.2 ms;
    - copying 2.70 M non-core phrases at K 7.2-8.1 ns costs 19.4-21.9;
    - the free-acquisition ceiling is about 8.6 ms, or 2.4 at the 1.3x margin: under the bar.
  - It changes only if K's byte part hides under the DRAM write (T2), or a constructor restricted to the core exists.
    The latter is a retained-set question that N1 already bounds at >= r events for cell constructors.
- **Front-assigned coordinates (MTF-time or queue-time order).** Still unexamined since W1, apart from the rescue's
  remark that any time-order coordinate needs a renumbering of >= 75.7 ms. Also unexamined: factorizing through the
  word-level BWT, and Lyndon splitting.
- **The non-lane stages.** Huffman, front, magic, CRC and scheduling were examined by no W2 angle. Yet the
  destination corners depend on them: realistic 2.6-5.5 against paper 27.8-47.9 ms. They are outside the campaign
  question but decide whether any lane result can reach 83.88.
- **FWA (W1 +1.60).** Unchecked and not re-examined. Its compatibility with O2 (both change how strips leave the
  front), and TBC's spare-bit and lane needs against S3's layout, are unexamined. The ~6.5 ms composed figure assumes
  they compose.
- **Distinct for the overlay family.** 0/60 fit. It needs a change to queue or links size, and packed links (the one
  priced) give 2-3 bits.
- **K-i (sorted batches).** Argued only, and not listed by the checker. Its ordering floor (>= 81.5 ms) makes this
  harmless.

**Unverified (inventor-only, modelled, or estimated).**
- **The SPI consumer's E1 price (23.57).** Not independently re-measured: spi--check checked its exactness and
  refusals and reused its price. Its 17-64 B slot prices carry L245's non-transfer risk. This does not affect any
  verdict.
- **spi--check's own estimates.** The front run-record emission (3.10 [0, 7.10]) is an estimate, and the order-free
  wiring (1.05) is argued. Neither matters.
- **Cables.**
  - No E1 kernel was run.
  - The event floor counts branches and assumes each is unpredictable at 3.65 ns.
  - tau is unmeasured: 0 is used, the most favourable value.
  - The W1 event prices (registration 2.1, emit 14.6, chase side 6.0) are carried, not measured.
- **Literal share.** The E1 formula over-prices the eliminator up to 2x (calibration k 0.506-0.684), so the
  calibrated central depends on the stage table. HELD and distinct were not measured.
- **Distinct-residency.** An LRU replay with no MLP or prefetch, calibrated to MODEL's 1.10 ns hop. The residual
  correction is arithmetic on bundle 4cc6dcbb that nobody re-derived.
- **Overlay.**
  - The replay attributions (front->strips 0.190 [0.121, 0.259]; memcpy->syms 0.652 [0.603, 0.701]) are
    estimates.
  - The late-refusal rate off Wikidata is unknown.
  - The 10w finish footprint is outside the frozen WS.
  - Every source-level liveness claim is unchecked (W3-S2).
- **Destination ledger.**
  - 0.5.38 has no measured stage split, and the table over-sums by 5.4 ms.
  - The floors are par_fused 0.5.35 issue floors.
  - K is VM-only.
  - H1 is untested.
  - It was written before spi--check, so its "SPI inventor-only, check pending" lines are superseded by s4.1.
- **RSF prices.** MODEL-level (2.85 ns a cell), now superseded by the checked 11.07, in the adverse direction.
- **Rescue replay.** 7 TRAIN blocks, two tables only, giving a lower bound on misses. It is decisive only for level
  order (the non-memory floor already fails there).
- **Shared modelled terms.** The spelling basis (rule-4 against the cost map), the chase hop on direct (1.10, derived)
  and composition c on direct are modelled, and every family's net moves with them. E3 only.

**Inputs unread or predictions untested.**
- **By this ranker.**
  - Read only partly: the inventor files beyond the cited sections, and the worker kernels and scripts.
  - Not read: `map/open-route.md`, `census/out/`, most of `model/inputs/`, and the prior campaign's P8-P12 notes
    and R10 file (taken through the W2 files' citations).
  - Not re-measured: no E1 was run.
  - One independent E0 count (the anchored parse, 2 blocks) and one arithmetic re-run (the destination ledger) were
    made.
- **Checker coverage.** No checker ran on literal-construction-share, distinct-residency or overlay-traffic-stack:
  their conditional checkers did not fire, because no body reached net_hi >= 9.80 (literal 7.27, residency 7.6,
  overlay 1.62). None ran on retained-set-frontier or destination-ledger either.
- **Untested held-out predictions.**
  - RSF s9 and destination-ledger H1 have frozen HELD bands, both untested.
  - literal-share, distinct-residency, overlay, spi-cell-kernel and spi-forest-kernel froze TRAIN forecasts without
    HELD bands.
  - spi--check covered the forest kernel and the consumer on HELD, but not the cell kernel (it stops on TRAIN).
- **Stale cross-references.**
  - destination-ledger, RSF and spi-forest-kernel were written before spi-consumer's checked consumer, or before
    spi--check, and price with W1's 31.50 consumer and 127.12 removed. The checked basis is 23.57 and 110.42 (rule-4).
    Their verdicts survive either basis.
  - The W1 SPI row's reopen text ("0.9-1.8 ns") and the W1 ranking's ("0.9-1.0 ns") disagree. Both are replaced by
    s4.1.

## Appendix: ranker spot-check (E0, TRAIN only)

Run as `python3 -I anch_indep.py 0 37` from any directory, with UC_DATA as in `tools/blocks.py`. Output:
`{'ord': 0, 'n': 899931, 'z_anchor': 23268, 'lit_anchor': 89, 'ge64_anchor': 2200}` and
`{'ord': 37, 'n': 900000, 'z_anchor': 26847, 'lit_anchor': 88, 'ge64_anchor': 2529}`. These are identical to
`destination-ledger/out/anchored-train.jsonl` rows 0 and 37. The arithmetic check is
`cd waves/W2/destination-ledger && python3 -B ledger.py | diff - out/ledger.txt` (no output).

```python
# Greedy parse whose sources must start at the parse's own earlier phrase starts.
# SA/LCP are cyclic-rotation oracles: match capped at n - i.
import sys, bisect
sys.path.insert(0, '/home/user/mibz2/research/uc-intermediate/tools')
import numpy as np, blocks as B
train = set(B.split('x1')[0])
for bid in map(int, sys.argv[1:]):
    assert bid in train, 'TRAIN only'
    b = B.load(bid, 'x1'); n = b.n
    sa = b.sa; lcp = b.lcp.astype(np.int64); isa = np.empty(n, np.int64); isa[sa] = np.arange(n)
    T = b.T
    rng = np.random.default_rng(1)                 # lcp[k] = LCP of rotations sa[k-1], sa[k]
    for k in rng.integers(1, n, 50):
        a, c = int(sa[k-1]), int(sa[k]); l = 0
        while l < n and T[(a+l) % n] == T[(c+l) % n]: l += 1
        assert l == lcp[k], (k, l, lcp[k])
    st = [lcp.copy()]; j = 1                       # sparse table for range-min over lcp
    while (1 << j) <= n:
        prev = st[-1]; h = 1 << (j-1)
        st.append(np.minimum(prev[:-h], prev[h:])); j += 1
    def rmin(lo, hi):                              # min lcp[lo..hi], inclusive
        k = (hi - lo + 1).bit_length() - 1
        return int(min(st[k][lo], st[k][hi - (1 << k) + 1]))
    held = []                                      # sorted ranks of earlier phrase starts
    i = 0; z = lit = ge64 = 0
    while i < n:
        r = int(isa[i]); pos = bisect.bisect_left(held, r); best = 0
        if pos > 0: best = max(best, rmin(held[pos-1] + 1, r))
        if pos < len(held): best = max(best, rmin(r + 1, held[pos]))
        best = min(best, n - i)
        if best == 0: lit += 1; step = 1
        else: step = best
        if step >= 64: ge64 += 1
        z += 1; bisect.insort(held, r); i += step
    print({'ord': bid, 'n': n, 'z_anchor': z, 'lit_anchor': lit, 'ge64_anchor': ge64})
```
