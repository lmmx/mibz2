# Per-thread core counters: where the pool's extra decode cycles go

Investigation `decoder-composition--pool-thread-counters` (lead 0 P1; owner direction, 8 December
2026, in `frontier/claims/decoder-composition.toml`). Registered 8 December 2026, **before any
timing**. Diagnostic only: no production path, adoption or release gate changes. It complements the
admission-window diagnosis (`../pool-admission-window/`), which measures the memory controller over
the whole decode and never assigns it to a phase; this probe uses counters that belong to one
thread, so it can.

## Revision before data (8 December, 10:54Z)

First registered at 7ec344f9 with pool8's eight-worker pool (`P8Ca0nL`) as the third arm and the
verdict pool against stream. Revised before any i9 data, after the admission-window receipt's
post-run reading (`docs/journal/2026-12-08-admission-window-reading-and-steering.md`, #2830): the
stream decoder averages only about 3.74 active decoders (its scanner starves its workers), while
the default pool runs about 7.07, and window 9 about 3.72 at 563.8 core-ms. A pool-against-stream
comparison of decode cost is therefore confounded by concurrency, and so was the "+15% at equal
worker counts". The eight-worker arm is replaced by the pool at window 9, and the verdict is
re-pointed: the **primary** comparison is the default window against window 9 (same pool, same
nine workers, concurrency changed: what extra concurrent decoders cost, per part and per counted
cause, which is the cost the 605 core-ms target must remove); the **matched** comparison is
window 9 against the stream at about the same active decoders (what is specific to the pool);
the original pool-against-stream comparison stays as context. Active decoders are measured in the
counted cells themselves.

## Question

At the same kernel and clock, the whole-block pool's per-block decode after Huffman reading costs
718.4 summed core-ms against 564.2 in the stream decoder (+27%), and 649.1 with eight pool workers
(+15%) (`../oracle-crossing-composition/{timeline,pooltrace,pool8}/findings.tsv`). The pool moves
2.62 GB per decode against 1.01. **Where do the extra decode cycles go, per thread and per part,
and does the extra traffic come from the decoding threads' own misses in that part?** Since the
admission-window reading, the question is asked first of concurrency within the pool: at nine
busy workers, what do the extra concurrent decoders cost, and in which part? In
particular: are they stalls on DRAM (L3 misses), stalls on L3 hits (L2 misses, the pool's Huffman
reading on the same core evicting the decode's working set), other stalls, or more instructions?

Closest prior: the phase attribution of Cells' memory traffic (#399, `bench-cells-phase`, LOG
6884716103), which counted offcore events per worker thread inside Cells' induction and writer on
this machine; its event encodings are reused. What differs: the pool against the stream decoder,
every decoding thread's time partitioned (not sampled scopes), and stall-cycle components.

## Arms and passes

Three arms, all in pool8's faithful lending cell (construction and codes and order supplied,
MTF/RLE2 real without the per-byte count, lent delivery folding every byte, ten requested threads),
none traced:

