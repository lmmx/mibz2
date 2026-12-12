# When does the scanner need to know the size of its neighbour?

Seat D — Physical Glider. A bounded secondary analysis from 17:48:08 to
19:48:08 UTC on 12 December 2026. No queue, new decoder or spending.
The paid experiment and the large/small census are already known.
Freeze this separate model and test before running its schedules.
No changes to the paid verdict. No held-out hardware claim.

Use only the 16 trace files, rounds 13–16 of C8 T8 C32 T32, from
release-envelope at 5e3463ed3c05f139a480bd7fcece23754974214d.
Check the same archive, frozen outcome, ordering and pins as #3106.
Use the exact x4 census at pool-output-writeback-bounds/blocks_x4.tsv.
A failure to join, reproduce or check a prerequisite withholds the study.

Keep every job, byte, worker service, check, reader turnaround and order.
Ignore startup, input waits, scheduling gaps, contention changes, CPU
migration and allocator behaviour. As in release-envelope/cuts.py, model
a serial scanner, eight workers and an ordered reader. Keep measured
services fixed separately in each file. Admission precedes scan and take
releases a slot before the reader consumes the output. Check the original
lower bound against each actual take. One more output loan can be live
under all policies. Count its separate allowance as common to all.

Charge logical pages of 4096 bytes per block separately for scanned u16
symbols and final bytes. Reserve from before scan through ordered take,
even if the symbols could be recycled earlier. For a source window w the
two caps are the separate peak rolling w-block sums of pages in the census.
Only these payload reservations are held equal. Allow up to 2w descriptors
instead of w in the alternatives. Report their maximum live count. A
reservation can tighten downwards but cannot be exceeded. No claim about
RSS or a codec-wide size bound. Worst-case demands below mean maxima
over this pin, supplied as constants.

1. Count. The original w jobs. Also report 2w ignoring both caps.
2. Advance. Know each job's two exact page counts before its own scan.
3. Scanned. Pay both maxima before scan. At issue settle the actual
   symbols. If symbols fit in one page, charge a page for output, else
   charge the maximum. Check this classification in both directions.
4. Completed. As Scanned but keep the full output reservation until
   DecodeEnd. Then settle its actual pages without waiting for take.
5. Unsplit. As Completed but keep the full output reservation until take.

Also test the supplied 900,000-byte groups from II. A full block or a
large block and its short suffix, with a separate small prefix at stream
start. Use exact supplied grouping. Reserve for the whole group before
its first scan through the last take, adding both per-block page counts
and tags. Do not join service, validation, take or loan. This asks about
the price of bundling only the permission. Apply the same budgets.

For each policy compute a lower bound using serial issue, individual job
latency, all suffix worker capacity and reader order, and a feasible FIFO
schedule. To credit early completion use the individual earliest end in
the lower schedule and the real scheduled end in FIFO. Retain both ends
of each contrast, lower minus feasible and feasible minus lower. No
trade of medians between files. Units are ms per x4 in the model.

Primary C8 and T8 separately. Call settlement material if Count minus
Completed lower saving has median at least 10 ms and is positive in
all four runs of each. Call the cost of waiting for completion small
if the upper on Completed minus Scanned is at most 2 ms in median
and at most 5 in every run of each. Require both to argue that
completion suffices here. Otherwise report which inequality missed.
Also report Scanned versus Advance, the unsplit price, grouped versus
Advance, and the 32-place controls regardless. The latter check
whether any nominal headroom carries to the faster regime. No
extrapolation of milliseconds to actual hardware. No tuning.
