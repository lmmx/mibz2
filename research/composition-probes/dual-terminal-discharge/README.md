# Discharge solved spans without ordering the output bands

Working overlay on the pinned decoder. The [measurement rule](PROTOCOL.md)
predates the comparisons. This is an experiment, with no default or queue
edit. On Linux x86-64 with Rust 1.99.1 and CPU 2 available, name the verified
compressed input wiki and the bzip2 reference ref. Place both beside a
new work directory and run the script from this directory.

```sh
bash replay.sh /tmp/dual/work
```

The checkout needs commits 31ab32cf0ac6f136b2aa90ac703267d72769889e
and 32e013d9412914ed08934c1080d363468c0415e3. The two file pins are in
run.py. The script stages the existing flat queue, a6 and each variant
in its own disposable source tree. There is no change to the original
queue producer, its memory ownership, the walk, consumer or CRC. B5
still applies to the imported producer before any production use.

## Construction

The right ends of two orders meet in the active system. A terminal
on the bottom carries a destination. Split each top terminal initially
at all changes of byte and retained-rank epoch. It now carries one
flat queue address, a literal, and four high bits of rank. A top or
bottom suffix shortened from width u to w keeps the same tag with
u − w added. Its matching prefix keeps the old tag. The two fields
have independent, contiguous offsets until discharge.

The opposite sides of both active tails determine the new interval.
If both are tagged, its whole width is solved. The two input intervals
are the last members on their respective real sides. Neither of their
other sides is in an active list. Keep the left residue of the wider
interval, pop the narrower one, or pop both at equality. There is no
need to repair a predecessor on either tagged side. Two real tails
with the same id still drop their isolated cycle, exactly as shipped.
The original tape concatenates the labels in their original order.
Each final address is written once by the corresponding span. Numbers
assigned to dictionary entries and sharing of long words can differ.

The first version (dual, d1) collects records with two terminal tags
after reduction. Scan wires in place from a separate active arena.
Pack first moves only the completed records to its front, using the
number of live nodes equal to initial nodes less equal-width moves.
Emit recognises the two tags at the instant of contact and appends
the solved span then. This overrides the default guard only inside
the private Open overlay, with the real checked fallback for all
unadmitted calls. None of the variants inserts a new unchecked access.

## Initial measurements

On 233 actual Open calls, every variant produced the same destinations
and full label bytes for all 26,567,581 edges. The independent stock
stream for cmp is 422,242,038 bytes. Each decoder also verifies the
209,700,196-byte output. Partitioning added 30,636 nodes, 27,945 moves
and 14,511 final spans. Every large call took the proposed route.

See data/r1.txt and data/r2.txt for separate process timings, nine
shuffled rounds after warmup. One row is summed time in the constructor
after image ordering through real wiring for one file, excluding all
other decoder work. The first arm took 1.1328 [1.0244, 1.2526] of a6.
Neither scan nor pack met both cost targets. Dispersion is high.

The tighter c1 diagnostic alternates the actual constructors per block,
in one binary, with the header restored outside each timer. It checks
every edge at round zero and replays the same real ranks, using identical
scratch lifetime, for nine shuffled rounds. Columns in data/c1.txt are
sums of per-block medians in ms for total, formation, reduction,
release, sealing and remainder. In these variants sealing includes
wiring. For flat and pop the remainder includes wiring. The c1 result
for emit is 89.071 ms versus 88.770 for pop and 100.915 for flat.
The independent last stages save time but the extra work is in formation
and the reduction loop. This is a diagnosis only. No reader speedup is
established. All data logs are compressed with gzip. Decompress in a
new directory, then use report.py for the c1 data or run.py with
score instead of run for r1 and r2.
