# W2 cables-multi-offset: closure test for multi-offset co-travel events (seed S4)

Angle: can one copy event in Open's frame span successive co-travel segments of the same source region, so that
cable coverage rises toward the theta-1 level at theta-8-like event counts? This is W2 seed S4 (waves/W1/RANKING.md),
the decisive test the W1 ranker set for the cable family.

Evidence: E0 exact counts over the captures, priced with the frozen MODEL.md prices and the W1 TBC event prices.
There are no timings, no E1 kernel and no hardware runs. The splits are x1 TRAIN (ord < 117, 117 blocks) and
distinct DEV (ord % 50 == 0, 60 blocks). HELD was never read; both tools assert the split. Units are x1 ms
(MODEL s0). Distinct numbers are x1-equivalent scaled by m, unless a line says otherwise. Scripts, outputs and the
replay are in `waves/W2/cables-multi-offset/` (s10).

## 0. Result

1. **STOP: co-travel cables in Open's frame are closed, single-offset and multi-offset alike.**
   - The best central net at tau = 0 (tracking fully hidden) is **5.72 [-3.07, +10.00] ms x1**: single-offset
     TBC, theta 32, with the role-flip reversed design.
   - Multi-offset events (MOC) do worse. Their best is **4.83 [-5.52, +10.33]** (probe at h >= 32, theta 28),
     and at most **6.29** even with free probes.
   - Every central is < 9.80. Under S4's rule this closes cables in Open's frame entirely.
   - At tau = 0.30 every body is negative; the best is -2.14 (TBC, theta 24).
   - **No `needs_louis` handoff.** The native tracking A/B could at best show tau = 0, and tau = 0 is already
     priced here and fails.
