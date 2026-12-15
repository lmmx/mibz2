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

## Physical follow-through and verdict

**Stop at the charged stage.** The final six-way process comparison
(15 shuffled rounds, one warmup) used the original clocks and all 233
calls per invocation. The medians were 144.165 ms shipped, 148.006 flat
and 120.685 a6 with the same flat queue. The leftmost ratio below compares
to flat and the last to a6. These ratios are within-round geometric
means and have high dispersion. The decision uses the frozen medians.

|Variant|ms|vs flat|vs a6 with 95% paired log t interval|
|---|---:|---:|---:|
|Pair|118.886|0.8654|1.0878 [0.8700, 1.3599]|
|Tickets|122.742|0.8175|1.0275 [0.9249, 1.1415]|
|Literals|131.106|0.8577|1.0780 [0.8794, 1.3215]|

Pair saved just 1.5% by median against a6. The comparison required
5%. High variability on this VM makes the sign uncertain. The host was
a shared Xeon Platinum 8573C, with five visible CPU numbers and a quota
of four cores. Some verification processes ran on other virtual CPUs
during the screens. Measurements are local and exploratory. No full
pool timing, transfer request or production change.

The sequence below accounts for all 12 layouts, including the first four
above. The raw data in data/c2 through c4 retain the same per-block
protocol as c1. Summed component medians do not add to total medians.

* c2. Key generation carries an address across gaps until a byte or epoch
  expires. The common case gains about half a millisecond. This was
  tried with emission, packing, masking the top splice through the dead
  sentinel, and appending both fields together. The last two failed to
  recover the reduction cost.
* c3. Pair packs both offsets, the byte, epoch and width into one
  64-bit word. Both incoming word handles fit in the other. A completed
  word never reaches the tape. Short operands join inside the inline
  dictionary value. Long ones are copied straight to the existing long
  word pool. Single tries a special case if just one handle is nonzero.
  This reduced the c3 reduction median from 59.664 to 46.273 ms. It
  raised seal plus wire from 21.912 to 23.749 ms. The packing guard
  restricts these versions to at most 262,144 retained rows and 32,768
  rows per live span. Wider cases keep the original path.
* c4. Tickets uses a one-word literal and an optional second word.
  Literals stores those one-word spans separately in the reusable
  extra vector, emptied before returning. It wires them straight from
  the byte tag. This lowered seal plus wire to 19.960 ms. The 93.851 ms
  diagnostic total beat the 101.267 ms a6 total in c4 and justified
  the r3 screen. That lead failed to reproduce in the individual builds.

For all three r3 variants the real reader took the experimental path
on all 233 calls. The diagnostic compared each edge by destination
and expanded label in every variant, including unvisited cycles.
Separate debug-assertion runs apply the independent LF check in
src/open/checks.rs to synthetic columns. The first 240 cases exercised
140 fast calls but missed the epoch boundary on that route. The final
312 cases retained all original cases and added 72 targeted columns.
208 took the fast path including 68 with epoch cuts. 104 declined.
All 120,852,022 input rows were covered. The original 13,100 owned
comparisons only exercised fallback. 160 further compressed-symbol
inputs forced the intended shape. Each finalist matched the original
queue path over 13,260 decoder results including errors and 9,025
positive CRC rechecks, with 240 fast calls including the rechecks.
See data/trials.txt. The generator requires commit
7876bc7d4d6a8ab87cf90a2b098c6eb292cea078 in addition to the two
listed above. The differential control disables the flat hint on the
same compact front. The separate stock build checks real stream parity.
