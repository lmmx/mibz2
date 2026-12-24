# Suffix quotas on existing queues

`decoder-composition--suffix-quota-links` across constructor golf.
24 December, base `552d93e693ba3af6d21c331f1ba16c41e2e50ef6`.
Experiment window 200 minutes from acquisition at 11:21:49 UTC,
then allow integration checks. No new unsafe code, hardware dispatch,
production or release edits.

## Changed construction

The exact obligation is the marked output on every input, with
RLE1, length and resource limits, block and combined CRC, and the
same errors. The count of visits and codebook are implementation
choices. Retain the original m source slots, one u32 per link, u16
commands, all 96 anchor addresses, queues, edits and guards.

[Fully closed layers](../fenced-prefix-links/) pay a vocabulary
product, [radix pairs](../../permutation-constructor-probes/radix-inline-wire/)
cap the length for every source in a class, [implicit first
links](../implicit-first-link/) carry side information and need
another emission. Keep all three STOPs. **Allow a literal to be a
legal suffix when alone, yet stop a growing word at that same
letter.** Each layer gets the quota of eligible codes published by
earlier layers. Give each member a fallback singleton and that
many compound codes. Publish every singleton to future tiers, but
only the compounds of selected letters. Reserve the others in a
separate terminal region in the same dictionary. One compare and
select, one translation, no secondary map. Every success removes
one visit and one emission. Inactive commands still use stock wire.

## Before comparisons

1. Derive and verify an exact cost recurrence. At each unpinned
   downward literal arc x→y the join succeeds unless y already
   joined into a terminal compound. A pair matrix is insufficient.
   Relate the total to descending paths, their alternating prefixes,
   the dictionary budget and the charged hardware actions. Check
   adversaries, including disconnected cycles. Use the production
   sorted bands and actual queues, mark, anchors and rank metadata.
   All edits affecting the content of a word would have to target
   its live copy. A refusal gets no gain.
