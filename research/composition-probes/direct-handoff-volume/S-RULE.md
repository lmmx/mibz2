# S, sparse recovery of the RLE1 band list

26 December 2026, after `16cc7c193`, before building or comparing. The
question is whether an ordered queue can give the downstream length editor
the same AA records without examining the endpoints of almost all written
bands and keeping the per-band filler on the portable path.

## One contract

Only `Kernel::construct_ranks`, after the ordinary band formation, for
narrow links and valid RLE metadata, with the default vector feature and
detected AVX2. Use the existing safe entry to the existing plain writer.
Do not touch its unsafe implementation, memory geometry or CPU preconditions.
Recover the exact list by the partition in [PRICES.md](PRICES.md).
Nothing retained between files. No change to the public API, formation of
strips or bands, kernel implementations, count edits, CRC or fallback.

One baseline, one candidate. A separate audit build runs the old filler too
on the same queues. Compare every packed link, every AA record in order,
all 257 starts and strict within-letter target ordering, including boundaries,
before allowing the editor to consume the result. Check the partition on
synthetic bands with nonmonotone destinations, boundaries and rank gaps.
Reuse scratch between blocks. Match the whole per-block stream of start
and end bit, level, CRC, mode, length and **bytes** to the control and an
independent libbzip2 decode. Validate the final bit and combined CRC chain.
Exercise the real public calls with the repository topology fixture to
reach direct dispatch on the VM. Check fresh output, limited growth, refusal,
damaged inputs and subsequent successes. Compare old and new errors by
kind, block and bit, and successful mutated output by bytes. Require zero
differences. A mismatch stops that version even if cheaper.

Inputs are the canonical Wikidata 431 blocks, ×4, the untouched 3,532-block
December prefix and all six `ab gen` controls at scale 16. Include at least
1,500 deterministic errors or mutations spanning valid input, truncation,
bit changes, false magics, CRC damage, header and concatenation seams.
Additional tests may include other compression levels, periodic data and
very short blocks. Run the library suite. Explicitly record cells outside
the speculative route. Check both default and JCC32 (exact flags in
`research/composition-probes/program-retained-ranks/i9/run.sh`), release
profile, rustc 1.99.1 and locked crates. Build only in staged trees at the
protocol pin. Keep actual branch sources unmodified.

## Mechanism decision on the small VM

No VM elapsed comparison, GB/s or ten-core inference. Count operations
on a one-worker forced direct decode, using Valgrind 3.24 Callgrind
(guest instructions and branch simulation) if it runs the real vector path.
Keep the two boundaries mechanically identical. Count the ranks-to-links
call including dispatch, all queue refills and the candidate's search and
metadata writes. Use the 431-block file and the first 256 blocks of the
held-out prefix for these counts, in both layouts. Check disassembly and
dynamic route, including the vector stores in the new writer and the
ordinary AA loop in the baseline. Also inspect the uninstrumented binary.
Do not compare a portable substitute for either side. If interception
or simulation is unsupported, repair the harness and log the gap before
using a substitute. Never time the asserts.

Predictions and decision, frozen before data

* On ×1 the ranks path reaches 232 of 233 full blocks. The AA list is
  4–7% of its bands. S touches under 30% of the baseline endpoint keys
  (count every search load, predecessor, candidate test and saved endpoint,
  even a repeated load). Search and record cost is 0.397 ms equivalent on
  ×4 at the paper prices. On held-out data expect at most 45% of keys.
* Predict guest instruction ratio 0.65 (range 0.52–0.78), simulated
  conditional miss ratio 0.80 (0.55–1.05). For a physical screen require
  exactness and intended code in both builds, reach on ≥90% of Wikidata
  full blocks, fewer than half the endpoint keys on both inputs, guest
  instructions ≤0.85 and `Ir + 12 × Bcm` ≤0.90 of baseline in each
  layout on each counted input. This is a filter for substantial removed
  work. It is not a prediction that a missed branch costs 12 wall cycles.
  Also report costs for the ordinary, untouched blocks. Charge the actual
  added probes and writes against the common model. Report all misses.
* If the plain writer wins enough work but search or delivery consumes at
  least half of the gross saving, spend the reserve L slot. Otherwise keep
  T and D as the two independent alternatives. If reach, counters or the
  paid sign fail, stop this version. One harness repair per diagnosed
  issue, no repeated sampling to rescue a verdict. Reserve up to four hours
  for this local decision and its checks. Never fit on held-out outcomes.
* The paper i9 forecast before any mechanism observations is 124.66 ms
  (0.9912) at the release median, both layouts as a prior. Unchanged rows
  and emitted bytes, reduced instructions and branches for wiring, no
  credit for first-touch, no assumption of fewer DRAM misses. Freeze any
  evidence-based revision and exact physical decision separately before
  the one reviewed workstation attempt. No physical measurement here.
