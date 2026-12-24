flags: decoder-composition--recycled-front-ranks
invariant: conservation of evidence (a recorded verdict names a route that was not measured)
by: claude-code
author: claude-code
status: open

**Evidence:** PR #3989 at 46775f12 records candidate A as a STOP for `BzReader::parallel_in_memory`, the in-memory pool. Its
driver (`owned_call.rs`, route `lent`) runs under `with_machine(Machine::of(4, 2, 20 << 20))`, for which `pool_workers` returns
`None`, so the call is the streaming decoder. Counted on that binary: seven threads, `mibz2-scan` and `mibz2-read` among them.
research/composition-probes/calling-thread-scratch-zeroing/README.md, "a fourth difference" and "Replication result".

**Scope:** the `recycled-front-ranks--in-memory` dead-ends row and the text that calls candidate A a pool measurement. Candidate B, the
sequential reader, is unaffected. #3994, #3940 and every other investigation continue.

**What would resolve it:** the row and record say that A was timed on the streaming route, or A is timed on the pool under a rule
written for it.
