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

## Next comparisons, frozen at 10:41 UTC

Two combinations with T. K tests an out-of-line rank constructor and
tighter growth. X adds the pinned b2v9 code, but pays for gap projection
only out of existing space. Its own recovery algorithm already handles
an arena too short for projection. Use the same growth rule in both,
request an additional eighth on growth above 65536 words, exact on the
initial request. This bounds the number of reallocations on a long
sequence of slightly larger blocks. No promise of lower peak until
measured. In both, limit the plain fallback too. Each strip except
possibly the leading and final runs needs at least four run digits,
and one primary split can add a record. The old row bound's BATCH/4
slack also suffices after a continuing batch. A fourth spare remains.

Test K/X against T and P on measured stage 3 instructions and retained
bytes, then original gates as above. One price per grid, no searching
over compiler flags or pad sizes. Attribute projection separately.
Check the reservation on runs of minimum strip width across the
narrow limit, primary splits and mixed block sizes under guard pages.

## Price replay and a constructor target

10:46 UTC. Recomputed the 32 archived V5 pairs through audit.py and
the two original scorers on the recovered census. Aliases G=FIN,
A=FINA **only** in historical-v5.txt. The same 748402.6 sample, 160348.3
loop and +7068.7 wiring. The historical narrative's 730k for the
file-wide total is the literals-only fit. Both predictors give 728164.4.
P on the initial 429 files also peaks at +3.403864% on empty. Extend
coverage in singles.py to every independently decodable block. Separating
blocks is important because the output allocation can hide cold peaks.

First measured pair 11+12 of G, after 7+9 as warmup (profile.sh G
wikidata 1). Of about 4.27M constructor instructions in Callgrind,
212462 belong to scan_long_word_flags. The flags test scans one spelling
for runs of four identical bytes strictly before its final byte. Test
Z = K with a safe Rust reduction over independent comparisons at 16
consecutive starts. Keep the exact suffix handling. Compare with a naive
window oracle on boundaries, generated words, runs and special byte values.
No target flags, new unsafe or ISA requirements. Look for a real stage 3
reduction over K, not just smaller generated code. Charge any effects on
the downstream stages in the same 32-pair model if the screen succeeds.

## K/X/Z constructor comparisons, 32-pair model and VM diagnostic

13:38 UTC. Built Z = K with safe Rust `chunks_exact(16)` plus `chunks_exact(8)`
and scalar tail quartet checks in `scan_long_word_flags` (Z.pin
`3fec90e89ca81834cd5f0fad409b249d37b6123d248e28696fc0a2c4a0c948cf`). Checked
against a naive window oracle over lengths 17..=80 (all positions and special
byte values), runs of three, final-byte-only quartets and 50,000 random words.
Baseline x86-64 SSE2 (`movdqu`/`pcmpeqb`/`pand`/`pmovmskb`, 15 instructions per
16 starts), zero new unsafe, no target flags. Verified K and X tree pins match
K.pin and X.pin.

`screen.sh` agrees bit-for-bit with S on T/K/X/Z (`receipts/*/exact.txt`).
Retained heap bytes on Wikidata (vs G 247,535,691 / S 248,321,468) and h06
(vs G 149,097,263 / S 149,878,258): T 247,181,007 / 148,742,579 (-355 KiB vs G);
P 247,582,303 / 148,732,707 (+47 KiB / -365 KiB vs G); K and Z 246,688,867 /
147,992,035 (-847 KiB / -1,105 KiB vs G); X 246,679,443 / 147,982,163
(-856 KiB / -1,115 KiB vs G). Across all 573 standalone real blocks in
`singles.sh`, every arm peaks below S on every block: maximum ratio vs S is
-12.13% for G and -14.54% for T/P/K/X/Z (`receipts/*/singles.txt`).

`boundary.sh` passed `continuation_capacity_and_last_partial_batch` (380 edge
cases including scalar fallbacks), `strips_must_fit_before_speculation` and
`quick_tables_are_the_plain_ones` on K, X and Z. Note an existing test defect
in unmodified V6 (`guarded/guards.patch`, `made.rs:maximum_claim_after_shipped_reader`):
it asserts `syms.bytes.capacity() == room(18_002)` (900,119), but `head.rs:173-174`
clamps `groups` to `(max_len + 1).div_ceil(50) == 18_001` whose `room(18_001)` is
900,069 <= 900,100, so `head` never needs to grow from 900,100. Reproduced
identically on unmodified G; V6 verdict and `guards.patch` left untouched.

