# Constructor and output investigation

## Entry, 29 December

The checkout was stale. Base cb1d3f1be is master after #4160, package 0.5.39.
The 12 verified windows from bench-data 21f17ee6f rebuilt 431 blocks,
11854933 compressed, 209700196 decoded. windows checked each with libbzip2,
lbzip2 and repository paths. Initial local acquisition failed on missing
repository-local identity, corrected and acquired. Recovery sensor unknown,
no open flag, dedicated branch and lease only.

* The fresh route in placed/contiguous.rs already carries retained ranks from
  the front (#3940), deletes matching parts of gaps and locates quartet candidates
  during construction (#4111), wires a u32 forward map, edits RLE1 before
  capturing a paged u16 tour and spells directly into its assigned output.
  Keep admission, fallback and combined validation. Historical stage prices and
  LazyCells/stream controls do not describe this pipeline.
* Frame demand 521a6f59, #4152/#4160 deals with allocation on exchange.
  LAZY_PAGES stands, two guard losses, later setup failure is no timing.
  No credit for the earlier −9.43 ms or its fault count. No frame-pool port.
* Fused Huffman c10c43e8 F1 removed traffic with only 2.01% fewer stage
  instructions (1.0022×); F3 added 12.3% instructions. The x4 joint reading
  c22ee0ef found a coupled HF ceiling on 0.5.33. Do not replay free symbols,
  move work to a serial reader or duplicate the entropy front.
* The LIMIT sweep, post-Open graph contraction, iterated Open, digram,
  selective trie, route-joining 21i and #4020 prefix groups paid extra row
  work or acquisition. A bounded interval operation needs to replace a
  paid path. Precollapsing strip chains removed 20.4% of steps but the
  discovery pass lost. One-sided promises discarded successors yet paid
  for ownership. Dual-terminal discharge 010f812d and Schur's direct pairs
  already attack the terminal copy. LB64 and settled word quanta already
  tested width-coded CRC reuse. Do not count a renamed version as new.

## Development census

The serial reproduction runs the actual Decoder::plan and Buffer::finish
with a fresh zeroed vector per round and one recycled buffer. All 210 blocks
exact, 117 on the ranked path. Round zero alone scans the edited links for
widths. Discard it for time. Nine more rounds give median plan+finish 259.685
ms, of which 52.813 through wire, 55.571 through edit, 28.531 chase (incl.
page capture), 97.307 finish (incl. first touch). These are individual
medians on a VM, excluding candidate search, job scheduling, final chain and
buffer drop. The 0.0954 ns/B physical scale is not a VM threshold.

The front feeds 378358 strips, 13.58M ranks. After 9.10M rows of common
gap removal, 697017 nodes, 1149238 meetings, 16.15 MB tape including its
reserved prefix, 315840 bands, 54.32 MB links, 27.16 MB used codes and
33.83 MB scratch lengths across blocks. Width census counts *rows*, including
1882 zero, 10974632 one, 866245 over 16. #3878's psi-closure-decay,
implicit-first-link, PackedQuantumV4 and the long-visit PMU result preclude
a large gain just from removing a subset of literals, limiting copy
instructions or relabelling a two-stage alphabet. The serial emit price
includes VM page faults which no speller gets for free.

## A1. Indexed exit replication stops

The direct hole algorithm also appears in cell-return-trace. Count this as a
replication against the *positioned* 0.5.39 baseline, not a new discovery.
117/117 valid, 13,580,276 successors, words, coverage and total mass exact.
The queue export is expanded to u32 for checking only. Loop over 8 rounds
alternating guide sizes, exclude first. Median times 95.89 / 96.35 ms for
64/256-row fences even before queue wire, RLE projection and dictionary
packing. Already over the full 52.81 ms budget. 422207 itineraries cross
5585912 strips, compared with only 378358 strips, and carry 6008119 bytes.
The 64 guide additionally scans 1002302 entries vs 3098288 at 256.
Time is an optimistic isolated price in a different binary, never summed
as a paid delta. Target the duplication, not finer fences.

## A2. Paid suffix reuse stops

Correction to A1. SHIFT 8 median after excluding round zero is 100.016 ms
(96.348 was its last round). See hole_price.py.
A2 (106) copies from the previous answer only inside a proven translated
interval. Both margins come from a reverse pass over the current path, clipped
by every subsequent boundary. Since each strip letter is prepended in reverse,
the shortcut bytes are the *beginning* of an older word. This is a direct
one-slot certificate, with no ordered-map lookup. All paths verified.
62629 hits remove 2197765 crossings (39.3%) and 143276 guide scans.
The trail and cache grow summed block live bytes from 25.22 to 34.08 MB,
excluding vector slack and fixed tables. 103.337 ms vs co-built 110.009,
still nearly twice stock with costs omitted. The >=50% repair condition
fails. Stop this family. No consumer.

## B1 and B2. Overlap is real, successful writes are not visits saved

Real same-worker pre-edit OutQ and call to stock wire on 117/117, all
13,580,276 entries per trial checked, 96 anchors preserved per block.
B1 writes in place in groups of eight (whole batch read before store).
B2 writes separately. Printable heads 32..126, suffix 0..127, pair
number 128a+b fits under the stop; reserved above the verified dictionary
of fewer than 4096 words. Mark anchors ineligible in both directions.
The pins bound each interval, so steps have positive length, cannot cross
a pin and cannot introduce a reachable shorter cycle on a valid path.
Check every changed edge and require the reached cycle to weigh m. The
actual decode in the harness uses stock, candidate verification is local.

B1 skips 4430647 (32.63%) at +1.442 VM ns/m or +0.706 scaled. Stop,
0.4684 below threshold even at c=3.6. B2, no hit voting or interning,
skips 5104534 (37.59%) despite *9653439* pair codes. Raw +1.362 ns/m,
scaled +0.635. At c=3.6 it passes 0.718 scaled, fails raw. At c=2
only 0.116 scaled. Each arm reads and rewrites 4m plus up to 4m gathers
and 96 tagging/untagging pairs. B2 also needs a second 4m destination.
Time includes pin arithmetic and restoration but excludes workspace
allocation and weighted verification. No speedup claim. The A1 dump
explains the word comparisons since the unedited <256 book is literal.

## B3 and B4. Fuse during rank drain, stop

Integrated the pull into the real ranked queue reader. Initialize the
graph once with a nonliteral, poison the 96 pins and preserve their flag
only on eligible writes. Suppress no source that already emits a pair.
A newly written pair absorbs an earlier singleton, so no two pairs can
overlap. Hence all hits now count. Ascending B3 and descending B4 skip
26.42% and 27.50%. One fill, one write and eligible anchor reads and
gathers cost 3.14 and 3.22 times stock, even without counting.
0.322/0.336 net under generous scaling fail, and raw increments exceed
1.65 ns/row. All per-row and pinned checks pass. The second field of
timers in the fused arms already includes all candidate work.

## B5. SIMD expression on an immutable frame

Same overlap and exact checks as B2. A Skylake-targeted build on the EPYC
still costs +1.490 raw VM ns/m (net −0.136 at c=3.6) and +0.580 scaled
(net +0.773 generous, +0.172 conservative). Keep B2 and B5 optimistic
passes, reject consumer spend under the raw gate. A 4m extra live table
and unreachable pair writes would also need repayment. No 10T credit.

## C1. Destructive tape in link storage

Place the existing 19-bit tape immediately past the maximum arena. Split
with exclusive borrows. Use the existing safe byte view. Keep the original
tape limit up to 512 KiB plus 32. Grow the vector to at least 262144 u32
on first request, zeroed by the allocator. This changes growth and first
touch as well as storage. The measured envelope is 14,724,033 shared of
16,147,261 tape bytes, 20.90% of 70,468,365 separate link + tape bytes.
Logical high-water extents per block, not physical touches. All pre-edit
and post-edit exports are identical to stock, including the exact tour
payload, paths and page IDs. Serial through edits median ratio 0.995, whole
1.026, noisy pairs 0.799–1.592 (compilation may have overlapped an endpoint).
C1 earns an extension, not a wall result. Small-strip review risk identified
before extension: when 5s < 1024, cutting the tail can suppress optional
long-word dedup. Preserve the control's available table for that case
before promoting any composition.

Callgrind 3.24 directly identifies 117 ranked constructor and 117 chase
calls. Primary process totals give −399927 LL data fills (−6.99%), of
which −331950 in inclusive construct_ranks, +0.19% Ir. The inclusive top
attempt alone shows −10.58%, excluding the loader and checksum. The
profiler's summary and totals disagree slightly (e.g. stock 5,758,308 vs
5,723,538 LL data fills). Both recorded. Compare like with like. At 64
bytes per simulated fill, scaling the *training* difference by decoded
size gives about 204 MB over ×4, not DRAM. No first-touch or time credit.
One harness startup omitted the rounds argument, panicked before input
and was corrected before profiling.

## C2/C3. Use the ranked column as its own pending result

Before a job's positioned constructor its private vector holds the rank
queues. Only after all interval edits complete, the chase writes backward
from the minimum full page envelope. Finish borrows exactly that prefix.
There is no change to shared scheduling, the fallback tape or a single
spelling instruction. 117/117 queue high waters cover the complete page
bound (33.00 of 75.00 MB union removed). Post-edit links, every live word,
segment order, page identities and used codes byte-identical, separately
and together with C1. pages in the price CSV is now the underlying
allocation length, no longer the bound. See *-extents.csv. The tape tail
line of paired.py is the C1 arithmetic, included even where C2 does not
move that tape. The stocks in the three panels are independent.

| rank path | through edit ratio | serial whole | process Ir | process LL data | attempt LL data |
|---|---:|---:|---:|---:|---:|
| C1 tape | 0.995 | 1.026 | 1.0019 | 0.9301 | 0.8942 |
| C2 column | 1.014 | 0.951 | 0.9835 | 0.8555 | 0.7880 |
| C3 both | 1.011 | 1.021 | 0.9856 | 0.7867 | 0.6842 |

The 2 MiB C3 fill delta inside the attempt is 1,239,877 lines or
79.35 MB per 105.30 MB decoded. This is address traffic in a single
worker model. The Ir drop includes Valgrind counting rep stosb by byte.
One worker eliminates precisely the adversary of long pending queues.
A2 in ten-worker-memory-traffic (PR #4109) saved zero-fills but **increased**
hardware reads and slowed both layouts. The swept scratch, first touch
and ordinary scheduling are risks, not credits. C2 and C3 clear the
development constructor screens, the three individual noisy medians
do not rank wall time. C3 is the leading mechanism on measured traffic.

## C. Four-worker fresh pressure and geometry

Default binaries, fresh processes, CPU quota four, affinity 0–4, twelve
balanced blocks in the order recorded in c-dev.jsonl. Training windows
×8, 842400840 bytes, 936 positioned plans expected. Every arm byte checked
once at this size. Every timed call used four and matched 656d75dad4ad4a25.
Time is in-process, faults, CPU time and peak are wait4 over the process,
including input, hash and release. Paired block resampling (10000 draws,
seed 7491, equal-tail 95%). C1/C2/C3 geometric time ratios against stock
0.840 [0.652,1.079], 0.840 [0.658,1.074], 0.905 [0.671,1.218]. The stock
and C3 sample medians are 1213.65 and 1213.01 ms. No timing win. C3
reduces minor faults by 2788 [2636,2947], even 703 [596,798] vs C2.
Median process peaks 880.2/878.4/872.1/869.5 MiB. Keep C3 for traffic,
C2 as ablation. Do not extrapolate 4-worker faults to ten workers.

Cache sensitivity: C3 process LL data ratios 0.9582/0.7867/0.9832 at
256 KiB (4-way), 2 MiB and 16 MiB (both 16-way). Inclusive attempt ratios
0.9517/0.6842/0.9670. The large value is a capacity effect. At 256 KiB
the chase itself still misses on 4.84 million data reads (stock 4.92).
At 16 MiB a handful of extra first writes to the repositioned pages are
visible. Neither number tells us dirty writeback or uncore traffic.

## D1. Signed widths suppress 136427 equal contacts

Store a matched image's ordinal in its domain's vacant high width half,
withhold that B entry and keep every A link through gap insertion. Once
closed, unlink the recorded A cells. An empty B link stays zero on every
interior vertex. The unique B survivor follows high halves to the unique
A survivor, writing the original letters in traversal order, exactly
the reverse of the forward strip chain. The latter takes the former's
place in B. Equal-contact cycles have no surviving B and write nothing.
Positive and negative lists are untouched elsewhere. The tape bound is
one byte per strip. Decline on a long escape or missing positive order.
Each link half in a dead cell is still in range. All written words point
below the tape ceiling. No change to unchecked reads, joins or spelling.

117 successful projections. The independent stable-sort, binary-search,
two-ring and phrase checker ran before induction. It saw 56,547 open
chains (192,974 bytes), 26,118,972 extra coordinates suppressed. Both
complete exports identical. 1,149,238 → 969,076 meetings (−15.68%),
more than one per suppressed contact, 16.147 → 15.611 MB tape. Setup
ratio 1.387, induction 0.817, through wire 1.041. Inclusive constructor
instructions +1.69%, conditional misses +23.91% in Callgrind. The
missing work reappears in deciding where the matches are. Reject D1,
keep one direct-lookup test under its 8% condition.

## D2. A tape-resident inverse directory

A lookup at (row >> 4) gives an untrusted u16 strip candidate. Validate
both start and width against the source. Each occupied cell was written
and unwritten ones cannot match, even with stale data. The independent
checker accounts for collisions at the cut mark. Same folding and both
exports as D1. The lookup does cut simulated excess constructor branch
misses from 495k to 336k but adds 2.58M data reads vs D1. Setup 1.722,
through wire 1.115, through edits 1.107. Reject.

The census independent of projection in seams.rs also finds 125019 S/S
contacts with one boundary in common. Greedy selection after following
the exact aliases keeps 62823 contacts, 12017940 rows. A left-only arm
would keep 42638. D1's measured removal plus one step per disjoint
unequal pair would be 21.14%. This is a reason to measure a generalized
substitution, not a lower bound on its net value.

## D3. Unequal contacts reach the work target locally and stop

Use untouched endpoints to guarantee each of the 62823 chosen contacts
still has its original width. The shorter side moves beside the longer
on just one order, after it for a shared right edge, before it for a
shared left. Subtract the matched length. The other order and the sum
of terminal widths are invariant. No new arena nodes. Audit both rings
and both full exports. 117/117 identical. Charge the matching pass,
tracking, splicing, and 12017940 additional rows removed. 909267
meetings (−20.88%), setup 1.817, induction 0.798, full build 1.109.
Inclusive construct_ranks retired-model instructions +13.92% and
conditional misses +26.55%. This is extra discovery and repair work,
not only VM variance. End the D forms. Neither 36% aligned contacts
nor a fifth of BM8 removed make the front of this approach free.

## E1. Carry the low-byte column and paired nibbles

All 117 edited blocks use 17 or 18 index bits. Ordered page identities,
tail lengths, every label, follower cycle and links after restoration
exact against the live stock walk. 10,974,498 ordinary literals, 134
other single-byte outputs. 429,856 quanta consume 20,633,088 B counting
partial padding vs 27,160,552 B used (−24.03%). Fixed allocation
−8,249,856 B. The ideal 16-code span replaces 9,059,289 singleton
stores. This need not remove as many machine operations.

Against stock, median over the ten paired totals shows 8.621 ms net
headroom vs the 7.791 ms screen. But the range is −11.18 to +20.40.
The separate medians of headroom and incremental cost give 8.882
minus 1.410 = 7.472, and summing per-block paired medians gives only
5.587. The historical literal ceiling is 6.069 ms even before paying.
This is a marginal optimistic pass. There is no credible speedup yet.
See if the table C3 already reserves eliminates the chain's safe
index checks before downstream spend.

## E2. A real padded table

The table already exists under C3. Borrow 2^bits entries as a fixed
array with the masked index bounded by construction. Keep m separately
for anchors and conservation. On all 117 the checked borrow succeeds.
The first build needed a shared reborrow before try_into. Net 8.725 ms
by the locked within-block median sum. The noisy sum-first median is
7.403. Keep exactly the downstream experiment. These are upper estimates
that do not pay for recovering the codes from nibbles or for spelling
literal spans. No physical prediction.

## Separate end-to-end verifier

independent.rs builds alone, with no dependency on the decoder, overlay
or even fixture.rs. Reconstitute the full last column, stable-scatter
every physical row, follow each retained return and compare its every
byte and successor. Skip all claimed bands. Walk again from the compressed
primary, independently expand RLE1 and check against libbzip2. Separately
walk the edited graph, consume each unique used page and name and compare
with the same answer. Read the header checksum directly at any bit
alignment. C3 training passed, including 6647 edit bytes. This is
independent software evidence, not a separate human or adoption review.

## E2s. Reject the packed product

117 ordered page sequences and all bytes agree. The real 48-byte
products shrink reads in emit from 59,808,690 to 48,331,676. But
extracting the exceptions more than doubles simulated conditional
misses there (×2.118), adding 9.68% instructions. The inclusive
attempt costs +3.75% instructions and +1.37% LL data fills. Median
paired serial emit +11.88%, whole +2.43%, with very wide dispersion.
Neither rescue threshold passed. Stop. See raw/e2s*, export-e2s,
cg-e2s. The separate independent verifier also rejected all six direct
mutations to primary, successor, pre-edit label, program code, edited
dictionary and final answer for C3, with the expected reason (negative.txt).

## Checkpoint. The counterfactual changed

During this investigation the existing, separately registered #4161
trial returned. Read its archived result directly, verified the bundle
and import hashes (frame_control.py, raw/frame-control.json). Its verdict
FRAMES, pooled ×4 ratio .92704 [.92493,.92916], −9.040 ms, −287.40 MB
reads, −376.12 MB writes, −5149.5 faults. These numbers belong to that
trial, superseding the *pending* status above. This is neither our trial
nor our implementation. Do not add any C2/C3 or stand-alone lazy saving.
The trial's base and cb1d3f1 have identical src. Use the exact imported
FRAMES against all subsequent composition candidates. No hardware access
or change to the owner's status or registration.

FRAMES already spends queues on page codes and pools vectors. It retains
a standalone Words loan and clears resized links. This leaves an
independent question about the *temporary phrase object*. A loan lasts
from before seating to after edit although its contents die at seal.
C1 had a distinct locality effect against stock. Test whether it survives.

## F1. Incremental locality, adverse serial cost

FRAMES pre-edit digest identical to stock. Actual framed pages
are 1024 names per full frame (vs 256 in the old tape). The exporter
marks these differently and reads the frames themselves. Direct F1
matches the imported control pre/post, 117 ranked programs, 19,716
pages, independent pass. The warmed one-buffer serial comparison is
unfavourable in all six pairs, median +10.49% through edit and +20.10%
whole, and +21.37% even in the unchanged writer. The tail of the
simulator process overlapped the start of pair zero. Keep all points.
This fails the time condition.

The other gate is open. The measured 2 MiB LL fills fall by 26.0%
inside induction (including seal), 44.6% inside wire and 12.21% for
the entire attempt at +0.28% instructions. The monomorphizations
inlined differently against the old driver. Count attempt_with once,
seat, induced and wire separately (all 117), don't add nested functions.
Process-wide −7.55%. No DRAM claim. F1 eliminates 117 loans and the
corresponding gives in this serial trace, not 117 physical allocations.
Use a zero-allocation control and see how much of the effect survives.

## FZ, F2. Separate allocation and lifetime

Each passes the same exports and full independent check. FZ removes
most seat instructions, giving only −0.77% attempt fills on its own.
F1 over FZ removes 35.1% of combined seat + induced + wire fills
(510811 vs 786895) and 11.52% in the whole attempt. F2 actually puts
the tape immediately past live nodes after positioning has finished
with the temporary guide. Narrow requires four words per live node.
No node is allocated after direct positioning. F2 vs F1 is −0.46% Ir,
−0.78% attempt fills. Prefer F1 per freeze. Control for LL capacity
undoes the encouraging part. Against FRAMES at 256 KiB and 16 MiB
F1 only saves 0.35% and 0.73% of the full attempt's modeled fills.

All 52 fresh W4 processes returned the same 842400840 bytes and
digest (each preflight also checked bytes). The 12 balanced blocks
give F1 −669 [−789,−550] faults vs FRAMES, −319 [−484,−182] vs FZ.
Time ratio vs FRAMES 1.162 [.933,1.473], peak .9973. The live split
does not improve this. Keep a narrow locality result. Reject a standalone
nomination, prefer the unchanged frame control for the next construction.

Attribution clarification. The low/high planes in E recapitulate the
nibble representation measured on 0.5.31 (regword-elim-split-literal-osf/
nibbles). The 0.5.39 request here charges it on C3's existing padded
links, with paired nibbles and a new safe merged spelling. That loss
confirms the prior stop even under a favourable storage assumption.

## G1 and G2. A backward constructor with contiguous band transfers

The earlier LF controls looked up bands at run pace. Here each 256-slot
chunk is assigned when the old one cannot take a whole run. The front
writes the address at U[i] instead of i at Q[x]. G1 writes u32 and
G2 writes low u16 and closes all active chunks on a high-bit change,
retaining the boundary in i. The replay shares the chunk maker and uses
an independent rank-epoch boundary plus 16 spare slots in the scattered
G0 control. All 7,081,402 thin input events reconstructed from Q + strip
barriers, lengths <=16. All 13,580,276 pre-edit commands checked in
both directions per repetition, slot uniqueness, full reachability, root
and conservation exact. The first one-round sanity output is also kept.

Savings by sum of within-block paired medians +11.778 and +7.845 ms.
The sum-first sensitivity capped on control wire is +11.945, +8.699.
G1 spends 116.81 MB nominal intermediate space vs 92.19 in G0,
G2 spends 99.25 MB despite the narrower names, due to 4.03M slots of
slack. These are sums over blocks, excluding the fixed tables and unused
capacity of the reusable harness allocations. Raw front Ir falls by
22.40 / 35.20M. But even leaving edit and output free of any surcharge,
the wire costs 39.79 / 56.64M vs the actual 30.29M allowance. Net
12.90 / 8.85M. The control's negative capped net in incoming.txt
is the amount of its price disallowed. Reject both. G2 loses 16.85M
vs G1 in link conversion, and it retains another 2,346,496 slots
on 16-bit epoch changes. Try to recover that part.

## G3. Displacement columns, stop

A consecutive run carries just one signed displacement X−i. Positive
distance is greatest at chunk birth, negative distance tested at every
append. A stale cursor is replaced. Eleven blocks still exceed +32767
because of wasted slots and restart from the original run sequence.
The time includes those restarts and saves only 3.527 ms by paired
block medians. The reported nominal pages field on refusal uses the
post-retry chunk count and G3 widths, not a peak or a credit. Check
each pre-edit link, including fallbacks. No RLE or writer spend.

The first scorer failed its 117-calls assumption (raw/displace.txt).
The same binary called the forward kernel 128 times, and the inverse
copy 106 times. Replay only the 11 refused trials with that identical
binary, so each forward routine runs twice on identical work. Subtract
half the retry-only instruction counts from the combined control
and debit that to G3. The resulting 196335653 + 46377673 control
matches G0 before the change, exactly. Net −30.465M capped Ir
(raw/displace-final.txt), against +33.55M needed. Even a free forward
retry wire fails. End this orientation.

## H1 and H2. Offset scarcity

Cold construction replay on each real post-edit FRAMES book, with ten
hot rebuilds. 12,690,596 eligible 1..15 visits, 889680 others. H1
covers only 75.87% of all visits. Its long payload also spends an
extra MB on headers and padding. H2 replaces the long addresses by
compact descriptor IDs. This models all extended bodies in one contiguous
vector, priced as a copy in the standalone harness. 76.51% coverage.
The 18 remaining failures all need 18-bit targets and run out of short
addresses before the sentinel. See h-width.csv. The nominal book costs
in h1.txt and h2.txt include their usize remap, the original ordinary
dictionary still exists on top. Both fail.

## H3. Ranged short words fit

116/117 dictionaries fit even after editing, 98.91% of visits,
12,335,184 short and 1,096,636 extended. Block 52 needs 1,413
extended names in 1,024 slots. The original graph keeps it. Standalone
builder cost 2.319 ms median across ten warm rebuilds. This experiment
makes the semantic width and addressing question real but leaves
rewriting the bands and serving RLE out. The nominal representation
plus standalone map is 1.354 times the ordinary book. H3 earns the
integrated price, no writer yet.

## H3. Failed integrated check, do not price

The first integration passes libbzip2 exact output, CRC and the independent
LF verifier (105300105 bytes, 210 blocks, 117 programs with 13580276
visits). But post-edit cmp fails at byte 38125956. Block 52 starts at
222 extended words, fits the address space and only overflows *during*
editing. Returning None then takes the fallback front and a different
page layout. Block 61 also takes the original path early (positioned
eligibility is stricter than final geometry). Preserve this version
and receipts. Restore the exact original graph *inside* the priced
boundary on a late overflow. Count actual admissions again.

## H3 through edit

Matched non-inline builder, shelf through actual RLE, training runs, all
pre + post exports now identical in ordinal coordinates. Both refusals
pay through this point, including restoring the one late overflow.
115/117 eligible, 13341710 visits (98.2433%), of which 1087396 extended.
Old plus new preparation raises the book from 7.45 to 12.28 MB over
admitted blocks (logical length, auxiliary capacity still extra). Builder
+24650902 Ir (+9.26%), +82089 simulated LL fills (+9.52%) and +129739
predicted conditional misses. Extremely noisy VM timing, 0.92 through
20.00 ms paired surcharge. Median 12.36 ms against 30.65 ms hot deletion.
At 6 and 16 instructions, 74.56M Ir room paid. At 9 and 36 instructions
only 16.04M. The optimistic gate passes. The other case would lose.
The raw whole, program, emit, and later trace in these harnesses include
an artificial inverse translation and validation. Do not score those.

## H3s. Stop after direct emission

All 13.58M pre and post units exact, including the actual encoded
pages and the two ordinary fallbacks. 57810 direct address parts,
1035 old parts (the two counts need not sum to the old number of
AVX calls, which excludes careful tails). The ordinary capture in the
same job clears book eligibility even after a refused ranked attempt.
The vector prefix uses a checked window and has space for any short
suffix of at most 256 times 15 B after its last extended command.

Serial pairs 0.789–1.236, median whole 0.944 but emit 1.012. Inclusive
attempt +8.52% Ir, +2.36% LL fills and +20.94% predicted conditional
misses. Inclusive emit_pages has 2.92M fewer data reads, but +70.38M
Ir and +985441 predicted conditional misses. Neither thought experiment
predicted actual code. Extra checks, long copies and the extra long
class are real costs. No component funds another writer. End H.

## Checkpoint

Readback in 1c559f697 (#4162) now confirms the pinned FRAMES evidence
and the records guard at 1.0127. No src changes versus cb1d3f1.
No adoption or new timing attributed here. Any later registration
must account for the separate 0.5.40 work, B5, the tight records
margin and the address-space and reuse obligations in that readback.

## I1. One record, two live positions, one reverse reference

The gap projection emits this structure directly. Tails of the active
orders, A on L and B on F, now have distinct slot names. Each A position
has three words, holding the B name, width, two predecessors and payload.
Word zero in slot k belongs to B at k and names its partner A. Initially
A and B names agree. For unequal widths, the surviving frontier's two
names become the just-consumed A and B tails. Its occurrence behind
the product cannot be consulted from that side while the product
remains. If reached via depletion of this side's order it must also
be the opposite frontier by equality of remaining mass, handled before
any use of a stale record. More directly, on each unequal step the
next load is the distinct predecessor of the exhausted position. That
cannot be the newly reused position. Both frontier fields of the
survivor are authoritative in registers. A tie leaves no survivor.
The final B walk writes forward A links in the unused high halves
of the inverse index. A and B are both out of active mass on exit.
The new code is safe Rust. A 14-bit address is admitted only under
both the original worst-case count and an already present array.

Independent explicit lists, uncompressed path vectors and payloads at
every meeting and final node agree. 257039 A-first, 504330 B-first,
387869 ties, no self encounters. 309148 surviving nodes. All exports
including RLE and pages unchanged. A separate unit-permutation check
does not implement the meeting algorithm. For two to seven slots, widths
one or two, every permutation at every shared internal cut, 2748842
checks including 1298304 with disjoint cycles, no mismatch. The original
test unwrapped a deliberate worst-case extra beyond this enumeration.
The disconnected 1 vs 32768 rotation exhausts flat storage. The amended
test derives the exact last successful stop, 524031, and requires that
specific refusal. Other wide and cold cases match.

Serial induction ratio 1.196, through edit 1.138. Inclusive induction
Ir 236401691 (+4.94%) despite 4361538 fewer stores. The new meet
including B settlement uses 133.49M Ir. Replayed with instruction
addresses, same total, exactly reconstructed. 14.89M of its own
35.40M data references go through the stack. The composition region
alone is 49.51M Ir, 20.77M references plus 8.49M Ir in cold callees.
Of 821236 nonempty joins, 738838 use the two overlapping copies.
In the fast case the emitted code spills two 16-byte halves and
loads them back, in addition to saves around lengths and publication.
At 36.0% of even the 41.40M stock loop references the stack charge
earns one repair. Keep the rejection on the original.

## I2. Overlap copies reduce references, stop on work

The direct transfers use copy_within. The source prefix of the second
word ends no later than the first destination. Each size and offset
is checked. Same 117 meeting traces, all exports and 2748842 exhaustive
cases, including the same refusal on the extra wide rotation. Through
edit 1.217 paired median. Inclusive induction +3.63% Ir against FRAMES
and 76.79 vs 83.58M references (−8.1%). Inside meet incl. settlement
130.53M Ir vs 133.49M in I1 and 35.54 vs 38.64M references. Stack
references actually increase to 15.98M. No third I trial. Six
constructor designs remain.

## J0 and J1. Use the future graph to hold every symbol

The direct compact reader writes all symbols as before, via a safe
chunk sink into an initialized u32 allocation viewed temporarily as
bytes. A borrowed column has a lifetime, even when returned in a
CompactSymbols. The new reader shares the parser and decode_runs. It
preserves the position-256 patches and charges every byte in both
controls. Existing owned jobs and the public stream retain owned
storage. edges_as_bytes_mut is a pre-existing safe API with an
unchanged body. No new unsafe operation or allocator conversion. Once
retired, the borrowed slice cannot be read again. An error means the
same whole input is reread as in FRAMES. J0 gives the vector back to a
separate shelf. J1 passes its ownership directly to the graph. Neither
uses the pending page frames for a new purpose.

117/117 real pre-edit and captured objects unchanged, directly checked
including pages and every independent LF return. All 12503500 symbol
bytes fit in the future graph, 99.17% fit even within its initial node
bound. 2 MiB LL inclusive attempt 2503463 data fills vs 3211784 FRAMES
(−22.05%), 2819753 F1 (−11.22%) and 2810594 J0 (−10.93%). +0.30%
Ir vs FRAMES, −0.01% vs J0. The threshold passes, but only −1.33%
at 256 KiB. Capture the 16 MiB result separately. For a scale only,
708321 fewer fills times 64 times the ×4/evens decoded ratio is about
361 MB, subject to both sharing and traffic exposure. This is a cache
trace, in particular a data write miss is not a measured memory write.

The first cargo test build found four test fixtures still constructing
a vector directly or extending one. Give the vector to the new column,
or explicitly extend its owned vector. No assertions changed. The same
isolated source now passes cargo check --tests (one dead-code warning
for the test push helper in the non-test library).

### J | serial time does not carry across

In the 16 MiB model J1 reduces LL data fills by 1.00%. In six paired
serial processes the median constructor and whole ratios are 0.82751
and 0.84688 against FRAMES, but 0.89182 and 1.04188 against J0.
J0/F1 0.95035 and 0.90753. Emission moves even though the code and
product are intended to be identical. Do not attribute this wall
difference to a particular stage.

All 12 balanced W4 even ×8 groups complete. Per new process, J1 sees
685 fewer minor faults [618,759] than FRAMES and a median peak ratio
0.99729. Against F1 only 32 fewer [−131,203]. Whole geometric ratios
0.99856 [0.77333,1.27550] vs FRAMES, 1.02603 [0.81747,1.27302] vs
F1 and 1.10666 [0.84185,1.41774] vs J0. Neither fresh result resolves
the sign of speed. Need to see if sharing destroys the 2 MiB effect
before deciding on the physical question.

### Controls at 12:06 UTC

Refreshed brief. master 44072e6c3bb9691c146443fc556a46bc4b82edb1
adds analysis only after #4162. The inversion build / size / apply
comparison and strong discount on paper forecasts of novel operations
in its 29 Dec journal are relevant. Keep both measured prices and
best-case room explicit. Compared #4163 b1dc417de5fd1eb0350bc30f8fabdf68209d9e20
to the exact FRAMES arm. Changes are tests in runs/ranks.rs and
placed/contiguous/budget/pooled_budget_tests.rs and an out-scratch-flat
cfg in open.rs for non-default builds. No default path algorithm change.
The live production lease is separate. Keep the measured control frozen.

### J1 fails the first shared test

Quantum 25000, total data fills 4571246 J1 against 4759662 FRAMES
(−3.959%) and 4535149 F1 (+0.796%). Already fails the frozen gate.
Do not choose by the second quantum. Keep the real page exchange,
code and symbol kernels of this control fixed in the next diagnosis.

### Shared capacity, final

Both scheduling groups calibrate directionally, reducing simulated
data fills 22.39% / 22.17% and dirty evictions 28.09% / 29.69%
for FRAMES over base. They disagree about J1 over FRAMES. Data fills
−3.96% / +3.05%, dirty −3.06% / +3.50%, instructions −0.41% /
−0.19%. J1 over F1 increases fills and dirty in both groups. F1 alone
gives −4.72% / −1.67%. Each trade at this scale is smaller than the
uncertainty from interleaving. The totals/summary event attribution
difference does not explain the sign change. In all cases sums of
instruction and data misses recheck against the log and every job
returns the W10 route and correct length and hash. The native brk
limit warning inside Valgrind can change allocation layout.
No incremental nomination on either, even if the second accounting
method is more favourable.

First marker trial on three bytes agreed about boundaries. A modify
must read before store even if it opens a line. Corrected before
pricing, then checked the compact stream by byte expansion over the
small decode and 200000 generated accesses (crossings, loads, stores,
modifies). Retain the first write even after many copies of a read.
Five ill-formed traces refused.

### Review preflight

The ungated J1 Cargo library on this four-CPU-quota, five-CPU-affinity VM
has 361 pass, seven ignored and one failure. The host topology assertion
read five cores of four CPUs. The very same executable, pinned to CPUs
0-3, passes that assertion. In addition J1's minimal build failed to find
the flat-tour module. FRAMES minimal passes. No change to measured J1.
Develop a separate cfg-gated loan for compatibility and run the full
default suite under quota-matched affinity.

The independent Rust cache accounting and Python ordered dictionaries
agree on all counters, including conflicting sets and all three eviction
and clearing policies. Three invalid binary streams per test refused.

### Review, recovery from complete overwrites

compat.py reconstructs exactly #4163 at the pinned head for the control.
It also applies the three small diffs to a copy of J1 with loan entry
and reader restricted to the x86_64 front-ranks configuration. In this
copy both arms build minimal, flat only, front-ranks and default. Two
J1 configurations without front-ranks additionally warn about an unused
Relaxed import. No claims about speed or about the minimal build of
the original. The isolated defaults still use the measured tree.

A separate harness asserts the loan uses the very pointer read by the
front. At (1) handoff, (2) after wire and (3) after edit, fill the whole
arena with a5 and return None. For each cut 117/117 transfers on real
Open jobs force 117 rereads. The same worker then plans the block again
with its actual refused flag, still correct. Also interposed the flag
before handoff and before the entire job, and tried 0, 1, 150, 696
frames against 2371. The first three never retire a column, 696 retires
all. Each of ten settings returned 420 exact blocks with the expected
checksum and libbzip2 bytes (one pass plus one immediate reuse).

### C3 confirmed only against 0.5.39

Both shared tests pass against stock. In order 25000, 100000, Ir
−2.56% / −2.31%, LL data −16.83% / −12.66%, dirty −18.24% /
−19.41%. Against FRAMES fills increase 7.15% / 12.22%, dirty
increases 13.70% / 14.62% despite Ir −0.87% / −0.59%. Replacing
FRAMES with C3 is rejected. Keep the original stock question as a
diagnostic control only.

### Negative controls

The C3 negative-fixture generator first refused the flagged 1024-code
page count in FRAMES before mutating any data. Its reader now accepts
96 or 96 with precisely bit 30 set, consistent with the serialized
format. The independent decoder rejected all six corruptions again on
J1 at their intended signals, including the payload, pages and CRC.

### Stopped at the owner's checkpoint, 12:28 UTC

No further candidate. The complete default J1 unit and integration run
under the VM quota passed 455 tests, nine ignored, 28 test binaries.
The earlier unrestricted topology failure remains in the record.

The opportunity census already in progress finished. For complete
page-aligned groups of 2/4/8/16/32/64 names an unlimited exact lookup
of earlier aligned groups covers 90.99/30.71/11.54/4.78/1.52/0.25%
of visits. Earlier unaligned sources (even across pages) raise the
8-code share to 33.34%. Restrict that to a source beginning at either
adjacent rank and already complete, and it is 28.14%. Requiring the
unit difference through every step gives 25.00% of visits and 17.94%
of output. Each statistic uses the actual edited labels within one
block only. There is no free index, readiness information, unaligned
probe, copy, CRC or elimination of chase. No online version was built
or costed. Preserve this as a censored observation without a forecast.

### Last running parity panel

damage.py recuts four large training blocks without changing their bit
payloads. Adds the widened fixture, periodic, dense, 256-byte alphabet,
long RLE1, boundary and mixed streams. Compares clean streams and
duplicates to Python bz2 and lbzip2, then changes primary positions,
headers, flags, CRCs, tail lengths and random bytes. 1639 inputs, 1520
distinct. Each of stock, FRAMES, C3 and J1: 3278 calls at one and four
requested workers, 110 successes, 3168 errors, 64 independent clean
oracles. All output bytes, route counts and exact debug errors compare
identically, SHA-256 91963d212e3f0cc430a0e6abc25dd0148e27e3dc5e547b1ceefdef3c6b4d3863
of the full length-framed record for each arm. The raw CSV streams
are also identical. The reader-only comparison inside J1 includes
953 successful first blocks, 25 ends, 538 failures, 51725749 symbols
and 29928 position-256 patches. Same bit cursor and overrun. These are
finite differentials. The held-out and physical questions remain open.

### Final stock receipt

The already-running stock Lackey call reached both marker stores, passed
the post-call FNV, used ten workers and returned all 105300105 bytes.
382 full counter intervals and one tail. Between boundaries 1154284744
instructions, 240367285 loads, 158165730 stores and 2621589 modifies.
417137838 line encounters before folding adjacent repeats, 306959420
compact records. The 2455675360-byte uncompressed intermediate has
SHA-256 4ad26811b0c21d3931dd3a6e909f905c886f0b2a2e32fd7b2f6561a8caed872d.
The branch keeps interval counts, route, hashes and the replayable
reduction. Compressed intermediate remains in scratch. The outer loop
was deliberately stopped by its existing non-overwrite guard on the
next path. The temporary directory used for that guard was removed.
No subsequent arm started, so there is no new relative comparison.
