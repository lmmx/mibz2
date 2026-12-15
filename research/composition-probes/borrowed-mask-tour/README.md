# When a copier can become a decoder

**The cost of first writing fresh output decides which thread is worth
having.** In a four-slot block pool on this VM, moving from two decoders
and two copiers to three decoders and one copier cost 6.1% in wall time
on ordinary pages. With a child-process glibc hint the same change saved
18.5%. Reducing the page cost alone at 2+2 saved system CPU but left
wall time almost unchanged. Each change made the other effective.

There is also a useful low-worker whole-decoder lead. On all twelve
Wikidata streams, an executable that **keeps the block locations found
when choosing the route** returned the owned vector in a median 273 ms,
against 396 ms for stock. The paired saving was 31.8%. A fairer control
for attributing that gain uses Open workers in the stream. The new route
beat that control by 11.0% here, but missed on the primary six-stream
comparison. The evidence supports the whole-route gain on this VM. It
does not establish that the pool generally beats the Open stream.

[Protocol and chronological results](LOG.md) · [Reproduce and audit](REPLAY.md) ·
[Raw trials](data/) · [Real selector](prefix.rs) · [Staging code](dispatch.py)

## What changed since Flat and Tour

[Flat alone](../flat-spelling-tour-factorial/README.md) removed expression
construction and deduplication. Induction cost fell 30.1%. Its many extra
words grew live spellings from 70.2 to 313.4 KiB. The working dictionary
now competed with four 4 KiB slabs during the walk, which slowed 16.2%.
The [sentinel tour](../sentinel-tour-paid/README.md) lets eight lanes
take 32 steps apiece before asking whether they have hit an absorbing
anchor. The edge walk can collect codes without reading words. Sequential
spelling then needs no lane slabs. With the tour, the walk changed from
663.7 to 645.5 ms when Flat was added. The induction saving survived.

