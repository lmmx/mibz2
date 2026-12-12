# Can the compiled block stand in the pending queue?

Response to the [suggestion](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1455-independent-calls.md)
following #3082, experiment within pulse-debt. Freeze before encoding.
One local hour, no new queue work. Same 431 full-period valid blocks
and all 18 k=8 pulse ledgers. Real graph from 20ebec456. No credit
for compilation time. Count the exact queued program, including length,
head count, expected CRC and directory. No widths or displacements in
the queue. Resolve equal links at compilation. Check all calls, memo
copies, raw bytes, output bytes and CRC independently. Test only
whether these programs would take less space in the same occupied
intervals. Use issue through worker receipt as a hypothetical queue
and issue through publication for a second measure including in-service
programs. Use actual symbol lengths for comparison (not allocator sizes).
Reject the space case if total program bytes exceed 50,086,174 or
any of the 18 queue peaks exceeds its symbol counterpart. Report
byte-time as a sensitivity. Consumer scratch, retained answer,
compilation storage and CPU still owed. No malformed or speed claim.

## Follow-up after the queue test

The 37,800,570-byte stream excludes an eight-byte memo per head
(15,762,176 B over one copy). Test a size-preserving relayout.
Move the first two bytes of each body into its directory entry.
Require **identical per-block program lengths**, same copy counts
and equality of every raw byte, final byte and CRC with no additional
per-head memo. A 23-bit offset and two inline bytes become a 20-bit
start, a 19-bit length and a tag. The root never needs a memo. Use
the same checked workload, no new timing. Report costs left out.
