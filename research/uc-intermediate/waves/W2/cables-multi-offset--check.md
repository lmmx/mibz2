# Check: W2 cables-multi-offset (adversarial)

Target: `waves/W2/cables-multi-offset.md` (the inventor). Bodies TBC-L32, MOC-32, MOC-16, MOC-4 and TBC-S, and the
family STOP.

Checker scripts and outputs are in `waves/W2/cables-multi-offset--check/`. Witness paths in this file are relative
to that folder.

Evidence class: E0 (exact capture counts), priced with the frozen MODEL. No E1 kernel was run, and no VM wall time
is used.

## 0. Verdict

**STOP confirmed, and strengthened.** With every cost charged, every body stays below the 9.80 ms x1 bar at the S4
decisive condition tau = 0. That holds on TRAIN, on x1 HELD, and on distinct DEV and HELD.

| key | inventor central [lo, hi] | checker TRAIN central [lo, hi] | checker x1 HELD central [lo, hi] | verdict |
|---|---|---|---|---|
| TBC-L32 (lanes SO, theta 32, R2) | 5.72 [-3.07, +10.00] | **4.63** [-4.54, +10.36] | **5.06** [-5.25, +11.44] | stop |
| MOC-32 (hp 32, theta 28, R2) | 4.83 [-5.52, +10.33] | **3.72** [-6.99, +10.75] | **3.98** [-8.21, +11.91] | stop |
| MOC-16 (hp 16, theta 16, R2) | 4.17 [-8.39, +10.70] | 2.75 [-10.25, +11.22] | 2.69 [-12.51, +12.39] | stop |
| MOC-4 (hp 4, theta 8, R1) | -6.24 [-28.21, +6.12] | -8.93 [-31.73, +7.13] | -9.59 [-34.82, +7.90] | stop |
| TBC-S (sentinel, theta 32, R1) | 2.95 [-4.47, +6.12] | about 2.3; ceiling <= 5.15 for any quanta (s5.5) | ceiling <= 5.64 | stop |
| family best at tau 0 / tau 0.30 | 5.72 / -2.14 | 4.63 / -3.29 | 5.06 / -2.62 | |
| distinct best (x1-eq by m) | 2.88 (DEV) | 2.25 (DEV, SO theta 24-32) | 2.11 (distinct HELD, SO theta 32) | |

The forecast (s1) was frozen before any HELD block was read. Every HELD result lands inside it.

What the check adds:

1. **The counts reproduce exactly.** An independent implementation, written from the mechanism description,
   matches the inventor's word-mode TRAIN totals to the visit on 13 of 15 compared variants. The other two differ
   by less than 0.03% (s3).
2. **Four costs were uncharged (U1-U4).** Together they lower every central by 1.0-2.7 ms (s5):
   - U1, the walker-side registration branch;
   - U2, the second emitter escape on reversed events;
   - U3, chase credit set against the measured round saving;
   - U4, working-set lines.
3. **The event floor binds harder than the inventor's two-branch floor.** An event has at least three
   unpredictable branches, plus one more on R2 reversed events. Those cost 12.1-12.4 ns. That exceeds the all-in
   break-even at every theta:
   - on TRAIN, where the break-even peaks at 8.06 ns at theta 8;
   - on x1 HELD, where it peaks at 12.04 ns;
   - in both cases before any record or source-line cost (s6).
4. **The bar would need a removed-visit credit of at least 2.78 ns (TRAIN) or 2.64 ns (HELD).** The frozen credit
   is 1.956, with a favourable end of 2.386.
5. **The exactness argument misses a necessary step.** Twin bits of RLE1-edited ranks must be cleared after
   `edited_length` (s7):
   - Without the clear, synthetic RLE1 blocks give wrong copies (289 of 2,041 on one block).
   - The step is W1's and its price is inside K1, but the W2 text and census omit it.
   - With the clear, skip falls 0.2-0.6%.
