# Direct quotient-digit constructor and the cost of exceptions

**PASS for a synthetic exact operation. STOP for this Wikidata route.**
The [stable-sort proof, examples and gap bounds](../products/2026-12-23-radix-orbit.md)
give a direct recognizer and a closed form for h forward steps with
ordered spelling. This first record measures the recognizer and the
consumer together. It makes no production recommendation.

## Evidence and reproduction

* [Registration](../../../research/permutation-constructor-probes/radix-orbit/REGISTRATION.md)
  at 257d12c428108560a268374a637e5342146eb652, base 0164e72d0a7fc7e0924d649e4dd2917b80239f30.
  [Standalone files](../../../research/permutation-constructor-probes/radix-orbit/)
  at 9681d62b5a75c48e260050b71821d45c3e70a945. Raw timing.csv,
  checks.txt and follow-up lock at 12fcefdb5. Follow-up at ba0a179223cd48fdf2656ff6989de8682ce2a3a4.
* The input fixtures are downstream of the shared scanner. From repo root,
  fetch bench-data if needed and use Lean 4.37.1, rustc 1.99.1, Python
  3.12.14 and NumPy 2.3.5. CPU defaults to 3. Keep new timings separate.

```sh
git fetch --no-tags origin bench-data:refs/remotes/origin/bench-data
cd research/permutation-constructor-probes/radix-orbit
python3 summary.py < timing.csv
python3 remainder.py
bash run.sh >/tmp/radix-fresh.csv
```

* Synthetic inputs are specified by (n,a,b), primary zero and A = 0..a−1.
  prepare.py constructs full L, independently encodes MTF and verifies full
  cycles, stable-sort output and block checksum via ground-up-decoder/bz.py.
  The other fixtures are the first whole large blocks of windows w00 and w11
  at 21f17ee6f953542e4b5af5fb3642739f47c90245 and a checked-in non-Open
  text block. See fixtures.txt for offsets, digests, counts and CRCs.
  Neither constructor receives n or a pre-decoded transcript.
* Tests cover all 18,030 binary and ternary columns through lengths 12
  and 8 respectively, 163,926 primary outputs, 22 accepted columns,
  and invalid rank, alphabet, overflow of the block limit, primary, CRC
  and missing count. Both full-size hits check all edges and labels.
  All five benchmark inputs passed output and CRC comparison before timing.
  Scope is non-randomized block semantics after successful Huffman parsing.
  The probe does not implement header parsing, stream CRC or library error ordering.

## Cost screen on Open

Use the checked-in [cost map](../../../research/cost-map/results/) and
the [ground-up ledger](../../../docs/journal/2026-12-22-ground-up-decoder.md).
The [existing census](../../../research/explorations/psi-closure-decay/output-wikidata-233-open.txt)
certifies all 233 Open blocks single-cycle, so all n source rows are used.
One-map matches cannot exceed the **15,141,602 maximal runs**, distinct
from the **16,320,934 records** used in the ledger. The initial table join
failed because block-costs.tsv's mtf_runs counts compact records on Open,
while all-corpora-blocks.tsv's mtf_runs coalesces adjacent equal records.
bounds.py checks the Open join against records, uses coalesced widths for
the bound, and uses the ledger field for price. Non-Open is unpriced.

For a sparse implementation issuing one explicit hop per miss, grant every
hit, selector, exception locator, constructor, spelling and phase repair
for free. This is deliberately stronger than patching an arithmetic code.
A one-hole word context can substitute a word at a known occurrence, as in
the [species identity](../../../docs/journal/2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md),
but a changed endpoint also invalidates subsequent digits. Finding the
first mismatch and restarting there is additional work.

| x1 split | rows | minimum misses, K=16 | L2 hop CPU ms | delete Pass 1 through spelling, CPU ms |
|---|---:|---:|---:|---:|
| first 117 | 105,298,817 | 86,248,352 | 114.710 | 76.070 |
| last 116 | 104,398,845 | 84,801,496 | 112.786 | 78.842 |
| total | 209,697,662 | 171,049,848 | 227.496 | 154.911 |

