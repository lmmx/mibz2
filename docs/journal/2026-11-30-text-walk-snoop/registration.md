# Text's walk cliff on the i9: cross-core transfers or shared-L3 contention? (registration)

Claim `fallback-walk-footprint`, question (3). A diagnostic under RULES C1a: it decides nothing
in production, and its rule is frozen here before any data. Recipe: `just bench-text-walk-snoop`
(`bench/text-walk-snoop.sh`, `bench/counters.py cores --events snoop`).

## What is already measured

Question (1)'s cell ([`../2026-11-30-text-walk-l3/verdict.md`](../2026-11-30-text-walk-l3/verdict.md),
`origin/evidence` 93df8c47) found the cliff in one regime: the same eight text workers spend
1.343x the CPU on 10 pinned cores as on 8, and the six-worker control stays flat (1.008). The
instructions (0.997), L1D load misses (1.001) and LLC load misses (0.967) don't change. But
memory-stall time rises 1.449x, and its non-L3 part (an L1D miss outstanding, no L3 miss) rises
1.565x. That non-L3 part is about 64% of the added CPU, while L3-miss stalls explain 11%. So
each L1D miss costs about half as much again, somewhere between the L1 and DRAM. Two mechanisms
fit, and that cell could not separate them:
- **Sharing:** cross-core line transfers. An L2 miss is served from another core's cache (a snoop
  hit, clean or modified), and these become more frequent when the threads spread across ten
  cores.
- **Contention:** the shared L3 and ring under ten memory-heavy threads. An L2 miss served by the
  L3 takes longer at the same traffic.

## The cells

Question (1)'s cells, unchanged: text from `ab gen` (16), `mibz2-occ-8-32` (the primary) and
`mibz2-occ-6-24` (the regime control), 8 and 10 pinned cores (the first CPU of each of the first
T physical cores, no SMT siblings), one regime (a fresh process under `perf stat` after the same
1 s settle, no spinner), arms alternating in order, 12 reps. Each (arm, cores) cell runs once per
event group in each rep. There are eight groups: `walk`'s four, then four more. Each group is
cycles plus three programmable events, so nothing is multiplexed. That makes 384 decodes, about
10 minutes.

The new groups use Skylake-family encodings with a `name=` (`counters.raw`). perf's symbolic names
for the snoop events differ between perf releases; their encodings don't (Intel SDM vol. 3B):

| group (from 0) | events |
|---|---|
| 4 | `load_l2_hit` (D1/02), `load_l3_hit` (D1/04), `xsnp_none` (D2/08) |
| 5 | `xsnp_miss` (D2/01), `xsnp_hit` (D2/02), `xsnp_hitm` (D2/04) |
| 6 | `offcore_ddr` (B0/01, L2-miss demand data reads), `offcore_ddr_occupancy` (60/01, their summed outstanding cycles), `offcore_ddr_cycles` (60/01 cmask 1, cycles with one outstanding) |
| 7 | `l2_miss` (24/3F), `l2_rfo_miss` (24/22), `mo_clears` (C3/02, memory-ordering machine clears) |

## Metrics

All figures are per byte of output unless they are ratios. Each rep's 10-core figure is divided
by the same rep's 8-core figure, and the summary is the median of the 12 paired ratios, printed
with a 4000-resample bootstrap 95% interval.

- *task-clock* and *non-L3 memory stall time*: as in (1).
- *snoop hits*: `xsnp_hit + xsnp_hitm`, retired loads served by another core's cache.
- *snoop share*: snoop hits over `load_l3_hit` (groups 5 and 4, two runs), the median at 10 cores.
- *latency*: `offcore_ddr_occupancy / offcore_ddr`. This is the mean core cycles an L2-miss
  demand data read is outstanding. It covers L3 hits, snoops and DRAM alike, and it is a ratio
  within one run.
- *traffic*: `offcore_ddr` a byte.
- *offcore-busy time*: `offcore_ddr_cycles / cycles` (group 6) times that cell's task-clock
  (the `walk` group's run, as in (1)). It is time with an L2-miss demand read outstanding, and it
  overlaps with execution, so it is generous.
- *offcore explained*: the primary's added offcore-busy time (the median at 10 minus the median
  at 8) over its added task-clock.

Also printed but not used in the decision: L2 hits, L3 hits, `xsnp_none`, `xsnp_miss`, each snoop
kind alone, L2 and RFO misses, machine clears, and all of (1)'s figures.

## The rule (frozen; `counters.SNOOP_RULE`)

**VOID** (no verdict) on any of these:
- a missing, duplicated, failed, unsupported, uncounted or multiplexed run;
- a run without resource usage or without cycles;
- the arms' outputs differing;
- no L2-miss demand reads or no L3-hit loads in any cell.

The checks run in order, and the first that applies decides:

1. **NO-CLIFF** if the primary's task-clock ratio is below 1.15.
2. **SHIFTED** if the primary's non-L3 memory stall time ratio is below 1.3. (1)'s finding does
   not replicate, so this cell can't locate it, and the claim re-reads (1).
3. **IN-CORE** if offcore explained is below 40%. The added stall is not spent waiting on L2
   misses (an L2-hit or in-core cost), and neither mechanism above is the cause.
4. **SHARING** if all of these hold:
   - the primary's snoop-hit ratio is at least 1.5;
   - at least 10 of the 12 reps' snoop-hit ratios exceed 1;
   - the primary's snoop-hit ratio is at least 1.3 times the control's;
   - the snoop share at 10 cores is at least 10% (the added snoops are material).
5. **CONTENTION** if all of these hold:
   - the primary's latency ratio is at least 1.2;
   - at least 10 of the 12 reps' latency ratios exceed 1;
   - the primary's latency ratio is at least 1.15 times the control's;
   - the primary's traffic ratio lies within [0.9, 1.1] (the same requests, each slower).
6. **UNLOCATED** otherwise.

SHARING takes precedence because snoop hits are slower than plain L3 hits: sharing raises the
latency too, so a latency rise alone can't rule sharing out. A CONTENTION verdict therefore means
latency rose while snoops did not.

## What each verdict opens

None of these verdicts adopts anything:
- **SHARING:** a layout or handoff fix, such as a written line read on another core or a block
  or output handed between threads. The next step is to find the lines (code reading, or
  `perf c2c` on the i9 if Louis's permissions allow it), under its own rule.
- **CONTENTION:** a count cap on concurrently active Segmented walks (or a text-specific worker
  count). This is a candidate distinct from (2), whose adoption rule (the claim's stop test)
  applies.
- **IN-CORE**, **UNLOCATED** or **SHIFTED:** the claim records which printed figures moved, and
  the next lever is re-derived from them. No `src/` change follows from them directly.