6. **N10 is refuted, in the family-favourable direction (s8).** A spare link bit exists on every block:
   `lanes::fits` forces bit 31 to zero, and a band bound leaves two free bits on all 233 x1 blocks. This changes
   no verdict.

## 1. FROZEN before HELD (checker forecast, 2026-12-26)

(This section is unchanged from the version written before any HELD block was read.)

Counts: the checker's own `cmo-check` (TRAIN x1 ord < 117, distinct DEV ord % 50 == 0), RLE1-edited ranks
cleared. Prices: `price_check.py` (MODEL frozen prices, the W1 event prices the inventor used, and the checker's
U1-U4). tau = 0, the S4 decisive condition. Central [lo, hi], ms x1.

| key | checker TRAIN net | inventor |
|---|---|---|
| TBC-L32 (lanes SO, theta 32, R2) | 4.63 [-4.54, +10.36] | 5.72 [-3.07, +10.00] |
| MOC-32 (hp 32, theta 28, R2) | 3.72 [-6.99, +10.75] | 4.83 [-5.52, +10.33] |
| MOC-16 (hp 16, theta 16, R2) | 2.75 [-10.25, +11.22] | 4.17 [-8.39, +10.70] |
| MOC-4 (hp 4, theta 8, R1) | -8.93 [-31.73, +7.13] | -6.24 [-28.21, +6.12] |
| family best, tau 0 / tau 0.30 | 4.63 / -3.29 | 5.72 / -2.14 |
| distinct DEV best (x1-eq by m) | 2.25 (SO theta 24-32, R2) | 2.88 |

Decision rule: a body survives only if the checker's TRAIN central is >= 9.80. Predictions for HELD (same scripts):
x1 HELD TBC-L32 4.6 +- 1.0, MOC-32 3.7 +- 1.0, family best <= 6; distinct HELD best 2.2 +- 1.5 x1-eq.

**HELD outcome (added after the freeze).**
- Every result is inside the forecast:
  - x1 HELD: TBC-L32 5.06, MOC-32 3.98, family best 5.06;
  - distinct HELD: best 2.11.
- x1 HELD is more repetitive than TRAIN. Lane twins are 0.4732 m against 0.4438, and lanes SO theta-8 skip is
  0.3264 m against 0.2929. That is why the SO and high-hp MO nets rise by 0.3-0.4 ms.
- Low-hp MO falls (MOC-4 -9.59, MOC-16 2.69), because the probe count rises with the repetition.
- The hi ends (11.4-12.4) exceed the bar only with every price at its favourable end at once.

## 2. Inputs and method

**Inputs.**
- Captures `bNNNN.{L,T,sa}` and `manifest.tsv` under `$UC_DATA` (default
  `/tmp/claude-0/s/999598212557/scratchpad/uc/data`).
- MODEL.md as frozen, including its Corrections:
  - removed-visit credit with wiring kept: 1.956 [1.71, 2.386] ns;
  - chase stage: 29.2 ms x1;
  - mispredict: 3.65 ns;
  - L2 and L3 line: 1.33 and 4.45 ns, MLP-inclusive;
  - about 0.205 ns a cycle;
  - bookkeeping margin: 1.3x.
- The W1 TBC event prices the inventor reused (W1 text-order-reconstruction s7). Units are ns.

  | term | price |
  |---|---|
  | K1, per m-row | 0.05 [0.035, 0.13] |
  | walked-bitmap zero fill, per byte | 0.045 [0.045, 0.09] |
  | offset table, per 32 codes | 0.30 [0.20, 0.50] |
  | probe | 4.7 [1.0, 9.1] |
  | registration | 2.1 [1.8, 5.3] |
  | chase-side event | 6.0 [5.0, 9.0] |
  | emit | 14.6 [10.6, 22.6], plus source lines |
  | source lines by distance (< 4 KiB, < 32 KiB, < 256 KiB, beyond) | 0 / 0.665 / 1.33 / 4.45; the favourable ends are lower for sequential reads |
  | reversed remote read | 4.45 |
  | MARK | 1.33 [0, 4.45] |

