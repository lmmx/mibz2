# W2 rescue critic: the escapes the workers and checkers missed

Role: rescue critic for wave W2. Every W2 body and family ended STOP, sub-bar or refuted. SPI counts as refuted,
because its check failed. For each target this file looks for the one kind of escape that can matter: a variant that
changes the binding term itself, through a different operation, order, coordinate, layout, or division of labour
between front, constructor and consumer. Re-tunings do not count. Each target gets:
- the missed escape;
- a sketch priced at the frozen MODEL prices, constructor first;
- the decisive test;
- a strength: strong, plausible, weak or none.

An escape that re-enters a closed row without new evidence is rated none.

Evidence:
- **E0.** Exact counts: the forward walk of `spi-forest-kernel/census.py`, re-run in two orders and two layouts.
- **Deterministic LRU cache replay** at the E1 geometry (L1 32 KiB 8-way, L2 256 KiB 4-way, 64 B lines) of the two
  tables that walk reads. It is not Cachegrind, and it gives a lower bound (s3).
- **Arithmetic** on frozen `model/MODEL.md` prices and on the W2 files' own counts.

What this critic did not do:
- **HELD was never read.** The replay asserts that every id is in `B.split('x1')[0]`. It ran only on TRAIN ids 0,
  37, 73, 90, 13, 61 and 100.
- No crate build, no benchmark, no hardware run, no git operation.
- Files written: this one plus `waves/W2/rescue/` (two scripts and their outputs).

Units are x1 ms, as in MODEL s0. The bar is 9.80 ms x1 net, and costs carry the frozen 1.3x margin.

## 0. Result

**No target has a strong or plausible rescue. Two are weak, and the rest are none.** The common reason is that
every W2 binding term is one of three things:
1. a per-event floor that already sits at the cheapest measured exact operation;
2. a removable pool whose free-ceiling is below the bar;
3. a frozen accounting rule (the s4 credit, rule 4) that no layout or operation can change.

| target (angle:body) | binding term (as checked) | missed escape examined | strength |
|---|---|---|---|
| spi-cell-kernel:K-iii, K-ii, K-floor, K-i | cells >= 40 Ir plus 0.2-0.3 dependent misses a cell; prepass 256-stream pass | level-order (breadth-first) vector walk with independent gathers; F-indexed single table | none |
| spi-forest-kernel:B1, B2, B3 | one dependent random read an event in a >= 510 KiB table, >= 25 Ir, 0.4-0.6 branches; 1.838 r events | the same, plus chase-price lanes | none |
| retained-set-frontier:RSF-1, RSF-4 | same walk at X = {',','['} / depth caps | same | none |
| spi-consumer:SPI-consumer | no constructor <= 53.83 ms x1 exists | inherits the constructor result | none |
| spi-consumer:SPI-composition, retained-set-frontier:RSF-2 | induction 0.73-0.83 m events > 0.35 m | trie over Open codes | none (already answered by RSF-2 N6) |
| retained-set-frontier:RSF-3, RSF-5, RSF-6 | N3 exchange rate 2.07 ns an event; 5.67 r heads; class choice <= +0.10 | none changes the term | none |
| literal-construction-share:CEIL, LBM | literal share of construction 6.2-7.3 ms < 9.80 | joint construction + visit literal representation | none (re-enters CSP and literal-regime B2) |
| distinct-residency:R1 | 2-3 bits a row worth 0.05-0.08 ns; RMW constructor 0.256 ns a row | none for CPU (see overlay for traffic) | none |
| distinct-residency:R2 | no aliasing schedule | queue-under-links aliasing; premise correction (s5.2) | none |
| distinct-residency:R3 | crossings x park | branchless park; perfect-residency free park | none |
| distinct-residency:R4, W1-A | owner lever; retained-set width oracle | - | none |
| cables-multi-offset:TBC-L32, MOC-32, MOC-16, MOC-4, TBC-S | >= 3 unpredictable branches an event (12.1-12.4 ns) against E* <= 8.06 ns | structural copy length (boundary-forest depth); merged registration + copy | none |
| overlay-traffic-stack:O1, S1, S2, S3, S4, O5 | CPU value 3 cycles a credited line (s4) | none can change a frozen rule; S3 and S4 already cross the traffic cap | none (no rescue needed for the traffic role) |
| overlay-traffic-stack:FS-SymBuf | dominated by O1 | - | none |
| overlay-traffic-stack:F-worker-lived (family) | wiring's queue + links live set; floor 3.416 > 3.39 | **a links-width change (R1 packed links) under the S2 stack** | **weak** (dominated by S3) |
| spi family as a whole at 1.0x margin | - | depth-first walk at free independence | **weak**, recorded only so the ranker sees the margin dependence (s4.1) |