| arm | decoder | decoding threads |
|---|---|---|
| `PCa0nL` | whole-block pool, window 36 (the default) | 9 pool workers (read and decode); the calling thread verifies the chain and consumes |
| `PW9Ca0nL` | whole-block pool, window 9 (about 3.7 active decoders, the stream's concurrency) | 9 pool workers |
| `Ca0nL` | stream decoder, real scanning | 8 workers; one scanner thread reads (Huffman); the calling thread consumes |

Each arm runs uncounted and with one **part pass** a process (`MIBZ2_PART_PASS`), twelve cells:

| pass | events (i9-10900K, Comet Lake; raw = event / umask, cmask) |
|---|---|
| none | (the uncounted twin: wall, memory controller, system-wide cycles and reference cycles) |
| `H1` | cycles, instructions, `CYCLE_ACTIVITY.STALLS_TOTAL` (a3/04, c4), `.STALLS_L2_MISS` (a3/05, c5), `.STALLS_L3_MISS` (a3/06, c6) |
| `H2` | cycles, instructions, `LONGEST_LAT_CACHE.MISS` (2e/41), `OFFCORE_REQUESTS.ALL_DATA_RD` (b0/08), `.DEMAND_RFO` (b0/04) |
| `H3` | cycles, instructions, `L2_LINES_OUT.NON_SILENT` (f2/02), `L2_RQSTS.PF_MISS` (24/38), `OFFCORE_REQUESTS.L3_MISS_DEMAND_DATA_RD` (b0/10) |

## Implementation

`src/phase.rs` (research branch only, feature `phase-counters`), module `parts`: each thread that
marks while counting is active opens one group of the pass's events, counting user and kernel mode,
that thread only, enabled at once. Each mark `part(p)` reads the group and adds the counts since
the thread's previous mark to the part it was in; the thread's flush (a guard dropped as its body
returns, before it is joined) adds the open part's counts. So every count of a counting thread from
its first mark to its flush lands in exactly one part:

- **read**: a block's Huffman reading: the pool worker's `read_item`; the stream scanner's `next`;
- **front**: `decode_owned` up to the inverse: MTF/RLE2 (`runs::front`) and taking the output buffer;
- **invert**: `InvertStart` to `InvertEnd`: construction (replayed here) and the walk;
- **finish**: after the inverse to `decode_owned`'s return: RLE1, the CRC, the output's bytes;
- **other**: everything else (waits, locks, the chain, delivery, consumption).

The child (`src/main.rs`, from the admission-window child at e2791500) activates counting just
before the clock, marks the calling thread, and after the timed decode flushes it and takes every
thread's sums; the record and check passes count nothing. It also reads one fresh group 1,000 times
outside the clock (the cost of a mark). The memory controller is measured as before; a counted
cell's `perf stat` counts only the memory controller, since system-wide core events would take
the counters the thread's group needs.

Local checks (VM, not evidence of time), repeated at the revision: library builds with and without the feature; `cargo test
--features phase-counters phase` (the part passes fit a group); the child builds `--locked
--release`; a smoke of the whole recipe with the software pass (`SW`: task clock, page faults) in
place of the hardware ones, every thread flushed, one invert window a block. The marks change
nothing a decode computes; the pool's and stream's output checks run on every child.

## Frozen contract

As the admission-window probe: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked
--release`, clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process per
child; memory-controller reads and writes around the timed decode, idle-corrected. 12 complete
paired rounds of the twelve cells, cell order from `random.Random(20261218 + round)`, per-child
timeout 180 s. One attempt; measurement cap 3,600 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the admission-window probe (failed child, output differs from libbzip2, construction
not ideal or a replay fell back, supplied information missing, scratch copy not skipped, wrong timed
path or pool window, a false magic, decoder plan differs, incomplete grid, temperature unreadable or
cell medians more than 5 C apart), plus: an uncounted cell that counted; a counted cell without its
pass, with counter errors, with the wrong number of events, without the calling thread (or the
scanner, for the stream), with more decoding threads than the arm has; decode parts on a thread
that does not decode; or invert windows over the decoding threads not equal to the blocks.

**Scheduling.** A pass whose counted cells' summed running time is under 99.5% of their enabled
time (multiplexed or unschedulable) is **UNMEASURED**, not VOID; the other passes are scored.

**Mean active decoders** in each H1 cell: the decoding threads' on-CPU time in the decode parts (a
per-thread group's enabled time advances only while its thread runs) over the wall; medians over
rounds.

**Verdicts (H1), paired by round:** **contention** (primary), `PCa0nL` against `PW9Ca0nL`;
**matched**, `PW9Ca0nL` against `Ca0nL`, labelled **CONCURRENCY-UNMATCHED** (with its outcome in
brackets) unless their mean active decoders are within 10%; **context**, `PCa0nL` against
`Ca0nL`. In each, the decoding threads' front, invert and finish parts together ("decode"):
- **GAP-NOT-REPRODUCED** if the paired 95% interval of the decode-cycle difference is not wholly
  above zero.
- Otherwise the difference is split into four components that sum to it: **DRAM-STALL**
  (`STALLS_L3_MISS`), **L3-HIT-STALL** (`STALLS_L2_MISS - STALLS_L3_MISS`), **CORE-STALL**
  (`STALLS_TOTAL - STALLS_L2_MISS`) and **NOT-STALLED** (`cycles - STALLS_TOTAL`). The outcome is
  `<COMPONENT>-DOMINATES` if one component's mean paired difference is at least half the cycle
  difference and its interval is wholly above zero; else **MIXED**, with every component's share.
- The part (front, invert, finish) with the largest share of the cycle difference is named.
- **MORE-WORK** is added if the decode's instructions ratio interval lies wholly above 1.05.

**Traffic (H2, H3), reported, not a verdict.** For each arm, core-counted LLC misses, offcore data
reads, RFOs, L2 non-silent evictions and L3-miss demand reads, by role (worker, scanner, caller) and
part, in lines and bytes (x64), beside the arm's whole-decode memory-controller bytes in the same
cells; and the per-part paired differences between arms. L2 evictions and prefetches are not
attributed to the thread that will need the line again; these are each thread's own requests.

Also reported: the uncounted walls (window 9 and stream against the default, stream against window 9), each counted cell's wall
against its uncounted twin (flagged above 1.03), the scheduled share per pass, and the effective
clock of the uncounted cells.

**What the readback must name** (owner, 8 December 09:37Z): the specific operation a new algorithm
could remove (the part and the counted cause carrying the cycle difference), the evidence for its
cost (its milliseconds of the 16), and the paired test that would show how much time removing it
buys back; or, if the counters do not separate it, the comparison that would.

## Running it

Workstation: `just submit bench-pool-thread-counters` at the ready pin. Local smoke:
`python3 research/composition-probes/pool-thread-counters/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/pool-thread-counters/test_physical.py`.
