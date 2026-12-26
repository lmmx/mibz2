# Stable strip positions on the direct route

**Paused by request.** Start with [HANDOFF.md](HANDOFF.md) and the
[archived raw records](archive/README.md). H81 is the best software
screen so far. The separate hardware registration still pins W1.

Investigation `decoder-composition--stable-strip-positions`.
The question is whether the stable strip ordinals already available to
the MTF front can serve both elimination and the final band consumer.
A win should remove the reconstruction of an order and its temporary
storage together. The decision is whether to take an exact paid candidate
through one reviewed physical comparison. No production change here.

## P0 · scope and prediction before profiling

Control is master `935239c7f9eabd1a01b87fd8a29988d78bde0fb6`, with
#3940 on. Time box ends 2026-12-27 02:29:47 UTC. One investigation,
one comparison on the i9 at most, no retries to pass. Rank at least
20 proposals before building, then take at most three from the list.
If closed, make a new list based on the obstruction. Freeze each
change of question, forecast and test before the corresponding data.
Keep failed forecasts. Only the reviewed workstation path can supply
hardware evidence. This checkout is for proofs, exact differential
tests, deterministic counts and simulation. No host timings or PMU.

- Objective is fresh `decode_parallel`, Wikidata ×4, 838,800,784 B,
  ten threads on i9-10900K. At 6.67 GB/s the reference is 125.76 ms.
  The goal is 83.88 ms. No GPU, PGO, stored index or model dispatch.
  Use the cost-map overlap correction on composed estimates. Its
  stale historical calibration and a single-worker simulation cannot
  certify wall time. Charge discovery, setup, refusals, fallback, moves,
  memory and downstream work. A gain in a component alone cannot win.
- Corpus from `origin/bench-data` at
  `21f17ee6f953542e4b5af5fb3642739f47c90245`, checked against
  `bench/wikidata.json`. Count the whole file. First 117 Open blocks
  in file order for development, final 116 held out from candidate
  comparisons until frozen. Use the first 12 MiB of c06 in
  `prefix/wikidata-20261214` for additional, distinct validation.
  Require identical bytes per block and CRCs for all 431 blocks, same
  Program accepts, whole-call bytes against libbz2, and equality on
  malformed data including error kind, block and bit. Guard the other
  routes. No new or changed unsafe code without independent B5 review.
- Rust 1.99.1, locked release with default features, default layout D
  and J with `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`.
  Inspect actual code and route, including AVX2 and BM8. Use disposable
  exports. Changes to expose or outline phases are instrumentation.
- Forecast the published 233 accepted captures, 755,021 strips,
  1,802,974 arena nodes, 2,668,970 steps, 827,858 bands, 26,567,581
  retained rows. No spiral or narrow failure on those blocks. The direct
  construction still stages 3 u32 copied and 2 u32 scattered per strip.
  I expect node construction and seal including address assignment
  together to exceed 20% of simulated instructions between the front
  and spelling, and elimination to exceed either alone. This is a
  forecast of instruction share, not of cycles. Measure inclusive
  Callgrind work for this interval on the training blocks with
  simulated branches and 32 KiB / 256 KiB data hierarchy (8-way,
  64-byte lines). Model results are separate from logical counts.
  Check layouts separately. Any route or count mismatch requires
  explanation before pricing, any broken simulator boundary or output
  invalidates that screen. If the fixed phases are smaller than
  forecast, prefer mechanisms that also change elimination.
- Scope of prior evidence includes the four 20–23 December journals
  on retained gaps, the overnight handoff, the ground-up ledger and
  the front. Preserve the six named STOPs in dead-ends.tsv
  (lines 271–272, 277–278, 283, 292 at the control) plus the
  destination-first and anchor-first exclusions. No credit for
  removing old Pass 1. The model receipt in the brief was stale.

Next, reconstruct and check the corpus, inventory construction and
terminal work on the current default, then price the alternatives.

## P0 readback and route correction