- `map/open-route.md`:
  - s2.4: bits and the `lanes::fits` refusal;
  - s2.6: `edited_length` runs after wiring;
  - s2.7: the chase. It has 96 anchors at (root + i·m/96) % m and 12 lanes (8 if m <= 65,536), and runs 32-step
    quanta. A lane that reaches an anchor idles until the quantum ends.
- Closure rows:
  - MODEL s6 F2;
  - CLOSURES "Co-travel cables in Open's frame, single-offset (TBC)";
  - prior R9 `f2-lite-in-frame` and its check.

**Simulator: `rs/src/main.rs` (crate `cmo-check`).**
- Written from the mechanism description, not from the inventor's `mo-census`. The header comment states every
  definition:
  - retained ranks, tour, nxt and word;
  - twin bits. The text frame clears root-1 and root. The lane frame also clears every anchor a and a-1;
  - the text oracle: BEST_STRICT, walked partners within ±15, and the MO probe at chain breaks;
  - Open's lane schedule: per-offset walker stacks, registration (the longer record wins), copy in one tick, and
    an exact resume;
  - the MO probe at h >= hp.
- Asserted on every executed copy:
  - the targets are unvisited;
  - words are equal at every step;
  - no anchor appears in a lane copy;
  - the resume equals the target's real next rank;
  - no two stacks collide.
- Asserted per variant: taken == m, and every rank is visited once.
- Build: safe Rust, release profile, `overflow-checks = true`, no target features.
- HELD ids (x1 ord >= 117, distinct ord % 50 == 25) need `CMO_ALLOW_HELD=1`.
- `CMO_RLE_CLEAR=1` clears the twin bits on both sides of every RLE1-edited rank (s7). Probes then also refuse
  edited ranks. All priced counts use it.

**Pricing: `price_check.py`.**

net = removed - U3 - 1.3 x (constructor + bookkeeping + U1 + U2) - U4, where:
- removed = copied visits x 1.956 in R2. In R1, reversed visits earn 1.04 [0.98, 1.32] instead;
- constructor = m x K1 + m/8 x zero fill;
- bookkeeping = offset table + probes + registrations + chase-side events + emits + source lines + reversed remote
  reads (+ MARK in R2) + tau x walked visits.

[lo, hi] takes every price at its unfavourable or favourable end.

The "inv" convention is the same counts without U1-U4. It reproduces the inventor's sheet, and the small gaps are
the RLE1 clear:

| body | inv | inventor |
|---|---|---|
| TBC-L32 | 5.65 | 5.72 |
| MOC-32 | 4.81 | 4.83 |
| MOC-16 | 4.16 | 4.17 |
| MOC-4 | -6.26 | -6.24 |

Counts are scaled to x1 by m: x2.0371 for TRAIN, x1.9643 for HELD, x2.1869 for DEV and x2.2384 for distinct HELD.

## 3. (a) Count reproduction on TRAIN (117 blocks, m 13,042,101, n 105,298,817)

Without the RLE1 clear and with word equality (`out/compare_inventor.txt`, from `compare_inventor.py`):

