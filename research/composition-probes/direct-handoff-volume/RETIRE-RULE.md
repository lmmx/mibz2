# Which worker and memory operations survive T?

26 December, before tracing either binary. Extend [the local worker
check](T-CHECKS.md) and [the return boundary](EXIT.md). Same two
binaries, no new implementation or hardware trial. Searches through
`a60552acc` included `worker startup`, `thread exit`, `worker cleanup`,
`teardown`, `pthread_create`, `lazy stack`, `shrink_to_fit`, `mremap`,
`munmap`, `unmapping`, `strace` and `futex`. The earlier
[memory audit](../../../docs/journal/2026-12-22-first-call-output-memory.md)
found a single in-place shrink of the default direct destination.
Preserve stopped placement experiments and the returned `Vec`.

## Questions

1. Are the nine scanner starts saved in the instrumented pool also
   gone at the OS boundary in the plain public builds? Is the team
   still alive across the destination reservation?
2. Does the new lifetime turn an in-place shrink into a copy, grow
   or second mapping? Does glibc reuse scan stacks, so removing an
   entire wave of starts saves fewer fresh mappings than threads?
3. Which work at the end is still serial? At the source, a successful
   direct call drops the buffers in `carry`, shrinks the destination,
   then drops the scratch still owned by `decode` on the caller.
   Count successful caller unmaps in that last interval. A thread
   can enter `exit` later than the end of its last scoped job. The
   first open of the verification file is a **post-return** witness.
   It does not identify the exact return instruction.

## Experiment and decision

Use one fresh process per request, `strace -f` with a syscall filter,
no timestamps, time summary or rates. Compare the existing default
and JCC32 public builds at the pinned compiler, original and T, ×4 at
1, 8, 10 and 20, plus held-256 at 10. Require exact full bytes via
the [public verifier](public.rs), all child outcomes accounted for
and a complete trace. No elapsed comparison, thread-rate calibration
or VM waiting fraction. The topology fixture only selects the public
route. The shaped cases (1 and 8) include a stream and parallel
assembly. They have no claim to one or eight OS threads. Keep them
separate from forced direct calls at those widths. A tracing failure
can be fixed with the failed record retained. Do not pick a trace
for favorable counts.

For the six direct cells per arm predict 18 starts and exits in the
control and nine in T. Predict nine starts before the destination
reservation in both, with all nine scanners having entered exit in
the control and none in T. Count successful `clone` and `clone3`
separately from failed attempts. Expect fewer than nine fresh
additional stack mappings in the control, identified by `MAP_STACK`.
Predict more than one start even at a single shaped request and
at least eight starts at eight. No direct routing at either.

In every direct cell predict a single destination mapping for the
source budget, no advice touching that mapping, a single successful
same-address resize to output length (allow one page of allocator
overhead), and one release **after** the verification open. On ×4
expect 962,315,200 bytes requested before rounding, 838,800,784
returned. Compute the held-out budget independently from the source
formula and already verified rows after the run. Expect at least ten
successful unmaps by the caller between shrink and verification open,
at least 10 MB in sum. Record worker exit entries relative to both
markers without predicting their order. A count in this interval
does not apportion any i9 time. A miss in stack reuse or the cleanup
threshold revises the explanation, not the measured start count.

A wrong result, launch mismatch or changed reservation pattern calls
for investigation before advancing T. Otherwise leave its forecast
unchanged. No reruns for a physical decision, no changes to S, no
attempt to infer page faults from syscall counts.
