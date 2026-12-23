# Two ways of carrying information across the split worker

One bounded comparison on the same split-worker control. The two
diagnostics use different intermediate data and have independent
verdicts. Both include online construction. No catalogue import.

## W1 width queues

**Epoch-resolved tickets for a labelled return map**

20 December 2026 · `decoder-composition--carried-facts` ·
[constructor, measured costs, input digest and rule](../constructors/2026-12-20-carried-facts.md#w1-width-queues)

**Target.** Same labelled permutation of retained rows, including
the marked row and every cycle, as the FlatQ16 worker at
`6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`. The first pass
queues global retained ranks modulo 65,536, grouped stably by byte.
The saved cursor for a byte at epoch k counts its slots below
k × 65,536. At seal, split the source slice at each distinct
interior cursor, advancing the destination by the same length.
An end at a cursor uses the preceding epoch. Cross every coincident
cursor before starting another piece there.

**Representation.** Each 16-byte ticket gives queue slot, destination,
shifted code OR epoch high bits, and length. Queues for widths 1–3,
4–7 and ≥8 drive separate fills. Each low half is widened, ORed with
the high field and written to its unique destination. Repeated writes
inside one piece agree. Reordering the tickets changes neither word
codes nor successors. The entire dictionary and primary are unchanged.
The [witness](../../../research/composition-probes/carried-facts/trials/width.rs)
is online. There is no discovery pass or offline product.

**Scope.** [TicketWire](../../../research/lean-bwt/LeanBwt/TicketWire.lean)
at `5eef86656cb189afb91dcc378557885a042a9e07` proves the split,
cursor, fill and field facts under the incoming stable partition and
packing bounds. The first untimed version excluded a 65,112-row block
unnecessarily. The final test includes that one-epoch case. Frozen
comparison `4e26cfdd05689be9906d0f6d294d4fdda47e9702`, local
results `7a5a3e8e61c335c6d64d3b14e93b33e294c5fa12`. Both
layouts exact on all 233 structures and 431 workers. The measured
consumer includes the live ticket drain. No isolated prebuilt time
or new product price. See the linked receipt for the physical verdict.

**STOP.** Removing all modeled issue and reload work still misses
the registered default gate. A distinct question is whether removing
both ticket traffic and large-loop exits changes the unexplained
transfer loss. The half-open split theorem gives the edge semantics.
It does not establish that an in-place implementation is safe. Any
replacement must account for displaced storage, validate overwrite
order and refuse before unchecked use.

## R1 interior certificates

**Exact grants to omit interior quartet comparisons**

20 December 2026 · `decoder-composition--carried-facts` ·
[constructor, measured costs, input digest and rule](../constructors/2026-12-20-carried-facts.md#r1-interior-certificates)

**Target.** An annotation of the existing labelled return map on
the #3780 worker, `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`.
No change to retained rows, cycles, anchor order, dictionary or word
bytes. At seal certify each LONG word with no all-equal four-byte
window. Each visit grants a whole aligned group only if its equality
bits lie inside a certified extent with guards on both sides. Use
coordinates relative to the currently unsettled output, retain marks
on deferral and reset them on commitment. Every vector still enters
the CRC fold. No offline discovery, saved input or persistent metadata.

**Witness.** The [reference proof](../../../research/lean-bwt/LeanBwt/CertifiedInterior.lean)
shows that masking certified equalities preserves every test for
three consecutive equalities, including the two cross-vector cases.
[Implementation](../../../research/composition-probes/carried-facts/trials/interior.rs)
and [comparison](../../../research/composition-probes/carried-facts/results/R1-kernel.tsv).
Freeze `4e26cfdd05689be9906d0f6d294d4fdda47e9702`. First results
`2b8ded33de27bda6c1ce9976bf482b172e8a9d6a`. Per-word ordinary
windows, bytes surrounding each grant, all 233 structures and all
431 outputs and CRCs agreed. Of 1,658,882 ideal groups, 1,334,246
were aligned. Only 1,222,365 reached the actual filter before exit.
Read the constructor receipt for the later untimed scope correction
and check. No independent prebuilt consumer timing.

**STOP.** Both kernel and both held worker comparisons lost. Even if
the marker array were supplied, the training-only change to the CRC
loop cost time in both layouts. A different attempt would need to
remove dispatch for a span of vectors and show when that span is
known without a per-visit mask. No catalogue addition.