Raw census and harness at `43428e556`. The hash of the direct strip
trace is `497f5f4c5d4cac0d6ff098a296d85984c4780c7e8ea01296fba8b6a5645fd1ce`.
431/431 plans, block CRCs and outputs agree to the last byte, with 233
Programs. **Miss** on coverage if all 233 were counted for the direct
front. 232 called `try_program_ranks`, all succeeded. Block 270 took
the older route. The first 217 file blocks contain 117 such successes.
The held-out 214 have 115 plus the older Program.

| front-produced work ×1 | training | all |
|---|---:|---:|
| rows retained | 13,042,101 | 26,368,392 |
| strips | 375,526 | 754,453 |
| initial nodes | 886,466 | 1,801,548 |
| elimination steps | 1,299,259 | 2,665,413 |
| bands | 398,488 | 826,786 |
| spirals | 0 | 0 |

[Simulated arcs](results/P0/arcs.tsv), [partition](results/P0/parts.tsv),
[disassembly audit](results/P0/machine.tsv) and [input pins](results/P0/inputs.tsv).
Valgrind 3.24.0, pinned D and J. Outline only the boundaries in
`build.py`. One reused production worker and buffer. The simulated
instruction count excludes the scan that provides exact block cuts
and the byte comparisons. Each inclusive arc below fired 117 times.
The coordinate row also includes scratch growth and dispatch. Seal
includes tape and dictionary setup. Only the middle is partitioned.

| training work | D M instructions | J M instructions | D per strip |
|---|---:|---:|---:|
| coordinates, including copy | 5.62 | 5.62 | 15.0 |
| rank nodes | 48.35 | 51.11 | 128.8 |
| elimination | 115.83 | 118.56 | 308.4 |
| bottom assignment | 5.31 | 5.31 | 14.1 |
| seal | 53.45 | 53.76 | 142.3 |
| wire including RLE sightings | 49.21 | 51.36 | 131.1 |
| edit | 8.76 | 9.05 | 23.3 |
| chase and recording | 142.06 | 145.64 | 378.3 |
| remainder | 0.02 | 0.02 | 0.05 |
| **middle** | **428.60** | **440.42** | **1,141.3** |

The fixed phases forecast held. Nodes + bottom + seal cost 24.99%
D and 25.01% J of middle instructions, with elimination at 27.02%
and 26.92%. The bottom traversal alone is 1.24% and 1.20%. A REP
copy counts iterations, and a 32-byte vector counts once. Treat these
as simulated instructions, never as a clock. The missing 3-word copy
would be worth far less than these 5.62 M instructions in reality.
The current Program path wires with the XMM `aa` loop, not the
plain AVX2 loop. The front and BM8 did exercise YMM. The const-bits
chase emits twelve lanes (17/18), despite the older page's eight.

### P0a · reconcile the one exception before pricing

Add a diagnostic at `try_program` and read the literal count from its
compact symbols outside the front. The prior census and the deficit
predict 179,972 literals (over the 144,000 guard), 900,000 rows,
199,189 retained, 568 strips, 1,426 nodes, 3,557 steps, 1,072 bands
for accepted block 270. Check these fields and the P0 totals over
both routes. If wrong, identify which test or count changed. No
threshold or route changes. Check whole ×1 and ×4 in both layouts,
forcing only the existing ten-thread test topology.

[P0a](results/P0/older.txt) matched all seven quantities. Block 270 is a
real accepted Program outside the direct guard. Adding it restores the
published totals exactly. Whole D and J with default features both matched
209,700,196 bytes at ×1 and 838,800,784 at ×4. The ten-thread topology is
the fixed test fixture in `check.rs`. D and J whole binary SHA-256 here
were `8e7f8685f1be6e16217c12def2ce8c90524e4dde05e70863b5b91080a167139b`
and `0dec9da34fc9b9a258e586a283e103c9c995c3b198b0c15b99b7e189c25b3d1d`.
[Reproduction](replay.md).

## P1 · inventory before pricing

