# Ordered settlement at a chase cut

**Keep A1.** The proved transfer can settle independent segments. On
the primary local comparison the new consumer took **1.4194×** as long
as the existing one. The registered transport to the i9-10900K
Wikidata ×4 full-decode wall gives **111.043 ms** against **94.494 ms**
with a gate of **91.659 ms**. Only the parent wall is an i9 measurement.
The search uses this law with its paid price. No production change,
candidate admission or physical recipe follows.

## What has to cross a cut

A complete segment is a function from an incoming phase to a pair of
emitted bytes and an exit phase. A phase is idle, or a byte with one,
two or three matching literals, or four literals awaiting their count.
There are 1,025 reachable phases. Idle discards the stale last byte.
Lengths and CRC contributions follow from the emitted bytes. A physical
summary can represent this function without a table of all its values.

* [Settlement.lean](../decoder-algebra/Settlement.lean) derives the
  action from the actual specification's `settle` and `finish`.
  Composition is associative and ordered. Feed the exit into the next
  action and append bytes in that order. An unfinished quartet only
  raises an error at the end of the block. Given uncomplemented CRC
  register `r` and decoded suffix `t`, advance `r` through `length t`
  zero bytes and XOR the result with `CRC(0, t)`. Complement once.
* [Separation.lean](../decoder-algebra/Separation.lean) proves that
  **no coarser relation** on the actions suffices for all byte contexts,
  observing only checked block bytes and CRC or an error. Four prefix
  bytes reach any phase. At most three suffix bytes expose the exit,
  using the unfinished-count error or a count of one. Choose a correct
  expected CRC for a successful continuation. The proof allows the
  decoder's entire byte language, including noncanonical encodings.
  It places no lower bound on the size of a representation.
* The ten-byte words `0000000001` and `0000100000` (digits denote
  byte values) both produce nine zeros and idle from fresh state.
  They separate when entered awaiting the count of byte 1. Even the
  fresh output, CRC, length and exit together lose information.
  Prepending bytes 1, 2, 3 to both makes their **complete** transfers
  equal on every phase. Clipping both to eight bytes separates them.
  If every clipping point can be requested later, the entire encoded
  input is observable. Resolve the budget first or retain a replay path.
* [Synchronize.lean](../decoder-algebra/Synchronize.lean) gives a
  compact implementation. Find adjacent changes `x ≠ y` and `y ≠ z`.
  After `y` the phase is idle or one `y`, so processing `z` is identical
  to a fresh start. Keep everything through `y` for ordered replay.
  Settle the rest immediately, retaining output, exit, decoded length
  and the CRC contribution from zero. With no such triple, defer the
  entire segment. There is no bounded lookahead assumption.
* [Lanes.lean](../decoder-algebra/Lanes.lean) proves arbitrary cuts,
  the partial initial word, the pre-RLE1 budget and follower order.
  The law assumes the observed link count reaches the recorded next
  anchor and that the complete count matches the prescribed tour.
  The experimental kernel checks these obligations for a single cycle
  consuming the exact block. The [whole decoder](../decoder-algebra/Program.lean)
  keeps the missed-orbit fallback and leaves non-Open blocks alone.

## Price on the real graph