| variant | skip (checker / inventor) | events | reversed | regs | bytes | |
|---|---|---|---|---|---|---|
| text SO theta 1 | 5,799,169 / same | 1,998,002 / same | - | - | 61,518,166 / same | identical |
| text SO theta 8 | 3,938,509 / same | 120,419 / same | - | - | 26,042,721 / same | identical |
| text SO theta 32 | 3,304,006 / same | 54,579 / same | - | - | same | identical |
| text MO theta 1 / 8 / 32 | 6,863,314 / 4,446,489 / 3,483,100, same | 1,609,097 / 163,090 / 56,007, same | - | - | same | identical |
| lanes SO theta 4 | 4,445,332 / same | 297,099 / same | 88,792 / same | 303,496 / same | same | identical |
| lanes SO theta 8 | 3,827,257 / same | 126,321 / same | 43,074 / same | 129,531 / same | same | identical |
| lanes SO theta 16 | 3,440,535 / same | 77,010 / same | 25,164 / same | 79,160 / same | same | identical |
| lanes SO theta 32 | 3,089,112 / same | 53,983 / same | 16,154 / same | 55,379 / same | same | identical |
| lanes MO hp 4 theta 8 | 4,264,795 / same | 159,036 / same | 51,084 / same | 169,339 / same | same | identical |
| lanes MO hp 8 theta 8 | 3,991,709 / same | 119,171 / same | 40,215 / same | 124,979 / same | same | identical |
| lanes MO hp 16 theta 16 | 3,576,665 / same | 74,174 / same | 23,863 / same | 77,115 / same | same | identical |
| lanes MO hp 32 theta 28 | 3,252,241 / 3,252,144 | 55,840 / 55,849 | 16,882 / same | 57,808 / 57,787 | +0.0004% | inventor's key is code mode |
| lanes MO hp 32 theta 32 | 3,203,829 / 3,204,527 | 53,072 / 53,082 | 15,697 / 15,705 | 54,856 / 54,815 | -0.012% | inventor's key is code mode |

Other comparisons:
- Twins: text 5,800,662 and lanes 5,790,828, identical to the inventor's word mode.
- Base rounds: 43,130 against the inventor's 43,247 quanta. That is about one a block, a convention for the final
  partial quantum. The round ratios agree: lanes SO theta 8 is 0.7226 here and 0.7233 in the inventor's count.
- Probe totals differ by 0.3-1.4%. The inventor's count includes the probe that ends an event by leaving the
  window; mine does not.

With the RLE1 clear (the priced counts), lanes SO skip falls:
- theta 32: 3,089,112 -> 3,069,902 (-0.62%);
- theta 8: 3,827,257 -> 3,819,830 (-0.19%).

**reproduced_counts = true** for TBC-L32, MOC-32, MOC-16 and MOC-4. TBC-S's sentinel quanta were not re-simulated.
s5.5 bounds it without them.

## 4. Invariant spot checks

| inventor invariant | checker result |
|---|---|
| N1/N2 offset monotonicity | **Confirmed.** Word mode, text MO theta 8: of 305,347 successful probes, 305,307 grow, 11 stay equal and 29 shrink. The share that leaves the window is 0.445 at theta 8, 0.607 at theta 1 and 0.463 at theta 32. HELD: 0.99984 grow. Reason: if the rows between s and t share the word and the next-offset, nxt[t] - nxt[s] is at least the row gap. A break therefore almost always widens the offset. |
| MO coverage against events | Confirmed exactly (s3). At equal lane events, MO hp 8 covers 0.3061 m at 119,171 events, against SO theta 8's 0.2935 m at 126,321: +0.0126 m. |
| Lane schedule against the text oracle | Confirmed. f_lane = 3,827,257 / 3,938,509 = 0.972. Events are 1.049x. The reversed share is 0.341 of events and 0.327 of skip. Registrations are 1.025 an event. |
| Code equality = word equality | Not reproduced, because the checker uses word equality only. The inventor's -259 twins are smaller than the RLE1 clear, which the inventor's code mode does not apply (s7). |
| Sentinel flag | Not re-simulated. Bounded instead (s5.5). |
| Event floor > break-even | **Confirmed and strengthened** (s6): three or more branches, not two. |
| Credit needed for the bar | Confirmed, and higher: 2.78 ns TRAIN, 2.64 HELD, 3.57 DEV and 3.66 distinct HELD (`out/credit_needed.txt`). The inventor had 2.585 TRAIN and 3.361 DEV. |
| Far continuation is a walk | Agreed by argument: past ±15 there are no twin bits, so each visit needs the target's own link, which is the chase hop. Not counted separately. |
| Theta cliff | Confirmed with the RLE1 clear. Lanes SO covers 0.2354 / 0.2231 / 0.1594 m at theta 32 / 40 / 48, against the inventor's 0.2369 / 0.2259 / 0.1627. Events are 109.7K / 98.3K / 58.4K x1, against 110.0K / 99.4K / 59.9K. |
| Distinct regime (DEV) | Confirmed. Twins are 0.4362 (lane) and 0.4366 (text). Lanes SO theta 8: 0.2535 m at 145,534 events (inventor 0.2538 at 145,325). Theta 32: 0.1482 (inventor 0.1489). The checker's best central is 2.25; the inv convention gives 2.85-2.97 against the inventor's 2.88. |
| N10 spare link bits | **Refuted** (s8). A spare bit exists on every block. |

