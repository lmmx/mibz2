# Integration follow-up after the 0.9240 diagnostic

The frozen local ratio (14368ee46) asks for integration analysis. The first
reference checked the endpoint partition using dense Ψ and an edit vector
indexed by all n rows. It did **not** locate edits in retained words. That
dense array cannot be the paid bridge. Use one of the two allowed repairs
for the missing coordinates. No new timing, input, classifier or training.

Replay the exact same fixture to check this repair. Starting from each count
row x, repeatedly locate the containing L strip. If there is one, its LF
translation steps back a byte. Stop at the first retained row, or decline
after 4096 steps per hit or 65536 per block. Decline also for 4096 or more
hits. Deduct the prefix of deleted rows for the retained coordinate. Compare
each (row,offset) and the emitted word against the independent dense tour.
For every accepted block charge all binary probes and LF translations, the
affected words copied once per touched row and the dictionary slots needed
if edits are applied after seal, as in src/open/interval_rle.rs. Check the
head guard separately. Failure of any coordinate stops the bridge. Price only
mapped terms, state the remaining break-even condition explicitly. Leave
unpriced terms open, do not infer a paid gain from a partial sum.

## Second and final repair

The LF lift returned 228/233 and exhausted the 65536-hop cap on blocks
22, 116, 315, 344, 409. Its 19,342,196 extra comparisons on the completed
blocks exclude the five refusals (their probe column was only set on success).
The reported hops include all attempts. Keep that result unchanged.

Instead of walking to the start of the word, address its **end** through
the thin queue. If x is retained, patch its own offset zero. Otherwise
find the first thin edge reached going forward. Its final occurrence rank
in the concatenated thin queues is a key into the monotone Band.end array
(src/open.rs wire_fwd_edges_plain). The containing band gives both source
rank and raw word length, so offset = length minus forward distance. No
inverse table of m rows on the paid path. Compare the exact coordinate and
word against the same oracle using maximal consecutive equal-length
translations as an oracle partition (any subdivision gives the same answer).
Count actual rank probes separately from synthetic band probes. Charge a
conservative ceil(log2(actual bands+1)) per such lookup from the cost map.
Same caps, fallback, no timing. Check each successful hit and the head guard.

## Integration check, 24 December — reuse a raw CRC across edits?

A post-seal correction is possible but has little leverage **on the patched
rows alone**. This is algebra and a projection from the existing terminal
receipt. No new census, repair, training or timing. Run
`python3 research/permutation-product-probes/diagonal-settlement/patch_budget.py`
from the repository root. The 1,052 identity checks use Python's bzip2
block header as an independent CRC reference for nonempty results.

**Which bytes count.** In [Program](../../../src/open/out_tail_tour/program.rs),
`capture` obtains final words from `interval_rle::edited_length` and `emit`
checksums their actual concatenation in 32 KiB tiles. The terminal lookup
above offers a different way to acquire edits. [PageSettlement](../../../src/open/out_tail_tour.rs)
instead receives raw words, commits around 8 KiB and carries a seam. The
direct path cannot also claim savings from removing that fused scan.

Consider a single use of each edited row. Take the 233 Open rows of
`terminal.txt` at 0704af72 and the original cost map at 0164e72d.
11,465 touched words account for 1,545,925 patched bytes, 0.7372% of the
209,691,304 Open output bytes. These are *row* counts. The estimate assumes
one traversal per retained row, as in a full-cycle block. It is not a
frequency bound on a repeated or clipped orbit.

For the historical Wikidata ×4 10T direct ledger take main plus worker
stage medians C (CRC) and R (RLE1), wall median W, in ms. Assume uniform
CRC cost over output, entirely parallel work and ten busy cores. Divide
the removed core-ms by 10W. The first scenario removes all CRC work on
that fraction f of bytes. The second also gives away the **entire** RLE1
stage, including work the correction cannot remove. No construction,
dispatch, output credit or other changes enter this optimistic screen.

| Build | W | C | R | fC / (10W) | (fC + R) / (10W) |
|---|---:|---:|---:|---:|---:|
| default | 193.562 | 50.732 | 14.433 | 0.0193% | 0.7650% |
| jcc32 | 191.352 | 50.640 | 14.523 | 0.0195% | 0.7785% |

Even with free RLE1, clearing 1% needs 9.70% / 9.11% of CRC time.
CRC alone needs 38.15% / 37.79%. These estimates use a historical
whole-call denominator, not recycled buffers or a current speed claim.
Nonuniform costs and critical-path effects can change them.

### One unchanged span suffices for an exact correction

Use only a certified, fully consumed word with ordered, row-specific
count edits. The four-step rule and its cut guard above must already
have accounted for preceding words. For example the raw word
`02 tail` keeps the 02 on plain entry, but replaces it with AA or BB
after four A or B literals respectively. An incoming partial run may
complete inside the word. The supplier must retain the next count event
even when the count lies in the following word. An unfinished quartet
at the endpoint still fails before success. On failed isolation,
uncertain entry, clipping or capacity refusal keep the ordinary route.
A CRC match does not certify these preconditions.

Let Z be the zero-seeded uncomplemented bzip2 remainder and T(k) multiply
by x^(8k) modulo the IEEE polynomial. T has an inverse since the constant
term is one. For the same dictionary code write its raw word as A U B,
its edited form as A' U B', choosing U as the longest unchanged interval
between, before or after edits. U may be empty. From its cached Z(A U B),

    H = Z(A U B) xor T(|U| + |B|) Z(A) xor Z(B)
      = T(|B|) Z(U)
    Z(A' U B') = T(|U| + |B'|) Z(A') xor T(|B'| - |B|) H xor Z(B').

This follows twice from Z(XY) = T(|Y|) Z(X) xor Z(Y). The middle shift
can be negative when counts vanish. The test includes this case and all
256 count values. Spell the flanks with each checked count k replaced by
k copies of its recorded letter and copy U exactly once. To append, shift
the incoming CRC by the edited word length and xor the edited Z. Use
all-ones initial state, final complement and the usual block and stream
comparisons. Only the raw Z is code-keyed. An edited Z also depends on
the edit list and the cut.

**Costs left even with that cache.** Building Z reads every selected raw
code once. A dense u32 cache requires 4 bytes per code plus validity or
eager initialisation. A direct correction reads the cached residue and
ordered events, folds both old and new flanks (total length
|raw| + |edited| − 2|U|), and pays three shifts for the correction plus
the append shift. A power table would add construction or static storage
and reads for those shifts. Splitting a tile also incurs gap handling.
The final destination still needs every byte. The
[code-keyed census](../../composition-probes/code-keyed-rle1-crc-census/INVESTIGATION.md)
already found costly short gaps. The
[interior and tail screens](../../../docs/journal/2026-12-20-astra-codesign.md)
charged marker dispatch and extra folds. None becomes free here.

**Decision.** Skip a native implementation for patched words alone.
This leaves ordinary repeated, unedited LONG visits outside the estimate.
Any larger opportunity must avoid their short-gap cost too, or remove
work upstream such as the terminal searches. The existing LF cap STOP
and paid constructor question stand.
