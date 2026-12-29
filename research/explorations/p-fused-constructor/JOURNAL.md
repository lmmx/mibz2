# Fused front-end constructor journal

Research only. Start at 10a5ffb1917a1a45bf7d0541e3a2b8977aea3c7c, immediately
after the capacity freeze 1c9ca3772 on 71dd4526dddf17ebf99e3552dde503a21492dace.
All paths below relative to ../compressed-front-end unless noted. The old
campaign's build limits and verdicts stand. This separate owner-requested
exploration reads its trees and runs additional experiments outside it.
No CI request, registration, ready signal, dispatch, merge or physical run.

## Recovery and decision rule, before new comparisons

* Stock S comes from join/make.py --stock, 29ce1ebc829a26a770188988df7dc0b1af9ec30c.
  V5 rebuilt via fused/make.py, 1fa05e2817363c95c18f0465746ad3aba2d80108b21f7623bd1e0e2473d86f7c.
  See prices/P-fused.md, prices/Q-fused-build.md §2, fused/results/{meter,review}.
  V5 saved 748k model cycles, 160k from fusion, worst later +7.1k.
  STOP remains on the valid mixed L9→L3 stream (+7.25% at one,
  maximum ratios +6.50/+6.18/+6.35% at 2/4/10). Its i9 draft was withdrawn.
* G and A are the unedited guarded/build.py and --alone. Verify both
  tree digests in pins.txt. V6 is evaluated once under prices/P-guarded.md.
  It requires capacity for both buffers, even if records grew the queues,
  and screens before either grows apart. A disables just speculative fusion.
* For each new arm carry all original gates. Pinned rustc 1.99.1 default
  release, same join/meter, one warm pair and stages 1–8. Require ≥600k
  mean saved per full block vs S on all 15 join/sample.json Wikidata pairs,
  ≥140k vs own apart at the file mean (OLS with symbols and literals),
  no later stage above +15k mean vs S. Report 17 h06 pairs separately.
  A pair may include intervening tiny blocks. Model cycles are a worker
  estimate, exclude scan and final chain check and cannot qualify i9.
* Attempt peak ≤105% of S on every input, compare refusal and retained
  state separately. At 2/4/10 workers use 31 alternating runs and compare
  maxima if medians breach, check disputed cases against S/S and forced
  overlap. Ambiguous or missing evidence stays open. Require exact output,
  errors and positions, sound blocks accepted, guard pages both ways,
  fault sensitivity, MSRV 1.80, frame pointers, two copies and independent
  review before proposal. Retain stopped arms, never rescue a verdict.
* Within this session bound the search to 12 distinct builds plus matched
  controls, diagnostic builds and checks. Screen by measured construction
  instructions (Huffman builder separately from stage 3), live allocation
  at equivalent times and paid full decode. Prefer fewer instructions and
  lower retained storage with no mean model regression vs G on Wikidata.
  Use alternating, untimed-warmup, byte-checked VM calls as a diagnostic
  for end-to-end regressions, report uncertainty. No selecting by best run.
  Stop a screen on mismatch, clear cost regression or no credible advantage.
  Carry promising combinations through the full gates. Revisit interaction
  with existing position construction separately from front-only credit.

## First hypotheses

The existing end-of-batch check in joined/dense.rs already limits the
inherited strip count to NARROW_STRIPS + 4. Test capping the row-derived
part at that limit while keeping **additional** slack for a whole batch,
primary split and final store. Then test reading the strips by reference
instead of copying into the rank arena, and improving the domain/image
emission loops. For Huffman, measure Quick::build independently and test
reducing suffix scratch/redundant work. All builds are generated outside
the checkout. Decisions on these changed mechanisms do not amend V6.

## C, capacity bounded by continuation (first screen)

10:23 UTC. Built C from G by changing only strip_words. L9 falls from
53,457 to 23,900 records plus two words. At a continuing batch boundary
the existing many check bounds the previous count at 21,848. The first
batch starts with at most two. One record per symbol suffices, since
strips selects a subset of batch literals. Replaying a cut rewinds to
the same pointer and partitions those sets. One primary split adds at
most one record. Allow four extra records, then two words of overstore.
Small levels keep the already tighter row-based limit. No assembly or
pointer operations changed. This tightens an allocation argument around
unsafe code and needs boundary tests and review.

The October stream reconstructed by inputs.py matches the manifest.
receipts/{S,G,C}/early.txt are split-ARM with RETAINED=1, 1 1, the named
guarded/cases.py files and Wikidata. This counts heap requests in the
attempt including output, then live bytes at the final successful take
under the pool lock before the decoder and pool are dropped. On Wikidata
G peak 247535691, idle 247417913. C saves exactly 354684 at both points.
On the old witness G and C both peak at 3069975 vs 3065640 for S.
This is a screen. No claim about the full campaign yet.

