# Decision before implementation

Base 139e39d32 (published 0.5.42), same pinned Cargo release defaults
and separately JCC32. Only a research patch against the tag. The recurrent
ideal-parts matrix is stale. Price directly from the release clock profile
and both physical controls in README. Local budget through 00:07 UTC
1 January, zero physical seconds. Stop earlier on a decisive negative
after checks and independent review. No admission from VM evidence.

One additional bounded Huffman lane, one compact successor outstanding
on resident compressed input. Trigger only on a sufficiently parallel
plain reader and resident multi-block span. Reuse the exact table decoder.
Search only for a prospective next magic. Trust a result only after the
ordinary scanner reaches that precise bit and level without overrun. All
other cases, errors, seams and ends stay with the ordinary parser. No new
source read, new output queue, worker rerouting, pooling or C4. Unlike
82ddf946's interleaved two cursors this runs independent tables on separate
cores. Unlike research/parallel-bitstream-scan it needs no full slice,
index or speculative stream reconciliation. Unlike full-window-scanner-decodes
it pays extra compute only on a candidate successor, never inverts in the
scanner. Charge the helper, copied compressed bytes, new scratch, wakeups
and false positives. Expect one more thread at 6W (six workers, two scan,
one caller, one feeder), no increase to the six decode slots in service.

The oracle permits 15.75% x4 on the profiled boundary. Estimate 30–45% of
blocks accepted ahead, 25–40% of scanner work transferred. Allow 3–6 ms/x1
for search, extra copies, unbalanced pairs and wakes (release memory-mode
magic cost about 3.64 CPU-ms/x1 for a full pass). Thus scanner 23–31 ms,
worker floor 29.375 ms, allowing 0–5% worker inflation and .5–1.5 ms
exposed imbalance. Take max, never sum. With fitted fixed and post costs
intact predict ordinary i9 x1 35.3–38.0 ms, EOF 34.4–37.0, x4 124–135 ms,
h06 .86–.98 wall ratio, distinct .88–1.00. CPU +1–7%, peak +0–5 MiB.
This is a test of material room, no 8 GB/s claim. Text and short streams
should retain stock delivery and the shipped worker paths within 3%.
H06 is the direct test of whether the prior large win survives, report
any shortfall even if faster than release. No import of a losing pool.

A four-CPU quota cannot reproduce spare physical cores. Expect x1 and x4
VM wall .97–1.12 and 2T .97–1.03. Require a separate isolated paired scan
screen (resident chunks, identical compact checks) with >=15% time saved
on x1 and x4 and >=25% blocks accepted for credible transfer if wall fails.
No physical proposal absent >=8% ordinary x1 wall **and** EOF improvement
in both layouts with pooled paired 95% upper bounds <1, direction confirmed
on x4, h06 and distinct, no material breadth cost. Flag every policy loss
and use docs/team/PERFORMANCE-POLICY.md, including CPU, absolute RSS and
bounded allocation. A small gain cannot buy more machinery.

Before reading timings check disassembly, bytes against independent bzip2
and stock, malformed prefix and error identity, cancellation and tests.
Time fresh ab child mibz2 processes at 10T and 2T on x1, x4, h06, text,
records, random, pattern, runs, onebyte and 10T distinct. Alternate first
arm by pair, 8 pairs per layout (4 for the long distinct guard), report
geometric ratios and t intervals on adjacent order-balanced pairs, peak
RSS, process CPU and post-EOF separately. Include both layouts when
feasible. One paid construction, no selection on test results. No unsafe.

## Pre-timing independent review, 31 December

The original adjacency assumption fails a structural check before any timing.
Run pairs.py on existing block ledgers. 198 of 431 blocks carry 8,295 of
24,979,299 symbols (including EOB). Weight the overlap of a disjoint pair
by the smaller symbol count. Per-stream maximum-weight matching permits
only 15.305% overlap for consecutive entries even with oracle selection,
versus 46.626% when intervening <=845-symbol blocks are free. These are
proxies, not wall bounds. The former cannot pay search and meet the
isolated gate at constant cost per symbol. Reject immediate adjacency on
paper. Keep a single future result until its exact bit, skipping prospective
compressed gaps <512 bytes while looking for a successor. Parse everything
intervening serially. This pre-data repair still forecasts 25–40% work
transfer but block count now likely 20–26%, risking the unchanged >=25%
criterion. Also count accepted symbols. All original gates stand. Never
select a second implementation on these timings. Bound searching at one
128 KiB probe per 16 KiB of progress and update the kernel route diagnostic
for the new magic search. No timing of the unrepaired patch.

Final static correction before any timing. At 2e25d665a the 16 KiB
search watermark would suppress nearly all useful work if the first item
is tiny. Independent inspection predicts only about 33/431 hits, 16% of
symbols in a resident view. Apply the same short-gap rule to the leading
span before picking the successor of the first substantial span. This
keeps the one-request, one-credit construction and the same thresholds.
All prior revisions are unmeasured. Reserve one slot inside both limits,
so the measured trade includes one fewer ordinary credit under pressure.