Stage-3 Callgrind attribution on Wikidata pair 1 (`11+12`, after `7+9` warmup,
`receipts/profiles/*/wikidata-1*.tsv`):

| arm | stage 1 Ir | stage 3 Ir | stage 4 Ir | stage 5 Ir | `scan_long_word_flags` Ir |
|---|---:|---:|---:|---:|---:|
| G | 3,712,905 | 4,268,852 | 802,107 | 323,042 | 212,462 |
| T | 3,711,217 | 4,270,454 | 802,107 | 323,763 | 212,462 |
| P | 3,712,401 | 4,139,613 | 447,593 | 243,855 | 0 |
| K | 3,711,223 | 4,270,542 | 802,107 | 323,763 | 212,462 |
| X | 3,710,457 | 4,234,366 | 527,699 | 245,634 | 0 |
| Z | 3,711,223 | 4,148,092 | 802,107 | 323,763 | 90,012 |

Z cuts `scan_long_word_flags` by 122,450 Ir (-57.6%) and stage 3 by the exact
same 122,450 Ir with no change in other stages. X vs P attributes `b2v9` gap
projection separately: removing `PROJECT_WORDS` in X forces `recover_positions`
(1,104,033 Ir on `11+12`) instead of `project_gaps`, costing +94,753 stage-3 Ir
and +80,106 stage-4 Ir vs P on that pair.

Full 32-pair core model (`audit-kxz.txt`, reusing archived `join/results/S/model.tsv`,
identical 4 unmeasured forms across all arms; per full block):

| arm | Wikidata saved (sample / file) | vs G | stage 3 Ir | h06 saved (sample / file) | vs G | stage 3 Ir |
|---|---:|---:|---:|---:|---:|---:|
| G | 749,620.8 / 729,568.6 (loop 162,303.0) | 0.0 | 1,974,800.1 | 1,260,016.9 / 1,251,957.2 | 0.0 | 2,372,977.3 |
| T | 756,673.8 / 736,376.9 | -7,053.0 | 1,974,800.1 | 1,269,087.3 / 1,260,927.8 | -9,070.5 | 2,372,977.3 |
| K | 761,042.8 / 740,625.8 | -11,422.0 | 1,974,879.8 | 1,274,909.3 / 1,266,907.3 | -14,892.4 | 2,373,027.6 |
| Z | 773,430.3 / 753,165.2 | -23,809.4 | 1,920,284.0 | 1,280,824.7 / 1,272,749.8 | -20,807.9 | 2,336,937.5 |
| X | 849,812.9 / 828,382.2 | -100,192.1 | 1,963,599.9 | 1,407,675.3 / 1,400,843.0 | -147,658.4 | 2,378,420.3 |
| P | 903,286.4 / 886,227.3 | -153,665.6 | 1,932,087.0 | 1,411,089.5 / 1,404,449.4 | -151,072.7 | 2,378,378.8 |

Worst later stage vs S on Wikidata: G +6,539.8, T +2,655.7, K +438.0, Z +2,251.0,
X +1,460.2, P +3,362.0 (all well under +15,000). Z gives a real stage-3
constructor win over K on both corpora (-54,595.8 Ir / -15,458.8 stage-3 cycles
on Wikidata; -36,090.1 Ir / -9,686.2 stage-3 cycles on h06). On h06 X matches P
within 3.4k cycles (arena already covers `PROJECT_WORDS`), while on Wikidata
dropping `PROJECT_WORDS` costs X +53,473.5 cycles/block vs P (+39.8k constructor,
+14.1k wiring).

Paired VM timing diagnostic (`receipts/vm/*.tsv`, 28 paired rounds after untimed
warmup, all bytes checked; KVM noise IQR 4–15pp at 1t, 14–33pp at 4t):
- `wikidata-1` median ms: S 561.99, G 508.34 (-9.55%), T 505.29, K 496.84 (-11.59%),
  Z 504.88 (-10.16%), X 483.46 (-13.97%), P 477.29 (-15.07%).
