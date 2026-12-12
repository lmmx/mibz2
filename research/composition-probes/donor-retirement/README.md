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
