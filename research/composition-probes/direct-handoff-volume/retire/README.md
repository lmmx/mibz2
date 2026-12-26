# Count worker lifetimes and destination operations

[Forecast](../RETIRE-RULE.md) at `032fcd681`. Requires Linux, permission
to trace the verifier's **own children**, and the uninstrumented
public binaries and logs from [S](../S-HARNESS.md) and
[T](../team/README.md). The earlier local tests ran without a tracer.
Use the same scratch root. No production or registration edits.

    d="$P/retire"
    python3 -B "$d/test_reader.py"
    python3 -B "$d/trace_public.py" "$S"
    python3 -B "$d/reader.py" "$S"

`strace` 6.13, `-f -q`, filtered names in
[the driver](trace_public.py). No timed fields. A file of events stays
local for each fresh process, including the thread IDs and addresses
required to follow the lifetimes. Store only counts and hashes.
Tracing can change scheduling. No elapsed, contention or overlap
estimate comes from this machine.

[The reader](reader.py) requires successful child exits, ordered
input and post-return verification opens, exact output via the public
verifier, and agreement of all thread IDs with launch and exit calls.
It matches split lines by thread and syscall name. The first print of
a launch can precede a child exit while the launch's result prints
later. The negative controls cover missing events and wrong associations,
including a reused address that was unmapped before the second launch.
For this libc every child must register its robust list and rseq.

For direct cases, recover the shape estimate after execution from
verified plans and the header test in `pooled.rs`. No such information
goes to the decoder. Match the mapped address through resize and
release. Also check for operations **within** the range so a partial
unmap or advice cannot be hidden. `last_unmaps` counts successful
caller releases after shrink and before opening the reference.
`exit_after_shrink` and `exit_after_open` count workers entering
`exit` after those markers. They do not locate the last CPU tick.

The first mapping forecast uses **all** `MAP_STACK` mappings after
opening the input, including signal stacks. Also count which mappings
actually contain each child stack argument and which contain an
installed `sigaltstack`. Reuse requires a prior still-mapped range.
These subcategories explain any difference and leave the original
forecast intact.

## First four held-out cells

[First reader output](held.txt). The [sandbox attempt](first-setup.txt)
refused tracing before the verifier started, with empty event and
verification files. With permission to trace these children the
driver issued the matrix once. The initial reader required the first
and final lines of the verification open to be strictly ordered. In
an unsplit record they are the same. Fixed the reader and used the same
traces. All five synthetic tests passed.

On the 186,300,000-byte prefix, all four processes requested 217,111,104
bytes and shrank in place. Both layouts cut 18 launches to nine.
Nine scanners have entered `exit` before the reservation in control,
zero in T. All worker exits in this sample precede shrink. The control
used nine distinct child stack mappings across both waves. Nine
additional alternate stacks make 27 versus 18 `MAP_STACK` in total.
The forecast of **fewer** than nine extra mappings missed twice.
The caller released 58–66 ranges for 80.55–90.96 MB after shrink.
These are address spans only.