The angles w1-held-verify and destination-ledger price no bodies (s4.8).

## 1. Inputs read, and the closure rows touched (exact assumptions)

Read, all on the working tree:
- **Campaign.** `README.md` (rules 1-9, evidence classes) and `model/MODEL.md` (s0-s7, Corrections). The MODEL
  prices used here are:
  - removed visit 2.17 ns, or 1.956 with links kept wired;
  - chase hop 1.10 ns (12 lanes, links ~442 KiB);
  - L2 gather 1.33, L3 gather 4.45 (MLP-inclusive), mispredict 3.65 ns;
  - radix 2.85-4.1 ns a record;
  - wire_row 0.214;
  - rule 4 (spelling basis 14.8 against cost-map 31.5);
  - the s4 traffic cap 3.39 B/B, with the frozen credit of 3 cycles a credited line, granted only if WS + 0.88 MiB
    < 2 MiB.
- **Closures.** `model/CLOSURES.md`, rows: SPI by induction; X subset of R / composition; residency-scheduled
  chase; compressed permutation per hop; front-fused / C-blindness; retained-set width; wiring variants; output
  residency.
- **W1.** `waves/W1/RANKING.md` (S1-S5, the completeness critique), `waves/W1/literal-regime--check.md` (B2, a
  post-wiring pass, refuted at -8.40), `waves/W1/alternate-factorizations.md` s3 (phase-partitioned chase;
  96 anchors) and `waves/W1/short-context-blocks.md` (w*).
- **W2.** Every body file and check: spi-cell-kernel, spi-forest-kernel, spi-consumer, spi--check,
  retained-set-frontier, literal-construction-share, distinct-residency, cables-multi-offset and its check,
  overlay-traffic-stack, destination-ledger, and STATE.md.
- **Prior closures.** `model/inputs/pic-DECISION.md`:
  - CSP (class-split page spelling) is exact, memory-safe and independently reviewed, but failed its frozen screen
    at 1.0-3.6 ms x1;
  - the wiring row records "aliased Links (refuted: fallback liveness)".

  `model/inputs/pic-map_stops-c.md`:
  - L244: the LONG-visit control-flow ceiling;
  - L245: a uniform-64 one-pass dispatch was KILLED, because it does not transfer fresh at four threads;
  - L257: a LONG visit costs 46.8 cycles = 8.5-8.8 ns, all visit work is about 14.5-14.8 ms x1, and control flow is
    6.3-7.1.

  `model/inputs/pic-vocab_prices.md` (le32 0.72, le64 1.02, long_exit 14.11).
- **Source map.** `map/open-route.md` s0 and s2.5: wiring reads the queue sequentially in byte-major k order and
  writes `edges[dst..dst+span]` at random band positions.

The exact assumptions each target relies on are restated in its section in s4.

## 2. Method

1. **Find the binding term.** For each target, take the binding term from the checker where there is one, and from
   the inventor otherwise.
2. **Ask whether any operation, order, coordinate, layout or division of labour changes that term**, not just its
   coefficient.
3. **Price the escape from its constructor outward.** Charge every indirect access, guard, sort, allocation and
   downstream cost.
4. **Use the most favourable defensible price and see whether the bar still fails.** If it fails at that price,
   the strength is none.
5. **Where a missing number decided the rating, measure it at E0 or with the replay** (s3).

Prices for independent misses come from `distinct-residency.md` s3.3:
- an independent L3-hit turn adds D_L3 = 21.27 / 10 - 0.255 = **1.87 ns** [lo 0.82, hi 3.12], where 21.27 is the
  single-lane L3 latency over 10 fill buffers;
- L2 hits under 12 lanes are hidden at about the issue cost.

An instruction costs 0.205 / 4 = 0.05125 ns, i.e. 4-wide at 0.205 ns a cycle (the ten-thread clock).

## 3. New evidence: the record-table residency of the SPI forward walk under any order and layout

The SPI checker's walk budget is **1.02 ns an event** (spi--check s8: (53.83 - 6.35 fixed - 17.51 merge at a 22-Ir
floor - 0.83 guard) / 28.58 M), or 1.83 at a 1.0x margin. The obvious missed escape is a different order, a
level-synchronous breadth-first frontier, whose gathers are independent, so they are fill-buffer-bound rather than a
dependent chain. It would be run with vector lanes and the F-indexed single-table layout that RSF N2 describes. The
unknown that decides it is the misses an event under each order.