Callgrind 3.22, split binaries, 1 worker, full process Ir including startup
(see diagnose.sh, challenges.txt). G/S near turns 1.032 vs far 1.521,
exact padding 0.993 vs excess 1.931. Confirmed table churn and double
header reading remain costs on valid artificial files. The unchanged V6
rules treat these as diagnostics. B now tests borrowing rank strips,
preserving the LONG table threshold and the other caller's fallback.

## V6 allocation, corpora and builder replay

10:30 UTC. Both compressed pins and independent decoded SHA-256s match
(receipts/corpora.txt, *.blocks). October 431 blocks, 233 full. h06 142,
136 full. The repository windows example (built with 1.90 solely to
reconstruct data) checked every CRC and independently produced identical
October bytes. Measurements use the pinned 1.99.1 compiler. Each frozen
pair is present. The original plan selects only full blocks by bit offset,
skipping intervening tiny blocks. Whole-file checks include the tiny ones.

429 one-worker files (421 generated, six registered ordinary guards, two
Wikidata streams). Maximum +3.403864% on empty. V5 +7.25% reproduced by
the same counter. Raw G/one.tsv includes two impossible wrapped refusal
deltas (-48 bytes on bad-112 and bad-138). Do not interpret as allocations.
The counter subtracts process-wide live bytes at thread entry. Reran ALL
129 refusals S/G/S, one process per file (isolated.py). All agree on held
bytes (106 zero, 23 at 117818), S attempt peaks repeat exactly. Those
two G peaks are 48 bytes higher in isolation and still below the gate.
The later fallback peaks vary even between S runs, as in Q-fused-build.
The V5 multiworker reconstructions give G median/max percent differences
+0.598/+0.127, +0.120/+0.065, +0.093/+0.121 at 2,4,10. The 4-worker
handoff maximum +22.31% despite median -2.58% deserves overlap checks.
No verdict inferred for the missing historical generated fixtures.

H omits speculative second-level stores when no root closes and fills
only outstanding shorter codes. Even on a skipped length the next code
boundary must advance. Standalone Quick under Callgrind, used tables of
full blocks only, G→H 5,911,308→5,739,263 Ir on October (-2.91%),
3,485,400→3,389,921 on h06 (-2.74%). Conditional mispredictions rise
by 1,276 and 1,673. All reachable entries agree with the plain builder
on both files and 21,504 generated length vectors. Separate whole-stream
probe G/instructions.txt includes tiny blocks and different code layout.
Next T tries draining equal-length tail octets, P combines C with the
archived b2v9 position patch. Neither H's local win nor P's earlier price
is end-to-end evidence. No approval, registration or hardware action.

## Borrowing and two canonical suffix variants

10:38 UTC. B eliminates the strips copy on the retained-rank path, but
the shared arena also has to hold the position permutation. It saves no
further retained bytes on either file in the initial screen. P is less
attractive on October at +46,612 live bytes vs G. Check its stages anyway
to isolate position costs. S/G/C/B/H/P agree in screen.sh on success,
output digest, fallback and error lines on direct and public calls.
See receipts/ARM/{screen,exact}.txt. G passed the locked Rust 1.80 dev
library build. Forced overlap (5 ms, S/G/S) resolves the handoff outlier
at +0.081% median, +0.078% maximum (G/overlap4.tsv).

T after H writes eight equal lengths at a time from the end of the
alphabet. All lengths and counts have been validated before the peel.
The exclusive end of each bucket decreases by exactly the keys already
written for that bucket. Remaining symbols still exactly cover all lower
parts. Keeping at least three retains the original two-ended pointer
argument. U instead credits identical final octets to the histogram
before the scalar count and scatters that one suffix. It misses groups
of other lengths following that suffix in reverse order.

| arm | October Ir | conditional misses | h06 Ir | conditional misses |
|---|---:|---:|---:|---:|
| G | 5911308 | 23973 | 3485400 | 13435 |
| H | 5739263 | 25249 | 3389921 | 15108 |
| T | 5462809 | 27450 | 3241577 | 16417 |
| U | 5611064 | 28182 | 3350673 | 16783 |

Both agree with Plain (tables.sh). Stop U at this screen. T saves
7.59% / 7.00% builder instructions vs G, with a branch cost to test
in the full model. TA disables only speculation in T. First run of the
stock damage harness chose empty.bz2 as a block source and panicked
in the generator. Discard that partial run. Use a fixed list of
block-bearing streams for damage, retain empty among direct checks.