- `h06-1` median ms: S 515.30, G 471.85 (-8.43%), T 448.87, K 467.03 (-9.37%),
  Z 442.70 (-14.09%), P 443.83 (-13.87%), X 428.18 (-16.91%).
- `wikidata-4` / `h06-4` medians all 8–19% faster than S; no end-to-end regression.

## Next step, frozen at 13:38 UTC

Two justified continuations remain within the 12-build budget (10/12 used):
1. Test **Y** (build 11/12) = `K + position` (keeps `PROJECT_WORDS` reservation
   with `growth` so `edges` grows by 1/8 instead of doubling, separating arena
   growth from dropping projection). Note `origin/master` already carries `b2v9`
   (`position_nodes`/`PROJECT_WORDS`), so Y tests the live position-constructor
   composition while Z tests the front-only improvement on `29ce1ebc`.
2. Carry the surviving front-only candidate (**Z** with **ZA**) and position-composed
   candidate (**Y** or **X**, with its own-apart control) through the remaining
   full gates: 32-pair own-apart loop gate (>=140k at file mean), full 429-file
   + 2/4/10-worker allocation campaign (`memory.sh`, isolated refusals, forced
   overlap if needed), `exact.sh` (guard pages start/end, 421 cases, 2/4/10
   workers, 1,500 damage cases), planted faults, MSRV 1.80, frame pointers,
   two crate copies and independent review.

## Y (build 11/12) and full gate campaign for Z and Y

14:39 UTC. Built Y = K + b2v9 position patch (keeps `PROJECT_WORDS` in `need`
under the 1/8 `growth` rule, `Y.pin` `7887d8310e4f9f06209dfb71be2632a804bbff82c3cbca4f6f5523c95d0a7ed3`)
plus matched apart controls YA (`76d001ec...`) and ZA (`927ab4aa...`).

Y separates arena growth from dropping gap projection:
- Retained heap bytes: Wikidata 246,679,443 (idle 246,561,665), h06 147,982,163
  (idle 147,864,385) — identical to X (-856 KiB / -1,115 KiB vs G; -903 KiB /
  -751 KiB vs P). P's +46.6 KiB overhead vs G was `Vec::resize` doubling, not
  `PROJECT_WORDS`.
- Stage-3 Callgrind profile on Wikidata `11+12`: constructor 4,139,725 Ir,
  wiring 447,593 Ir, edit 245,634 Ir (recovers all of P's projection gain,
  -94,641 constructor Ir and -80,106 wiring Ir vs X).
- 573 standalone real blocks (`singles.sh`): max peak ratio vs S -14.5350%
  (`wikidata-270.bz2`), sum -604,891,827 B vs S.

Full 32-pair model with own-apart loop checks (`receipts/audit-all.txt`;
identical 4 unmeasured instruction forms):
- **Z** (front-only, build 10/12): Wikidata saved 773,430.3 sample / 753,165.2
  file-fit (gate >=600k), own-apart loop ZA-Z 176,723.6 at file mean (gate
  >=140k), worst later stage +2,251.0 (gate <=+15k), vs G -23,809.4; h06 saved
  1,280,824.7 / 1,272,749.8, loop 342,652.2, vs G -20,807.9. **Clears model lines.**
- **Y** (position-composed, build 11/12): Wikidata saved 904,996.2 sample /
  888,070.2 file-fit (gate >=600k), own-apart loop YA-Y 171,901.6 at file mean
  (gate >=140k), worst later stage +1,118.6 (gate <=+15k), vs G -155,375.4
  (-55,183.3 vs X, -1,709.8 vs P); h06 saved 1,407,720.0 / 1,401,189.5, loop
  329,609.8, vs G -147,703.1. **Clears model lines.**

Full allocation campaign (`memory.sh`, `isolated.py`, forced 5 ms overlap):
- 429 one-worker files (`receipts/{Z,Y}/one.tsv`, `idle.txt`): zero inputs
  above +5%; maximum +3.403864% on `empty.bz2`, `witness.bz2` +0.141406% on
  both Z and Y.
- All 129 refusals in isolated single-file processes (`receipts/{Z,Y}/isolated.tsv`):
  0 S/S drift, 0 held-byte mismatches, max attempt peak +3.403864% (`empty.bz2`).
