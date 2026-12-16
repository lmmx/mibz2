# Can the pending object replace the pre-output?

This is the 0.5.31 transfer check on the recovered #3485 branch.
[The original result](../REPORT.md) and [its protocol](../PROTOCOL.md)
remain historical. The larger original gains came from a pooled reader.
Its fresh-output helper first collected separate vectors. Today's caller
uses one guarded contiguous destination and a bounded pool of plan and
finish jobs. It can keep a queue arena on a worker even if a different
worker ultimately spells the block.

The experiment moves an executable object across that boundary. It
retains no pre-output on successful large blocks, spells only on the
final bounded slice and computes the CRC there. The early version can
release a speculative prefix before visiting the orbit. The late version
sends checked pages and avoids transferring the larger graph. See the
[length proof, failure semantics and traffic accounting](ARCHITECTURE.md),
[independent review of the earlier unsafe storage code](SAFETY.md) and
[reproduction steps](REPRODUCE.md).

## Comparison contract

[The decision rule](PLAN.md) was committed at
`a6dc9d67d237b99ddbe4621f5cf4c6853eb23d10`, before the supply count.
The supply gate passed. The following six standalone builds share the
same public caller. The last five change only the machine-admission
condition in common, so the direct placement code can run here.
The machine is a shared [Xeon VM](logs/host.txt) with five visible
CPUs and four CPUs of quota. The x4 call requests ten unrestricted
threads. This cannot establish an i9 ordering.

| Name | Work charged in the caller |
| --- | --- |
| vm | Unmodified public dispatch at 0.5.31 |
| stock | Same decoder with direct placement admitted |
| legacy | #3485 U3_full, including uninitialized worker storage, through current placement |
| ew | #3497 EW interval discovery, edited spelling into pre-output, tile CRC and copy |
| early | Edited links plus dictionary, checked tour on the receiving worker |
| late | Checked typed pages plus dictionary, final spelling on the receiving worker |

The [builder](build.py) stages the archived sources into private
directories. It uses pinned objects and contains no changes to product
files, defaults, measurement infrastructure, release state or workstation
queue. [The handoff](ticket.rs) is safe Rust. The inherited unsafe arm
is isolated as a comparator. A successful transfer would need a new
review of any production patch.

## Checks before pricing

The input is the 431-block canonical compressed file and its fourfold
concatenation. Every copy traverses the decoder independently. Neither
a previous decode nor a supplied layout enters the timed executable.
Python bz2 supplies the uncompressed reference. The driver checks
each complete result chunk by chunk against that independent copy,
including all 838,800,784 bytes at ×4. [Lengths and SHA-256 values](logs/inputs.txt)
include the reference digest of one copy for the ×4 input. Its LE64 sum
covers the actual ×4 byte sequence and includes word crossings between
members.

The public differential is a single reproducible [411-case packet](data.py).
The first 36 success results also match Python bz2 byte for byte.
The remaining 375 errors include truncated data, block and stream CRC
damage, malformed RLE and mutations of multi-level members. Each arm
returns an identical stream of lengths and full bytes or complete
debug errors for requested widths 1, 4 and 10. [The two handoffs and
both baseline routes](logs/cases-vm-stock-early-late.txt) use the same
packet as [the legacy check](logs/cases-legacy.txt) and
[EW](logs/cases-ew.txt). [The original five optimized calls](logs/preflight-x4.txt)
and [EW](logs/full-ew-x4-x1-text-runs-random-records.txt) all returned
exactly 838,800,784 bytes with LE64 sum 8821857777123572288.
The same byte comparison passed on [one copy](logs/full-vm-stock-early-late-legacy-x1.txt)
and on [text, runs, random and records](logs/full-vm-stock-early-late-legacy-text-runs-random-records.txt).

[Early-cut delivery](logs/witness-early-x1-x4.txt) at ten requested
threads used ten workers. On ×4 it published and finished 932 tickets
for 838,765,216 bytes. It traversed 106,270,324 edited links into
461,528 typed pages on the receiving workers. A four-request guard used
four workers and confirmed the same coverage. The per-plan *capacity*
sum for early was 796,579,660 bytes at ten and 893,744,776 at four.
Its logical payload is only 485,585,272 bytes. Vector growth and reuse
matter. A queue Vec reached capacity 1,800,016 on this run. No ticket
moves this queue or copies the entire link allocation. Adding capacities
over reused objects still counts the same allocation many times. The
paid RSS, faults, worker count and CPU ultimately decide whether the
smaller logical handoff is useful.

[Late-cut delivery](logs/witness-late-vm-x1-x4.txt) at ten also
published and finished all 932 large blocks. It carried 461,528 pages
across the handoff, or 236,302,336 bytes including the unused portions
of the last pages. With the 60,503,976 dictionary bytes the live logical
payload summed over blocks was 296,806,312. The measured sum of the
tickets' vector capacities was 521,426,432 bytes. This is substantially
below the early graph's capacity sum, but much higher than the logical
payload. Estimated savings from payload alone would overstate the
available memory benefit.

## Did this just move the output mapping?

In the separate [allocation trace](logs/alloc-stock-early-late-legacy-vm.txt)
and [EW control](logs/alloc-ew.txt), all five direct routes shrank a
962,318,336-byte mapping to 838,803,456 bytes. VM dispatch instead grew
its mapping from 758,718,464 to 1,517,432,832 bytes before shrinking it.
The data below sum writable anonymous mmap lengths over each process,
excluding separate thread stack, file map and PROT_NONE reserve classes.
The sums include non-decoder setup and omit arena suballocations and
growth through mremap. They quantify mapping activity, never physical
peak residency or bandwidth.

| Direct arm | Anonymous mmap calls | Bytes requested |
| --- | ---: | ---: |
| stock | 88 | 1,072,832,080 |
| legacy | 88 | 1,072,832,080 |
| ew | 94 | 1,074,232,912 |
| early | 163 | 1,108,737,616 |
| late | 155 | 1,097,383,504 |

The transfer arms introduced more allocations. A useful consequence of
this measurement is that even a large reduction in logical intermediate
traffic can coexist with more mapped storage. The receiver has to bring
its own private tape or retain typed pages in the pool. Detached
dictionaries and queues add lifetime overlap too.

## Check the route separately from the clock

The [stock and EW](logs/witness-stock-ew-x4.txt) and
[legacy](logs/witness-legacy-x4.txt) witnesses also returned ten
workers on ×4 at ten, and four at four. The unmodified VM witness
returned the fallback path in both cases. The control arms produce
zero tickets because they do not implement this handoff. The witness
programs share the staged decoder source with their corresponding
timed arms, with added route reporting and lower optimisation.
No logging appears inside the paid decoder. The mapping trace is a
second check on placement using the actual [timed builds](logs/build.sha256).

The release-mode early library passed [both hostile ticket tests](logs/ticket-early.txt)
and [all 21 contiguous-adapter tests](logs/placed-early.txt), including
bad late checksums, an already written prefix, output limits and the
exact recovery error. The late build [passed the same ticket assertions](logs/ticket-late.txt)
in a standalone driver. The two focused tests check page and graph
reuse with poisoned destination margins, a split cycle and invalid
or incomplete graphs. They exercise the same ticket implementation
directly, independent of the machine gate.