2. `corpora/wikidata.bz2` SHA-256
   `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
   First 117 enabled blocks for training, last 116 for a locked
   transfer test. The blocks themselves have been used for other
   investigations. Use only training label paths for the selection
   here. At most 24,000 possible size profiles, at most 24 actual
   tier profiles in an offline integer search, at most 12,000
   reserved slots, two to eight levels. Use at most four trained
   finalists. Select **one** table before observing its held
   behaviour. Optimize D minus a lookup charge, nominally 0.25
   joins per extra lookup, with α and the source prices fixed.
   Keep detailed lookup sensitivity. Avoid transfer of any Open
   savings to bypassed guards or other routes.
3. The executable [0.5.35 model](../fenced-prefix-links/cost.py)
   prices the original visit at 1.605104 ns chase plus up to
   2.032810 ns row spelling at 10T. The latter is what remains
   after subtracting first touch and LONG in an older stage timer.
   The actual shipped direct kernel, verified by the transitive
   feature list, emits **one short command at a time**. Use the
   [PMU short controls](../../explorations/long-visit-residual/pmu-i9/readback/extras.txt)
   of 2.98–3.02 cycles at the model's 4.881 GHz, **one common**
   3.00 cycles per removed short code with endpoints for uncertainty.
   Keep the rest of the direct wall charge fixed. Give no credit
   for LONG (the regression slope is not its kernel price), fresh
   output pages, whole bursts, construction, CRC, band work,
   upstream counts, memory or fallbacks. The original 2.032810
   is a favourable sensitivity. Keep all other prices and overlap
   fixed. Show the rate required to reach 3% and 10 GB/s. Reprice
   earlier decisions only for the operation that changed.
4. Charge one insertion per active physical row and one access
   per eligible source even if the result is hidden. If even free
   construction misses 3% under the short control, stop there.
   Otherwise implement the actual queue constructor. Include
   graph initialization, all queue and rank epoch crossings,
   original AA ordering, anchor protection, exact visit
   certification and stop capacity. Refuse insufficient capacity
   before touching the graph. Compare every packed result with
   independent unmodified arrows. Abort at any mismatch. Require
   a valid build and look for unintended scalarization before
   timing, no layout search. CPU 2, Rust 1.99.1, Skylake and
   Skylake JCC32, a warm pair then twelve balanced observations
   per block and build, ratio of sums of block medians and paired
   whole-block bootstrap. Run each valid cell once.
5. Charge the incremental constructor ratio against the 0.383914
   marginal row price, with the old 0.294 and 0.453 sensitivities.
   Require room for 3% after this cost in **both** held cells.
   At a failure under even the generous residual, stop. At a
   decision split between that and the kernel control, try a
   direct discriminator before a consumer. Compare the two exact
   raw tapes spelling identical bytes through the same production
   kernel, including identical output bounds, under a further
   pre-timing lock. Count any dictionary locality change. The
   kernel-scale saving has to close the shortfall. No gains from
   the untouched CRC, page or placement charges.
6. Only a survivor warrants integration of dictionary production,
   discovery, edits, chase, fresh output and error parity,
   fallbacks and memory on full calls. Freeze the physical
   predictions, guardrails and decision rule before timing them.
   No VM comparison alone qualifies a decoder for adoption.
   Record a scoped obstruction or a complete proposal. No
   physical run without review and the standard acceptance process.

## Training lock

Input `training.sha256` from the unedited source. 13,042,101
commands, inserting 96 breaks per block *before* the protected
addresses. 110 literal types, 5,075 unequal directed pair types,
43,897 distinct-letter ordered triple types. No held census of
this operation or constructor timing before this lock.

For fixed layer sizes and numbers of publishable compounds,
[fit.rs](fit.rs) exchanges letters to improve `8(P₁−P₂)−2Q`,
where Q is all lookup sources and Pⱼ counts strictly descending
literal paths with j arrows, no incoming protected arrow and
every interior letter terminal for compound use. The lower
bound avoids repeated rescans for longer interactions. Exactly
24 profiles, four starts each with fixed seed. Rank the four
best profiles by the exact alternating sum D in `8D−2Q`.
No global optimality claim.

Lock **17**, first line of [tables.txt](tables.txt), for all
further tests. Tier sizes (12,8,8,8,10,11), publishable
compound heads (0,4,2,1,0,0). Total extra slots 11,575.
D = 3,614,050, Q = 6,212,337, exact score 16,487,726 versus
lower bound 16,465,734. For comparison the closed-layer table
C had D = 3,560,059 and Q = 6,956,829. Train only. No new
table after testing. The reserved slots are above the original
identity alphabet. Unassigned letters use original codes only
after all gathers are done.

## Decision split and lock before the spelling comparison

Constructor `b3afd8356` passed exact preflight on both binaries.
On held blocks D = 3,670,133 of m = 13,525,480. Ratios 2.100231 /
2.124920. Before any other cost this needs **1.707288 / 1.742219**
ns saved in the writer per cut. The planner residual passes. The
PMU-scaled 3.00 cycles miss. This triggers the registered contrast.

Use the actual stock Program after RLE1 dictionary edits, ordered
96 segments, live pages, arena traversal and exact output length.
Time four ready tapes in matched scratch space through stock
`spell_program_page` without CRC on the same warm destination.
No grant for changing CRC or page installation. Verify stock,
Q and M byte equality and production finish CRC beforehand.
S has its own filtered length. This is a conditional emitter
experiment, not a full candidate.

* B is the original production tape.
* Q contracts each segment at the **exact** pre-edit cuts, keeps
  its surviving page prefixes, and uses the actual static quota
  dictionary plus the original shifted nonliterals. At a compound
  with an internal edit, allot an edited word in the extra code
  space only if legal. Any inability to reproduce the byte stream
  prevents advancement.
* M densely renames only the used codes of Q with the most frequent
  first, offline, for free. This measures whether dictionary
  locality could rescue the spelling result. It is not a legal
  free constructor or a production fallback.
* S retains only non-LONG commands of B with their actual widths.
  This is the same short-command control as the i9 experiment
  with the additional retention of segment boundaries.

Preflight all cases without timing. Then 1 warm group and 12 balanced
rotations of B,Q,M,S per block, each arm three consecutive emits per
bracket. CPU 2, same two builds. Report ratios of sums of per-block
medians, paired bootstrap, cells and all raw observations.
No fresh caller cost or VM clock frequency is inferred from this.

For arm X in Q,M let f = D/m and g = (B−X)/S as times. Test
`g × (number of S commands) × (3.00/4.881) / D` ns per removed
command in the writer. Also show ± the observed short price range.
Sensitivity grants the **entire warm remainder** of direct spelling
(all except the output page charge) proportional to `1−X/B`.
Keep total output and unchanged work fixed in each case. Require
Q to meet both held thresholds with the short control before
integrating. If M alone passes, the next proposal must first pay for
obtaining and consuming its compact numbering. Do not use M, the
warm remainder or a layout choice to overturn a Q STOP.