- Multiworker 2/4/10 x 31 alternating runs (`n2.tsv`, `n4.tsv`, `n10.tsv`):
  `multi-{2,4,10}`, `witness`, `down-3` all <= +2.10% (most -15% to -36%).
  `handoff.bz2` showed the same scheduler-overlap median (+22.31%) as G; forced
  5 ms overlap (`overlap{2,4,10}.tsv`) resolved all three worker counts on both
  Z and Y to +0.080744% median and +0.0797%..+0.0834% maximum.

Full correctness, safety and buildability gates on both Z and Y:
- `exact.sh` (`receipts/{S,Z,Y}/exact-suite.sha256` identical bit-for-bit):
  448+16 start guard-page checks, 448+16 end guard-page checks, 842 direct+public
  checks on all 421 cases, 54 multiworker checks (2/4/10), 1,500 damaged streams.
- `boundary.sh` passed 380 continuation/partial-batch cases,
  `strips_must_fit_before_speculation` and `quick_tables_are_the_plain_ones` on
  both Z and Y; all 154 release unit tests in `joined::`, `open::`, `placed::`
  passed (skipping only V6's pre-existing `maximum_claim_after_shipped_reader`
  defect noted above).
- Planted faults caught: 4/4 on Y (`dense.rs` x2, `fast.rs` x2) and 6/6 on Z
  (same 4 plus 2 boundary faults in `scan_long_word_flags` caught by an injected
  naive-window oracle test; upstream `open::` tests alone did not catch an
  off-by-one in `scan_long_word_flags`, so any production port of Z must include
  the direct oracle unit test).
- Frame pointers (`-C force-frame-pointers=yes` release build): passed Z and Y.
- Two copies of crate in one binary (`mibz2` + `mibz2_copy_b`, `text.bz2`):
  `TWO_COPIES_OK len=7937675` on both Z and Y.
- MSRV 1.80.0 (`cargo +1.80.0 build --lib --locked`, `receipts/{Z,Y}/msrv.log`):
  passed Z and Y.
- Paired VM diagnostic (`receipts/vm-zy/*.tsv`, 16 rounds S/G/Z/Y):
  `wikidata-1` median ms S 642.28, G 572.00 (-10.94%), Z 564.15 (-12.16%),
  Y 529.09 (-17.62%, paired vs G -4.50%); `h06-1` S 504.70, G 450.78 (-10.68%),
  Z 444.29 (-11.97%), Y 419.48 (-16.88%, paired vs G -3.98%).

Independent safety and evidence review of `receipts/review/G-to-Z.diff` and
`receipts/review/G-to-Y.diff` plus raw receipts is next before any handoff.

## Independent review and qualification handoff

14:46 UTC. Independent adversarial B5/correctness/memory/evidence review
completed (`receipts/review/independent-review.md`):
- **Z** (`3fec90e8...`): **PASS WITH CAVEATS** — zero B5/UB/correctness defects;
  `dense.rs` max 410 strips/batch proven <= 512 with >= 314 spare words past
  asm overstore; `fast.rs` `tails` (`remaining >= 3`) and `skip` (`r == w`)
  proven sound; `open.rs` `growth` overflow-free; `interval_rle.rs` `flags`
  exact on all `len >= 17`.
- **Y** (`7887d831...`): **PASS WITH CAVEATS** — zero B5/UB/correctness defects
  across `dense.rs`, `fast.rs`, `open.rs`, and `b2v9` (`PROJECT_WORDS` /
  `retained.rs`).
- Persisted verbatim gate logs in `receipts/{Z,Y}/{boundary,lib-tests,faults,frame-pointers,two-copies}.log`.
- Pre-port caveats recorded in `HANDOFF.md`: fix inherited V6 test defect in
  `src/joined/made.rs:maximum_claim_after_shipped_reader`, add in-tree oracle
  unit test for `scan_long_word_flags` (Z), update two stale comments, and
  explicitly reconcile `b2v9.patch` vs `origin/master`'s `retained.rs` if
  porting Y.
- Qualification handoff written in `HANDOFF.md`. Research branch only: no
  production merge, release, cooperative registration, or physical i9 dispatch.