## 5. (b) Uncharged costs and re-pricing

**5.1 Constructor (priced first).**
- K1 twin bits in the wiring fill plus the walked-bitmap zero fill cost 1.48 [1.08, 3.75] ms x1, as the inventor
  has it.
- Added: the RLE1 clear after `edited_length`.
  - There are 54 edited ranks a block (6,370 on TRAIN), so about 110 bit clears a block, under 0.001 ms x1.
  - It removes 0.2-0.6% of the skip (s7).
- Nothing else is added: no sort, no scatter, no allocation. The registration table is epoch-tagged, so it needs
  no zero fill.

**5.2 U1: the walker-side registration branch, 3.65 [0, 3.65] ns a registration.**
- The walker registers when a stack ends with h >= theta and an unvisited target start. That is data-dependent
  and happens once in 50-60 walked visits, so the branch is mispredicted almost every time it is taken.
- None of the inventor's terms covers it:
  - the 2.1 ns registration covers the record store and flag RMW only;
  - the chase-side 6.0 covers the copier's flag branch;
  - the emit 14.6 covers the escape.
- Central before the margin: 0.41 ms (TBC-L32), 0.43 (MOC-32), 1.27 (MOC-4).

**5.3 U2: a second emitter escape on reversed events, 3.65 [1.8, 5.0] ns a reversed event.**
- An R2 reversed event needs two escapes: the target is spelled from the source's tape (remote read), and the
  source becomes a memcpy (MARK). The inventor prices one emit event.
- In R1 the reversed target's escape is unpriced, because the emit term covers forward events only.
- Central: 0.12-0.38 ms.

**5.4 U3: chase credit against measured rounds. U4: working-set lines.**
- U3. The removed credit assumes 1.10 ns of chase work saved on every copied visit. The simulated rounds say how
  much lane time is actually saved.
  - U3 = max(0, (skip - events) x 1.10 - (1 - q) x 29.2), with the copy tick allowed in the central.
  - It comes to 0.10-0.23 ms, which confirms R9's makespan-neutral result.
- U4. The new structures (twin, walked and offset tables, plus records) take about 3m/8 + 16 x regs bytes.
  - They sit beside a working set already over the 2 MiB share (MODEL s4). No structure is removed, so there is
    no cliff credit.
  - Charged at 2 traversals x 3 cycles a line: 0.21-0.31 ms.

**5.5 TBC-S (sentinel): bounded without re-simulation.**
- At tau 0, TBC-L already tests the flag on every hop for free. TBC-S can save at most the copier's in-loop flag
  mispredict, 3.65 ns an event.
- That saving is generous: the anchor-or-cable test at the end of each quantum is still data-dependent.
- Its events, registrations, emits and reversed costs match TBC-L's, and its quanta are worse.
- So TBC-S <= TBC-L(theta) + 1.3 x events x 3.65 ns:
  - TRAIN: 4.63 + 0.52 = 5.15 at theta 32, and 2.13 at theta 8. The maximum over theta is 5.15.
  - HELD: 5.06 + 0.58 = 5.64.
- On the inventor's measured quanta: 2.95 - 1.3 x (U1 + U2) = about 2.3.

**5.6 Re-priced TRAIN sheet** (tau 0, best design per variant; `out/price_train.txt`).