Use only the saved front data. Compare the two **initial** partitions
of [0,n), with G a domain gap, I an image gap, and S a thick strip.
The stable order of S within a byte is the only extra fact available
for free. Count the number of seams between bytes, nonempty intra-byte
gaps and exact coverage of G∩I, G∩S and S∩I. In particular count S
wholly over a gap on the opposite axis, including S bracketed by gaps
on both sides of the permutation. Do not call such a strip free to
skip. The two landing coordinates and any relative order among
different exits must still be delivered to seal and wiring. Count
unconditional work and the retained rows per such opportunity.
The dynamic intersection ledger is a second, independent check using
a width-only model of the current stock elimination. Check each
block's initial nodes, step count and final byte-split bands against
P0. Record contacts by whether the other two ends are terminal,
whether a terminal survives a split, whether both ends are untouched
and whether a slot is read again immediately.

Expect 0.65–0.80 G and 0.60–0.75 I per S, under 5% as many byte
seams as strips and at least 90% of I internal to a byte. Predict
3–15% of strips wholly between two gaps, 20–40% of steps with two
terminal exits, and 10–30% of products immediately reused. A count
miss must change the corresponding price. Above 15% inspect a
literal-leaf scheme, below it demand a free detector and no extra
tax on other steps. Above 30% immediate use inspect a bypass.
Mismatch to P0 blocks the price list. Use training data for design,
reserve the remaining blocks for frozen comparisons. This census
builds no candidate and does not claim any speed.

## P1 readback

Run `python3 "$P/inventory.py" "$W/stock.trace" "$W/P1.tsv"` and compare
to the [per-block ledger](results/P1.tsv). All 117 training blocks agree
on initial nodes, contacts and band counts. The model labels an edge by
its two ends, with active coordinates positive and terminal coordinates
ending at zero. At frontier d, X ends at (d,j), Y at (k,d). A w-wide
contact leaves the product ending at (k,j), the surviving left remainder
has both ends reduced by w. No node identities or splice schedule enter
the calculation. Every final band is accounted for including 5,616 extra
byte cuts. Sum of (path length + 1) × width equals n on every block.

| prediction | training observation | result |
|---|---:|---|
| G / S 0.65–0.80 | 265,159 / 375,526 = 0.706 | inside |
| I / S 0.60–0.75 | 245,781 / 375,526 = 0.654 | inside |
| seams / S below 5% | 8,544 / 375,526 = 2.28% | inside |
| internal / I at least 90% | 237,767 / 245,781 = 96.74% | inside |
| pure leaves / S 3–15% | 5,817 / 375,526 = 1.55% | **miss** |
| both terminal 20–40% | 392,872 / 1,299,259 = 30.24% | inside |
| immediate 10–30% | 1,304 / 1,299,259 = 0.100% | **miss** |

The leaf bound shrinks and immediate reuse is immaterial. The latter
is also consistent with the 2,626 whole-corpus immediate aliases in
[one-sided promises](../one-sided-promises/README.md). The same prior
and [pre-build exclusion](../open-prebuild-node-skip/README.md) should
have made the two misses foreseeable. 217,763 of 392,872 terminal
contacts are already literal G∩I, covering 10,692,603 retained rows.
A fresh merge to find them was paid and failed. Most gaps are visible
in the per-byte stream, but the remaining 8,014 I hold 1,723,155
rows. Joining byte boundaries exactly is necessary.

Next, price proposals against these counts and the present direct
route. In particular distinguish deleting a scatter and its reread
from relocating the same work into a more expensive mutable list.

## P2 · price the other orientation before picking implementations

A right cut reaches the last part of a terminal first. A left cut
instead leaves both terminal and active links pointing forward, so
a two-slot contact could avoid deciding which orientation to store.
Left-end elimination alone was tried on an older constructor
([cycle 28 summary](../../../docs/journal/2026-11-22-open-construction/native-report.md)).
Here the question is whether the same arithmetic as P1 on the reflected
partitions leaves headroom to price a **different representation**.
No new order is presumed to win on its own.

