# Lifetime refinement before the first timed launch

On the first untimed implementation (185bfc0a6), the join ledger on
Wikidata ×1 showed 42 buffers with 75,598,988 bytes of capacity in
Buffer.pre for Q. The queue no longer holds any pre-output for accepted
jobs, but reusing the old backing allocation strands an entire decoder
work area there. The initial reserve(n) followed by resize(n + INLINE)
can double that capacity. The retained tape actually sums to 59,075,584
bytes *across the entire 233 jobs*, about a quarter MiB per job.

Use two distinct lifetimes for both Q and T. Construct in the worker's
existing Scratch.rle vector. The first pass and OSF dictionary still see
exactly n + INLINE bytes. Reserve only the Phase 1 page bound in the
pending Buffer.pre, once known. The order calculation and stores use
the end of that allocation as their common page origin. Unused bytes in
a reused buffer never enter the tour or CRC. Both bounds were checked
before, and the sum of live worker and pending capacities is measured.
On a refusal the normal reserve and inverse are still allowed to grow
the pending buffer. Materializing E keeps the stock backing storage.

This refinement follows an allocation audit only. The original frozen
workloads, arms, criteria, control, and timed-child ceiling are unchanged.
No timing on the first construction. Repeat validation on this one.
The first test of generated disturbances also revealed a coverage miss.
The leading block of window 00 expands to 13 bytes. All 323 streams
agreed with stock, including 279 errors, but none of the 44 successful
ones exercised the new program. Keep the tiny family and use window
00's subsequent full block plus enough budget in the mixed members
for the additional direct-path differential suite.