| variant | net central [lo, hi] | inv | probes free |
|---|---|---|---|
| lanes SO theta 8 (R1) | 0.91 [-11.56, 8.63] | 3.05 | - |
| lanes SO theta 16 (R2) | 3.86 [-7.51, 10.82] | 5.27 | - |
| lanes SO theta 24 (R2) | 4.47 [-5.38, 10.57] | 5.61 | - |
| lanes SO theta 28 (R2) | 4.56 [-4.92, 10.47] | 5.65 | - |
| **lanes SO theta 32 (R2) = TBC-L32** | **4.63 [-4.54, 10.36]** | 5.65 | - |
| lanes SO theta 40 (R2) | 4.51 [-4.12, 9.89] | 5.46 | - |
| lanes MO hp 16 theta 16 (R2) = MOC-16 | 2.75 [-10.25, 11.22] | 4.16 | 4.51 |
| **lanes MO hp 32 theta 28 (R2) = MOC-32** | **3.72 [-6.99, 10.75]** | 4.81 | 4.99 |
| lanes MO hp 32 theta 32 (R2) | 3.76 [-6.69, 10.66] | 4.79 | 5.07 |
| lanes MO hp 4 theta 8 (R1) = MOC-4 | -8.93 [-31.73, 7.13] | -6.26 | -0.11 |

Central decomposition, ms x1:

| body | removed | constructor | bookkeeping | U1 | U2 | U3 | U4 |
|---|---|---|---|---|---|---|---|
| TBC-L32 | 12.23 | 1.48 | 3.58 | 0.41 | 0.12 | 0.10 | 0.23 |
| MOC-32 | 12.88 | 1.48 | 4.73 | 0.43 | 0.13 | 0.14 | 0.23 |

At tau 0.30 the best body is -3.29 on TRAIN and -2.62 on HELD.

## 6. Event floor against break-even (new invariant)

The break-even all-in event price, for R2 SO lanes at tau 0 and the central credit:

E* = (removed - U3 - U4 - 9.80 - 1.3 x (constructor + offset table)) / (1.3 x events)

The branch floor, at 3.65 ns each, comes to 12.1-12.4 ns an event before the 0.6 ns record and the source lines:
- the copier's flag branch, 1 an event;
- the walker's registration branch, 1.015-1.025 an event;
- the emitter escape, 1 an event;
- the R2 second escape, on the reversed share.

| theta | E* TRAIN | E* x1 HELD | E* distinct HELD | branch floor | floor + record + lines (TRAIN) |
|---|---|---|---|---|---|
| 4 | 6.43 | 8.10 | 3.51 | 12.1-12.4 | 14.83 |
| 6 | 7.76 | 10.38 | - | 12.2-12.3 | 15.70 |
| 8 | **8.06** | 11.52 | 1.40 | 12.3-12.4 | 16.41 |
| 10 | 7.92 | 12.03 | - | 12.3-12.4 | 16.70 |
| 12 | 7.51 | **12.04** | -6.95 | 12.3-12.4 | 16.88 |
| 16 | 5.93 | 11.57 | -18.28 | 12.2-12.3 | 17.15 |
| 32 | -1.00 | 6.64 | -64.44 | 12.1-12.3 | 17.73 |

- On every set, E* stays below the branch floor alone at every theta. The family therefore cannot reach 9.80 at
  the central credit, whatever the record and source lines cost. A negative E* means the removed work cannot pay
  for the fixed costs plus the bar even with free events.
- A branch-free registration (an unconditional record store per hop) removes U1 but adds a per-hop store, which
  is a tau term. Even then, the floor of 2.3 branches plus the record (9.0 ns) exceeds TRAIN's E* at every theta.
- TRAIN's E* would reach about 14.5 ns at theta 8 only at a 1.0x margin, which is not the frozen margin.

## 7. (d) Exactness

**7.1 Real blocks.** No assertion fired, and taken == m in every variant:
- blocks: 117 TRAIN, 116 x1 HELD, 60 DEV and 59 distinct HELD;
- every executed copy is asserted (s2);
- variants: text SO and MO at theta 1, 8 and 32; lanes SO at theta 4-48; lanes MO at hp 4-32.

