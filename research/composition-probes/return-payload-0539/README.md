# What survives the constructor price at 0.5.39

**Halted by request on 29 December 2026. No new physical nominee.**
[Continuation and qualification boundary](CHECKPOINT.md) ·
[prospective rules](FREEZE.md) · [journal](JOURNAL.md) ·
[raw measurements](raw) · [replay](replay.sh).

The fresh contiguous Wikidata ×4 target is 838,800,784 bytes in 83.88 ms
at 10 threads. The reference 124.50 ms leaves **40.62 ms**. The
independently registered frame-demand run [recorded in #4162](https://github.com/lmmx/mibz2/pull/4162)
is the strongest supported mechanism. It measured **9.04 ms** paired,
0.9270 [0.9249, 0.9292], about 22.3% of that nominal gap. For scale,
applying the paired difference to 124.50 leaves 115.46 ms or 31.58 ms
to find. Its own medians were 114.18 and 114.88 ms (30.30 and 31.00 ms
above target) from somewhat faster controls. Those are different
statistics. The [receipt](raw/frame-control.json) belongs to the frame
team, including its 287 MB fewer reads, 376 MB fewer writes and
5,150 fewer faults. No gain below is additive to it.

**Newly demonstrated i9 savings from this branch are 0 ms credited.**
There is no defensible positive incremental time forecast. No i9 run
was made here. In particular a simulated miss is neither a measured
memory-controller read nor a fixed number of cycles. C3 is the strongest
new result against stock on shared traffic. Its result goes the other
way against FRAMES. J1 gives the largest single-worker incremental
locality effect against FRAMES and loses that effect under contention.
F1 has a smaller consistent direction at W10, below the required size.

## Scope of each price

The 12 original pinned compressed streams rebuild 431 blocks. All
development prices use the six even windows, 105,300,105 decoded bytes,
210 blocks, 117 ranked Open programs and 13,580,276 retained visits.
The 117 account for 105,295,209 output bytes. No copies from another
block or concatenation. The odd half, normal ×4 and h06 remain unpriced.
The [baseline](raw/base.txt) on one VM worker has 259.685 ms for plan and
finish. Setup, induction, seal and wire together cost 52.813 ms, through
the RLE1 edit 55.571 ms, through page capture 84.223 ms. Final emission
including first touch costs 97.307 ms. These are separate medians.
The one-worker harness excludes search, placement and final join.

Below, **construction** in integrated rows means the actual rank handoff
through RLE edit unless explicitly narrower. **Whole** in serial rows
means that same plan and finish. The isolated trials include discovery
or conversion up to the stated boundary. A failure at that boundary
has no end-to-end timing. Instructions and branch misses are Callgrind
events. LL refers to simulated last-level data fills. Time deltas are
for this VM panel only. The detailed qualification rules preceded
each price. See the corresponding section in JOURNAL.md for the
caveats and intermediate failures.

## Every alternative

| Arm | Changed representation and constructor-inclusive comparison | Result |
|---|---|---|
| A1 | First returns found by translating hole intervals. 64/256-row fences cost 95.89/100.02 ms before queue wiring, RLE and dictionary vs 52.81 ms for the entire ordinary build through wire. | 5.59M crossings of only 378k original strips. Stop. |
| A2 | Memoize a proven translated suffix with both clipping margins. 103.34 vs 110.01 ms co-built, still before the omitted stages. | 39.3% fewer crossings, extra trail and cache, still too expensive. |
| B1 | Overlapping literal pair jumps in place, including pinning and rewrites. 3.402× matched wire, +1.442 ns per retained row. | 32.63% of visits skipped. |
| B2 | Immutable original plus separate pair table. 3.161× wire, +1.362 ns/row. | 37.59% skipped, another 4 bytes/row. |
| B3 | Ascending fused queue drain and pin protection. 3.140× wire, +1.722 ns/row. | 26.42% skipped. |
| B4 | Descending fused drain. 3.225× wire, +1.651 ns/row. | 27.50% skipped. |
| B5 | Vector expression on the immutable table. 2.973× wire, +1.490 ns/row. | 37.59% skipped. None of B clears raw cost. |
| C1 | Temporary induction tape in the dead suffix of the future link array. Construction 0.995×, whole 1.026× stock. | 20.90% smaller combined logical extent. Small-strip dedup caveat. |
| C2 | Job-private rank queues become their own pending code pages after edit. 1.014×, whole 0.951× stock. | 33 of 75 MB of logical extent disappear. |
| C3 | Both lifetimes with the small-strip guard. 1.011×, whole 1.021× stock. | Strongest stock-relative traffic result. Shared comparison below. |
| D1 | Equal contacts folded during positioned projection. Setup 1.387×, construction 1.050×. | 15.68% fewer meetings but +1.69% construction instructions. |
| D2 | Inverse contact directory in the temporary tape. Setup 1.722×, construction 1.107×. | Lower branch penalty costs 2.58M extra reads vs D1. |
| D3 | Shared endpoint with unequal widths, single-side splice. Setup 1.817×, construction 1.105×. | 20.88% fewer meetings, +13.92% constructor instructions. |
| E1 | One low byte and one exception nibble per visit. Capture including packing 26.50 vs 23.63 ms, paired surcharge 1.41 ms. | 24.03% fewer used code bytes. Free spelling model too optimistic. |
| E2 | Same packets with an actual masked-link provider. 20.95 vs 16.89 ms by sums of within-block medians, paired surcharge 3.10 ms. | 8.73 ms optimistic net in that serial screen. |
| E2s | E2 plus actual writer on C3. Through capture 0.961×, emit 1.119×, whole 1.024× C3. | +3.75% attempt instructions, +1.37% LL. Stop. |
| FZ | Fresh zeroed link growth alone above FRAMES. Full attempt −0.77% LL. Fresh W4 1.159×. | Allocation control. |
| F1 | Temporary phrases above the maximum possible live nodes on FRAMES. Construction 1.105×, whole 1.201×. | −12.21% LL at 2 MiB, +0.28% instructions. Weak under sharing. |
| F2 | Split after actual live nodes. Whole attempt −0.46% instructions and −0.78% LL vs F1. Fresh W4 1.176× FRAMES. | No material advantage over F1. |
| G1 | Inverse occurrence coordinates, u32. Event front 26.55, wire 14.24 ms vs 42.85, 15.67 in harness. | Only 12.90M net instructions removed after capping wire credit at the real producer, below 33.55M. |
| G2 | u16 with epoch closures. 25.53 and 20.36 ms in same harness. | 8.85M net removed, 4.03M spare slots. |
| G3 | Signed run displacements. 30.39 and 11.97 ms vs 31.70 and 14.34 in retry panel. | 11 restarts. Corrected capped cost **adds** 30.47M instructions. No G consumer. |
| H1 | Address low bits carry width. 1.793 ms standalone rebuild on top of existing book. | Only 75.87% visit coverage. |
| H2 | Compact descriptor for long bodies. 2.906 ms standalone additional build. | 76.51% coverage. |
| H3 | Four disjoint short ranges and a descending fifth. 2.319 ms standalone. First integration overflowed during edit. Corrected build including rollback +12.36 ms median, +24.65M instructions. | 115/117 integrated, 98.24% of visits. |
| H3s | Address book plus real writer. Whole attempt +8.52% instructions and +20.94% branch misses vs FRAMES. Serial whole 0.944× across pairs ranging 0.789–1.236. | Emit alone +70.38M instructions despite fewer reads. Stop. |
| I1 | Two position orders plus one reverse reference instead of linked rings. Construction 1.138× FRAMES. | 4.36M fewer stores, +4.94% induction instructions. |
| I2 | Same positions with direct overlapping copies. Construction 1.217×. | 8.1% fewer induction references, +3.63% instructions. Stop. |
| J0 | Separate u32 bank for the symbol column on F1. Construction 0.950×, whole 0.908× F1. | Matched provisioning control. |
| J1 | Symbols, positioned header, temporary phrases and final links share initialized storage successively. Construction 0.828×, whole 0.847× FRAMES. Against J0 0.892× and 1.042×. | All 12.50 MB of symbols fit inside future links. Shared result fails. |

E2s and H3s are the two consumer trials. The other 28 entries are
constructor designs or deliberately charged controls. A1 replicates
the earlier exit idea and E revisits earlier nibble packing at the real
0.5.39 boundary. F1 here denotes the phrase overlay. The previously
explored fused-Huffman F1/F3 in c10c43e8 combine different front work.
J keeps every symbol, reader check, MTF and bitmap operation.
The separate FRAMES experiment changes frame exchange and first demand.
Counting its savings again as C3 or J1 would be double counting.

## Fresh process and capacity challenge

One direct call per new process. Even panel ×8, four VM workers,
12 balanced groups, paired log ratios with 95% bootstrap intervals.
Different groups are independent. Peak is total process resident peak.
The serial observations above are too noisy to override these tests.

| Comparison | Time | Minor faults | Shared 20 MiB LL data at two quanta |
|---|---:|---:|---:|
| C3 / stock | 0.905 [0.671, 1.218] | −2,788 | −16.83%, −12.66% |
| C3 / FRAMES | No paired time | No paired count | +7.15%, +12.22% |
| FRAMES / stock | See separate i9 study | See separate i9 study | −22.39%, −22.17% |
| F1 / FRAMES | 1.162 [0.933, 1.473] | −669 | −4.72%, −1.67% |
| J1 / FRAMES | 0.999 [0.773, 1.276] | −685 | −3.96%, +3.05% |

C3, F1 and J1 peaks respectively 0.988, 0.997 and 0.997 of their
controls. [C](raw/c-dev.txt), [F](raw/f-dev.txt), [J](raw/j-dev.txt),
[W10](raw/shared.txt), [C3 W10](raw/c3-shared.txt). The emulated
schedules use all workers together and count whole process events,
including startup and the final hash. They have no timing meaning.
J1's 22.05% reduction inside the serial 2 MiB attempt is only 1.33%
at 256 KiB and 1.00% at 16 MiB. The original 5% shared threshold fails.

## Where the proofs and checks live

* [A](hole.rs) verifies the missing-domain exits and clipped reverse
  words. [B](jump.rs) pins 96 boundaries and checks positive weights
  over the cycle. [D](check_stitched.rs) reconstructs both orders and
  joins. [G](incoming.rs) checks both coordinate systems, including
  the inverse identity on every retained row.
* [I](index_audit.rs) compares uncompressed paths at all 1,149,238
  meetings. [Exhaustion](index_exhaust.rs) checks 2,748,842 small cuts
  including 1,298,304 with disconnected cycles and a separate capacity
  refusal. [Independent verifier](independent.rs) rebuilds LF from the
  full column, checks primary, words and all successors, independently
  expands RLE1, walks actual pages and compares bytes and checksums.
  [Fault insertion](raw/fj1-negatives.txt) detects all six mutations.
* [Recovery](raw/loan-recovery.txt) includes 351 forced rereads after
  erasing all earlier symbol storage. [Cargo](raw/fj1-tests.log) has 455
  passes and nine ignored. [Damage](raw/damage-fj1.txt) matches stock,
  FRAMES and C3 byte for byte on 3,278 calls each. The [original minimal
  build](raw/fj1-min.log) failed. Only the [separate compatibility
  overlay](compat.py) passes that configuration. The first unrestricted
  Cargo test also had an affinity mismatch. Both failures are preserved.
* [Final recurrence census](raw/reach.txt) is an oracle on the already
  emitted labels. Aligned 8-code matches cover 11.54% of visits, any
  earlier offset 33.34%, an already complete immediate rank neighbor
  28.14%, and strict parallel rank trajectories 25.00%. No constructor
  or speed forecast for this observation. Work halted at this boundary.
