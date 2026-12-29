# Repair 2. Acquire rank state only for a queued block

Final structural repair under PLAN.md. Registered after the owned x1, text and
secondary cells, while distinct is in progress. No reinterpretation of the
owned verdict. Its primary gains clear the 3% line. Several secondary medians
miss, even where no rank queues are built, with intervals spanning one. The
onebyte allocation penalty is gone but unnecessary work remains on all blocks.

**Change to test.** Fold rank admission into SeqRouted's existing symbol route.
On the stock route, use the saved route bit rather than calling the route setter
again. Keep the reader's allocation and the original fallback. Remove the three
256-entry tables and queue descriptors from inline Runs storage. Keep a lazy
box initialized on the first access by the producer after its bitmap check.
No source changes inside the unsafe producer. Do not compute the Program-only
metadata prefix for this non-Program constructor. The scratch reduction must
exceed 3,000 bytes and the common fallback must not acquire rank storage.
The previous audit predicts zero acquisitions on every guard except the
one late refusal in text. The price is an allocation on the first attempt
and pointer indirection on hits. No corpus parameters or changed thresholds.

**Experiment.** Independent processes for pinned master vs this binary, same
64 KiB reader, toolchain, affinity, two layouts and ABBA/BAAB grouping as
OWNED.md. Increase power for noisy, inexpensive guards before seeing data.
32 groups per Wikidata x1 cell, 8 distinct, 128 per guard cell. Fixed sample,
no sequential selection, no removal of outliers. Keep the same median and
interval rules as OWNED.md, including peak memory. Validate with identical
malformed-input and success transcripts, plus crate tests, before timing.
The grouping order below pairs layouts within each group. Report VM steal,
but do not adjust the wall by it. No production switch, CI request or i9
decision from a partial comparison.
