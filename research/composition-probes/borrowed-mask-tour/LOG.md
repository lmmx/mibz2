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

## 4. Compact admission and folded construction, before data

The narrower tour has hit its stop. Change the point of composition.
See the 27 November mtf-fold-batch-measure STOP (#1234), the still blocked
streaming-admission protocol, preserved 16f37aa2 and the 7 December
mtf-rle2-handoff-split oracle. Old OFF→ON saved 3.38% worker CPU but paid
an entire failed first pass on text and staged runs. The earlier
streaming cutoff checks state during a fold. Do not reopen that verdict or
exercise that claim. Instead ask whether *before* the fold the compact
handover's own length and sampled runs can cheaply exclude wasted work,
and whether the batch can feed the current OSF pass without a record table.
New disposable overlay only. No edit of unsafe kernels or production sources.

Use a prefilter on compact length 1/24..1/4 of the bound (prior full block
range from runs/fold.rs), skipping sparse-256. A prefilter miss always uses
stock. Every positive still pays the exact fold admission and late fallback.
Census via stock scanner on train and the six ab gen scale 8 guards. Require
at least 90% of Open train blocks selected and <=10% of text and runs blocks
selected to use that gate. Otherwise price sampled literal density as the next
test. Compare eligible fold with stock and unguarded fold under current OSF
using actual compact handover. No held data until selection is frozen.
Decision at >=2% worker or whole CPU reduction or >=2% total instruction
saving for a second composition, with the same malformed guard and no
competing direct entropy decode, queue layout or zero-fill edits.

The length-only guard fails: 118/118 large training blocks selected,
1/30 text and 1/1 runs selected. Those runs are 72.83% literals and 5
large training blocks exceed 70%. Fitted second screen: require <=70%
literal symbols in 16 evenly spaced contiguous 128-byte windows. Test the
same coverage criterion. No decoder decisions are certified by the sample.

Sample qualifies, 109/118, 1/30 and 0/1 respectively. Compare stock,
fold (ungated), foldgate and foldslot. The latter reuses the existing
constructor's Slot8 and thick routine for complete runs, following the
preserved F8 sink but without the old record-based streaming cutoff. Test
the same gates. No raw-pointer changes, no paid slot claimed for RLE1.

folds.tsv: old fold 0.954 (19/36), gate 1.002 (18/36), gated
Slot8 0.966 (19/36). w00 overhead +4.06%, +4.15%, +1.88% Ir.
The new selector reduces paid text refusals from 30 to 1 in bz_w2, runs
from 1 to 0, qualifying for further work. No conclusion on speed from
a bare majority. Raw and gated use the same existing safe sink.

## 5. Recover the mark once, before data

The marked thin row is unique. Most of the paid batches used the checking
loop in foldslot. The F8 prototype accumulates a sum in the unsafe producer
to skip those checks. Instead retain the start (m,pos) of a register batch.
The existing thick routine still handles the marked strip, including any
split. At batch exit the two monotone endpoints identify whether the mark
was crossed. Only then replay that batch's widths to recover a thin mark.
At most 512 words revisited. This removes per-run tests without touching
the unsafe producer. Test this alone and with the earlier borrowed mask
(2x2 with foldslot and masked foldslot). If no arm saves >=2% on train
or >=2% Ir move on. If any qualifies, take best by median of per-window
paired CPU ratios for further control. 8 alternated rounds.

recover.tsv: foldslot 0.966 (27/48), mask 1.006 (22/48), once 0.968
(26/48), oncemask 0.912 (31/48). w00 Ir for once and oncemask
are +0.15% and +0.90% vs stock. Conditional simulator misses fall by
~4%. Select foldslotoncemask. Selection in a noisy VM can easily find
a false lead. Confirm on the joined training half for 24 counterbalanced
pairs, one warm then one measured copy, stock vs selected. Require median
serial CPU <=0.98 and >=16/24 wins before separate held or parallel
confirmation of the fold. No native worker counts inferred from VM.

recheck.tsv: 0.9957, 12/24. Stop fold and its mask combination here.
All three new variants pass the malformed and valid controls. This screen
does not justify consuming the held inputs.

## 6. Borrow the dead rule domain during induction, before data

The mask chase failed on coverage. Induction has a stronger property:
arena_words admits 8 * (3 ns + 3) words for Narrow after the strip header,
although OSF needs just 4 per node there. The next power of two times
four fits without any growth. That gives a safe Rust leaf with a static
upper bound on every neighbor index. Cost ceiling on stock w00:
46.73M Ir (15.8% total) and 324k simulated conditional misses attributed
to the two leading source rows of induced_out_scratch_flat_with. This
includes setup and seal. Use the existing 2.67M cut census across 233
blocks (open-strict-suffix-price) and its 8.41M logical strict stores.
The separate strict entry test in open-strict-phase-loop lost on generated
work. endpoint-packed-tie also lost. Use the tail registers of the top3gram
hybrid investigation without its full constructor. Leave each moving
list's final next and sentinel prev unconstrained. A proper move needs
only predecessor and interior successor. The equal-width move can use
the same operation with the other node's predecessor instead of that node.
No grouping, lookahead, changed record, word or arena allocation. Restore
both end invariants before assign_bottom. Keep Wide and spirals on stock.

Screen stock vs bounded, holes and their combination. Price real training
coverage and elimination share first. Implement if at least 90% of ordinary
steps fit two static bounds and elimination costs >=7% of serial wall,
or use the dynamic arm only if time clears. Demand byte and error parity.
Require >=2% full w00 instruction reduction, >=10% full w00 simulated
conditional miss reduction, or >=2% median CPU and 2/3 wins on six joined
train pairs to advance any combination. A generated-work win still needs
an independent timing confirmation. Test straight branch orientation and
one merged update as needed. No changes to active Flat representations.

cutprice: 1,311,186/1,311,186 training cuts fit a single 16,384-node
domain with >=65,536 pre-existing initialized arena words. All 118 blocks
ordinary. 25.996 ms of 267.30 ms wall (9.73%) on the diagnostic decode.
This permits three designs. cutbound uses the old scalar updates with the
static range. cutholes uses stale tail successors and checked dynamic
indices. cutboth is the conjunction. The index mask is an identity on all
live handles, never an admission test. Keep the source cap test too.

cutbound 291.473M Ir, cutholes 294.896M and cutboth 288.932M,
against 295.523M stock. Together -2.23%, including an extra 1.914M
beyond the separate reductions. Screening CPU 1.144/0.982/1.079 with
2,3,2 victories of six. Only cutboth earns a generated-work follow-up.
Source attribution on its w00 profile: 68,991 and 38,471 simulated
conditional misses at width decisions, 49,953 and 24,581 at the two
empty operands. The adjacency branches together have 438.

## 7. Unify the two dominant tests, before data

Test cutmerge, a single index-selected splice retaining the adjacency
branch. Also exploit the 32-byte write guard already paid in FlatSlice.
When both handles have lengths 0..16, write both payloads speculatively
and advance only when both nonempty. On an empty operand return the
other handle, with no birth and unchanged capacity. Dead trailing bytes
do not participate in logical words. This is the same word representation
with no tagged registers or monoid, computed in the ordinary Flat arena.
Compare on cutboth both separately and together (cutmerge, cutguard,
cutblend) under the stage 6 rule, then confirm the lowest-miss survivor
vs stock and cutboth. Incremental test must remove >=5% w00 conditional
misses or >=1% Ir vs cutboth. Do not extrapolate simulation to speed.

Results: cutmerge 296.421M Ir / 1,141,408 Bcm, cutguard 292.914M /
1,109,482 and cutblend 299.601M / 1,076,803. Only cutblend passes the
conditional-miss gate at -10.65% vs stock and -7.74% vs cutboth, but it
adds 1.38% instructions vs stock. CPU ratios 1.042/1.019/1.011. The
standalone transition check exhausts every prefix on 1..5 labelled nodes
with arbitrary second permutation and widths 1..3. Both code paths, with
and without the guard, agree through 243,187 prefixes per schedule.

Confirmation rule: 24 joined training pairs, measured as before, stock
vs cutboth vs cutblend. Freeze <=0.98 median CPU and 16/24 wins, and a
ratio <=0.98 of lower-quartile CPU (sensitivity to high VM preemption).
No outliers excluded. Use held data only for a candidate clearing all
three. Stop here otherwise. No i9, production or performance-policy claim.