2. **Offset monotonicity: one event cannot ride many segments.**
   - At 99.99% of successful probes the new offset is larger than the old one (|d'| > |d|). At theta 8 that is
     302,185 of 302,206; 5 stay equal and 16 shrink.
   - 44-60% of probes push the offset out of the ±15 window at once.
   - So a multi-offset event is a short walk outward to the window edge: 1.86 probes an event at theta 8.
   - The text-order oracle lifts theta-8 coverage from 0.3020 m to only 0.3407 m, and needs 35% more events to do it.
   - Under Open's lane schedule, at an equal event count (about 120K TRAIN events), MO covers 0.3060 m against
     SO's 0.2935 m. That closes 8.3% of the gap to the theta-1 level (0.4446 m).
3. **An event floor binds even with free tracking.**
   - With every event at its physical floor (two unpredictable branches, a record write and read, the source lines),
     tau = 0 and the central credit, the best single-offset body reaches **9.02** (theta 8).
   - Multi-offset reaches **9.80** only if its probes are also free (9.8018, hp 4, theta 8). Probes cannot be free:
     each one is a data-dependent load and compare.
   - At the frozen event prices, the bar needs a removed-visit credit of **>= 2.585 ns**. Wiring is kept, so the
     frozen credit is 1.956.
4. **Lane-schedule facts replace W1's carried assumptions** (theta 8, code equality).
   - Against the text-order oracle, lanes keep 0.972 of the skipped visits but split events into 1.049 times as many.
     W1 assumed f_real 0.85 for both.
   - The reversed share is 0.341 of events and 0.327 of skipped visits; W1 assumed 0.315.
   - Registrations are 1.025 an event; W1 assumed 1.3.
   - Code equality loses only 259 of 5,800,662 twin bits (0.0045%), so f_real's low end does not bind.
   - The sentinel flag design loses 71% of the chase saving at theta 8: quanta are 0.920 of baseline, against
     0.723 with an in-loop flag.
5. **Distinct regime (W1 text-order next-question 4).**
   - A copy family in Open's frame is above zero there only when tracking is free. The best is TBC, theta 32,
     role flip: 2.88 [-4.30, +5.78] x1-eq, or 3.24 with free probes and multi-offset.
   - At tau = 0.30 every body is negative; the best is -5.66.
   - Events are shorter than in x1: 21.2 visits and 102 B an event at theta 8 (30.3 and 201 B in x1). The theta-32
     coverage falls to 0.149 m (0.237 in x1).

## 1. Inputs, and the closure rows this angle touches (exact assumptions)

- **MODEL.md (frozen).**
  - s1: chase stage 29.2 ms x1 (12-lane).
  - s2 prices:
    - branch mispredict 3.65 ns;
    - random gather 1.33 ns at L2 and 4.45 ns at L3 (the L3 price already includes about 3.15 MLP lanes;
      Corrections);
    - dependent L1 load 1.02 ns;
    - removed visit 2.17 ns realistic, 2.6 optimistic, and **1.956 when every link stays wired** (Corrections:
      2.17 includes wire_row 0.214);
    - sequential DRAM write 0.62 ns/B; zero fill 0.045 ns/B (pic-vocab_prices `pass1_out_zero_byte`).
  - s3:
    - rule 1, charge everything;
    - rule 2, 1.3x margin on checked copy/skip bookkeeping (C1 #4010 measured 71.7 against 29.44 single-priced);
    - rule 4, byte-proportional time is not removable by visit-structure changes;
    - rule 5, constructor first;
    - rule 6, malformed input, and distinct priced separately.
  - s4: traffic credit rule. Only a removed structure earns cliff credit, and only when the new per-block working set
    plus 0.88 MiB fits in 2 MiB.
  - s6 F2 row (LZ77 records).
    - Consumer K = 7.2-8.1 ns a record (42.0-47.3 ms x1 in total; Corrections).
    - Source discovery costs 276 ns a copy.
    - Reopen: row-sparse decoders with <= ~10 ns non-walk resume acquisition.
- **CLOSURES.md, row "Co-travel cables in Open's frame, single-offset (TBC)".**
  - Value <= 0.30 m at theta 8 (0.445 m at theta 1).
  - About 26 ns a copy event; per-visit tracking 0.30 [0.12, 0.60] ns.
  - Below near-bar even at tau = 0 (5.61).
  - Measured on x1 TRAIN; inventor-only.
  - Reopen: "native A/B with tracking <= 0.02 ns a visit and copy events <= 15 ns, or multi-offset events (W2 S4)".
- **W1 text-order-reconstruction s7 (Body B, TBC).** Its exact assumptions, all reused here unless s3 replaces them
  with a count:
  - K1, the twin bitmap built in the wiring fill: 0.05 [0.035, 0.13] ns an m-row = 1.33 ms x1.
  - Tracking tau: 0.30 [0.12, 0.60] ns a chased visit.
  - Registrations: 1.3 [1.1, 1.6] a copy at 2.1 [1.8, 5.3] ns (16 B record plus a flag RMW in the target-start
    link's spare bit).
  - Chase-side event: 6.0 [5.0, 9.0] ns (mispredict, record probe, lane resume).
  - Forward emit: 14.6 [10.6, 22.6] ns (COPY escape 3.65, source offset resolution, wild-copy issue), plus source
    lines by distance class (0 / 0.665 / 1.33 / 4.45 ns, hi 20 beyond 256 KiB).
  - Reversed copies: a remote tape page read of 4.45 ns, with a chase-only credit.
  - Emit offset table: one u32 per 32 codes at 0.30 [0.2, 0.5] ns.
  - f_real 0.85 [0.75, 0.95] and reversed share 0.315 [0.25, 0.40], both carried from R9's D = 1 lanes measurement.
  - Results: TBC-8 nets -0.32 [-16.84, +8.71]; 5.61 at tau = 0; the family free ceiling is 30.7 ms (theta 1,
    2.6 ns, zero bookkeeping).
  - W1 N1: the offset changes 3.46 times a copy.
  - W1 N4 BEST_STRICT: 0.4446 / 0.3876 / 0.3482 / 0.3020 m at theta 1 / 2 / 4 / 8.
  - W1 N8 (distinct): 0.186 breaks a step; copies of 26-128 B.
- **Prior R9 `f2-lite-in-frame` and its check** (ph:research/inversion-discovery/rounds/R9/).
  - Cables at D = 15 cover 0.284 m at theta 8.
  - Caps do not fit in the 2 spare bits; out-of-band caps cost 1.33 ns a visit, against tau* <= 0.378.
  - Reopen line: a native A/B with tau <= 0.083.
  - The check found:
    - the MARK store is overpriced;
    - 2-twin-bit extraction is unpriced (about 0.15 ns a visit, inside tau);
    - "bits-18 blocks have no spare link bits (31/233)", unpriced in the STOP direction.
- **Prior principal notes P8-P12 (interval-walk floors, K-T16 1.99-2.08 ns a lookup).**
  - Not applicable. No body here uses a select or an interval walk.
  - The multi-offset operation is a different one: a single code compare against a link word that lies within
    15 ranks (60 B) of the walker's own link.
- **map/open-route.md.**
  - Links are `edges[x] = code << bits | next`, with bits = ceil(log2 m).
  - Anchors: 96 at (root + i·m/96) % m, each holding a sentinel.
  - Lanes: 12 (8 if m <= 65,536), in 32-step quanta.
  - Refusals: taken > m, len == 0, num_pages, stop not on an anchor, taken != m, non-single cycle.
  - Seal: short words get a new inline16 entry per band, LONG words are deduplicated by hash, and a literal's code is
    its byte.

What S4 asks is a genuinely different operation: carrying one event across offset changes. The TBC row names it as
its reopen condition. The row's binding costs are per-event prices and per-visit tracking. S4 tests whether more
visits per event can amortise them.

## 2. Method

- **Frame** (mo-census, `rs/src/main.rs`).
  - Retained ranks are L runs of width <= 16 plus the primary, in row order.
  - nxt[x] is the next retained visit along the tour.
  - word[x] = T[pos(x) .. pos(nxt x)).
  - Twin bit: twin[x] = eq(x, x+1) and nxt[x+1] == nxt[x] + 1.
  - chain(a, c) holds when every twin bit in [min, max) is set.
- **Equality.**
  - Word mode: byte equality of words.
  - Code mode (keys `c_`): Open's code equality.
    - Literal code = its byte; LONG (>= 17 B) words deduplicated (word equality).
    - Short (2-16 B) words get one code per seal band. A band is a final elimination node cut at queue-byte
      boundaries.
    - Bands come from the W1 exact elimination replay (`bands_export.py`, reusing
      `waves/W1/short-context-blocks/elim_replay.py`). On every k it asserts the spelled length, the last byte, a
      constant first byte per band, and full-word equality on a 1-in-64 sample.
    - Against research/cost-map/results/block-costs.tsv, (final nodes, bands, steps) match on 115/117 TRAIN blocks.
      Block 61 has Nf 3913 vs 3943 and steps 12833 vs 12834; block 75 has 3352 vs 3361 and 11336 vs 11820.
    - Mean 3,405.9 bands a block.
  - All priced numbers use code mode.
- **Text-order oracle.**
  - One lane walks text order with the W1 BEST_STRICT rule: any walked partner within ±15 ranks whose chain holds,
    every source visit walked, the longest h wins, and theta is the minimum h.
  - SO reproduces W1 `twin_check.py` best_strict on all 117 TRAIN blocks: copies and skip at theta 1/2/4/8, m and
    twins match, and 0 blocks differ (`out/train.agg.txt` line 4).
  - **MO**: when the chain of a live pair (s, t = s + d) breaks, probe t's link and compare codes.
    - If they are equal, the visit is copied and the next pair is (nxt s, nxt t), at offset d' = nxt t - nxt s.
    - The event continues if |d'| <= 15. Otherwise it ends after this visit, and its resume nxt t is exact because it
      was read from the probed link.
  - **MOF** also continues past |d'| > 15 by probing every step. It is a ceiling only (s3 N9).
- **Lane simulation (Open's chase schedule).**
  - 96 anchors, sentinels at each, 12 or 8 lanes, 32-step quanta.
  - A finished lane takes the next unstarted segment after its quantum.
  - Walker-side live stacks are deduplicated by offset (the longest is kept), and a stack is dropped once its
    current target has been visited.
  - In MO a broken stack with h >= hp is probed; hp is the minimum stack length before a break is probed.
  - A stack ends with a registration if h >= theta and its target start is still unvisited; a longer record wins.
  - A lane that reaches a flagged rank copies h visits in one tick (in-loop flag) and resumes at the record's rank.
  - With the sentinel flag, the lane instead idles until its quantum ends.
  - Twin bits are cleared at every anchor and its predecessor, and probes refuse anchors.
  - **Every executed copy is verified.** The asserts check that target ranks are unvisited and equal the tour, that
    words or codes equal the walked source's, and that the resume is exact. `taken == m` and all ranks visited are
    asserted per block. All asserts passed on 117 TRAIN and 60 DEV blocks in every mode.
- **Counts.**
  - events and skip (copied visits);
  - rev: target text position before the source's (the copy runs backward in text);
  - regs, plus unused and dead records;
  - probes: ok, fail, and those on executed events;
  - quanta against the no-copy baseline;
  - bytes by source distance class (< 4 KiB, 4-32 KiB, 32-256 KiB, >= 256 KiB);
  - segments an event;
  - `dmove`: offset movement at successful probes.

## 3. Invariants (TRAIN unless marked; witnesses in s10)

**N1. Code equality is word equality for twins.**
- TRAIN: 5,800,403 code twins against 5,800,662 word twins in the text frame, -259 (0.0045%). In the lanes frame
  (anchors cleared) it is 5,790,569 against 5,790,828.
- DEV: 5,305,109 against 5,305,244.
- At block 0, c_lanes_mo4 at theta 8 has 1,171 events and 32,413 skipped visits; word mode has 1,173 and 32,440.
- W1 put f_real's low end at 0.75 because of short-word band splits. That split costs nothing measurable.

**N2. Offset monotonicity at probes** (`out/dmove_train.txt`; text-order MO, code mode).

| theta | successful probes | d' larger | equal | smaller | leaves the ±15 window | extra skip per probe |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1,672,761 | 1,672,680 (0.99995) | 21 | 60 | 1,009,252 (0.603) | 0.632 |
| 2 | 1,710,419 | 1,710,324 | 26 | 69 | 1,024,490 (0.599) | 0.987 |
| 4 | 909,540 | 909,465 | 13 | 62 | 414,391 (0.456) | 1.184 |
| 8 | 302,206 | 302,185 | 5 | 16 | 133,626 (0.442) | 1.669 |
| 16 | 151,647 | 151,642 | 2 | 3 | 67,989 (0.448) | 1.706 |
| 32 | 107,336 | 107,331 | 1 | 4 | 49,307 (0.459) | 1.659 |

Mechanism:
- If words s and t are equal, the rows between them with the same word map in order between nxt s and nxt t, so the
  offset can shrink only if some row between them has a different word.
- A break is almost always a foreign row inserted between the two successors, so the offset grows.
- Within the ±15 window an event therefore has at most 15 offset changes, and the window is left within about two.

Consequences:
- MO cannot turn many short theta-1 events into a few long ones. At theta 1 the event count falls only from
  1,996,889 to 1,614,065 (-19%).

**N3. Coverage against events** (text-order oracle, code mode; skip/m and events).

| theta | SO skip/m | SO events | MO skip/m | MO events | MO probes/ev | MOF skip/m | MOF events |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.4446 | 1,996,889 | 0.5257 | 1,614,065 | 1.04 | 0.5666 | 1,463,300 |
| 2 | 0.3876 | 659,631 | 0.5171 | 1,390,683 | 1.23 | 0.5594 | 1,253,274 |
| 4 | 0.3482 | 292,376 | 0.4308 | 506,931 | 1.79 | 0.5250 | 842,161 |
| 8 | 0.3020 | 120,419 | 0.3407 | 162,809 | 1.86 | 0.3805 | 223,899 |
| 16 | 0.2752 | 73,472 | 0.2951 | 80,151 | 1.89 | 0.3021 | 83,409 |
| 32 | 0.2533 | 54,579 | 0.2670 | 56,001 | 1.92 | 0.2705 | 56,416 |

- MO at theta 8 spans 1 segment in 8.7% of events, 2 in 26.8%, 3 in 41.6%, 4 in 17.8% and 5 in 3.9%. It carries
  27.3 visits and 200 B an event.
- Literal visits are 0.759 of MO's skip at theta 8 (0.772 for SO).
- MO's extra coverage comes at extra events: +0.039 m for +42K events at theta 8.

**N4. Lane schedule** (`out/summary_train.txt`; code mode, in-loop flag).

| variant | theta | skip/m | events | vis/ev | B/ev | rev events / skip | regs/ev | probes/ev (on events) | quanta/base |
|---|---:|---:|---:|---:|---:|---|---:|---|---:|
| SO | 4 | 0.3408 | 297,098 | 14.96 | 110.7 | 0.299 / 0.317 | 1.022 | - | 0.6892 |
| SO | 8 | 0.2935 | 126,320 | 30.30 | 201.4 | 0.341 / 0.327 | 1.025 | - | 0.7233 |
| SO | 16 | 0.2638 | 77,009 | 44.68 | 280.9 | 0.327 / 0.321 | 1.028 | - | 0.7481 |
| SO | 32 | 0.2369 | 53,983 | 57.22 | 360.4 | 0.299 / 0.313 | 1.026 | - | 0.7713 |
| MO hp 2 | 8 | 0.3284 | 161,783 | 26.48 | 195.4 | 0.321 / 0.320 | 1.071 | 11.30 (1.79) | 0.6920 |
| MO hp 4 | 4 | 0.3663 | 277,163 | 17.24 | 127.4 | 0.295 / 0.312 | 1.051 | 1.72 (1.52) | 0.6625 |
| MO hp 4 | 8 | 0.3269 | 158,857 | 26.84 | 195.5 | 0.321 / 0.320 | 1.064 | 4.49 (1.75) | 0.6936 |
| MO hp 8 | 8 | 0.3060 | 119,216 | 33.48 | 237.1 | 0.337 / 0.325 | 1.048 | 1.88 (1.63) | 0.7106 |
| MO hp 16 | 16 | 0.2742 | 74,188 | 48.21 | 330.9 | 0.322 / 0.318 | 1.039 | 1.97 (1.74) | 0.7386 |
| MO hp 32 | 28 | 0.2494 | 55,849 | 58.23 | 401.6 | 0.302 / 0.313 | 1.035 | 1.90 (1.70) | 0.7602 |

(Base quanta are 43,247. The MO hp 32 row is from the fine sweep, `out/train_fine.tot.json`.)

- f_lane at theta 8 is 0.2935 / 0.3020 = 0.972 of the text oracle's skip, but 126,320 / 120,419 = 1.049 of its
  events. Lanes cut events at segment ends and at quantum interleavings.
- At theta 8, 2.48% of records go unused and 0.59% die (theta 32: 2.52% and 0.86%).
- Walker-side probing needs hp close to theta. With hp < theta, most probes are spent on stacks that never register:
  MO hp 1 at theta 8 makes 30.18 probes an event, but only 1.82 an event on executed events.
- The theta cliff falls at 33-64 visits. SO coverage is 0.2369 m at theta 32, 0.2259 at 40, 0.1627 at 48 and 0.0905
  at 64; events drop from 110.0K to 99.4K, 59.9K and 21.7K x1 (`out/price_train_fine.txt`,
  `out/price_train_hi.txt`).

**N5. The sentinel flag gives back the chase saving.**
- Testing the flag only at quantum ends (zero per-hop cost) makes the lane idle until its quantum ends.
- SO quanta are 0.9202 of baseline at theta 8 (in-loop 0.7233) and 1.2162 at theta 4, worse than no copies at all.
- That is 20.6 wasted lane turns an event at theta 8.

**N6. Event floor against break-even** (`out/price_train.txt`, sections "break-even" and "floor-event").
- The break-even all-in event price for 9.80 is computed at tau = 0, the central credit and the 1.3x margin. In R2 it
  is 4.5 / 7.2 / 9.6 / 8.2 / 1.8 ns at theta 2 / 4 / 8 / 16 / 32. In R1 it is <= 3.9.
- An event's floor is two unpredictable branches: the copier's flag test (rare and data-dependent, about 1 in 30-60
  hops) and the emitter's COPY escape (rare in a u16 code stream), 7.30 ns together.
  - Add a 16 B record write and read, 0.6 (L1) to 2.66 (L2) ns.
  - Add the source lines: 1.55 / 2.12 / 3.55 / 4.32 / 5.00 ns at theta 2 / 4 / 8 / 16 / 32.
  - That gives 9.45 / 10.02 / 11.45 / 12.22 / 12.90 ns at the L1 end.
- **The floor exceeds the break-even at every theta in both designs.**
  - With every event at its floor plus MARK on reversed events, tau = 0 and the central credit, the best is 9.02
    (SO, theta 8). It would need a credit of 2.056.
  - With probes also free, the best is 9.8018 (MO hp 4, theta 8). That is the family's absolute ceiling at a
    physical event floor.

**N7. The removed-visit credit decides; tracking does not.**
- At the frozen event prices and tau = 0, the bar needs a credit of:
  - 2.585 ns a removed visit for TBC (theta 20, R2);
  - 2.687 for MOC hp 32;
  - 2.729 for hp 16;
  - 2.991 for hp 8;
  - 3.828 for hp 4.
- These sit at the 2.6 optimistic price, which includes the 0.214 of wire_row that a body keeping its links wired
  cannot claim (MODEL Corrections).

**N8. Probe-price sensitivity** (tau = 0, best over keys, theta and design).

| probe price | best central net |
|---|---|
| frozen 4.7 ns | 5.72 (SO) |
| 1.0 ns, the incremental price over SO's break handling at tau = 0 | 5.89 (MO hp 32, theta 32) |
| free | 6.29 (MO hp 1, theta 32) |

- MO's marginal over SO at equal theta, with free probes, is at most +2.13 (hp 4, theta 4).

**N9. Far continuation (MOF) is a walk.**
- Past the window there are no twin bits. Each further visit needs the target's own link (its next rank), and that
  is the chase hop the copy meant to remove.
- Such visits can be credited only the spelling share, <= 1.956 - 1.10 = 0.856 ns, minus a compare.
- MOF's extra coverage over MO is 0.0398 m at theta 8 (0.0409 at theta 1), 1.06 M x1 visits. That is <= 0.91 ms x1,
  even free.

**N10. Spare link bits.**
- On TRAIN, 23/117 blocks with 30.8% of m have m > 2^17 (bits = 18). They hold 31.1% of TBC's theta-8 skip and 29.7%
  of its theta-32 skip.
- R9's check counts 31/233 x1 blocks with no spare link bit. W1 states that two spare bits are zero by construction.
- The pricing here follows W1 (flag in a spare bit). Where no spare bit exists, cables must be off for that block, or
  the flag must move to a side bitmap tested on every hop (a tau term). That is in the STOP direction, at up to about
  13-31% of the value.

## 4. Bodies (MODEL s7 form) — FORECAST FROZEN

The forecast is frozen as of this file. Nothing below changes after HELD is read; no inventor reads HELD.

Shared constructor for every body (**priced first**):
- K1, the twin bitmap (m bits, written in the wiring fill from each link's code and next against its neighbour's):
  26,567,581 x 0.05 [0.035, 0.13] ns = 1.33 [0.93, 3.45].
- The walked bitmap's zero fill: m/8 B a block, 3.32 MB x1 at 0.045 [0.045, 0.09] ns/B = 0.15 [0.15, 0.30].
- **Constructor 1.48 [1.08, 3.75] ms x1.**
- No sort, no scatter, and no new per-block allocation: tables are reused, and the registration table is
  epoch-tagged, so it needs no zero fill.

Consumer delta terms (counts are lane counts scaled by m, x2.0371):
- tracking tau a walked visit: 0 or 0.30 [0.12, 0.60];
- probes x 4.7 [1.0, 9.1] (mispredict, near-line link load, about 8 uops including the new-offset bitmap test);
- registrations x 2.1 [1.8, 5.3];
- events x 6.0 [5.0, 9.0] (chase side);
- memcpy'd events x 14.6 [10.6, 22.6] plus source lines;
- reversed events x 4.45 remote read (+ MARK 1.33 [0, 4.45] in R2);
- offset table m/32 x 0.30 [0.20, 0.50].

Removed: 1.956 [1.71, 2.386] for each forward copied visit.
- R1: reversed visits earn the chase share only, 1.04 [0.98, 1.10].
- R2 (role flip): the later region becomes the memcpy, so every copied visit earns the forward credit.

Net = removed - 1.3 x (constructor + consumer delta). [lo, hi] takes every term at its unfavourable or favourable end.

| key | body | theta | tau | constructor | consumer delta | removed | net central | [lo, hi] | verdict |
|---|---|---:|---:|---:|---:|---:|---:|---|---|
| TBC-L32 | single-offset cables, lane counts, R2 | 32 | 0 | 1.48 | 3.59 | 12.31 | **5.72** | [-3.07, +10.00] | stop (family) |
| TBC-L32 | same | 32 | 0.30 | 1.48 | 9.67 | 12.31 | -2.19 | [-18.88, +6.83] | |
| TBC-L8 | single-offset, R1 (W1's point re-priced on lane counts) | 8 | 0 | 1.48 | 6.05 | 12.91 | 3.11 | [-8.63, +7.76] | |
| MOC-32 | multi-offset events, probe at h >= 32, R2 | 28 | 0 | 1.48 | 4.78 | 12.96 | **4.83** | [-5.52, +10.33] | stop (family) |
| MOC-32 | same | 28 | 0.30 | 1.48 | 10.76 | 12.96 | -2.95 | [-21.07, +7.21] | |
| MOC-16 | multi-offset, probe at h >= 16, R2 | 16 | 0 | 1.48 | 6.28 | 14.25 | 4.17 | [-8.39, +10.70] | |
| MOC-4 | multi-offset, probe at h >= 4, R1 (S4's theta-8 point) | 8 | 0 | 1.48 | 14.42 | 14.44 | -6.24 | [-28.21, +6.12] | |
| TBC-S | single-offset, sentinel flag, R1 | 32 | 0 | 1.48 | (via quanta) | - | 2.95 | [-4.47, +6.12] | |

Consumer-delta lines (central, ms x1):
- TBC-L32, tau 0: registrations 0.24, chase side 0.66, emit 2.25, reversed 0.19, offset table 0.25.
- MOC-32: probes 1.02, registrations 0.25, chase side 0.68, emit 2.38, reversed 0.20, offset table 0.25.
- MOC-4: probes 6.82, registrations 0.72, chase side 1.94, emit 4.23, reversed 0.46, offset table 0.25.
- tau 0.30 adds tracking of 6.08 (TBC-L32) and 5.98 (MOC-32).

Margin conventions:
- With K1 outside the margin (W1's convention), TBC-L32 is 6.16 and MOC-32 is 5.27.
- At 1.0x margin they are 7.24 and 6.70.
- All are < 9.80.

**Traffic and working set** (TRAIN mean m = 111,471).
- New per block:
  - twin bitmap 13.6 KiB;
  - walked bitmap 13.6 KiB;
  - offset table 13.6 KiB;
  - registration table (16 B records, 473 a block at theta 32 and 1,107 at theta 8) at most 32 KiB;
  - lane stack state about 6 KiB.
- That is about **79 KiB** beside Open's ~1.43 MiB + 0.88 MiB output, already over the 2 MiB share. No structure is
  removed, so the s4 rule gives no cliff credit.
- Far copy sources (>= 256 KiB back): 4.03 MB x1 at theta 32 (7.65 at theta 8), +0.019 B/B if all from DRAM.
  They are already priced as source lines at 4.45 [hi 20] ns.
- **B/B delta about +0.01 [0, +0.02].**
- Distinct (mean m 202,475): about 24.7 KiB a bitmap, about 110 KiB in all.

**Exactness.**
- Spelling is a function of the code alone (open-route s2.6, s0.7). Twin bits come from the final edges.
- Constant-offset step:
  - chain(s, t) means every twin bit between them is set.
  - Each twin bit was computed from the actual link words: equal code, next + 1.
  - So code(t) = code(s) and next(t) = next(s) + d.
  - The prior Lean lemma `cable_copy` / `cable_delivers` (R9 CER.lean; any link map f and code map c; axioms propext
    only) covers h such steps.
- Probe step:
  - The walker reads link(t) and compares its code with code(s). It continues only on equality, and takes t's next
    rank from that same link word.
  - So each copied pair has equal codes, and each target step follows the target's own link.
  - By induction over the h visits of an event, the copier's visits t_0 .. t_{h-1} are exactly the ranks the chase
    would visit from t_0, and they spell exactly the walker's h words.
  - Those words are one contiguous source region, because the walker's visits are consecutive.
  - The resume t_h is next(t_{h-1}), known from the chain or from the last probed link.
- The argument uses no capture, oracle or rank fact beyond the link words. It holds for any link map. Extending the
  Lean lemma to the probe step is a small induction on the same invariant; it is not written.
- Unvisited targets:
  - A lane reaches t_i (i > 0) only through t_{i-1}, or by starting there.
  - Starts are anchors. Their twin bits are cleared, and probes refuse anchors and the primary.
  - Lanes are software-interleaved in one thread, so there are no races.
- Visit counts per lane gain h, so `taken == m`, the stop-on-anchor check and `trace_cycle` see the values the walk
  would.
- The census asserts all of this on every executed copy, 177 blocks in every mode.
- CRC tiling is unchanged, because the output bytes are the same.

**Malformed-input plan.**
- Cables add no refusal point. Every failure degrades to plain Open, because copies are optional:
  - a full or epoch-mismatched record table, a flag without its record, or a block with no spare link bit (N10):
    do not register, or walk;
  - in R1 a reversed copy is spelled from the walker's tape.
- A non-permutation link map (two predecessors for one rank): a record is consumed on first use, and the second
  arrival walks. Open's own taken > m, stop or cycle refusal fires at the same point it would without copies, because
  copied visits are counted.
- Window reads clamp to [0, m), with bounds-checked indexing.
- Fallback cost on refused blocks is unchanged from Open: no new refusals, and nothing is charged.

**Closure-atlas rows touched.**
- CLOSURES "Co-travel cables, single-offset (TBC)".
  - Its multi-offset reopen condition is now tested and **fails**. Monotone offsets (N2) bound the lift.
  - Its native-A/B reopen condition is **superseded**. At events <= 15 ns and tau = 0, TBC-8 (R2) nets
    15.25 - 1.3 x (1.73 + 0.2573 x (15 + 0.45)) = 7.83 < 9.80. The A/B's best outcome is already in the table.
- R9 F2-lite-in-frame: same costs, same verdict.
- MODEL s6 F2: per-copy events are LZ-record-like consumer costs (K 7.2-8.1 ns a record realised). The cable
  break-even (<= 9.6 ns all-in at the best theta) is at the record-consumer price alone, before any resume or
  registration work.
- Interval-walk floors (P9-P11): not touched (s1).

## 5. Distinct regime (answers W1 text-order next-question 4)

Distinct DEV: 60 blocks, n 53,996,782, m 12,148,478 (n/m 4.44), scaled to x1-eq by m (x2.1869). By n the factor is
x3.8835: multiply nets by 1.776 for a distinct corpus of x1's byte size.

| variant | theta | skip/m | events | vis/ev | B/ev | rev events | regs/ev |
|---|---:|---:|---:|---:|---:|---:|---:|
| text SO | 1 | 0.4366 | 2,260,169 | 2.35 | 14.3 | - | - |
| text MO | 1 | 0.5320 | 1,780,191 | 3.63 | 20.2 | - | - |
| text MOF | 1 | 0.5746 | 1,615,988 | 4.32 | 22.8 | - | - |
| text SO | 8 | 0.2590 | 145,160 | 21.67 | 103.6 | - | - |
| text MO | 8 | 0.3165 | 204,669 | 18.79 | 92.8 | - | - |
| lanes SO | 4 | 0.3106 | 340,908 | 11.07 | 55.7 | 0.373 | 1.019 |
| lanes SO | 8 | 0.2538 | 145,325 | 21.21 | 101.7 | 0.394 | 1.017 |
| lanes SO | 16 | 0.1891 | 54,418 | 42.22 | 198.1 | 0.383 | 1.014 |
| lanes SO | 32 | 0.1489 | 27,234 | 66.42 | 315.5 | 0.371 | 1.013 |
| lanes MO hp 16 | 16 | 0.1969 | 52,324 | 45.72 | 228.3 | 0.382 | 1.033 |

- Twins: 0.4367 m, near x1's 0.4447. Code mode loses 135 of 5,305,244 twin bits.
- **Above zero only at tau = 0.**
  - Best central: TBC, theta 32, R2, **2.88 [-4.30, +5.78] x1-eq** (5.11 by n).
  - MOC hp 16, theta 16: 1.72. With free probes: 3.24.
  - At tau = 0.30 the best is -5.66 (TBC, theta 16); every multi-offset body is <= -6.60.
- Break-even all-in event price (R2): 3.1 / 4.2 / 3.2 ns at theta 2 / 4 / 8.
- At the event floor, the best is 6.34 (theta 8). The credit needed is 2.469 at the floor and 3.361 at the frozen
  prices.
- Free ceilings (text oracle, theta 1, all forward, zero bookkeeping):
  - SO 0.4366 m: 30.2 ms at 2.6 ns, 22.7 at 1.956;
  - MO 0.5320 m: 36.7 and 27.6;
  - MOF 0.5746 m: 39.7 and 29.9.
- The regime has as many twins as x1, but they sit in shorter events. Copy families in Open's frame are worse there,
  not better.

## 6. Counterevidence, and what could overturn the STOP

- **The hi ends exceed 9.80.** TBC-L32 reaches 10.00, MOC-16 10.70 and MOC-32 10.33.
  - Each needs every term at its favourable end at once: credit 2.386, chase-side event 5.0, emit 10.6,
    registration 1.8, probe 1.0, K1 0.035.
  - N7 isolates the credit as the decisive term. With wiring kept, only a measured credit >= 2.06 (at floor event
    prices) or >= 2.59 (at the frozen event prices) reopens it.
- **No E1 kernel was run.** The decision rests on E0 counts and frozen prices.
  - Tracking is the only per-visit term nobody has measured, and tau = 0 is its most favourable value, so no
    measurement of it can raise the central.
  - The event floor (N6) uses 3.65 ns mispredicts, which Cachegrind would not refine.
- **The probe price may double-count the break mispredict at tau = 0.** N8 bounds the effect: 5.89 at 1.0 ns, 6.29 free.
- **The lane model is a simulation of Open's schedule** (anchor placement, refill after the quantum, 12/8 lanes),
  not the shipped code.
  - Event splits depend on refill order. f_lane is 0.972 of skip and 1.049 of events against the text oracle, which
    bounds the schedule effect at a few percent.
  - At the text oracle's counts (+0.0085 m skip, -5,901 events), TBC-8 (R1, tau 0) would gain about +0.7.
- **The code-equality replay** mismatches the cost map on 2 of 117 blocks, with band counts within 1%. The twin loss
  is 0.0045% in any case.
- **STOP-direction omissions, not priced:**
  - blocks without a spare link bit (N10);
  - per-visit 2-twin-bit extraction (R9 check, inside tau);
  - bookkeeping for records that die (0.59% of records at theta 8).
- **W1's theta-8 figure.** At tau = 0, W1 had 5.61; the re-priced value is 3.11 (R1, lane counts). There are more
  events (1.049 instead of 0.85) and a 1.3x margin on K1, partly offset by fewer registrations (1.025 against 1.3).
  The W1 ranker's rule-adjusted TBC was about -4.7 (tau 0.30); here it is -4.21 (R1, theta 8).

## 7. Decisions

- Cables (co-travel copy events) in Open's frame: **STOP**, both the single-offset and the multi-offset form, with
  the in-loop flag or the sentinel flag, R1 or R2, and theta 2-256.
  - Closure row: value <= 0.25-0.33 m at the priced thetas.
  - Offsets grow at 99.99% of probes (N2).
  - The event floor exceeds the break-even (N6).
  - The credit needed is >= 2.585 ns against 1.956 (N7).
  - The best central at tau = 0 is 5.72 x1 (2.88 distinct x1-eq).
  - Reopen only with a measured removed-visit credit >= 2.06 ns with wiring kept, or with an operation that removes
    the per-event pair of unpredictable branches. A copy that the chase never has to detect, such as a COPY token
    planted by construction, is no longer a cable.
- **No `needs_louis` handoff.** S4's conditional branch (central >= 9.80 at tau = 0) is not reached.

## 8. Next questions

1. The binding number for any copy family that keeps Open's links wired is the removed-visit credit (1.956). Does a
   skipped run of >= 30 visits save more per visit than isolated skips do: chase lanes freed for others, or tape page
   locality? Only a native measurement can say, and only if some body comes within about 2 ms of the bar on it.
2. Monotone offsets (N2) say co-travel groups widen as they go. A representation keyed on the context interval, not
   the pair, would follow the widening group. It meets the band-splice row (split-piece floor 3.6-7.7 ms) and the
   context-interval alternation row; a new body would have to escape both.
3. Above theta 40 the theta cliff (0.226 m at 40, 0.163 at 48, 0.091 at 64) marks long field-level repeats. Are they
   the same source regions repeated block after block (cross-block dictionary)? That would be outside Open's frame
   and outside this angle.

## 9. Measurements (E0; exact commands in s10)

- TRAIN: 117 blocks, n 105,298,817, m 13,042,101, literal visits 10,692,603. Lane baseline quanta 43,247.
- DEV: 60 blocks, n 53,996,782, m 12,148,478. Lane baseline quanta 40,034.
- Census dumps are kept out of the repo, in /tmp/claude-0/s/999598212557/scratchpad/mo_out/ (run_all.sh
  `MO_DUMPS`). `out/jsonl.canon.sha256` holds their sha256 with lines sorted by block id. The totals
  (`out/*.tot.json`), aggregates, price sheets and summaries are in `out/`.

## 10. Replay and witnesses (files in `waves/W2/cables-multi-offset/`)

- `run_all.sh` replays everything: build, band export, census (TRAIN, DEV, extended and fine theta sweeps, offset
  movement), canonical hashes, aggregation, pricing and summaries. `MO_SKIP_BANDS=1` reuses exported bands.
- `rs/` (mo-census, safe Rust, overflow checks on, no dependencies):
  `CARGO_TARGET_DIR=$PWD/rs/target cargo build --release --offline`
  - `./rs/target/release/mo-census $UC_DATA x1 2 $BANDS $(cat out/train_ids.txt)`
  - Env `MO_THS=a,b,..` sets the thetas, `MO_ONLY=variant,..` selects variants (`lanes_mo32` only by name), and
    `MO_CODE_ONLY=1` skips word mode.
- `bands_export.py OUTDIR SSET ID..`: Open's seal bands per queue rank, from the W1 elimination replay. It prints the
  per-block (m, final nodes, bands, steps) to `out/bands_*.txt`.
- `agg.py DUMP [W1 twin_train.jsonl]`: totals and the W1 cross-check, writing `<dump>.tot.json`.
- `price.py TOT x1|dev`: every forecast number in s0, s4, s5 and s6, including the break-even, floor-event, probe
  sensitivity and credit-needed sections.
- `summary.py TOT [FINE]`: s3 N4 and s5 tables. `dmove.py DUMP`: s3 N2. `canon_hash.py`: dump hashes.
- Replay check: `MO_SKIP_BANDS=1 ./run_all.sh` ran end to end in 13m52s on the shared VM. It reproduced every
  aggregate, summary and price sheet byte for byte against the pre-replay copies (the price sheets gained only the
  later sensitivity sections). The totals match once the added `dmove` diagnostic key is ignored.
- The band export (`bands_export.py`, about 4 minutes) was run once for TRAIN and DEV. Its per-block output is in
  `out/bands_train.txt` and `out/bands_dev.txt`.