The joint approach still retained an extra 2,584 KiB per worker.
[#3200](../out-tail-packed-tour-inline-flat/README.md) reused the output
for construction scratch, kept only needed long spellings, then reused
the unwritten tail for 512-byte code pages. Once the walk finishes, its
edges are available for any codes that must move out of the writer's way.
Only the 2 KiB page directory persists for the tour. These tests start
with the shipped implementation, including the [terminal-cycle repair](../../../src/open/out_tail_tour.rs).
Reusing dead storage is valid only after every way out of that phase has
been accounted for.

This suggested testing **when a cost ceases to delay the next stage**.
The [midday notes](../../../docs/journal/2026-12-12-persistent-i-midday-update.md)
and [research review](../../../docs/journal/2026-12-12-problematising-persistent-research.md)
motivated separate controls for the factor that makes the saving possible.
We used [Valiant's busiest-processor argument](https://github.com/appendens/exp/blob/a53b63562b4bd694214717793d79267ccf0b01b8/2026/12/bsp-bridging.md)
to price a lost copier as well as a gained decoder. The implementation is
an asynchronous pipeline. Each output epoch must still join all its writers.

## What was actually run

The [borrowed-input worker pool](../whole-pool-parallel-copy/parallel_copy.rs)
can consume independently proposed block locations. The prior high-thread
experiment [#3429](https://github.com/lmmx/mibz2/pull/3429) received
[a negative i9 readback](https://github.com/lmmx/mibz2/pull/3474).
We tested a different low-worker question. The existing unforced stream
on this VM uses eager Cells at these counts. Both the pool and the matched
stream use OpenCells, with the current compact symbols and OSF. The
separate worker-only proposal is [#3402](https://github.com/lmmx/mibz2/pull/3402).

1. At 2–4 requested workers and at least 2 MiB of compressed input with
   a valid header, use the first 512 KiB of four-byte probes. Require at
   least twice as many 4–128 KiB candidate gaps as workers. The hint only
   chooses a route. Reuse this sorted prefix as the start of the exact job
   list. Finish the remaining disjoint probe intervals in parallel.
2. Workers decode complete candidate blocks in bounded scanner views.
   The caller follows the true bit chain, checks levels, CRCs and stream
   ends, and returns reusable buffers as copies finish. Speculation that
   cannot finish is discarded before the shipped decoder returns bytes
   or the exact diagnostic. The cost of both paths is charged.
3. Use the shipped [epoch assembler](../../../src/whole.rs) with fresh
   storage and ordinary output shrinking. For the fixed-slot experiment
   alone, hold discovery at two threads and change the number of writers
   after discovery has joined. The caller is extra in every pool arm.
   The stream has its usual scanner and input supplier. All are confined to
   CPUs 0, 2 and 4 in the main comparisons.

### Four decoder and copier slots

Each row uses 20 fresh processes per arm, both allocator settings and the
same candidate list policy. Entries are medians of paired wall ratios.
The interaction divides the hinted 3+1 / 2+2 ratio by the ordinary one
**inside each round**. Below one means that cheaper page provision makes
the extra decoder more valuable.

| Input and run | Ordinary 3+1 / 2+2 | Hinted 3+1 / 2+2 | Interaction, 95% interval | Interaction wins |
|---|---:|---:|---:|---:|
| [First six](data/slots-summary.txt) | 1.082 | 0.866 | 0.753 [0.593, 0.933] | 15/20 |
| [Fresh order](data/reallocate-summary.txt) | 1.079 | 0.829 | 0.805 [0.728, 0.871] | 18/20 |
| [Second six](data/replicate-summary.txt) | 1.061 | 0.815 | 0.733 [0.704, 0.903] | 17/20 |
| [Open stream, second six](data/replicate-summary.txt) | 1.095 | 0.993 | 0.935 [0.818, 1.085] | 12/20 |

On the second six, 2+2 minor faults fell from 31,154 to 6,210 and
system CPU from 107 to 67 ms. Paired wall was 1.005. At 3+1 faults fell
from 31,911 to 7,021 and system CPU from 123 to 72 ms. Paired wall was
0.795. The two-worker decode appears to leave enough time for two copiers
to absorb first touch. With one copier, page cost can hold up the entire
epoch. The actual frequency of huge-page backing was not measured.

| Same hint on both sides, second six | Wall [95%] | Wins | Process CPU | Peak RSS |
|---|---:|---:|---:|---:|
| Pool 3+1 / pool 2+2 | 0.815 [0.770, 0.884] | 16/20 | 0.949 | 1.008 |
| Pool 3+1 / Open 3+1 | 0.906 [0.861, 0.993] | 14/20 | 0.950 | 0.977 |
| Pool 3+1 / pool 3+2 | 0.991 [0.933, 1.051] | 11/20 | 0.924 | 0.973 |
| Pool 3+1 / Open 3+2 | 0.993 [0.924, 1.033] | 12/20 | 0.944 | 0.956 |

The fixed-budget gain comes from moving a slot. With five slots available,
dropping a copier gives little evidence of faster return. The three
interaction intervals also exclude parity when [orders and their reverses
are resampled together](data/sensitivity.txt). The same-round pool
interaction divided by the Open interaction is 0.857 [0.667, 0.954] in
that secondary analysis. These are exploratory intervals on one VM.

### Full-cost API comparisons with the default allocator

Three workers, shipped two copiers. Each wall clock starts after reading
the compressed input and ends at return of the complete owned Vec. Process
CPU and high-water RSS include process startup, input loading and teardown.
A separate process checks every output byte for each arm and input. Each
timed child verifies the length and reports the actual route.

| Prefix pool vs control | Wall [95%] | Wins | Process CPU | Peak RSS |
|---|---:|---:|---:|---:|
| [Reserved six / separate stock](data/primary.txt) | 0.747 [0.679, 0.786] | 21/24 | 0.763 | 0.791 |
| Reserved six / stock in same binary | 0.772 [0.729, 0.827] | 19/24 | 0.798 | 0.786 |
| Reserved six / Open stream | 0.980 [0.838, 1.146] | 15/24 | 1.038 | 0.993 |
| Reserved six / pool rescanning the sample | 0.940 [0.827, 0.995] | 18/24 | 0.987 | 1.002 |
| [All twelve / separate stock](data/slim-summary.txt) | 0.682 [0.621, 0.801] | 11/12 | 0.730 | 0.844 |
| All twelve / separate Open stream | 0.890 [0.832, 0.981] | 10/12 | 0.945 | 0.973 |

The last two rows use three separately linked, single-route executables
on reused streams. They are a sensitivity test. The first selector scan
took [0.356 ms](data/deep.txt) on training data, much too little to
explain the observed difference against rescanning on its own. The
sample also changes how the remaining search is split. No additive
credit is assigned to avoiding one scan.

All seven guard inputs declined. In a [30-round check](data/check-guards.txt)
runs took 1.100 times stock wall, against 1.014 times the same binary's
stock call. The two stocks themselves differed. Separate single-route
images put runs, pattern and records at 1.025, 1.018 and 1.011 versus
stock. The runs interval still reaches 1.177. A 64 KiB-member input
also [qualifies](data/pressure.txt) even though it is outside the target
population. The heuristic is deliberately fallible.

## Negative results worth keeping

| Cost attacked | Composition and paid outcome |
|---|---|
| Checked edge loads | The [M3 mask](../packed32-limit-l2-overlay-open/REPORT.md) could borrow initialized padding for only 52.94% of visits. Paid growth lost. Scaled dictionary addresses also raised instruction count. |
| Failed fold attempts | Sampling the compact handover retained 109/118 Open blocks while removing 29 of 30 wasted text attempts. With one mark recovery and a masked tour the joined CPU ratio was 0.996, 12/24 wins. |
| Link repair | Borrowing the retired constructor range and postponing dead tail links saved 2.23% of whole w00 instructions, 1.91 million beyond the two separate reductions. Joined CPU 0.986, 15/24, missed the rule. The [exhaustive checker](check_links.py) compares the actual overlaid loops at each prefix. |
| Tiny handovers | Attaching 97 of 220 jobs to the preceding output saved handovers but wall was 1.023 against the same unpaired pool. |
| Caller waiting on a full channel | Let the submitter place the rejected piece itself. A 0.931 screening ratio at 3+2 became [0.973, 12/20](data/reallocate-summary.txt) against the same blocking queue. Closed. |

[Relaxed chronologies](https://github.com/appendens/exp/blob/a53b63562b4bd694214717793d79267ccf0b01b8/2026/12/zero-forcing-relaxed-chronologies.md)
suggested postponing writes until their first reader. For the tiny-block
test, [stateful traversal fusion](https://github.com/appendens/exp/blob/a53b63562b4bd694214717793d79267ccf0b01b8/2026/12/stateful-traversal-fusion.md)
suggested carrying block count as well as CRC across the merged step.
The second checked block contributes a second rotation. Both ideas were
tested with the real consumer in the loop.

## Decision

Keep the prefix and fixed-slot mechanism as a VM research result.
No production, requested-thread, allocator, queue or workstation changes.
The next eligible validation is an independently registered low-count
comparison against the then-current Open stream, with fresh inputs,
matched caller and helper budgets, and the refusal guards. Keep the
allocator policy equal within a pair. Do not infer a high-count result
or carry the 31.8% over to a system already using Open at three workers.
The allocator-only x4 question belongs to the separate page-provisioning
investigation.
