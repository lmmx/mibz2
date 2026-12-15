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

The price build reports 95.37% <=32 B, with 118/118 and 116/118
fitting 16- and 8-byte units, max 86,592 and 75,280 bytes. Proceed.

Screen units (grid.py units stock unit16 unit8 stock_diag unit16_diag unit8_diag):
unit16 1.034, unit8 0.947. Phase ratios 0.864 and 0.820, with unrelated
phase 1 also at 0.881 and 0.817. The apparent lead earns diagnosis only.
Stock varies by 1.87x. Scope future screens to local alternation within
windows, equal order, same fold, median paired log-ratio over windows and
rounds. Advance at >=2% whole CPU in train or >=15% phase for a further
distinct composition. Price Ir, branch instructions and simulated misses
on w00 with Callgrind 3.24 (one serial decode including verification).
No inference to hardware counters. Stock versus unit8 and unit16.

Local paired diagnostic (pairs.py local unit8 unit16) reversed the ranking:
unit8 1.027 (11/24), unit16 0.946 (14/24). No reliable win yet. w00 Ir
+3.55% on unit8 despite 5.7% fewer simulated conditional misses, 265320
indirect branches versus 245945. All 5 original arms match all 840 guard
outcomes including full bytes and errors (see guards.txt).

## 3. Before optimizing the cost exposed by the scaled addresses

Test 16-byte units with a fixed, bounded record arena and overlapping writes
in construction. Use a single hot output loop and 32-byte chunks in place
of general long copies. Keep 32 readable/writable bytes of slack. Contrast
against a 16-byte hot loop on the same layout. Measure w00 instructions,
train signed paired CPU on six windows, 6 rounds, same cutoffs. Byte gate
on full train. No held selection. The construction cannot clobber the
header on a refused attempt. The variable record and the existing flat
bump tape are disjoint. Demand at least 1% fewer total instructions or 2%
whole CPU before spending further on this layout.

Stop both accelerated arms. fast16 1.046 (13/36), fast32 1.037 (15/36)
in fast.tsv. Indirect branches fall from 245945 to about 84k, but total
instructions rise to 328.4M and 329.2M against 295.5M. Guards identical.
No mask or scaled-string design advances. No inference from isolated time.