The 10-thread atlas primitives give 1.33 ns for an eight-lane Open L2
hop, 0.67 ns for L1. Break-even is 0.9056 ns. L1 would leave room
(114.603 ms), but 4-byte explicit miss links alone occupy at least
684,199,392 B summed over the blocks, 2.94 MB/block on average.
Even granting the MTF ledger as well (185.595 ms total) leaves a deficit
at L2. One predictor misses at least 194,556,060 rows. Allowing 16
arbitrary intercepts and slopes 2..256 **per run** and repeated labels
still misses ≥170,099,208 rows (226.232 ms). See counts.txt and
remaining.txt. Counts are bounds in the specified model. Prices are
conditional, with no current paired ideal-parts or wall-time inference.

The exact detector cannot accept any Open block, or 150 of 198 non-Open
blocks, by the repeated-neighbor test alone. For the remaining 48,
remainder.py verifies all window primary pointers, independently tests
each candidate by stable sorting, verifies CRC, then checks Rust parity.
**Zero hits in 431.** No native hybrid or workstation request is warranted.

## Standalone native evidence

Xeon Platinum 8573C VM, CPU 3, single thread, shared host, warm inputs,
-O -Ctarget-cpu=native. Two warmups, nine alternating pairs. Each cell
shows independently computed median build / consume / total in µs.
Build includes fresh allocations, validation, selection and fallback.
Consumption includes the actual n-byte walk, materialization, RLE1,
final bytes and CRC. Destruction of returned buffers, the fixture reader
and post-check comparisons are outside both timers.

| block | explicit | guarded | median paired total ratio | wins |
|---|---:|---:|---:|---:|
| 531441,4,1 | 6241 / 21891 / 29354 | 713 / 4177 / 4971 | 0.1774 | 9 |
| 390625,6,1 | 4148 / 14207 / 19031 | 561 / 3372 / 3899 | 0.2274 | 9 |
| w00 | 4478 / 29991 / 34060 | 5385 / 32960 / 38833 | 1.2489 | 2 |
| w11 | 4777 / 35694 / 40773 | 5349 / 35421 / 40957 | 0.9277 | 5 |
| text | 11531 / 31675 / 42429 | 10255 / 31771 / 42643 | 1.0133 | 4 |

The hits pass the registered synthetic rule against scalar MTF with a
single-lane explicit table. All three misses built the same fallback,
with noisy ratios including losses. No repeat until green. This is a
diagnostic against the specified reference, not a comparison to shipped Open.

The detector costs O(a²) for first-period MTF, O(n−a) scalar tail checks
and O(h aʰ) dictionary work. It eliminates n−a MTF updates, all n link
stores and all dependent pointer loads on a hit. It still requires
floor(n/h) divisions and dictionary accesses plus the scalar remainder
and output. h is maximal up to eight with aʰ ≤ 4096. No 64-bit overflow
at n ≤ 900000. The 64-byte map plus the dictionary occupies 24,640 B
and 5,248 B on hits, versus 2,125,828 B and 1,562,564 B explicit.
Explicit construction also holds a 900,000-byte L buffer, a 2,048-byte
cursor array and an a-byte MTF copy. Detection uses an a-byte copy,
released before fallback. Both retain input payload a+2·tokens bytes,
then during consumption hold map + n raw bytes + out_capacity
(timing.csv). These are live payloads excluding allocator overhead,
transient reallocation copies, stack headers, shared CRC table and the
untimed oracle. They are not RSS measurements.

A different calculation could escape the count by changing coordinates
to compress whole runs before applying the digit law, or by skipping
misses in bulk. Neither a cheap locator nor a benefit on that changed
problem has been established. No catalogue import or follow-on claim.
