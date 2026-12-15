claim: decoder-composition--pool-contiguous-output
by: codex
outcome: partial
evidence: [i9 registration](2026-12-15-pool-contiguous-output.md), [untimed parity and VM rows](https://github.com/lmmx/mibz2/tree/16d56d5f9ef74a9acfb202035b7d03352aec13f5/research/composition-probes/pool-contiguous-output/diagnostics), [bounded growth](https://github.com/lmmx/mibz2/blob/bd4e3295c26209bef0ed430969cb11e5ac50bd92/research/composition-probes/pool-contiguous-output/diagnostics/epochs.md)

**The speculative vector in #3430 is blocked for production.** Under a
680 MiB address-space limit, three 80 MiB test outputs returned exactly
through the public decoder. At four threads the reviewed vector worked
for 1 MiB BZh9 streams. The 1 MiB BZh1 and 64 KiB BZh9 concatenations
requested 880 MiB and 1 GiB respectively and aborted. These are separate
from the four registered, unrestricted i9 workloads. All four registered
inputs produced exact bytes directly on the reviewed build.

The [safe Rust follow-up](https://github.com/lmmx/mibz2/blob/5805a5adeb846e8c2e4491e14c98ab56b10e9d9c/src/placed/contiguous.rs)
grows fallibly after joining the workers and retaining every unfinished
plan. All three pressure cases passed directly. A forced refusal at
48 MiB also recovered exactly through the public decoder in each case.
Eleven unit tests, seven whole-file comparisons and the overlong-item
check passed. Growth can still pay serial zero fill, worker restarts
and relocation. It has no measurement authority on the i9.

Four interleaved 4T VM pairs per variant and file were inconclusive.
The fallible variant used less CPU in all four Wikidata pairs and
returned earlier in two. Both variants lost three text API pairs.
Check both text sizes on the i9. A [contiguous writer](https://github.com/lmmx/mibz2/blob/0b946c0cfcf5e5f7db68b121c073868e48a46535/research/composition-probes/pool-contiguous-output/diagnostics/linear.md)
removes page-boundary continuation work from the finish loop.

The [private Python bytes probe](https://github.com/lmmx/mibz2/tree/b7a3cb8899598d4bed6ed27bad4383d6c18fb183/research/composition-probes/pool-contiguous-output/diagnostics/python)
filled a known-size immutable result directly on seven corpora and
passed six tests. PyO3 still zeroes it. No public API or #3432 change.

The only eligible physical comparison remains #3430 at
`a5ae4b37e3a961a3e2a38b159eeaed4508ca7640`, review 6349278860,
registration #3434. The release-0-5-29 lease owned the queue at this
checkpoint. Follow the queue-direct-i9 continuation and the completion
row gates. Preserve release priority and the one-attempt budget.
Verify the final receipt and score using the
[readback command](https://github.com/lmmx/mibz2/blob/16d56d5f9ef74a9acfb202035b7d03352aec13f5/research/composition-probes/pool-contiguous-output/diagnostics/README.md#read-the-one-registered-attempt).
No physical result or adoption decision yet.
