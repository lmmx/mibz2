# Borrowed masks for the OSF tour

Base b3770017298f3418def43242cd04c4d6223c5206, decoder-composition--borrowed-mask-tour.
VM exploration only. Budget through 2026-12-16 12:45 UTC, at most 32 distinct
designs and 2500 full decodes including warmups. No queue, production or safety
changes. Preserve exact bytes, errors, refusal and fallback. Any divergence
voids that candidate. Use pinned 1.99.1 and bench/wikidata.json, train on
windows 0–5, reserve 6–11 for a frozen comparison. Stock is the same source,
flags, input, route and output contract with no patch. Report whole CPU, wall
and high water RSS including preparation, placement, verification by decoder
and CRC. Validate separately against independent decompression and malformed
controls. No inference about workstation speed.

## 1. Before data

The previous packed32-limit-l2-overlay-open M3 got a safe branchless loop
but missed the memory gate. OSF now pays the page storage, and a reusable
constructor may have left initialized slack. Measure stock paid phase 1
including anchor retirement on train. Grant free phase 1 as an optimistic
ceiling only. If it exceeds 6% of single-thread time, try a const-width
masked quantum with borrowed padding. Also price a fully paid allocated
control if fewer than 90% of visits qualify. No change to phase 2.
Preserve the real cycle proof and stock fallback, including multi-cycle
inputs. Pursue distinct rescues if the dominant exposed cost has a concrete
removal. Shortlist at >=2% median whole CPU saving on three alternating
train pairs, or >=15% phase saving for a further composition. Use 5% whole
as the threshold for a substantial lead. A timing-instrumented build only
prices phases. Compare uninstrumented binaries separately.

Train serial stock_diag, one copy with byte check, data/oracle.{txt,log}:
13,166,114 visits across 118 tours. Phase 1 took 19.65 of 283.47 thread ms
(6.93%, including byte check and logging in denominator), spelling 40.63 ms.
Only 6,970,466 visits qualify for borrowing (52.94%). Proceed to borrow and
grow per rule. Borrow and grow dispatch the same const-width leaf once per
quantum. Grow charges exact reserve and zeroing once per high-water mark.

Mask screen (grid.py mask stock borrow grow stock_diag borrow_diag grow_diag).
Both miss. Train ratios 1.077 and 1.209, phase 1 totals 36.30/33.84/38.87 ms
(stock/borrow/grow). Large VM variation, even within stock. No speed inference.
objdump of grow's quantum::<17> has one backedge, no loop range branch.
Increasing retained padding is not justified. The remaining 78.4 ms per two
copies of spelling suggests removing interpretation from the transfer.

## 2. Addressable spelling, before data

Use the 32-byte overlapping write from rle-certified-packed-direct-out
V3B and the cycle-tape emitter interaction result, but without a fixed 32
bytes per code, a dedicated slab or a dual dictionary. Treat the u16 on the
already paid tape as a scaled address. Cost oracle on stock train: count exact
visits of each length and size a no-sharing variable-slot representation from
every band. Require >=90% of visits <=32 B and >=85% of blocks fitting
the spare forward code domain at 16-byte granularity before implementing.
Ceiling is the observed phase 2 (over 15% CPU), not a saved-time claim.
Compare paid variants at 16 and 8 bytes per address unit with a single
32-byte fast transfer, stock otherwise. The 8-byte form can force a
fallback on oversized dictionaries, which counts. Same train thresholds
as stage 1. No competing slot8 hot tier, word classification masks, RLE
edits or page settlement. Keep the stock order and evacuation.