On training blocks only, reflect [0,n) and the terminal [−m,0) separately.
Use P1's right-end width arithmetic with the reversed byte counts.
I expect ratios in [0.95,1.10] on steps and joins, [0.8,1.25] on
payload bytes, unchanged final interval counts and byte cuts, and
at most three new tape refusals. Include the four-byte prefixes when
length is at least 8,191, the initial 256 and the 32-byte guard.
The conservative output length is n+16+256×2,048, with 2,048 bytes
per used chunk (sum of per-byte ceilings at 1,008).
Compare every ordered width, destination and letter length with
the right cuts after unreflecting. Any different partition rules
out an identical-seal claim. Any tape increase requires a charged
stock retry where the new route fails, even on a single block.
If the change in elimination cost alone exceeds 10% (4.50 ns/step,
5.55 ns/join and 0.095 ns/copied byte from the cost map), reject
the reflected order for this list. No built arm or held-out result.

## P2 readback · STOP on reflection

`python3 -B "$P/reflect.py" "$W/stock.trace" > "$W/P2.tsv"`
produces the [ordered-partition comparison](results/P2.tsv).

| training | right | left | ratio |
|---|---:|---:|---:|
| steps | 1,299,259 | 1,403,642 | 1.0803 |
| nonempty joins | 809,619 | 949,618 | **1.1729, miss** |
| payload bytes | 16,120,125 | 18,855,950 | 1.1697 |
| final intervals | 392,872 | 392,872 | 1 |
| bands | 398,488 | 398,488 | 1 |
| tape refusals | 0 | 1 | |
| weighted arithmetic in core-ms | 11.8715 | 13.3781 | **1.1269** |

Zero width, destination or path length differences. The forecast
missed 140k extra joins. The weighted cost exceeds 1.10 even before
retry. On block 54 the left orientation advances to 785,958 against
524,288 available (right ends at 251,833). Retain the right cut.
Any proposal using two names must now pay for the right-to-left
active order and left-to-right terminal order, without a reversal
appearing by assumption.

## P3 · RLE1 and stable rank availability before pricing

Observe stock output immediately after wiring and inside the **unchanged
decision path** of the RLE1 edit on the same 117 training blocks. For a
fixed byte the ranks in the already-wired band slices should increase
strictly across all slices and total the front's thin count. Any violation
invalidates using a binary search over all bands of that byte. Verify the
actual AA records as well as their count. Compare per-byte first and last
ranks to J(a,1) and count the nonempty J(a,2) and J(a,3) intervals stock
searches, queries to the edit's range emitter, hits by class and bands.
No new search or new wire implementation yet.

Expect fewer than 10% as many AA records as bands, stock issuing a
J(a,3) band query for under 5% of the nonempty queues, fewer than 100
actual hit locations per block on average. Estimate the number of
interval comparisons in the stock single-hop probes, and a worst-case
extra comparison budget if a new representation loses early negatives.
If all ordered slices check, price both a band-index and a front-queue
route. If query or additional search overhead costs the per-band checks
saved, require reuse of stock negative certificates or drop it. No
credit for changing capture, chase or the dictionary on this account.

## P3 readback

```sh
python3 -B "$P/build.py" "$W" stock rle D
"$W/bin/stock-rle-D" visit "$W/wiki.bz2" "$W/wiki.raw" 0 217 > "$W/rle.dat"
python3 "$P/p3.py" "$W/rle.dat" "$W/P3.tsv"
```

All 117 captures passed the [observer](ordered.rs), including every
wired code, the order of 13,042,101 queued ranks, and the full AA
list. [Counts by block](results/P3.tsv). 393,085 of 398,488 bands
needed the J1 test. 20,625 AA records (5.18% of bands), 6,330 suffix
and 189 interior bands. The three classes found 1,973 + 600 + 3,875
= 6,448 candidate hits, 55.1 per block. Both density predictions held.

**Miss.** 2,367 of 10,002 nonempty queues needed a J3 range lookup
(23.67%, forecast below 5%). Only 2,123 bands actually reached
`emit_band_range_hits` for J3, 0.53% of all bands. The edit made
103,604 J2 probes and 38,471 J3 probes plus 5,695 AA cuts. The 9,621
queues with nonempty J1 would take at most 322,372 single-hop probes
if none of the negatives survived (four binary searches of the
entire J1 range). An envelope of first and last ranks leaves 7,715
queues and a ceiling of 277,872 probes. With the old AA certificate
there are 6,245 queues and an analogous loose ceiling of 238,188.
P3 column `aa_bytes` counts byte values, `j2` nonempty J2 from AA,
`j3` J3 searches started, `searched` nonempty J3, `bands_hit` range
emitter calls. These differences set the query costs on paper.