**Replay** (`rescue/lvl_replay.py`):
- It runs census.py's exact forward walk: the same cells and the same events. Only the processing order changes:
  LIFO (depth-first, the kernel's) or FIFO by trie depth (level-synchronous).
- It replays the accesses to two layouts:
  - **K**, the measured kernel's: rec[k] at 8 B a run, plus the 16 B out-edges of multi runs;
  - **F**, RSF N2's form: one 16 B record per F-piece j, which is also the record of L-run oq[j]. A single run then
    needs one random line, and a multi run one contiguous slice.
- Only those tables are replayed. Frontier, path buffer and dictionary are excluded, so the misses are a **lower
  bound** for every mode.

Pooled over seven TRAIN blocks, events/r 1.869 (`out/lvl-train7-priced.txt`):

| mode | accesses / event | L1 misses / event | **L2 misses / event** | per-block range | memory ns / event at D_L3 1.87 [0.82, 3.12] | walk budget 1.3x / 1.0x | Ir / event left for everything else, 1.3x / 1.0x |
|---|---:|---:|---:|---|---|---|---|
| depth-first, K | 5.96 | 0.623 | **0.315** | 0.229-0.445 | 0.589 [0.258, 0.983] | 1.020 / 1.830 | 8.4 / 24.2 |
| level-order, K | 5.96 | 0.634 | **0.356** | 0.280-0.511 | 0.666 [0.292, 1.112] | 0.639 / 1.449 | **-0.5** / 15.3 |
| depth-first, F | 5.69 | 0.534 | **0.352** | 0.287-0.424 | 0.658 [0.289, 1.098] | 1.020 / 1.830 | 7.1 / 22.9 |
| level-order, F | 5.69 | 0.543 | **0.367** | 0.311-0.457 | 0.686 [0.301, 1.144] | 0.639 / 1.449 | **-0.9** / 14.9 |

The level-order budget is lower by (11.47 - 0.57) / 28.583 = 0.381 ns. Breadth-first order loses the depth-first
walk's free path-buffer dictionary and pays the copy-on-branch dictionary, 11.47 ms (RSF s6).

**Invariants (E0 counts, LRU replay):**
1. **Level order never lowers the misses.** Pooled, it raises them by 13% in layout K (0.356 against 0.315) and by
   4% in layout F (0.367 against 0.352). Depth-first order
   is the locality-friendly order, because siblings land in adjacent runs. Breadth-first interleaves unrelated
   subtrees. A level schedule buys independence only, never residency.
2. **The F layout does not help either** (0.352 against 0.315). Its 16 B record doubles the table, and that costs
   more than the edge read it saves.
3. **No order or layout goes below 0.229 L2 misses an event on any block.** That is the same density as Open's own
   chase (0.305 L2 misses a row on block 0, distinct-residency s3.3), in a larger table.

**Pricing the escape** (constructor first; merge, guards and fixed terms at the checker's floors, inside the 1.02
budget):
- **Level-order vector frontier.**
  - Memory alone, at full independence, is 0.666 ns an event. That is more than the whole 0.639 budget, before
    any instruction. **Killed at the frozen margin at every price end**: at lo D_L3 the memory is 0.292, which
    leaves 6.8 Ir an event.
  - Gathers alone exceed that. With AVX2 and no compress-store, two 4-qword gathers per 8 lanes for a 16 B record
    cost about 2 cycles an event (0.41 ns) at gather throughput.
  - On top of that, 27% of events are multi-run cell steps (0.500 r of 1.838 r; 12.8% of them at degree > 64).
    They need a scalar fan-out at about 40 Ir: 0.27 x 40 x 0.05125 = 0.55 ns an event.
  - **Floor >= 0.666 + 0.41 + 0.55 = 1.63 ns an event**, against 0.639 (1.3x) and 1.449 (1.0x). It fails at both
    margins.
- **Depth-first lanes.** They keep the free dictionary, but the measured 8-lane form adds +43 Ir and +0.755
  mispredicts an event (spi-forest-kernel s4). That is 2.2 + 2.76 = 4.96 ns before memory. Killed.
- **Depth-first at chase prices.** An SPI event is at least a chase hop: one dependent load plus a byte or
  separator test, against a larger table. At the chase's 1.10 ns, 28.58 M events cost 31.4 ms, against a walk
  budget of 29.14 ms (1.02 x 28.58). It fails even if lanes were free. The spi--check issue floor (>= 25 Ir, 1.28
  ns) is higher again.

Witness:
- `cd waves/W2/rescue && python3 lvl_replay.py 0 37 73 90 13 61 100 > out/lvl-train7.jsonl` (about 10 s, one
  process);
- `python3 lvl_agg.py out/lvl-train7.jsonl`.

Block 0 reproduces census.py's 93,348 events.

## 4. Per-target rescues

### 4.1 SPI constructor family (spi-cell-kernel K-iii, K-ii, K-floor, K-i; spi-forest-kernel B1, B2, B3; RSF-1; RSF-4)

**Binding term.**
- N1: events are at least r for every X.
- Each event is one data-dependent L2-or-worse record read, at least 25 Ir, and 0.4-0.6 inherent branches.
- The constructor checked at 386.54 ms x1 [218.82, 548.01] (guarded 393.16), against an admission line of 53.83
  (77.05 at 1.0x).
- The checked issue floor is 153.4 ms, and the idealised floor 80.4.

**Missed escapes examined.**
1. *Order: a level-synchronous vector frontier.* Its new feature is the independent gathers. B3 priced
   level-synchronous scalar work at 40 Ir and 3.23 ns of memory, and assumed no residency effect. Killed by s3: level
   order raises the misses, and its memory floor alone exceeds the level-order budget.
2. *Layout: the F-indexed single table, with no separate edge table.* Killed by s3: 0.352 against 0.315 misses.
3. *Coordinate: carry cells as F-positions, so that a child's own record is the record its parent already scanned.*
   This is layout F: the child's (st, J0, J1) sits in the scanned record. It saves the second random read of multi
   runs, but the bigger table gives that back.
4. *Division of labour: take the run graph from Open's wiring instead of the merge (17.51-24.4 ms).* That is the
   composition body RSF-2, closed at 0.73 m induction events (s4.2).
5. *Division of labour: have the front emit the F-order lists already merged.* The F-order per-byte lists are
   complete only at block end (spi-forest-kernel next question 3), and front C-blindness keeps F-side facts out of
   the front (CLOSURES). This re-enters closed rows.
6. *Per-word work (the CLOSURES reopen clause a).* It needs the words before decoding them. Cross-block reuse is
   closed at 0/1,962, and no exact per-word source exists.

**Priced sketch (best case, level-order vector).**
- Constructor: merge 17.51 + fixed 6.35 + guard 0.83, with the depth-first dictionary (0.57, inside the fixed 6.35)
  replaced by the copy-on-branch dictionary 11.47: 35.59.
- Walk: 28.58 M x (memory 0.666 + gathers 0.41 + multi-run scalar share 0.55 = 1.626) = 46.48.
- Total **about 82.1 ms x1 against 53.83**: it fails by about 28, or 53%. Even at the 1.0x line of 77.05 it fails,
  by about 5.
- Exactness would be B1's: the same cells, so the same pieces and the same words. Malformed input would take B1's
  guards: arena bound, multi-cycle refusal after ceil(log2 r) + 1 rounds, separator/p checks. Neither matters once
  the price fails.

**Decisive test.** Already run (s3), and it kills. What would overturn it: an exact SPI walk measured at E1 with at
most **0.10 L2 misses an event and at most 8 Ir an event** together. s3 shows the first is unattainable by order or
layout at the TRAIN table sizes.

**Strength: none** for every body in the family.

There is one recorded margin dependence (weak). Depth-first order at free independence leaves 24.2 Ir an event at
the 1.0x margin. No known mechanism delivers that independence, since the measured lanes cost +43 Ir, and the frozen
margin is 1.3x. The ranker should not read this as an opening.

RSF-4 (depth caps) gains only through spelling above 64 B, and its depth pass costs about 1 ns an event. **None.**

### 4.2 spi-consumer:SPI-consumer and spi-consumer:SPI-composition (with RSF-2)

- **SPI-consumer.** The consumer is checked: ceiling 79.78 at a free constructor, exact on every composed block. Its
  only blocker is the constructor (s4.1). There is no consumer-side escape, because the consumer does no lookup.
  **None.**
- **SPI-composition.** Its reopen condition is an induction that shares Open-band paths across pieces (a trie over
  Open codes) in at most ~0.35 m steps at 1.10 ns. RSF-2's N6 already answers it: the exact shared induction count
  is E_comp = 1.310 per thin run = **19.36 M x1 = 0.73 m**, more than twice the threshold. The spi-consumer census
  gives 0.826 m unshared. The two W2 files closed the same question from different sides, but neither cites the
  other. **None.** It re-enters a closed row, now with the count that closes it.
- **N7, not a rescue but an attribution the ranker needs.** RSF N7 finds an 8.99 ms x1 "wide-slot spelling credit":
  W1's le32/le64 slot prices applied to Open's own words over 16 B. Three closures make that credit unavailable to
  Open:
  - the uniform-64 one-pass dispatch, the direct mechanism, was KILLED fresh at four threads (L245);
  - all visit work is about 14.5-14.8 ms x1, of which control flow, the only part slots could change, is 6.3-7.1
    (L257);
  - class-split page spelling measured 1.0-3.6 ms x1 (pic-DECISION).

  So 8.99 exceeds anything removable on Open's side (at most 6.3-7.1, and measured at most 3.6). The SPI consumer's
  own le32/le64 prices carry the same L245 non-transfer risk. The consistent treatment is to deduct nothing from SPI
  budgets for N7, and to mark the SPI consumer's 17-64 B spelling prices as unproven fresh at four threads.

### 4.3 retained-set-frontier:RSF-3, RSF-5, RSF-6

- **RSF-3 (hybrids S u R_Z).** N3: retaining thin rows saves events at no better than 2.07 ns of budget lost per
  event saved. Retained thin rows must be wired and chased like Open's, and the term is the per-row visit-plus-wiring
  cost against the per-event cell cost. Changing it needs a cell cheaper than a retained row. That is the s4.1
  question again, which s3 answers. **None.**
- **RSF-5 (run heads).** 5.67 r events (76 M x1) by construction. **None.**
- **RSF-6 (per-block class choice).** It is bounded at +0.10 ms x1 for c <= 2.0 by the frontier's flatness. No
  operation changes a selection ceiling. **None.**

### 4.4 literal-construction-share:CEIL and literal-construction-share:LBM

**Binding term.** The literal share of construction is 6.2-7.3 ms x1. CEIL is 6.71 [6.16, 7.27], 9.02 uncalibrated,
below 9.80 with the pre-merge free. LBM's own constructor is 12.50 raw (floor 2.76), net -0.81.

**Missed escape examined.** Change the division of labour, so that literal rows leave construction and the
visit/spelling side together: literal rows are 82.0% of m. Three versions:
1. *Literal visits spelled from bands without wiring them.* Wiring is not removable for retained rows. Literal rows
   are retained rows whose return words are one byte, and un-retaining them is the adaptive-retained-set direction:
   +2.84 bands and +26 steps per removed width-1 run (CLOSURES retained-set width; RSF s1). Raising the retained
   width the other way is penalised by the I7 premium (distinct-residency s6.5).
2. *A literal-class spelling path.* This is CSP, measured at 1.0-3.6 ms x1 and failing its frozen screen
   (pic-DECISION). The literal-regime W1 B2 post-wiring pass was refuted at -8.40.
3. *A free I7 premium.* The I7 premium (1.20 / 0.72 ns a wired row) is available only to a body that shrinks the
   wired table. That needs renumbering, at a radix pass of at least 2.85 ns x m = 75.7 ms.

**Priced sketch (joint ceiling, constructor first).**
- LBM's constructor floor 2.76, then CEIL 6.71 + CSP's measured best 3.6 = 10.31 gross.
- Net <= 10.31 - 1.3 x 2.76 = **6.72 < 9.80**, at the most favourable end of both measured pools.
- Exactness: the shipped literal band semantics. Malformed input: as LBM.

**Decisive test.** None is needed; the ceiling is under the bar on measured pools. What would overturn it: a
literal-row representation that removes wiring for literal rows (0.214 ns a row x 0.82 m = 4.66 ms) as well as
the chase hop. That requires that literal rows are not retained, which re-enters the retained-set width closure.

**Strength: none** for both.

### 4.5 distinct-residency: R1, R2, R3, R4, W1-A

- **R1 (bit-packed links).**
  - Binding: the information floor of 29.0 bits a link (distinct) or 29-30 (x1) leaves 2-3 bits a row, worth
    0.05-0.08 ns a row. The read-modify-write constructor costs 0.256 ns a row (6.80 ms x1), and the per-hop
    extraction 0.14.
  - No operation changes the information floor. A front-side packing is C-blind (ranks are known only after the
    front).
  - **None for CPU.** Its traffic use is the overlay family's weak rescue (s4.7).
- **R2 (cliff overlay ceiling 0.91).**
  - Missed escape examined: alias the queue under links (wiring writes links into the queue's own lines).
  - The premise R2 used, "aliased Links refuted: Runs live until capture can refuse", is **stale for the queue in
    0.5.38**. Per overlay-traffic-stack s1 and S3's exactness item, the queue's only reader on every path,
    fallbacks included, is wiring, and every fallback re-plans from symbols (`front_compact`), never from the
    queue.
  - The real obstruction is write order. Wiring reads the queue sequentially in byte-major k order and writes each
    band's `edges[dst..dst+span]` at random dst. An in-place schedule needs every write to land in already-consumed
    queue lines, which holds only for dst-ordered wiring (the closed wiring-variants row) or after a radix
    re-ordering of the queue (at least 2.85 ns x m = 75.7 ms).
  - The ceiling is 0.91 ms x1 anyway, under the frozen s4 rule. **None**, with the premise correction recorded in
    s5.2.
- **R3 (residency-scheduled chase).**
  - Binding: crossings x park, with crossings 0.3446 a row at 256 KiB slices and park 2.0 [1.0, 5.7], against a
    break-even of 0.86-0.88.
  - Missed escapes examined:
    - *A branchless park.* An unconditional store of lane state to the bucket of the target slice, with a
      predicated pointer advance. That is about 6 instructions on every hop (0.31 ns a row) plus the reload of
      parked lanes (0.07). New chase = 0.416 (L2-resident floor) + 0.15 x 1.87 (in-slice L2 misses) + 0.10
      (compare) + 0.38 = 1.18 ns a row, against 1.10 today: a loss.
    - *Perfect residency and a free park* (in-slice misses 0, compare 0.10). The saving is (1.099 - 0.516) x 26.57
      M = 15.5 ms x1. Reaching that needs both the free park and a perfectly resident slice that shares L2 with the
      page tape, and neither has evidence. At the doc's in-slice central of 0.15, a free park gives (1.099 - 0.797)
      x 26.57 = **8.0 ms < 9.80**.
    - *Another slicing coordinate.* The crossing rate is set by the decoded byte's bucket, which is effectively
      random in rank space for any rank-contiguous slicing. A time-order coordinate needs renumbering (at least one
      radix pass, 75.7 ms). The CLOSURES reopen ("a coordinate with local hops at zero renumbering cost") is not met.
  - **None.**
- **R4 (2 MiB pages).** +3.8 ms x1 gross. It is an owner lever (the route STOP's escape d), not an in-scope
  mechanism. **None.**
- **W1-A re-signed (LIMIT 24 on dense blocks).** +0.19 ms x1 and +1.71 x1-eq distinct. The retained-set width
  oracle closes per-block LIMIT at <= +2.22 ms x1. **None.**

### 4.6 cables-multi-offset: TBC-L32, MOC-32, MOC-16, MOC-4, TBC-S

**Binding term** (checker s6). Each event has at least three unpredictable branches: the copier flag, the walker
registration (1.015-1.025 an event) and the emitter escape, plus a fourth on R2 reversed events. That is 12.1-12.4
ns. The source lines add about 3.5 ns (s6 table: 16.41 - 12.35 - 0.6 record at theta 8). The all-in break-even E*
peaks at 8.06 ns on TRAIN (theta 8). The bar also needs a removed-visit credit of at least 2.78 ns (TRAIN),
against the frozen 1.956.

**Missed escapes examined.**
1. *Coordinate: acquire the copy length from structure rather than by walking twins*, the destination-ledger's
   largest unexamined region.
   - For an adjacent rank pair (x, x+1) in one L-run, LF keeps them adjacent until the pair reaches an L-run
     boundary. The co-travel length is therefore the depth of the pair in the run-boundary pass-through forest.
   - A structural length is therefore either precomputed over that forest or walked per copied visit. Walking per
     copied visit is the family's existing operation.
   - Precomputing it is a walk over the run graph. Each interior gap interval of L-run k maps onto k's F-piece,
     where it is cut by the target's run boundaries, so the walk needs at least one dependent record read per run
     (an N1 analogue). The pass-through forest is measured: depth up to 42, 6 doubling rounds, 1.63-1.78 r live
     element-rounds.
     - Pointer doubling costs +35 to +117 ms.
     - Memoising costs at least 0.689 r reads plus 0.2075 r jumps, i.e. at least 0.90 r x 1.10 ns = **15.3 ms
       x1** at the chase price.
     - A plain per-run walk costs r x 1.10 = 17.1.
   - The family's whole free-event pool is coverage x m x credit = 0.3061 x 26.57 M x 1.956 = **15.9 ms x1**
     (MO hp 8, the best coverage), before records, U3, U4 and the bar.
   - The length mechanism alone costs as much as everything the family can remove.
2. *Operation: merge registration and copy* (the checker's next question). The checker already priced a
   branch-free registration: 2.3 branches plus the record = 9.0 ns, above E* at every theta. With a structural
   length, the copier flag and the copy exit remain data-dependent: 2 x 3.65 + 0.6 + 3.5 = 11.4 ns > 8.06.
3. *Division of labour: detect twins at wiring.* Psi-adjacency (`links[x+1] == links[x] + 1`) is a wiring-time fact.
   But a copy also needs the source to be decoded first, a time-order fact known only during the chase, so the
   copier-flag branch stays. Removing wire_row (0.214) for copied rows would lift the credit only to 2.17, still
   below 2.64-2.78.

**Priced sketch (most favourable, constructor first).**
- Forest memo 15.3, events at 2 branches (11.4 ns x 242.8 K x1 events = 2.8 ms), records and U3/U4 as checked.
- Removed <= 15.9. Net <= 15.9 - 1.3 x (15.3 + 2.8) = -7.6 < 0.

**Decisive test.** None is needed; it fails at the most favourable prices. What would overturn it: an exact
co-travel length source costing at most 0.30 ns a run all-in, which is (15.9 - 9.80) / 1.3 / 15.55 M.

**Strength: none** for all five bodies.

### 4.7 overlay-traffic-stack: O1, S1, S2, S3, S4, O5, FS-SymBuf, F-worker-lived

- **O1, S1, S2, O5 (sub-bar elements) and S3, S4 (cross the traffic cap, sub-bar on CPU).**
  - Their CPU value is fixed by the frozen s4 rule (3 cycles a credited line). No operation changes a frozen
    accounting rule, so their sub-bar CPU is structural: +0.2 to +0.7 ms x1.
  - Their purpose is the traffic cap. S3 (3.354 B/B) and S4 (3.147 B/B) already meet it, so there is nothing to
    rescue in the traffic role.
  - O5's 3.369 with O4 crosses the cap only by counting the Huffman LUT, which is outside the frozen s4 WS list.
    Counting it moves the baseline too, so this is a MODEL question, not a mechanism.
  - **None** for each.
- **FS-SymBuf.** Dominated by O1 (it removes at most min(flat, syms) and carries the recompute). **None.**
- **F-worker-lived (family STOP: worker-lived overlays alone cannot reach 3.39 B/B).**
  - The STOP's own text says only a queue or links change moves wiring's live set. The worker missed that such a
    change is already priced in W2: **R1 packed links**, exact, one dependent load, w = 29-30 bits. It cuts links
    from 435 to 401 KiB (-34 KiB, -7.8%) in exactly the live set that binds the floor on 99/117 blocks.
  - *Priced sketch.*
    - Constructor: R1's RMW wiring stores, 6.80 ms x1, plus the per-hop extraction 3.72 [1.06, 6.38]. Removed CPU:
      R1's 2.09 plus S2's credit.
    - CPU net = S2's +0.2 to +0.7 plus R1's -8.4 = **about -8 ms x1**.
    - Traffic: the wiring-function cliff is 206.9 MB x4 (139.86 + 67.06). A 6-8% cut in wiring DRAM lines (R1's
      replay) gives at most 2 x 14.5 / 838.8 = **-0.035 B/B at full credit**, less where f < 1. So S2 + R1 lands at
      3.38-3.41 against 3.39, straddling the cap.
    - Exactness: R1's identity decode (w <= 32), plus 8 B tail slack in the links allocation, plus S2's
      symbol-recompute fallback. Malformed input: every refusal is the shipped one; one checked build for the
      bit-offset reads. B5 applies to any unchecked bit-offset read.
  - *Decisive test.* Add a links-width option to `overlay-traffic-stack/ledger.py` (`links_b = ceil(w m / 8) + 8`,
    with w per block from its rank bits and code bits). Attribute the links share of the wire cliff with the
    calibrated replay (`calib.py`), then run `python3 -B ledger.py` on TRAIN. The family reopens only if S2 + R1 is
    at most 3.39 under every attribution.
  - **Strength: weak.** It is the only worker-lived escape that changes the binding live set. But it straddles the
    cap at best, and it costs about 8 ms x1 of CPU, where S3 crosses the cap at +0.67. It is dominated, and the
    ranker should prefer S3.

### 4.8 Angles without bodies

- **w1-held-verify** is a check of W1 forecasts and has no bodies.
- **destination-ledger** prices no bodies. Its open region is F2 length acquisition for anchored copies (T1). That
  is a research frame, not a STOP to rescue.

s4.6 adds one fact to it: **any co-travel length that is precomputed as a depth in the run-boundary forest costs at
least 0.90 r dependent accesses (>= 15.3 ms x1 at the chase price)**. A T1 mechanism must therefore not be a forest-depth
computation over all boundaries. It must touch only the boundaries that copies actually cross (0.38 resumes a run,
destination-ledger s10.6).

## 5. Corrections and invariants for the record

1. **The per-event residency law for run-granularity walks** (E0 counts, LRU replay; s3). For the SPI forward walk
   on TRAIN:
   - L2 misses an event are at least 0.229 per block, and 0.315-0.367 pooled, under depth-first or level order
     and K or F layout;
   - level order raises them by 4-13%.

   It sharpens spi-cell-kernel's proposed general law (next question 3). A level-synchronous schedule is an
   independence lever, never a residency lever. CLOSURES' SPI row may cite it as the reason the "different order"
   escape is closed.
2. **The fallback-liveness premise is stale for queue aliasing in 0.5.38.**
   - pic-DECISION's "aliased Links (refuted: fallback liveness)" was the reason distinct-residency R2 gave for "no
     constructor feasible".
   - In 0.5.38 the queue's only reader is wiring, and fallbacks re-plan from symbols (overlay-traffic-stack s1).
   - The binding obstruction to in-place queue/links aliasing is wiring's write order: sequential byte-major reads
     against random-dst band writes.
   - The pic-DECISION reopen clause ("aliasing after moving the refusal earlier") is therefore already satisfied,
     yet the aliasing is still infeasible without dst-ordered wiring.
3. **N7 attribution.** The 8.99 ms x1 wide-slot spelling credit is not available to Open (L245, L257, CSP). It
   should not be deducted from SPI budgets. The SPI consumer's 17-64 B slot prices carry the same unproven-fresh
   risk (s4.2).
4. **R3 free-park ceiling.** At the in-slice miss central (0.15), a free park and a 0.10 compare give at most
   8.0 ms x1, under the bar. Only a perfectly resident slice (unevidenced, since it shares L2 with the page tape)
   lifts the free ceiling to 15.5.
5. **The cables length-mechanism ceiling.** A precomputed structural co-travel length costs at least 15.3 ms x1.
   The family's free-event pool is 15.9 ms x1. The two leave no room for the bar.
6. **SPI composition** is closed twice in W2, by the spi-consumer census (0.826 m unshared) and by RSF-2 N6
   (0.73 m shared). The two should cite each other in CLOSURES.

## 6. Counterevidence and biases (direction stated)

- **The replay covers two tables only.** Frontier, path buffer, dictionary and output are omitted, so the misses
  are understated and the s3 kill is conservative. LRU instead of the i9's replacement policy, and no prefetch:
  random record reads do not prefetch, so the direction is neutral to slightly pessimistic.
- **Seven TRAIN blocks, not 117.** Their events/r is 1.869 against the pooled 1.838, and the per-block spread is
  0.229-0.511.
  - For level order the counts do not decide the verdict: the non-memory floor (gathers 0.41 + multi-run scalar
    0.55 = 0.96 ns) already exceeds the 0.639 budget at zero misses.
  - For depth-first order the kill rests on the measured lane overhead and the chase-price argument, not on these
    counts.
- **The vector-frontier instruction price** (gather throughput 2 cycles an event, multi-run scalar at 40 Ir) is a
  derivation, not a measurement. It is irrelevant to the 1.3x kill, which holds on memory alone.
- **The 1.0x margin.** Depth-first order at free independence and level order at 15.3 Ir an event would fit at 1.0x.
  The frozen margin is 1.3x. That is the only reason the family's marginal note is "weak", not a rescue.
- **The overlay S2 + R1 traffic estimate** (-0.035 B/B at full credit) uses R1's 6-8% wiring-line cut from the
  distinct-residency replay, and a links share of the wire cliff that nobody has attributed. It is an estimate with
  unknown sign margin, which is why the rating stays weak.
- **The cables forest memo cost** uses spi-forest-kernel's pass-through forest counts (TRAIN, seven blocks for
  depth) as the co-travel forest. The pair forest over boundaries is the same object up to the separator exclusion,
  and that exclusion only adds boundaries.

## 7. Next questions

1. **CLOSURES wording (SPI row).** Should the reopen clause name the residency law (s5.1)? An SPI walk needs at most
   0.10 L2 misses and at most 8 Ir an event together, and no order or layout reaches the first.
2. **Overlay decisive test (s4.7).** It is a cheap E0 ledger run. It matters only if a later body needs worker-lived
   traffic without QueueTape's +0.13 B/B counter-cost at a fitting worker set.
3. **T1 length acquisition (destination-ledger).** Is there a co-travel length source that touches only the
   boundaries copies cross (0.38 resumes a run), not all boundaries? That is the only form s4.6 leaves open.
4. **N7 consistency.** Does the spi-consumer check's spelling-slot E1 port transfer fresh at four threads? L245
   says the analogous Open dispatch did not.

## 8. Files and witness commands

From `research/uc-intermediate/waves/W2/rescue/`:

```sh
python3 lvl_replay.py 0 37 73 90 13 61 100 > out/lvl-train7.jsonl   # E0 walk + LRU replay, TRAIN only, ~10 s
python3 lvl_agg.py out/lvl-train7.jsonl > out/lvl-train7-priced.txt  # pooled misses and the priced budget table
```

- `lvl_replay.py` imports `lf_starts` from `../spi-forest-kernel/census.py` and the block loader from `tools/`. It
  asserts TRAIN ids.
- Outputs: `out/lvl-train7.jsonl` (per block, four modes) and `out/lvl-train7-priced.txt` (the s3 table).
- Every other number is quoted from the named W2, W1, MODEL or prior-campaign file and section, with its own witness
  there.