Source [A1](https://github.com/lmmx/mibz2/tree/b607368cb83d9449b9428da01ed86b6e6b2c4481)
uses `par-fused,worker-kernel-stack,split-flatq,retained-ranks`.
Its [i9 evidence](../rank-gap-streams/results/rust-1.99.1/i9.json) records
the registration pin `2f939084a13dd0a2a54f767e7465065bff2cfdbf`.
The [journal](../../../docs/journal/2026-12-20-decoder-algebra.md)
freezes each forecast, budget and exact kernel before scoring.

[build.sh](build.sh) works inside a private archive of A1. A capture call
copies the wired graph, root and exact spelling dictionary into memory
before the parent's consumer. No saved graph, cut lengths, placement map
or disk index. The [price census](../../cost-map/results/block-costs.tsv)
selects the same Open IDs and checks counts. The parent itself admits
all 233 through retained ranks. The other 198 blocks retain the same
full-decode intercept, including any speculative split work.

[kernel.rs](kernel.rs) restores the same graph into the same warm work
buffers before each consumer call. The existing A1 `try_walk_settle` is
the control. Both arms start with a full output allocation, mark 96
anchors and follow 32-link quanta, with 12 lanes on the 232 blocks
with 17/18-bit links and 8 on the other block. The trial spells each
stack batch via A1's safe page speller without persisting a code tour.
It settles a segment as soon as it hits an anchor and joins summaries
only after reconstructing the follower cycle. Scalar prefix replay,
dirty tails, CRC shifts, placement, buffer growth and safety checks
are charged. Preparation, graph refresh, one-time shift basis and
independent validation are outside timing. The shift basis is 4 KiB.

All 233 match an independent stable Psi walk, RLE1 and header CRC for
both builds and the storage profile. Each sweep visits 26,567,581 rows,
spells 209,697,662 bytes and places 209,691,304 output bytes. Across the
22,368 summaries only 47,566 bytes require ordered prefix replay.
26 segments defer completely. Dirty tails expand into 48,158,177 bytes
of additional storage traffic. The 53,135,162 bytes of persistent
code writes and the corresponding reads disappear. Scratch writes
and final output placement remain.

| Local x1 consumer | Parent ns/visit | Lanes ns/visit | Median paired ratio | Wins | Prior ms | Mapped ms |
|---|---:|---:|---:|---:|---:|---:|
| [F2 wide](wide.tsv), primary | 4.516 | 6.357 | 1.419404 | 0/11 | 102.343 | 111.043 |
| [F1 eight](eight.tsv), diagnostic | 4.740 | 6.250 | 1.315716 | 0/11 | 100.685 | 106.951 |
| [F3 pooled wide](pooled.tsv), instrumented | 4.656 | 6.094 | 1.299864 | 0/11 | 106.331 | 106.326 |

The ratio is the median of the eleven individual candidate/control
pairs. The two timing columns are independent medians. Each arm has
two warmups, the first arm alternates and the block start rotates by
37. Keep all samples, including the 2.127× pooled pair. Fixed eight
uses its own matched control with wide dispatch disabled. F3 charges
internal clocks. Only F2 supplies the extraction price.

The [extractor](../decoder-algebra/search.py) changes the planner's
chase and spell/settle shares together (147.745 and 231.658 CPU ms ×4).
For F2 this adds 159.123 CPU ms. The wall delta uses 0.104 ms per CPU
ms. [plan.py](../../cost-map/plan.py) attenuates multi-stage savings
by 0.1641. It assigns **zero** overlap credit to regressions. Charge
the consumer ratio once. Adding a separate join price would charge it
twice. The shares are a proxy because the A1 readback gives an aggregate
wall. Neither the local ratio nor the forecast is a new i9 result.

F3 reduces scratch high water from 9,266,520 to 3,042,944 bytes per
worker by storing slices per physical lane. Median summary and join
intervals are 27.114 and 17.496 ms per local sweep. Subtracting the
entire join in each pair leaves a median ratio of 1.1651. Subtracting
both intervals leaves 0.9525, or 92.927 ms including overlap. This
arithmetic is diagnostic only. Even this schedule needs a better way
to chase, spell and place bytes before a faster join could pay. A
3% full-decode gain needs a consumer ratio of 0.9141. Reaching
83.88 ms at this boundary alone would require 0.6782.

## Independent B4 check

The [sibling proof](https://github.com/lmmx/mibz2/blob/998e47f1e3842c5e3c43060e8ab4f9e17e8f0466/research/lean-bwt/LeanBwt/Observability/InductionWiring.lean)
is sound for a well-formed exchange with common width, in-range start,
offset, successors and return words. Coalescing preserves the band
relation. A writer still owes coverage and correct order.
`funcView_isCoarsest` uses the direct observer that asks for the
successor and word. Minimality does not carry over to text alone.
[TapeAudit.lean](../decoder-algebra/TapeAudit.lean) exhibits identity
and swap with the same constant readout. It extends the one-step
active-byte bound through elimination and shows a real two-step
exchange where dropping an overwritten word changes readout.

[audit.rs](audit.rs) independently replays the two orders with vector
splices. It assigns a fresh ID to each put, records every subsequent
use and separately marks surviving references. The production model
matches eight census fields per Open block, including puts, put bytes,
steps, initial and final nodes. All widths satisfy A1's one-step
certificate. There are no self-closes. Short pieces around the primary
are classified differently by the survey but affect zero blocks here.

| [x1 payload bytes](tape.tsv) | Original survey | A1 empty-operand forwarding |
|---|---:|---:|
| Puts | 35,940,635 | 32,908,218 |
| Consumed by later puts only | 24,696,172 | 21,812,236 |
| Consumed and sealed | 0 | 274,507 |
| Sealed only | 11,244,463 | 10,821,475 |
| Neither | 0 | 0 |

**68.71% absent at seal** reproduces on the survey. A1 forwards
empty operands and avoids 573,838 of those puts. On A1, 66.28% of
put bytes are absent at seal. The equal 11,244,463-byte sum over
active words also includes reused references and atoms. The census
counts logical payload, excluding overstores and headers.

Every absent put feeds a later concatenation. Deleting such stores
in place would break induction. A one-step online exception can hold
a fresh pair of sources until the next comparison and emit three
operands directly if the new word is used and retired immediately.
The greedy disjoint count is 1,626 pairs and **80,529 bytes** (0.245%
of A1 put payload) before the deferral cost. The decision uses only
the current operands, widths and one pending ID. The trace verifies
each selected put has unique next-step use and no final reference.
A concatenation DAG instead requires visiting its nodes to unravel
the surviving words. Other online representations remain possible.
There is no support for scaling the 237.13 CPU ms induction and wiring
span by the absence percentage.

### How much can be bypassed online?

A later use need not force an extra traversal. The [bounded
representation](flat_pairs.rs) uses the unused length-zero tags of
A1's 32-bit handle. Zero stays empty. A nonzero offset with length
zero indexes an 8-byte entry containing two ordinary flat references.
The entry never points to another pair.

1. Forward on an empty operand. Defer two nonempty flat operands if
   their combined length reaches the threshold. No liveness query.
2. For any other join, copy the two to four flat slices in order.
   Reuse of a pair through forwarding is safe because its slices stay
   immutable through elimination.
3. On A1's existing `assign_bottom` visit, resolve a surviving pair to
   a flat word. Cache the handle in its entry and rewrite each live
   reference. That pays the payload once even when several names share
   it. The ordinary seal and wiring then see only flat handles.

[FlatPairs.lean](../decoder-algebra/FlatPairs.lean) proves the update
against `WordIET.step` and the entire replay against `elimToWidth`.
Emitted and deferred bytes add up to A1's eager payload. Adding back
empty-operand forwarding recovers the sibling's `elimPutBytes`.
`seal_view` proves `SameFuncView` and charges the distinct referenced
pairs, assuming handle lookup gives the current words. The checker
compares the bytes after every step with the eager tape. It also checks
every final destination and return word against the original LF, on
all 26,567,581 retained rows. These oracle reads take place only in
validation. No word history enters the policy.

| [Minimum length](pairs.tsv) | Payload writes avoided after seal | Pair and node traffic added | Net logical traffic saved | Peak pair table |
|---:|---:|---:|---:|---:|
| 2 | 8,447,605 | 19,884,636 | −2,989,426 | 44,760 |
| 9 | 7,879,485 | 9,720,772 | 6,038,198 | 18,072 |
| 17 | 6,597,680 | 7,532,044 | 5,663,316 | 11,360 |
| 33 | 6,405,384 | 5,918,500 | 6,892,268 | 7,192 |
| 65 | 5,258,887 | 4,595,068 | 5,922,706 | 3,040 |

All figures are bytes per copy except peak used bytes per block. Each
avoided materialization saves one logical read and one write. Add 8
bytes per descriptor read or write, including cache updates, 4 bytes
to check every surviving node and 4 bytes per rewritten node handle.
The 8 bytes of escape prefixes are unchanged. Spare vector capacity,
inline overstores, cache misses, branches and alignment have no price
in this census. The policy also requires scratch for the table.

Unconditional deferral bypasses **38.73% of A1's absent payload**.
Length 33 gives the best net traffic of the five policies. It avoids
83,704 puts after paying for 38,730 surviving pairs. This is a partial
positive answer to the traversal question. It supplies no time credit.
Reversing the 3% gate against the 94.494 ms parent would require
27.258 CPU ms ×4, or 2.553 ns per elimination step net of seal and
all other costs. The planner counts both within induction, so the
multi-stage overlap term is zero here. Its step price does not
separate out the cost of a put. The [tests](../decoder-algebra/test_search.py)
check the conservation identities, traffic arithmetic and gate.

## Reproduce

From the repository root, on the matched Rust 1.99.1 toolchain and
a machine with the A1 feature checks satisfied, run the following.
Validation can take a few minutes. These commands do no timing.

```sh
set -euo pipefail
p=research/composition-probes/ordered-lane-settlement
w=target/lane
pin=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
mkdir -p "$w"
git cat-file -e "$pin^{commit}" 2>/dev/null || git fetch --no-tags origin "$pin"
git archive "$pin" windows/wikidata-20261019 | tar -x -C "$w"
python3 bench/cells-gap/corpus.py bench/wikidata.json "$w/windows/wikidata-20261019" "$w/wikidata.bz2"
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $w/wikidata.bz2" | sha256sum -c -
"$p/build.sh"
"$w/audit" "$w/wikidata.bz2" | diff -u "$p/tape.tsv" -
"$w/audit" "$w/wikidata.bz2" --pairs | diff -u "$p/pairs.tsv" -
"$w/wide" "$w/wikidata.bz2"
"$w/eight" "$w/wikidata.bz2"
"$w/wide" "$w/wikidata.bz2" --pool
```

To reproduce original binaries, use a separate checkout of the exact
source in [measurement.json](measurement.json) for F1/F2 and
[profile.json](profile.json) for F3. The latter refactors segment
storage to support the diagnostic. Its unpooled form reserves 2,344
additional bytes for slice and profiling metadata. Paths and toolchains can change
binary hashes. The scored invocations used `taskset -c 2` with
`--time` on wide then eight at F2/F1, and `--profile` on wide at F3.
Keep new observations separate. To recompute the existing prices
and prove the rules without rerunning any experiments, follow the
[search instructions](../decoder-algebra/README.md).
