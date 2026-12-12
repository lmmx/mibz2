# When could a first pass release a compiled block?

Investigation decoder-composition--prefix-cursor-debt, 55 min local
from 14:58 UTC. No workstation request. Freeze before native counts.
Respond to [strict](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1445-independent-strict.md)
and [calls](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1455-independent-calls.md).
I's [early width reader](https://github.com/lmmx/mibz2/tree/fbc4deb1e40151509d1850e72cee51080128878a/research/synthesis/lengths)
asks for the comparison with the shipped pack. Keep the multi-symbol
table, two-lane and speculative same-table cursor STOPs. This test
changes what is known after one dependent lookup. No new scanner
timing or production proposal.

* Source 6bb68a833, check scanner inputs against fa25974a0aa8 and
  6c65738016f4. Instrument the three lookup sites of Huff::decode_run
  in a target copy. Count launches including failed lookaheads in
  BzReader (eight workers, 32 slots, lazy, real validation and delivery).
  Verify every output byte on the pinned 82f65ace…9915 ×4 and all block
  and symbol totals. Keep the cost of failed attempts visible.
* Reacquire each block's width stream from its real payload and
  canonical lengths. A release here means knowing code lengths,
  RUNA/RUNB, ordinary move or EOB through the end. No letter, F order,
  spelling, public output or slot follows from geometry alone. Recheck
  positions, ranks after suffix completion, and all symbols against
  the actual reader. Compare on one copy to the published digit-tag
  census. Trusted complete pin only.
* For each root width W=10..24 count the minimum number of launches
  needed to learn that geometry on *one* forward cursor. Count a
  root even on overflow, granting its first symbol for free beyond W.
  Any number of symbols per index. May finish one partial code if the
  tag is decided. Respect coalesced selectors. Also give a relaxation
  dropping even the selector changes and a whole-symbol control.
  Report suffix bits, unresolved ranks, and distinct 64-byte input
  lines (logical stream at offset zero) containing deferred bits.
  This prices the reach of a later pass, never DRAM transactions.
* Use the actual scanner spans on the 12 real-scanning Ca0nLt
  traces of bench-oracle-crossing-timeline (9–10 logical roles,
  8 workers). This is supplied downstream work. Sum SlotGot to
  Issued excluding input waits only for issued blocks. Give the
  modified reader a single constant price per launch per round,
  that measured sum divided by all native launches on ×4. Give it
  free tables, headers, overflows, retries, deferred work and a free
  consumer. Also show a per-block price sensitivity if available.
  Launch count is a bound within this access model. Its conversion
  into time is an explicit hypothesis, no hardware lower bound.
* Screen for the 83.8800784 ms deadline. Retain the 10-bit geometry
  root as sufficient under this price only if its median fits and
  at least 8/12 rounds fit. Report the first fitting W in the range
  and the price change needed at W=10. Report direct table footprint
  at one byte per entry for six tables as context. Even a fit owes
  construction, residuals, delivery, codebook handling and contention.
  Never infer the cause of the sentinel interaction from this run.

## First result and changed mechanism before a new count

Native 48,055,025, W10 geometry 40,309,948. W10 missed in both
reductions and W15 first fits in both. Direct 15-bit, one byte per
entry for six dictionaries, costs 192 KiB just for the roots. Of
732,882 payload lines, 717,722 contain a deferred bit at W10. A
second fetch pass is unattractive. Can two parallel, overlapping
reads cross the useful width in the current 24 KiB root budget?

Within the same local period. Change the product to a **cursor
certificate**. Release a bounded interval of complete codes for
separate evaluation by giving the next bit position and selector
count. Emit a view of the original bits for each interval. Layout
and letters now both follow the cursor. No free claim of early
geometry. Check all intervals and their complete independent symbol
reconstruction against the native reader. Fixed split with low
eight bits. For width W of 15 or 16 use an eleven-bit high index.
Read each of the two tables once independently per launch. High
byte carries displacement and code count up to the first boundary at
or beyond W−8. Low 64-bit word contains one byte per possible suffix
start, each with displacement ≤15 and count ≤8. Charge an extra lookup
whenever no progress can be made or a one-symbol tail is required.
An incomplete crossing can stop early. No speculation into another
selector. Explicitly report cold events and truncated launches. No
per-symbol offsets given to the launch routine. Check a conservative
geometry tag (length and digit class or EOB) and a length-and-EOB
tag which leaves even the digits to the evaluator. They answer
different questions. Branch-only, valid input. Output CRC, input
validation, table building, queueing, consumption and scheduling
remain unpriced by the projected time.

Test all four combinations on all blocks. Retain as a *compact
cursor candidate* if one meets the same global price rule, is
correct, and uses ≤24 KiB across six pairs of tables. Report both
price models again, first-passing width for each tag, actual room
for extra cost per launch, and the rate of bits exposed to the
evaluator. The two table loads must not depend on each other.
One logical launch price even with two reads deliberately asks what
the new launch would have to cost, not what machine time it takes.
A pass invites a cost test. It cannot change any previous verdict.