**7.2 RLE1 hazard: a necessary step missing from the inventor's exactness argument.**
- `edited_length` runs after wiring. It gives every row whose word holds an RLE1 count byte a fresh code, but K1
  writes the twin bits in the wiring fill, from pre-edit codes.
- A copy across an edited rank is wrong when the two words place the count byte differently: the bytes in T are
  equal but decode to different output.
- Real TRAIN, without the clear: 40,513 of 5.2 M simulated copies (all variants) touch edited ranks, and none is
  a hazard.
- Synthetic blocks, without the clear (`out/synth_report.txt`):
  - block 0 (random binary): 289 of 2,041 lanes SO theta-1 copies are wrong, and 47 of 99 MO hp-4 copies;
  - block 8 (RLE1 contexts): 8 of 136.
- With the clear (W1 s7: "bits for the <= 4,096 edited rows are cleared after edited_length") there are zero
  hazards everywhere.
- The W2 text says "twin bits come from the final edges" but prices K1 in the wiring fill, and its census applies
  no clear. Its exactness therefore holds only with W1's clear. The clear costs nothing material, and the W2
  counts are 0.2-0.6% optimistic.

**7.3 Synthetic adversarial blocks** (`synth.py`, deterministic seed; `out/synth_cases.txt`).
- There are ten cyclic texts, with m from 214 to 26,226:
  - random binary;
  - random 4-letter;
  - three repeated blocks with mutation: 300-byte, 64-byte, and 1,000-byte with 0.2% noise;
  - identifier lines;
  - Thue-Morse with noise;
  - Fibonacci with noise;
  - RLE1 contexts;
  - near-periodic.
- The BWT comes from a rotation sort, and each block is checked to walk back to T.
- Every variant passes every copy assertion and taken == m. The variants are text SO/MO at theta 1/4, lanes SO
  at theta 1/2/4/8, and MO at hp 1/4.

**7.4 Malformed input** (`malformed_check.py`, `out/malformed_check.txt`).
- `CMO_CORRUPT=k` applies k pseudo-random transpositions of link targets, giving a permutation with several
  cycles. Words stay with their sources, and twin bits are recomputed from the corrupted links.
- This is the only malformed shape a once-written, code-bounded link table can take. Queue ranks are unique and
  the bands cover 0..m, so no rank can have two predecessors.
- Each variant is compared with plain walking on the same corrupted map: taken, the follower map (segment to end
  anchor) and every segment's visited-rank sequence (hashed).
- Runs: 9 TRAIN blocks at k = 0, 1, 7 and 200 (144 variant-blocks), and 10 synthetic blocks at k = 1, 3 and 30
  (120 variant-blocks).
- **0 mismatches.** Open's refusals (taken != m, `trace_cycle`, stop-on-anchor) see identical inputs with cables
  on. That includes the blocks Open would refuse: 7 of 9 at k = 200.
- The inventor's malformed plan is sound. Its "two predecessors" case cannot arise, but it is handled anyway.

**7.5 R2 MARK protocol: an obligation the inventor does not state.**
- Source sharing is common (`src_overlap_ev`, `rev_src_overlap_ev`):
  - lanes SO theta 32: 93% of events share source visits with another event, and 87% of reversed events share
    sources with another reversed event;
  - theta 8: 87% and 82%.
- A reversed target is spelled from the source's tape codes when the target is emitted, which is before the
  source region is emitted. So the MARK must not destroy codes a later remote spell still needs:
  - the record keeps the overwritten code;
  - two marks on one source start must chain, or fall back to R1.
- This keeps exactness and lies inside MARK's [0, 4.45] range.
- If conflicts force R1, R1's lower nets apply: the best R1 net on TRAIN is 3.76, at SO theta 32. That is the STOP
  direction.

## 8. N10 spare link bits: refuted

- Construction step 7 refuses a block unless `lens.len() - 1 <= (u32::MAX >> 1) >> bits` (`lanes::fits`). Bit 31
  is therefore zero on every non-anchor link the lane chase sees, apart from codes that `edited_length` adds after
  wiring.
