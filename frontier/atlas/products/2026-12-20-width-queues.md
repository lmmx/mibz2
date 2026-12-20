# W1 · Epoch-resolved tickets for a labelled return map

20 December 2026 · `decoder-composition--carried-facts` ·
[constructor, measured costs, input digest and rule](../constructors/2026-12-20-width-queues.md)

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

**Distinct question.** How much of the cost comes from the extra
ticket write and reload rather than constructing the packed high
field itself? The half-open split proof also permits in-place
expansion of a single ticket class. Such a test would have to account
for all displaced storage and retain refusal before unchecked use.
