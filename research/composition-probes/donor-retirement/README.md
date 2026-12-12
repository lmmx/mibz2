# Exact last-use tests from active multiplicity

decoder-composition--donor-retirement. Complement to the worker deadline
analysis and [the active-stack result](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1418-inverse-width.md).
Unlike the proposed AW threshold projection, keep every original copy.
Can we recover last-use times from the active width alone, with a bounded
private store? Freeze before measuring. One hour local, no workstation
run. Trusted full-period pinned Wikidata ×1, 431 blocks. Use the
first-use writer at e7a000538220a5ec56dc71e69ffb102b7f63d21b and
repo library at 130d6b45e. No speed or production claim.

Align 64-byte lines from offset zero per block. Process writes backwards
in pieces ending at either source or destination line boundaries. For
width w and length n, credit destination n(w−1), debit donor nw.
Close the destination line once filled. A closed line is reusable when
its outstanding count vanishes. Require agreement at **every piece**
against independent future read counts, no underflow, empty at end,
valid ordered bytes, exact reference and CRC. Track peak simultaneous
lines including the open writer, update counts, and total lifetime
weighted by written bytes. Compare to retaining all written lines until
block end. Report byte-point peaks separately. If every block fits 256
KiB of live payload plus a dense 4-byte counter per original line,
consider a private line pool. Otherwise reject this specific L2 fit.
Even a fit omits indirection, acquisition, stack and delivery. No release
of public bytes or of the raw answer implied. No inference for edited
copy graphs, short cycles or altered schedule.

## 64-byte census and next test

All 209,706,557 pre-expansion bytes agreed with the independently
reconstructed marked output, 431 blocks. The 5,413,900 copies and
15,148,121 first letters gave 26,419,211 pieces. 11,271,090 source
debits and 7,586,901 nonzero destination credits. The peak donor-only
payload fit (3,980 lines on zero-based block 270). **The registered
fit failed.** Even omitting the slot map, payload plus dense counters
reached 310,972 bytes. Four blocks exceeded 256 KiB. After each piece
weighting the live line count by that piece's length, lifetime was
322,848,381,938 vs 1,474,633,147,133 line-bytes (21.89% of retaining
all). This is a logical storage integral. Peak individual positions
with future users at piece boundaries was only 117,598 over all blocks.

Changed hypothesis before data. Dense counters and line fragmentation
cost different things. Test 16, 32 and 64 byte slots with an actual
dense uint16 slot ID per input tile and a uint32 debt per **physical
slot**. Reuse the debt field as a free-list link. Round each of the
payload, count and directory arrays separately to 64B. Check all
bytes and retirements again. Keep the first verdict. Look for a fixed
width fitting all blocks within 256 KiB and ≤1.5× the original 18,857,991
updates. Also report the best-by-block envelope, no credit for a
selector. If none fits, report that failure. This test covers only
donor storage. The original answer and other working sets remain out.

## Compact test

| Tile bytes | Peak indexed bytes | Blocks over 256 KiB | Counter updates | Lifetime ratio |
|---|---:|---:|---:|---:|
| 16 | 282,112 | 12 | 39,721,026 | .14300 |
| 32 | 244,928 | 0 | 25,950,608 | .17060 |
| 64 | 298,816 | 2 | 18,857,991 | .21893 |

**32 passes this storage and update screen.** The peak is also the
best-by-block envelope. In block 270, 5,239 slots. As a check against
vector capacity growth, a second build uses one fixed aligned object,
5,240 slots, counters, directory and free-list head, 244,992 bytes
by sizeof. It reproduced every row of slots32.tsv under UBSan. This
is an observed capacity on this pin, not a theorem about bzip2.
17,152 bytes remain before 256 KiB. Nothing establishes cache residency.

### Why a source debit knows the future

A position x in the primary-only history has multiplicity M(x) from
the active stack. The width theorem gives

    M(x) − 1 = sum of M(y) over direct copies y from x.

All terms are positive. At birth initialise this debt. At each direct
use subtract the newborn's own multiplicity from the donor. Exactly
zero means exactly no direct uses left. The descendant debt has moved
to the new position. Sum over an aligned tile to retire all its
positions at once. A copy in one active context has constant width.
Split at tile boundaries and multiply once per part. Pay the debit
before adding the credit, never recycle a still-open writer, and check
both endpoints even when they share a tile. By induction total debt
equals the sum of weights of fresh letters so far minus positions
already written. Total fresh mass equals block length on this full lap,
so a 32-bit counter suffices. This argument needs the unedited graph.

The recorder adds one observation to III's charge hook. Inputs to the
allocator are just that record and the fresh letter, processed in birth
order. A separate checker sees the future and counts direct uses, compares
the nonzero status after every piece for each touched tile and position,
and verifies the reconstructed raw output against export.rs. The writer,
reference, full output and offline log are **outside** this physical
object. The lifetime ratio samples immediately after each piece, including
the still-open tile. Peak counts include simultaneous source and target
before release. The count of updates omits free-list operations and
address resolution. Shortening a donor lifetime never grants permission
to drop the only copy needed for final delivery.

### Repeat

From a full checkout, fetch the mathematical pin if needed. Build only
on trusted inputs with assertions enabled. No i9 queue use.

```sh
git fetch origin e7a000538220a5ec56dc71e69ffb102b7f63d21b
P=research/composition-probes/donor-retirement
bash "$P/inputs.sh"
bash "$P/run.sh" > target/dense.tsv
cmp target/dense.tsv "$P/lines.tsv"
for w in 16 32 64; do
  bash "$P/run.sh" -DCOMPACT -DTILE=$w > target/compact.tsv
  cmp target/compact.tsv "$P/slots$w.tsv"
done
bash "$P/run.sh" -DCOMPACT -DTILE=32 -DFIXED32 -fsanitize=undefined -fno-sanitize-recover=all > target/fixed.tsv
cmp target/fixed.tsv "$P/slots32.tsv"
python3 "$P/report.py"
```