- Upper bound on the codes after edits: D <= 256 + (bands_max - lit_bands_max) + edited. The bands come from the
  census `base-*-all.tsv`, the edited counts from the checker.
  - x1: the worst block uses 0.464 of the fits limit (block 143: 3,802 against 8,191). All 233 blocks leave two top
    bits free.
  - distinct: the worst is 0.566 (block 2075). 116 of 119 blocks leave two bits free, and all 119 leave one.
- One guard a block is enough: check D - 1 < limit. It also keeps a flagged code from equalling the stop pattern.
- The inventor's "up to 13-31% STOP-direction" unknown does not exist. R9's "31/233 blocks without a spare bit" is
  not supported. The inventor's pricing already assumed the bit, so no verdict changes.

## 9. (c) Closure rows

- **CLOSURES TBC row.** The row holds the value at <= 0.30 m at theta 8, about 26 ns an event, and tau 0.30
  [0.12, 0.60]. It reopens if a native A/B shows tau <= 0.02 with events <= 15 ns, or on multi-offset events. This
  body **duplicates** it:
  - the multi-offset reopen is tested and fails, because offsets widen at more than 99.98% of probes;
  - the native-A/B reopen is superseded. At tau 0 and the frozen event prices the best net is 4.63 (TRAIN) and
    5.06 (HELD). At an all-in 15 ns event, U1/U2 included, it is about 7.8-8.3, still < 9.80.
- **R9 f2-lite-in-frame and its check.** Same STOP direction. Its makespan neutrality matches U3's small size. Its
  "bits-18 no spare bit" is refuted (s8).
- **MODEL s6 F2** (per-record consumer cost, K 7.2-8.1 ns). The branches alone, 12.1-12.4 ns an event, exceed
  every break-even.
- **Interval-walk floors (P9-P11).** Not touched.

## 10. Witness commands

```sh
cd /home/user/mibz2/research/uc-intermediate/waves/W2/cables-multi-offset--check
./run_all.sh                    # build; TRAIN (clear off/on), DEV, synthetic, malformed; ~4 min, 2 threads
CMO_RUN_HELD=1 ./run_all.sh     # also x1 HELD and distinct HELD (after the frozen forecast)
python3 credit_needed.py out/train_main.tot.json
```

- Replay check: `./run_all.sh` ran in 2 min 04 s. It reproduced these byte for byte: `price_train.txt`,
  `price_dev.txt`, `compare_inventor.txt`, `synth_report.txt`, `synth_cases.txt` and `dev_main.tot.json`.
  - `train_main.tot.json` differs only in the taken and hash fields of the malformed test. They were added after
    the first run, and every count is identical.
- The per-block dumps are in `/tmp/claude-0/s/999598212557/scratchpad/cmo_check/*.jsonl`. Their sha256 sums are in
  `out/dumps.sha256`.
- Outputs:
  - `out/price_{train,dev,held,dheld}.txt`;
  - `out/{train,train_main,dev_main,held_main,dheld_main}.tot.json`;
  - `out/compare_inventor.txt`, `out/credit_needed.txt`, `out/malformed_check.txt`;
  - `out/synth_cases.txt`, `out/synth_report.txt`.

## 11. Counterevidence and next questions

What could overturn the STOP:
- **A removed-visit credit above 2.64-2.78 ns.** The MODEL's favourable end is 2.386. It would take new E1 evidence
  that a skipped run of 30+ visits saves more per visit than isolated skips do.
- **An event with fewer than three unpredictable branches.** The copier, registration and escape decisions are
  each data-dependent, and the check found no predictable form for any of them.

Next questions:
- Could one branch-free mechanism merge registration and copy, so that the walker's write is the copier's flag?
- Does the context-interval representation (the inventor's next question 2) escape the band-splice split-piece
  floor?
- Should CLOSURES record that a spare link bit exists on every block (s8), so that future flag-in-link bodies stop
  carrying the N10 unknown?