A range call for the final letter asks for the **rank y**, never
its incoming destination. The failed forecast rules out treating
that search as rare per byte. It is rare per band. Inspect both
ways to use the same order, via bands and via the raw queue.

## Round 1

[Prices, sources and selection](round1.md) and
[all 34 proposals](results/prices/prices.md). Start with W1, then E7.

- [Method and gate](screen.md), [exact controls and replay](replay.md).
- [W1 proof and outcomes](W1.md), [reviewed i9 protocol](i9/README.md).
- [E7 prospective representation and gate](E7.md).

## Round 2

E7 stopped. W1's independent review and one physical comparison
remain separate. The next paper list uses the evidence in [P5](P5.md)
to price taking work out while keeping the original elimination loop.

[Two-loop audit](P6.md), [bidirectional visibility](P7.md),
[literal-only differences](P8.md) and the next [30 prices](round2.md).

- [Z3 provisional gaps](Z3.md), [later default check after #4027](P9.md).
- [H10 exact matches in both orientations](H10.md).
- [X1 post-screen budget](P10.md). Both paid bodies stopped. Leave
  the provisional one-sided third body unbuilt.

## Round 3

Take W1 as a provisional control for studying what the edit rebuilds.
The physical decision on W1 stands alone.

- [P11](P11.md) checks the ordered prefix search on subsequences.
- [P12](P12.md) prices removal of J1 against queue and epoch costs.
- [P13](P13.md) tests the storage, packing and refill assumptions
  behind wiring at seal.
- [P14](P14.md) locates the removable work and reconciles the
  masked stores in both W1 listings.
- [P15](P15.md) counts one-sided searches and segment continuations.
- [P16](P16.md) splits new and duplicate LONG copy and flag costs.
- [Round 3 pricing and gate](round3.md) and [39 more prices](results/prices3/prices.md).
- [Q3](Q3.md) reuses ranked queues and keeps J1 only. Held plan
  and finish −.353/−.315% vs W1. Separate from the physical pin.
- [B4](B4.md) removes even J1 using band order. Held saving below
  the gate. [P17](P17.md) reconciles a second appearance of the
  more expensive common loop in unmodified source.
- [S10](S10.md) tests the implied terminal byte before appending.

## Round 4

Use Q3 as a provisional control. The physical pin stays W1.

- [P18](P18.md) maps the empty G and I intervals onto common rows.
- [P19](P19.md) prices the exact and split encounters separately.
- [P20](P20.md) counts contacts visible to twelve discovery schemes.
- [P21](P21.md) supplies both ordered lists using one L traversal.
- [P22](P22.md) separates the scatter, replay and peak scratch.
- [Round 4 prices and gate](round4.md), [40 more designs](results/prices4/prices.md).
- [L14](L14.md) eliminates the replay with per-byte I ranges. D
  misses through-seal and middle. [P23](P23.md) stops L2 on cost.
- [L17](L17.md) uses dense G S I triples with no inactive addresses.
  Both one-pass builds stopped below the held improvement gate.

## Round 5

- [P24](P24.md) joins the two final orders at physical queue cuts.
- [P25](P25.md) separates the refill and fill at those cuts.
- [P26](P26.md) tests legal writes and compares payload locality.
- [P27](P27.md) prices length handling in the two known orders.
- [P28](P28.md) adds the producer, arena requirements and wider writes.
- [Round 5 selection](round5.md) and [32 more prices](results/prices5/prices.md).
- [Two-order invariant](terminal.md), [D04 moved cells](D04.md)
  and [D02 sparse marks after the tape](D02.md).
- [P29](P29.md) separates allocator work from unchanged bulk copies.

## After the two-order join

- [P30](P30.md) tests whether the existing thick-strip order
  supplies interior RLE1 hits all the way back to a retained row.
- [P31](P31.md) restricts the witnesses to three ordered
  diagonal contacts, [P32](P32.md) checks the cost of the scan.
- [P33](P33.md) tests the opposite projection against the existing terminal ranks.
- [P34](P34.md) includes the fourth membership test, bound and final hit mapping.
- [P35](P35.md) relates every suffix length to those same diagonal intervals.
- [P36](P36.md) combines the sparse unqualified hits and the original prefix.
- [P37](P37.md) measures the additional work removed by joint discovery.
- [P38](P38.md) obtains every active slice at byte boundaries.
- [P39](P39.md) models the two original sweeps with raw coordinates.
- [P40](P40.md) checks the lifetime of a temporary bottom word.
- [Round 6 selection and gate](round6.md), [34 more prices](results/prices6/prices.md).
- [Joint projection contract](positions.md), [F01](F01.md)
  and [F03](F03.md).
- [P41](P41.md) splits the position work and tests the transfer assumptions.
- [P42](P42.md) checks the actual search and producer loops.
- [P43](P43.md) asks when one empty operand removes an incidence without changing the tape.
- [P44](P44.md) prices those contacts in the unchanged F03 body.
- [P45](P45.md) checks which common terminal extents the producer can supply at once.
- [P46](P46.md) tests occupied stretches as joint witnesses for the two neighbouring terminal gaps.
- [P47](P47.md) combines paid contact costs with the ordered producer decisions.
- [P48](P48.md) audits the per-record credits before pricing a replacement.
- [P49](P49.md) prices the stronger, simpler implication of two consecutive exact gaps.
- [P50](P50.md) checks guide lifetimes and additional data traffic.
- [P51](P51.md) tests a single packed comparison and the original end-only advance.
- [P52](P52.md) checks one transition per common run on the actual F sequence.
- [Round 7](round7.md) and [41 first prices](results/prices7/prices.md).
- [P53](P53.md) checks simultaneous four-order creation and slot bounds.
- [P54](P54.md) checks the cost of each merge decision and its continuation.
- [P55](P55.md) models simultaneous consumption and overwriting of ordered descriptors.
- [Revised selection](results/prices7b/prices.md), [X72](X72.md), [C71](C71.md).
- [Four-list projection and proof](gaps.md), [P56](P56.md) cost attribution.

## After resolving aligned endpoints

- [P57](P57.md) separates the remaining L and F work on X72.
- [P58](P58.md) asks which of the original strip positions can stand in for a gap descriptor.
- [P59](P59.md) checks one-word and implicit gaps on 52,002 small orders and the training records.
- [P60](P60.md) prices simultaneous A formation at nominal data addresses.
- [P61](P61.md) tests using the preceding physical position at creation.
- [P62](P62.md) exercises the exact slot bound for carrying the complete A link.
- [Round 8](round8.md) and [36 prices](results/prices8/prices.md) for feeding the surviving merge.
- [H81](H81.md), [K84](K84.md) and [P63](P63.md) trace attribution.
- [P64](P64.md) checks stable positive I supply and both names for S.
- [P65](P65.md) checks the end of each stable byte slice.
- [P66](P66.md) measures the nominal data traffic of the two names.
- [P67](P67.md) checks the costs inside the inlined worker.
- [P68](P68.md) checks both positive sentinel heads and the width at a join.
- [Round 9](round9.md) and [36 prices](results/prices9/prices.md) for early B and the positive I visit.
- [V91](V91.md) and [V92](V92.md) issue B in L order.
- [P69](P69.md) isolates the cost of the new visit order.
- [P70](P70.md) transfers a complete prelinked stretch at an already aligned endpoint.
- [P71](P71.md) tests which initial gap positions retain their name through the last split.
- [P72](P72.md) checks local split recovery using only in-range endpoints.
- [P73](P73.md) proves two one-way slot schedules with permanent bottom destinations on the captured steps.
- [P74](P74.md) prices the actual width updates and maps them to the cheaper common body.
- [P75](P75.md) freezes the slot supply checks. **Unfinished** at handoff.
