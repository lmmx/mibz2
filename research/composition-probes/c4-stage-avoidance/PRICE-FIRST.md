# Can changing the section of the inverse pay for 10 GB/s?

Frozen on 1 January 2027 before code or new corpus work. Investigation
`decoder-composition--c4-stage-avoidance`, entry ba2d6e67a. Use the
[whole-output study](https://github.com/lmmx/mibz2/tree/880a799eabb4301ed24dc615050657704afd1b06/research/composition-probes/c4-whole-service)
at **880a799eabb4301ed24dc615050657704afd1b06**, in particular its
`data/whole.json`, `census.tsv`, `pricing.txt` and per-block schedules.
Published code is 139e39d32f452fc86df4fcc0b93f2b9b2301da32, 0.5.42.
No reuse between blocks, recognition of files, new unsafe, streaming,
workstation, queue or release change. No constructor for grouped return
links or search over its cuts, orders, capacities or representations.

## The operation

Take the run-length last column L of a block of n rows **before** RLE1
expansion. Let f(x) = C[L[x]] + occ(L[x], x) be stable LF with exclusive
counts. LF steps emit L[x] in reverse text order. Use exactly the published
front's thick strips T (width over 16, split at the protected primary),
with S their complement, m = |S|. Keep the published fallback for all
other blocks. The front has the letter and occurrence number of a thin
row as it produces it. C is available when the block ends.

Use the physical **image** B = f(S) as the tour domain. There are m such
sites. A row in S holds a raw LF instruction (letter, occurrence ordinal)
at its absolute row number. No letter queue and no forward link array.
Only E = B intersect T needs thick work. Put K = |E|. Each e in E has
a first arrival z in S after h positive LF steps. Its word w is the h
thick letters, in LF order. The target lies in S outside B. For adjacent
e that pass through the same strips and finish in the same thin gap,
the entire map is a translation, with the **same** w. Walk the first e
and take the minimum right margin at every strip, the starting E interval
and the final gap. That is the exact width d that can share one discovery.
Advance e by d. This asks only for a run-location index, the thick strips
and interval ends. No dense retained permutation is an input.

* Separate steps. Install a tagged jump to z for each crossing. Execute
  m ordinary instructions and K thick jumps. The two instruction types
  have different output obligations.
* **Move the terminal instruction.** At e+i copy the thin instruction
  from z+i, adding a prefix reference to w for 0 ≤ i < d. The z+i sites
  become dead. Now every step on B emits a raw byte, sometimes preceded
  by w, and jumps straight to f(z+i). All m thin instructions execute
  exactly once on a full cycle. The thin letters within an interval
  can differ. No arbitrary successor gather is needed for this move.
  A general version can use a 64-bit slot, or a 32-bit slot with 20 bits
  of ordinal and 12 bits of (prefix, final byte) name if the dictionary
  fits. Price the formation of names, address correction and sparse space.

Use backward segments and raw byte storage with sparse prefix insertions
so individual literal bytes need no later dictionary lookup. This still
requires ordering, byte stores, reversal by placement, segment accounting,
a correct length before destination claim, RLE1 handling at every seam,
block and combined CRCs, bounded fallback and output-page ownership.
Begin with L[primary], then walk from f(primary) and take n−1 more bytes
before reversing. A short primary cycle, a failed cap or any uncertainty
must use the existing exact path. No assumption about arbitrary cyclic
columns can be inferred from the corpus.

## Price from the existing receipt, before any new observations

Calls return 838,800,784 fresh bytes. From 103.972735 ms to 83.8800784
ms at W = 10, with the historical 0.8359 positive-saving factor, the
target is 240.3715 core ms. At 5.0495684 GHz this is about 1.214 billion
cycles. Also show the unadjusted conversion. The twelve original baseline
rows stay visible, with only the original nine compatible rows used for
the adjusted range. No wholesale service change follows from the VM.

Work in millions of items below. Use **pre-edit** counts for geometry.
The C4 census has m = 105.473568 and 85.949724 literal steps. Therefore
K = 19.523844 (a forward return has length one iff the preceding raw
LF step stays within S). M = 106.270324 includes four other programs.
Price user work alone. Keep the front, **all** residual rank/pass one
work (38.7034), edits, CRC, scan, kernel time, other blocks, fallback
and other service paid. Reserve the same 61.9541 long-word charge as
C4. The optimistic displaced pool in core ms is

    (m/M) × (118.1091 induction + 97.2855 wire + 138.7287 chase)
    + (85.949724/M) × (167.5744 spelling − 61.9541 long) = 436.89

The per-block replay will use the C4 block allocation, retaining all
non-rank jobs. The expression here is a transparent scalar screen.
It gives **196.52 core ms or 992.35 million cycles** to replace that
pool. That is 7.94 cycles per separate step or 9.41 per moved step.
The reference chase costs c = 6.592 cycles per visit, leaving 168.38
or 297.08 million cycles for everything else. A whole additional cycle
per original thin row costs 20.89 core ms.

Let U be initial strips, G maximal crossing intervals, H the sum of
their **unweighted thick lengths** (one representative per interval).
The weighted sum must equal n−m on a full cycle. These simple prices
are engineering hypotheses in cycles, independent of new counts.

| Case | per step V | per strip U | per interval G | per crossing K | per raw byte m | per representative LF step H |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Favourable | c | 12 | 8 | 2 | 1/16 | 4 |
| Planning | c + 1 | 24 | 16 | 4 | 1/8 | 8 |

V = m+K or m. U pays for the ordered strip locator, G for family setup,
K for installation and exceptional metadata, m for moving raw bytes and
H for locating the next strip, extending the word and updating the width.
The first line assumes unchanged chase despite a larger domain, no
extra correction charge, generous vector stores and near-perfect issue.
The second allows one extra cycle per instruction and doubles the other
terms. Neither line is a measurement or a lower bound. The old nonliteral
spelling charge is still in the kept pool. Additional selection, edits
beyond today's allowance, mapping, storage, fallback, joins and miss
penalties can only spend the remaining margin.

With the older geometry of roughly 3.02 M strips and 1.50 M nonliteral
bands, the favourable H limit is **18.62 M separate, 50.80 M moved**.
For H = 35 M the favourable prices save 227.40 and 252.89 core ms and the
planning prices save 156.33 and 185.68. These are scenarios, not counts.
The overlap of the moved case with the target warrants an exact census.
The key questions are how much traversal remains per distinct interval,
whether its terminal labels fit and what the sparse addressing costs.

## Bounded decision

1. One untimed read-only observer on the published C4 front. Use two
   locked release exports (Rust 1.99.1, empty flags D, 32-byte branch
   alignment J as in the C4 study). Verify the nine original compressed
   and decoded hashes. Count the complete ×4, ×1 and disjoint h06 rank
   blocks under the original direct measurement contract. Compare counts
   by block and layout, the actual released bytes with independent bz2,
   and geometry with C4. The four copies are one decode. The h06 file
   and six other guards are checks only. Test degenerate cycles, all
   small columns, marks and the crossing equations independently.
2. Price both cases, memory, hot cache lines, cap violations, raw output
   traffic and sensitivity at the actual counts. Keep changed schedules
   conditional. Require a credible way to pay for address correction,
   label and length settlement, scratch, decoding and all writes **and**
   meet the 240.37 ms scale. A favourable arithmetic intersection by
   itself buys only a discriminator, never decoder implementation.
   Allow one distinct arithmetic or structural correction to a measured
   obstruction. No tuning against guard results. Preserve failures.
3. If counts leave an unresolved route to the target, permit a matched
   D/J diagnostic of the necessary operation, with a specific price gate
   frozen before any timing. A diagnostic cannot qualify a decoder. If a
   mechanism survives, freeze the exact assumptions and guards separately
   before paid work. No default or hardware adoption. Any paid challenger
   must compare full fresh returns, stock errors including kind, block and
   bit, pressure and guard paths with the same D/J contract, bounded
   scratch, both layouts and an independent review before handoff.
4. Limit this inquiry to the two layouts, one primary count and guard
   set, small tests and one diagnostic round of investigation. Reassess
   at 14:16 UTC (60 minutes from entry). Stop by 14:46 if the price or
   evidence leaves no concrete route to substantial removal. No rerun
   to change a verdict. Preserve one scoped answer on a research branch.

## Boundaries from prior work

* [Schur-T](../../../docs/journal/2026-12-23-schur-strip-complement.md)
  identifies the same crossing sets. Its reduction still executes
  endpoint elimination, seals and wires the residual. Its invariance of
  tape puts is a reason to replace that path, not retry it.
* [Deferred LF](../deferred-lf-origin/README.md) carries the occurrence
  in the MTF list for a dense full-column decode. Here only thin slots
  are produced, and the disjoint terminal slots are relocated to E.
  [Inverse Open wiring](../inverse-lf-open-wiring/RESULTS.md) still
  resolves a band cursor on the thin ranks.
* The [December whole-column screen](../../../docs/journal/2026-12-21-representation-programme.md)
  rejected following every original row. Here only one representative
  visits the interior of each shared path, and reads its margins.
* The [two-sweep stop](https://github.com/lmmx/mibz2/tree/1812689a95111c8b0d23be76f0966479d05539f1/research/composition-probes/worker-return-cost)
  remains binding. No packed successor path, graph search, shortcut over
  a finished permutation or ordered-reader inference enters this proposal.
