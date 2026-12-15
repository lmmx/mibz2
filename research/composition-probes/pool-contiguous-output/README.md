# Contiguous output from the compact-symbol pool

Investigation `decoder-composition--pool-contiguous-output`. Baseline
`a17830b731fa80436a289085ddf49e9849e1b2a2`, with the compact handover in
#3399 and the parallel copiers from #3366. This is a branch-only research
candidate under `pooled-division`. It changes no default dispatch.

## Question and prior evidence

Can each worker finish RLE1 directly into the contiguous destination returned
to a caller, with no ring, finished-block buffer, reader append or parallel
copier? The worker must discover lengths, handle real allocation, validate
CRCs and verify the stream chain. Correctness, full API return latency and
resource costs all count.

* [#2835](../pool-direct-placement/README.md) established the operation of
  planning RLE1 from an inverted block, deferring until the prefix is known
  and expanding into the destination. Its own test of waiting and a lending
  ring stays unqueued. [#2823](../pool-output-writeback-bounds/README.md)
  explains why fresh output cannot beat a lending ring on writebacks alone.
* The [public reader](../pool-lent-bzreader/README.md) delivered about
  6.3 GB/s lending bytes. [Parallel placement](../whole-output-parallel-placement/README.md)
  returned a fully materialised result at 4.05 GB/s on Wikidata ×1 and
  10 threads. The gap motivates a direct paid test, without treating the
  lending result as a prediction. #3317 and #3340 remain BLOCK for their
  serial append and first-touch pool configurations. The text ×8 loss in
  #3340 remains a particular risk.
* The worker uses compact symbols and the shipped run/column choice.
  This follows the pool's own inversion and the old placement plan.
  The stale ideal-parts matrix does not price these changes. No traversal,
  compressed-data lookup or workload-specific oracle is assumed.

## Development rule before data

Bound this iteration to 90 minutes of active development after acquisition,
up to four materially different local variants, up to eight paired development
rounds per variant and at most one new cooperative physical screen of up
to 30 minutes. The six-peer launch's earlier custody limit still applies.
One registration and decision rule must precede any physical measurements.
Keep release priority. Stop on an exactness or safety failure and repair it
before comparing, on exhaustion of the bound, or if no distinct credible
lever remains. External dependencies carry an exact-pin handoff.

Compare bytes and error identities to `decode_parallel` for single and
concatenated streams, levels, incompressible data, exact and short
destinations, RLE1 extremes, corrupt/truncated input, adversarial candidate
offsets and multiple worker counts. Require the direct path itself on valid
fixtures with enough space and verify guard bytes around caller storage.
A failed speculative attempt may only return the result of the production
decoder, after dropping speculative storage. No changed unsafe code.

Use the same release build of `ab`, fresh processes and interleaved arms on
the pinned Wikidata ×1 and text corpora. Hold random, records, runs and
text ×8 for independent parity and transfer checks. Report return, wall,
CPU and RSS separately. The shared four-vCPU VM is a correctness and cost
diagnostic only. In particular, an unpinned nine-worker decision requires
the i9. Select the simplest exact candidate that demonstrably avoids the
finished-block copy, has bounded allocation and lacks a structural serial
output step. If the VM exposes a dominant cost, change its mechanism
before freezing the physical comparison. A result on supplied storage
alone cannot qualify an owned-output change.

## Implementation

At `9d7a4ce90718b7a065470675cb72b9778e883ff9` on
`research/pool-contiguous-output`, build `--features pooled-division`.
The feature already contains #2835. The new arm is
`src/placed/contiguous.rs`, with no new unsafe code or dependencies.

1. Parallel disjoint stripes scan every bit alignment with the existing
   magic finder. Include the caller, with at most ten threads in either
   phase. Cap candidates at 16,384 and check each stripe every 64 KiB.
2. The pool speculatively inverts one block per job with production's
   compact-symbol front end and OpenCells. Its retained intermediate
   is the inverted bytes before RLE1 and the run list. A literal block
   already has its final contents at this point. RLE1 planning gives an
   exact length without constructing another expanded buffer.
3. The scheduler holds the remaining output as one mutable slice.
   It assigns the next prefix with `split_at_mut` only when the next block
   in bit order has a plan. Every finish job has its own disjoint slice
   for its lifetime. Any available worker can finish a ready block and
   recycle the intermediate. Otherwise it can plan up to four blocks per
   worker ahead, so a late length need not stall all workers. The lock
   protects scheduling only. The data writes and CRC are outside it.
4. The finish writes the destination once. Each 64 KiB tile of expanded
   data is CRC-checked there. Literal blocks take the CRC on scratch and
   copy once. At most four times the worker count of unfinished plans and
   one additional in-flight finish per worker can own buffers. Worker
   scratch persists for this call only. There is no ring, expanded-block
   handover or assembly thread.
5. Failure wakes any sleepers. After joining, accept only an exact walk
   of all stream headers, block boundaries, levels, END markers and
   combined CRCs, consuming all candidates and the whole input. A false
   magic, including a duplicate with a valid CRC, invalidates the attempt.
   The vector wrapper drops all speculative state before using production
   for exact bytes and errors. The benchmark treats any fallback as a
   failed run. Callers of the storage probe discard its destination on
   refusal. This probe is for private, unobservable output memory.

### Capacity and production risk

The owned arm charges a fresh zero-initialised vector of length
`min(24 × compressed bytes, 1 MiB × candidates, 1 GiB)`, truncation
and `shrink_to_fit`. These are upper limits on speculation. A valid stream
can expand past every estimate, which simply refuses direct placement.
The estimate covers many ordinary files with large blocks without
knowing their decoded length. On the target, large zeroed allocations
normally fault in on worker writes. A reusable heap or another allocator
can pay a serial zero fill or shrink copy. The clock includes those costs.

This cap is a research choice. It can reserve more address space than
the shipped initial 4× capacity. A successful screen would still need a
production treatment of allocation pressure, including the constrained
address-space check from #3294. In particular `vec![0; n]` is infallible
in the API and an allocation failure can abort. A production route could
use the same prefix scheduling over fallibly reserved spare capacity and
the verified initialisation argument in `src/whole.rs` with separate
unsafe review. Another route is caller-owned storage with a real capacity
limit. Neither production change is authorised by this comparison.

## Frozen physical development screen

One `bench-pool-contiguous-output-i9` cooperative run, two balanced
batches of eight paired rounds, one warmup per batch, 900 s per batch
and 1,800 s total. Use the registered i9 regime unpinned. At 8, 10 and 20
threads requested, the candidate uses 8, 10 and 10 workers including the
caller. The public API keeps its own shipped policy. The pool has no
concurrent reader or caller dedicated to delivery, so the tenth physical
core can also decode. This is a joint architecture comparison. It does
not isolate the effect of placement from scheduling or worker count.

Use a single release `ab` built with `pooled-division` for both
`mibz2-whole` (the public `decode_parallel`) and
`mibz2-whole-placed`. Before dispatch compare the recipe's source pin
with the reviewed branch pin as specified in the JSON. Use that exact
reviewed pin only. The public control has the #3399 compact representation
and #3366 parallel output assembly. The harness reads the compressed file,
clocks the call to the returned vector, then hashes every output byte.
The registration pins the four compressed files. The `text-x8` fixture
is exactly #3340's concatenation of eight text streams.

* Primary question is Wikidata ×1 at 10 threads on the API span. Report
  every cell, including file-to-verification wall time, process CPU, peak
  RSS and absolute latency. Rates are decoded decimal GB/s from median
  return latency. Do not compare different timers to claim a speedup.
* Use the final evidence receipt's archive SHA-256 and dispatch pin.
  `python3 score.py EXTRACTED_DIRECTORY PIN` verifies finality, recipe,
  checksums, both batches, registered order, regime, arm success,
  expected output hashes, valid spans and budget. Any mismatch invalidates
  the screen. Run `python3 test_score.py` for synthetic checks.
* Pair within each global round. Use `bench/coop_decoder.py`'s geometric
  mean of candidate/control and two-sided 95% Student intervals on
  paired log ratios. Only the focal cell can establish a gain. Lower
  endpoint above one gives **SLOWER**. Otherwise an upper endpoint at or
  above one gives **UNRESOLVED**. Other cells are diagnostics or guards.
* A focal gain gives **REDESIGN** under any of these conditions. Apply
  `bench/primary_tradeoff.py` separately to API and wall, treating both
  text sizes as primary text. Either result outside the delegated
  envelope blocks advancement. Random API point loss above 5% also
  blocks it. For each median RSS increase above 10%, require at least a
  5% focal API point gain and a maximum candidate RSS minus minimum
  reference RSS of at most 64 MiB. Report and weigh CPU costs with the
  results under PERFORMANCE-POLICY §2d.
* Otherwise the result is **ADVANCE** to a production design. No score
  adopts the change or permits a release. Production still needs
  allocation and dispatch controls, full correctness and safety review,
  an independently reviewed adoption comparison and release gates.

### Correction before measurements

The first implementation pin `abecc22e29e296de4aa26cba0f803ec67db5365d`
used all remaining compressed input for each speculative item. #3429
highlighted the production scanner's 64 MiB per-item bound. Even a valid
Huffman table can contain repeated no-op coding steps. The current pin
limits each view starting at the byte that contains the first bit, tests
the unaligned boundary and falls back on refusal. No physical or paired
development data were taken at the earlier pin. The rule, comparison
and budget are unchanged.

Review 6349176289 found that the first per-block budget of 900,000
bytes guaranteed refusal on text. Its eight blocks produce 7,937,675
bytes after RLE1. The bound concerns the inverted bytes before RLE1.
The current pin uses the production assembly's 1 MiB piece as a generic
per-candidate allowance, with the same 24× compressed and 1 GiB absolute
caps. A new one-block regression expands to 970,000 bytes. Both text files
remain hard direct-path guards. The scorer also requires the registered
roles, harness digest and unrestricted target CPU set and quota. The
decision, budget and files are unchanged. No physical or paired timing
data preceded these changes.
