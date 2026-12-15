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
