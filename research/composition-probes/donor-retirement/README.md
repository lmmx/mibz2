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
