# Inverse design notebook · 12 December 2026

Independent investigation. Base 508282764, journal through 314b525d2. No relay
turn, live claim substitution, production edit or workstation spend. Keep
this record and raw observations on the isolated branch. Original horizon was 13 December
08:42:47 UTC. Later extended by the owner to 15 December 17:27:50 UTC, subject to the active execution deadline.
Hardware needs separate review, registration and queue entry.

## Starting constraints

The historical [matrix](../../docs/journal/2026-11-24-algorithm-level/ideal-parts/results/full/README.md)
has an S×C difference of differences of −0.28 on log wall at 8 workers. The
current frontier calls the matrix stale. The [hybrid analysis](../../frontier/DECODER.md)
gives a maximum as a necessary condition, with backpressure, ordering and
concurrent rates still to pay. In particular a reader folding 8-byte words
in order must sustain 27.96 GB/s for 30 ms, 20.97 for 40 and 13.49 for 62.19.
At [4.905 GHz in the pool comparison](../composition-probes/oracle-crossing-composition/pool/findings.tsv)
these allow 5.61, 7.49 and 11.64 cycles per 32 bytes on that one thread.
The [10T bandwidth](../composition-probes/i9-bandwidth-budget/findings.tsv)
of 32.95 GB/s is a corrected read-only second attempt. Single-thread
21.07 GB/s was for DRAM. A short reused loan may stay on chip.
Do not charge a whole output writeback by fiat, or suppose that sharing
dirty cache lines is free. Compare lending with local reuse.

The [SCMa0L contract](../composition-probes/oracle-crossing-composition/faithful/README.md)
is the anchor. Replaying a prebuilt destination or a CRC action with no
proof of its constructor is a diagnostic. Separate spelling, RLE1, CRC,
lend and full-byte fold from trusted supplied data. Track the number of
times the decoder must *distinguish* positions separately from output volume.

## Candidate 1 · two colours of the lap

Start with two independent streams, a compact sequential literal source
and a table of reusable substrings. A packet advances both cursors by
small integers and emits two overlapping wide writes. Ask which observation
would suffice. Colour a step by whether it belongs to an L run wider than h.
A maximal wide excursion is shared over a band of the partial translation.
Short excursions can instead be charged to the literal source. Maximal
remaining literal islands can be emitted without a decision per letter.
Take the marked linear lap, including its broken first and last pieces.
The key unknown is the population of *changes* of colour after removing
short excursions, and the joint price of literals and table, not just r.
This changes the valuation of routes, even with the same underlying strips.
Compare [writer](../../docs/journal/2026-12-12-two-stack-direct-output.md)
and [disclosure](../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md).
Avoid searching for globally optimal positive shifts or replaying donors.

### A · structural screen, frozen before census

On all 431 pinned blocks once, h in 4,8,16,32,64 and minimum wide length
in 1,4,8,16,32. Determine maximal coloured pieces from L and primary,
in forward order, without consulting the independently decoded bytes.
Partition each surviving wide spell and literal island into chunks ≤32.
Count packets for both independent and paired emission. For the first
screen charge 4 bytes per independent chunk, literal bytes and the bytes
of each distinct surviving wide spelling once per block, plus 32 bytes
guard per block. This price allows arbitrary reuse with byte offsets.
Count guard/metadata separately for actual arms. Advance if any arm
represents ≤45% of pre-RLE1 volume with ≤1 independent chunk per 13
bytes and ≤25% literal bytes. Select least bytes among passing arms.
Otherwise state which inequality fails, reconsider the valuation.
No wall inference. One census, repeat for correction or verification.

A result · PASS. The selected (8,8) gives 75,157,027 B, of which
25,333,247 literal, 13,756,884 reused pool and 9,013,276 four-byte
commands plus guards. The output is 209,706,557 pre-RLE1 bytes. At
1,909,096 pairs including terminal fragments there is room to make the
long copies implicit. The count obtained by charging max of the two
chunk counts is only a statistic. Executing such pairs alternately
would interleave the two words incorrectly. Keep independent chunks.

### B · supplied lap, frozen before timing

VM diagnostics, not a forecast. Use four distinct copies, all 1,724
blocks, no sharing across copies, verify against libbzip2 outside timing.
Use safe Rust, root scan and MTF then dense reference for the supply.
Charge every chunk, RLE1, block and combined CRC, ordered materialisation
and same wrapping eight-byte consumer as 4203df92. Time a repeated warm
process with reused buffers, including worker launch/join for pools.
Use one thread locally and three workers plus the caller (4 CPU quota).
Compare independent chunks with a one-step-per-return supplied code
control (h=16, no island folding, independent 32 byte splits of long
words), also pre-expanded pre-RLE1 bytes as an explicit diagnostic.
This is a matched local reference, not reconstruction of the physical
decoder. Form both words by the same cut convention. Alternate a full
per-block RLE1 buffer and a direct output with dense RLE1 scan in
place. Seven randomised rounds after parity pass per cell. Compare
paired medians and report all values. Invalid on any parity or fold
failure. Seek ≤0.8 of the matched code control at equal scheduling and
finish and report even if it fails. Check whether the best floor sits
within 20% of the matched byte diagnostic. If so focus next on why
materialisation/consumption dominate, else inspect command economics.

B result · PASS. Raw [timings](screen.tsv) and [build sizes](screen.log).
Run summary.py screen.tsv for paired ratios. Median paired ratios 0.593–0.711
vs the return stream and 0.848–1.073 vs the supplied pre-RLE bytes. The
fastest island cell (3 workers, separate finish) took 158.799 ms median
on this VM, with a wide 136.817–220.164 ms range. Control takes 227.956 ms.
The supplied *larger* source can lose. Every parity pass compares raw
output at the ordered reader and all timed passes verify fold and CRC.
The 300,628,108 bytes of logical input (plus 124,128 headers) occupy
343,789,022 bytes capacity plus headers. The comparison prices commands,
not the original production implementation. The shared control
cuts just after a thin letter in forward order. No cycle tracking,
MTF, construction, reordered segments or speculative scanning are paid.
Reusing Vec allocations still pays resize initialization on growth.

### C · change cache ownership, frozen before timing

A single consumer needs a succession of **loans**, not necessarily a
fixed OS thread. For a transferable, stateful synchronous consumer,
pass exclusive state to the worker that owns the next block. Keep
the *same ordered call* reading the entire block after block CRC. No
commutative reduction, prefetch of subsequent consumer reads or shared
output. A stateful fold is intentionally mobile. This does not support
an arbitrary thread-affine caller and is not a drop-in BufRead. A fair
fixed-reader counterfactual is in B and will run alongside it.
Use the same full ×4 parity, timed fold and CRC requirements as B.
Compare workers=3 + fixed consumer, workers=4 with mobile consumer,
and mobile workers=3 (resource control). Compare all three
representations with a separate finish, seven shuffled rounds using the
same process. Fix one outgoing block per mobile worker. Test also
whether a single buffer's cache reuse is worth absorbing the RLE1
compaction overhead (in place, island arm). Restrict to valid streams.
A paired median ratio ≤0.9 vs fixed using the same finish justifies
further testing, otherwise quantify the obstruction. Report the 3-worker
ratio to separate mobility and extra worker effects. Test a new schedule
if ordered waiting dominates. VM only, all stops local.

C result · STOP on mobile single buffer for the island evaluator.
In mobile.tsv 3 = fixed plus three workers, 13/14 = mobile with three/four.
Median paired ratios for islands (13 then 14) 0.977 and 1.073 separate,
1.238 and 0.979 in place. The large byte diagnostic alone reaches
0.874 on 14. This is compatible with the cost of losing the second
outstanding loan as well as with cache differences. It does not identify
a cause. Each lap must now wait for the whole preceding callback before
its worker can start a new one. The unmodified controls and 198 small
blocks invite a different schedule. The preceding criterion does not
support prescribing mobility.

### D · certified count cursor, frozen before timing

If an earlier computation recognises quartet counts, supply only their
locations in the tape. Carry the actual count byte in that tape and read
the repeated byte from the most recent write. Replace just the count with
that many copies. No full output staging, rerotation, length prefix or
replay. RLE1 classification is supplied, expansion and CRC are paid.
Use the ordered parser to supply the cursors now. The diagonal result
gives a separate route on certified single laps. No inference about its
price. Pay a fixed source range per cursor plus any additional commands.
Compare the same (8,8) representation with dense finish in B. Include
a single reused buffer in the one-thread case and paired fixed reader
plus three workers. Test replacing the worker→reader loan of a whole
900k block by batches of consecutive blocks with total encoded size near
900k, including runts. Require strict order, materialisation, same fold,
byte and CRC checks on the full ×4, seven shuffled rounds. Advance a
transformation on median paired ratio ≤0.9 vs separate finish with
individual loans. Price any interaction directly. Time generation
separately. Print occupancy in bytes. Inspect the fixed reader's
waiting time using a clock around each receive. This changes scheduling
and overhead, so rerun the baseline in the same instrument.

D result · PASS. Ordered, grouped, real count expansion from supplied
cursors cost 91.765 ms (median seven, three workers and one fixed reader,
VM), with 33.740 ms median inside receives. Individual loans 100.620 ms,
dense individual loans 208.198 ms. Median paired ratios to the latter
0.507 and 0.529. Grouping alone 0.807. The non-wait portion is not all
consumer compute, and the wait term is not all useful worker compute.
Serial individual 135.493 vs 234.945 ms, ratio 0.606. See ownership.tsv
and diagnose.py. The direct arm has 36,091,424 four-byte commands, a
156,415,692-byte source (including guard), 48,116 eight-byte cursors
and 165,504 bytes of headers. Capacity and output allocations are in
ownership.log and the TSV. Building this tape by first obtaining the
dense lap is a dead end. On one copy, dense reference with MTF 8.316 s,
recording tape 458 ms, classifying counts 205 ms, attaching stops 20.6 ms,
outside timed replay. These are single diagnostic observations, exclude
scan and do not predict a different construction.

### E · a subsequence on which RLE1 commutes, before data

Question left by D: must the supplier know any accepted count positions?
Within each maximal wide spell choose an interior [i,j) of length ≥8.
At a cut require adjacent changes x≠a | b≠a, where x,a are just before
and b just after. Apply at both cuts and also require a≠d for the first
letter d following j. Choose the longest such interior (earliest on ties).
No inspection of quartet status inside is necessary. Number equal
interiors by exact bytes. **Leave the first copy in place. Delete all
later copies.** Nothing else moves relative to anything retained.

After consuming x,a, parser state is idle or one a or possibly one a
after x was a count. It cannot be pending. The next different letter
started from this state acts as if from idle. Thus the two cuts in the
original and the joined cut after deletion are safe. The conditions are
local to one spell. At least two letters remain on the left and one on
the right, so simultaneous deletions cannot erase each other's guards.
In particular the shorter string has exactly the same accepted count
status on retained positions, and every deleted count is an image of
one that remains. This includes counts 0, 255 and competing quartets,
with identical unfinished-tail status. No claim for arbitrary cuts.

Give each retained source segment (interior or literal gap) its list of
uses, in units of output commands. Segment length s costs ceil(s/32)
commands per use. The k-th raw byte of a segment, zero based, has a
trivial inverse at *every use*: add k/32 rounded down to the use's
first command and take lane k mod 32. So expanding just the shorter
string's sparse count list suffices even if a quartet crosses many
command boundaries. The sum of fanouts paid is exactly the number of
true full-output count bytes. Look up only these positions. Never
gather a dependent word per step to test seams. The receiver pays for
the directory and the sparse join. This responds to the selective
contraction obstruction with a bulk residual, and differs from precompiled
five-state RLE1 actions or requiring the physical BWT row of a count.

Test all binary words to length 14, every legal single cut including
unsuccessful parses at the ends, and stress multi-cut, periodic and
adversarial counts, then compare the complete ordered count list on
all 431 pinned blocks and outputs against libbzip2. Structural target:
shorter string ≤25% of n, logical commands + directory + source ≤50%
of n using 32-bit coordinates (include tail guard, report headers).
If missed, keep the theorem and identify the dominant expense.
No timed comparison yet.

Physical preparation separate from this attempt: PR #3053 at
3acd4f7f594d89ae4105f8dbb266320b400c1ae8 passed full local smoke.
Continuation decoder-composition--island-loans-i9--review-3acd4f7f
declared for independent review. Lease released for independent work.
There is no queue row, signal or evidence yet.

E result · PARTIAL / SIZE FAIL. 56,320 legal cuts on binary words to 14
plus 1,340 repeated inputs, all correct. All 431 blocks, 209,706,557 rows:
the 45,209,399-byte subsequence (21.56%) has 6,195 accepted counts,
lifting to all 12,029 accepted counts. The explicit directory consumed
8 × 1,876,568 + 4 × 3,539,463 = 29,170,396 bytes. With commands and
guards the 108,971,631 bytes (51.96%) miss 50%. No waiver.

### F · the forward program is its own principal inverse

All references point back to the first occurrence. Therefore at any
source byte p its primary command is the first whose end exceeds p.
Store just a cumulative maximum end per 64 commands. One lower bound
and at most 64 probes find that command. Give primary commands one
spare bit for membership in a repeated core. Only if set, do a second
upper bound on the sorted list of **secondary core starts**. This list
needs only the ordinal of the first command of each later use, the
source key is in the command itself. The predecessor at p is exactly
the start of its own core by disjointness. Every equal key gives one
more image. Reverse iteration stops at the first different key.
O(ceil(commands/64) + number of later uses) 32-bit words. If sorting
is too expensive one can emit equal-key ranges directly from per-core
use lists in source order. This is a different index, not an E retry.

Same structural targets as E. On the same parity tests charge a SIMD
scan of the subsequence, finding the true edits, inverse lookup, sorting
the resulting command/lane positions, spelling with edit bursts, CRC
and delivery. No supplied count information or count-conditioned cuts.
Compare with dense finish and supplied cursors on this same book,
seven paired rounds, one thread and 3 workers with fixed ordered reader,
grouped schedule from D, using the same ×4. Measure the combined cells.
Seek ≤0.85 paired median vs dense and ≤1.25 vs supplied in each schedule.
Track sizes, copy counts, errors. The oracle still provides master,
dictionary identity, use order, coverage directory and aliases.

F result · PASS on the prospective structural and local median criteria.
Maxima 135,378 and secondary heads 1,663,326 give 7,194,816 bytes,
cutting the E directory by 21,975,580. Total 86,996,051 plus 62,064
headers per source copy. Master scan recovers 100% of edits without
their supply. See recover.tsv and ratio.py (modes 0 dense, 1 positions
supplied, 2 recovered). Ratios vs dense 0.8341 (one thread), 0.8417
(3 workers plus reader), vs supplied positions 1.2036 and 1.1060.
These are medians of within-round ratios. The seven-round VM data
include serious outliers (dense pool maximum 541.63 ms). Even the
direction of the ratio of medians vs supplied in the pool disagrees
with the median paired ratio. Treat as viability evidence only. No i9
inference. Raw timing keeps comparison supplies allocated, including
the unused positions in mode 2. Only mode 1 reads those positions.
Group output grows in place. The scan reuses the existing AVX2 count
finder via a scratch export, and all offsets and guards are checked.

### G · ask the real constructor for the response

No dense lap, spelling hash or count oracle. Export a borrowed view of
the existing Open kernel's return dictionary and marked edges, constructed
from the entropy reader and production MTF/RLE2 to Runs. One marked cycle
repeated and capped as in the source. Each Open word already includes its
trailing thin letter. Test h=8 and h=16 (the latter has a dedicated fast
constructor). Verify the walk, expansion, block CRC, end CRC and decoded
bytes. For each minimum 8,16,24,32,64 retain both guards, move the
interior to a separate pool *once per code*, delete every use. Charge
literal residual + one 32-bit residual offset / code per insertion if
possible (20:12 field split, otherwise 64-bit), one 32-bit end per core,
and every core byte. Test an alternate in-band way to carry the position
(1 unused alphabet symbol plus 16-bit list). Record how often the
trimmed payload per step exceeds a single overlapping 16-byte store.
Prospective gate: at least one unmarked layout under 30% n, at most
one insertion per 100 pre-RLE bytes, fewer than 1 out of 1000 steps too
large for a 16-byte residual write. Prefer least supply volume among
passing cells. Measure the scarcity of ambiguous boundaries too. This
screen is structural. It does not establish the acquisition or copy wall.

G result · PASS. h=8,min=8 is the sole passing cell. 51,848,295 bytes
(24.724%) = 30,177,356 exterior + 13,864,711 cores + 127,414 ends
and 1,824,143 sites at four bytes each. Include a further 4 bytes/block
if storing the initial zero. All 20,398,894 visits can emit their entire
trimmed residual with a single 16-byte overlapping write, including
the 7,975 visits that have long enough words but no legal interior.
At most 1,155 cores/block. Zero partial-word cases. Both h values use
forward edges on every block. See actual.{rs,tsv,py}. This establishes
a direct constructor, not the price of ordering or a cycle rate.

### H · sparse insertion with two independent RLE parses

At a legal cut a fresh symbol follows a singleton or a count. No run
of four and its count can straddle that cut (the two preceding symbols
differ). Each removed core thus parses independently and ends cleanly,
even if its final c is itself a count. Expand each code once. Classify
runs on the residual. Stop at each true event, interleaving all sites
up to the run's first byte, then handle the run and continue. This
needs no inverse, count-conditioned data or edited cursor for each site.
No supplied final bytes. Supply all three arrays and ends from G.
Test exhaustive splice equivalence on legal binary substrings and
arbitrary counts, verify actual supply and bytes and CRCs on x4. Time:
0, dense RLE after interleaving raw G, 1, recovered F as live reference,
2, split-before-interleave using Vec appends, 3, bounded 32-byte
overwrites for short gaps and short cores with a preallocated loan.
Seven paired VM rounds in the two F schedules. Prefer the faster H arm
by geometric mean of paired wall ratios. Advance the layout if <=0.95
of F on both schedules, otherwise identify the costs. Keep the math
and compact builder even if interleaving is slow. No physical claim.

H result · FAIL. 51,850,019 bytes including initial zeros + 44,824
Sheet headers. Only 680 core counts plus 5,258 exterior counts.
All outputs and CRCs correct, including legal binary and adversarial
splice tests. Median paired mode 3 / F was 1.5031 local, 1.3457 with
3 workers + ordered reader. Mode 2 was worse. Even the dense interleave
was competitive with the split. See interleave.{log,tsv}, ratio.py
(reference 1 is F here). Two variable-size moves per site, a dependent
pair of boundaries and an unpredictable tail survive. An unbranched
evaluation and a small acquisition are separate challenges.

windows.py reconstructs the pinned local input from the committed
bench-data windows and uses Python bz2 for the independent reference.

### I · restore acquisition and measure end to end

Price the productive path even after H failed. Use the real serial
entropy reader, real Runs, h=8 or 16 Open, paid order, paid trimmed
dictionary, paid exterior and sites, H3, CRC, lend and ordered fold on
a single thread. Compare matched Open.walk + dense finish at both h.
Allow the original constructor's normal scratch reuse. Also a control
that emits original words directly from the same new ordering, and
a 16-wide slot diagnostic checking only pre-RLE placement in untimed
validation. Five paired warm rounds per one-copy lap. Stage means
are explanatory, full paired walls decisive, VM only. Every block and
end CRC, folded value, compare all bytes to bz2 on validation. The
path must cover the full lap. Make no claim about general inputs.
If paying for a sheet exceeds 1.05x matched Open *through evaluation*
in either cut, do not pursue a production fork. Price the price of
ordering and distinguish it from the residual fill. Report viability
even when an expensive old constructor remains.

Use a self-linked sentinel at each fragment entry. A lane starts with
its saved first edge. On reaching any entry the lane emits only sentinels
until the next boundary check. Eight lanes can therefore advance 32 steps
without a barrier test, then compactly append every live prefix. Assemble
the cycle by fragment successor. Related prior: cycle-tape V2 (tested
tags within each group), AOS4, multi-anchor studies. A bounded spill
branch only for too few rows, unsupported layouts or short laps. For the
fast path precompute each slot and use one 16-byte residual store plus
one potentially dead 32-bit site store per step. No hash or count oracle.

I result · WITHIN the 1.05x criterion at matched h. At h=8, ordered
20,394,397 visits in 23,620,608 lane advances. 254 sheet blocks,
remaining 4,497 visits via unaltered Open. Median of paired full walls
(mode2/mode0) 1.0061 at 8, 0.9371 at 16. But 8 is 1.2534x Open-16.
The cheaper tape that directly emits unchanged Open words is still
better at 16 (0.8906x). Representative stage medians for h=16 sheet:
47.72 ms order, 6.74 trim, 69.28 produce, 48.68 finish, 15.48 CRC +
fold. See paid.tsv, paid.log, paid.py. One thread, one copy VM with
visible noise; acquisition restoration, no hardware inference. Cost
of 8 confounds the cut and the fact that 16 has a specialized first
pass. No production proposal: replacing whole words with sites in this
way does not eliminate the one action per retained row. The advantage
of the tiny dictionary is spent already before evaluation begins.
Clarification: split columns in paid.py are stage medians, read these
as explanatory; full paired wall statistic is the registered decision.

### J · deal an address set to each code

Interleaving bytes does not require interleaving actions. For every
site, supply a decoded-coordinate destination to the list of that
core. For a consecutive gap supply pairs (source,destination) at offsets
0,32,... before its end. First write each such 32-byte burst in
increasing destination order. It can overwrite any later byte, nothing
earlier. Then fill *only* the actual ranges of all insertions, in any
order. For a length l in [w,2w), copying its first w and last w in
that order covers it exactly, even with overlap. Dispatch by length once
per distinct code and reuse those same two words at all destinations.
This turns varying counts of bytes into varying counts of destinations.
Threat: cache pressure of dirty out-of-order lines, scatter costs.
An important simplification is that for a primitive lap the size of each
destination list already follows from the multiplicity of its Open
code (sum of band widths). The missing coordinate is a weighted prefix
at that occurrence. Compare against the strict placement obstruction
and the right-end placement construction on the journal.

Pay real RLE recognition/expansion on the **encoded** residual and each
**encoded** core. The address oracle supplies the consequences on
positions and lengths, including expanded gap coordinates, never decoded
payload bytes. Price this explicitly; obtain the supplied geometry from
the same input by parsing the separated streams in the constructor.
Outside timing verify all decoded words, map and bytes and CRC. Measure
0 = recovered F, 1 = sequential 32B bursts on a single concatenation of
independently decoded streams (also supplied geometry), 2 = fanout using
slice copies, 3 = fanout using the constant ends. In all cases supply
separate copies and charge CRC, materialisation, grouped delivery and
full ordered reads. Same seven VM rounds. Is the best grouped scatter
by geometric paired ratio at least 10% cheaper than 1 in both schedules,
with <=40% of n supplied? Which arm is fastest vs F? Keep the result if
neither wins. Test splices, overlap, growth, malformed tail and all 431
blocks. Next, ask if weighted addresses can be removed from the pattern.

J result · SIZE PASS, TIME FAIL. 44,553,447 encoded bytes including
boundaries, plus 25,917,504 placements in bytes. Header cost 68,960
(plus CRC/stream-end metadata). 2,263,694 gap bursts, 1,824,143
addresses, 127,845 cumulative counts. Serial 1 has 8,788,335 ops
(79,706,787 with raw bytes, plus headers). Paired medians 3/1 were
1.0658 and 1.0723 on 0 and 3 workers, 3/F were 1.2580 and 1.0948.
All checks passed. Sequential 1 is still slower than F in this run.
No proof that scattering itself explains the loss: both 1 and 3 also
expand the residual and many dictionary entries instead of expanding
only at events. See deal.{log,tsv}. Layout diagnostics coexist in RAM
throughout. The receipt for J is a cost for weighted geometry supplied.

### K · another researcher's independent words

Read the first Persistent I review and the actual signed-queue reference
at ea9776c5fd0a7773591a8fc3724543c3e58da03a, research/synthesis/sew.
Take the default (wait) graph. On all 431 blocks reconstructed from
entropy symbols, verify the claimed words, resets, exact raw lap,
expanded output and CRC. First ask if identity of the whole words
suffices for a nontrivial oracle (sum distinct bytes plus 4B per visit
and end, aim <=50% n). Treat a nearly full spelling as a diagnostic.
Then use the actual term DAG: for u=2,4,8,16, choose maximal nodes with
occurrence multiplicity >=u. Within each take the original guarded
interior if length >=8,16,32. Concatenate all other bytes. Never spell
that node after first use in a putative constructor, except for its
two exterior fringes. Count useful volume, sites and fanout as in G
including the dictionary but **without** merging by equal contents.
If a pair costs <=40% n, choose smallest volume, keep its provenance.
Otherwise count location conflict and search the geometry again.
Specifically ask whether independent hub words can be acted on without
returning to terms or paying for their full spelling each time.

K result · FAIL. The checked constructor has 4,751,418 hubs (4,749,165
on large blocks), 30,908,015 terms. 2,447,443 distinct whole words cost
125,753,693 bytes, 154,550,861 including just flat IDs and ends. The
best threshold on *term* occurrences was u=4,min=8: 91,547,928 bytes
(43.66%), including 69,492,688 exterior. Failure is largely exterior
and fragmentation. All 431 compressed entropy vectors to the published
signed queue algorithm, no alternate/pending words, all outputs and CRC
verified by C++, and raw letters, rises and ends against Open by Rust.
The Rust screen uses a dense raw lap only to evaluate potential savings.
The graph export includes all term and center pointers, not a cheap
constructor. See encounter.cpp, graph.rs, cut.{rs,tsv,py}. No timing
claim. Cost of the graph deliberately *excluded* from the supply target.

### L · use the free order at a meeting

When a suffix arm and prefix arm seal at L row i, the transition
LF(i) -> i has just been spelled. It pays for the fresh hub birth on
the right. Thus hubs sorted by incoming meeting are **already** in
rotation rank order. At most one primary interruption (instrument it
too). Repeated prefixes of any length occupy consecutive entries in
that order, with possible holes where an intervening word is shorter.
Question: can this rank information alone supply thin enough exterior?

Price an ideal prefix dictionary, plus an optimistic two-ended
diagnostic that additionally sorts the reversed words. Also price
widening the cuts from term uses to the length of the *original maximal
L run at birth* as a test of fragmentation. At millisecond resolution
no performance claims. Verify every incoming rank against true P and
the raw lap, including late/early primary. For t in 8,16,32 count
prefix and suffix lengths that can be shared at least twice, raw
remaining bytes at non-overlap. Keep the dictionary and occurrence
selection price separate: the diagnostic asks if even free shared
ends can leave <=25% n per threshold. Compare adjacent-only and ideal
after removing holes. Also measure how much of the useful overlap is
available if reset words are never joined. When stretching across
meetings matters, try an order-free intervention at a meeting rather
than attributing savings to a supplied text order.

L result · The incoming rank is indeed free. All 4,751,418 meeting ranks
and 209,706,557 inherited widths verified. At threshold 8, an optimistic
two-ended residual is just **13,122,616**. Adjacent rotation prefix
alone leaves 74,676,868; ideal prefix leaves 73,643,856; ideal suffix
36,762,977. Holes cause a loss for 74,578 words. For 16 and 32, even
the two-ended residuals are just 16,408,618 and 23,456,052. This is
free-reference *coverage*, allowing overlap and no dictionary charge.
Guarded width >8 spells confined inside hubs cost 57,388,131 bytes;
allowing 1,279,082 interior seams to disappear costs 52,713,947 bytes.
Contrast K. The major loss was using term multiplicity in place of
the run's mass **before** fragmentation. Width is known at each
letter birth. No hash-free algorithm for merging the inherited pieces
in that comparison is implied. See ranks.tsv, observe.py.

### M · flat two-ended support without storing a trie

For an order of m words and k>=2, let H be the k-window minimum
of the k-1 adjacent LCPs, reversing words for suffixes. Follow a
nondecreasing path of overlapping windows to a local maximum plateau.
A positive maximum can be paid by one physical string. At any adjacent
windows their intersection proves agreement through the smaller H.
Two separate local maxima cannot share even one word: their intervening
windows would all agree through the smaller height. Thus <=m/k
records and <=n/k stored bytes on this side. For each word take the
greatest H over the windows containing it, point at its reached peak.
The argument works in arbitrary orders and has a linear-time version
by sliding minima/maxima and a scan of equal runs. It attains all
k-supported requests in lexical order. Compare the local cover theorem
of the two trees for the distinct (nonflat) extension cost.

Use the free meeting order for prefixes. On the suffix side screen
incoming meeting order of the *next* word, then stable sort it by the
last one or four letters, then use true colex. First key is the known
L letter at the meeting. k=2,4,8,16,32, common across ends. Use whole
words when covered by a prefix, otherwise require a safe cut after the
prefix and at least two bytes inside the shared suffix before its cut.
Allow storing prefix, literal middle and suffix, side min 8, with no
byte stored twice in the output. Measure #sources, raw, and command
counts. Exclude any decoded supply. Aim <=35% n raw and <=50% n with
32-byte 4B sequential bursts and one neutral separator per source,
without inverse. If successful select minimum total, find the weakest
suffix order that suffices, and establish an honest recognition price.
Otherwise diagnose the gap. One structural census plus correctness tests.

M result · PASS. Even the two free orders (q=0, k=2) leave 15.62MB
literal with 48.87MB in the two stores and 8.04M bursts, estimated
46.598% before inversion. Sorting by last letter almost changes nothing
there. The smallest is q=99 (colex), k=4: 31.88MB literal with 21.66MB
in the stores, 8.06M bursts, 41.371% before inversion. Explicit 8-byte
units plus 4-byte heads would just fit 50%. See support.tsv and
support.py, tested every LCP profile through 9 words, heights in 0..3.

### N · retire the shared tape into the destination

Inspired by the longest-survivor law in ea9776c5f/research/synthesis/
destinations. The key addition here is **time direction**. A class
contains nested prefixes or nested suffixes. Retain the longest earlier
request with its actual destination. A longer request uses the earlier
one in full and provides the missing bytes as literals. A shorter request
uses its own extent of the earlier one. Thus every copy points back,
exactly one per noninitial request, and total fresh bytes equal the
maximum length in the class. During a word's visit perform at most a
back-copy of a prefix, one fresh interval and a back-copy of a suffix.

For RLE1 require the prefix cut to be legal also *in the representative*
when a further extension is possible. Use suffix cuts at least two bytes
inside the shared suffix. Full independent word ends are already safe.
Only separate fresh intervals if deleting one or more copies puts equal
symbols next to each other. One different dummy byte suffices then.
Emit 32B commands with absolute addresses and advance. With B decoded
seed bytes (including dummies) and N output bytes, put the seed at
[N+32-B,N+32). Any unread suffix has at most as many bytes as the
remaining answer, discarding a separator before its intervening copies.
A deliberate overshoot therefore cannot reach an unread source. Sources
in the past have their required part strictly before this command.
The same buffer and same unconditional fixed-width move serve both.
Charge a final 32B read guard. No interpretation of the overlap as
semantic aliasing with not-yet-written bytes.

Test M q=0,k=2 and q=99,k=4. Compare 0 F recovered, 1 D supplied
classification, 2 free orders weighted, 3 colex weighted, 4 colex
raw address + full dense finish, 5 colex weighted disjoint seed at
N+32 as diagnostic. Weights are supplied lengths and command addresses
in decoded coordinates, *not* decoded bytes. Pay discovery and expansion
on the entire fresh encoded stream. Compare seven paired x4 warm VM
rounds, serial and 3 workers fixed reader as before. Track byte, CRC,
service and size. Advance either weighted arm beating F and no more
than 1.10x D by median paired walls on both schedules, aim <=50%
payload. Price recognition and positioning separately next. If both
miss, test economics of weaker geometry and the effect of artificial
fresh-byte staging. Cover overlapping backfills, short cuts, pending
tails, growth and deletion, arbitrary orders and both orientations.

N result · PARTIAL / MISS against supplied D. The q=99,k=4 weighted
version in the output buffer cost 0.9531 local and 0.9485 with workers
compared with recovered F, but 1.2529 and 1.2014 against D. 53,478,449
fresh encoded bytes including 12,636 dummies. 4,917 fresh count events.
7,853,564 bursts, total 84,892,705 bytes plus 31,032 headers. q=0,k=2
is 95,368,556 + headers. Staging in the tail beat the disjoint
allocation of the same bytes in this screen. All tests pass, including
all count bytes, 4,096 small word sets and full reference parity.
See nest.log, nest.tsv and ratio.py. The movement is real, the weights
and the backwards addresses are supplied. Use the direction property:
all *fresh* count events occur in increasing seed order, no aliases
needed to detect them when other reads are from the final destination.
The missing piece is lifting the addresses and lengths economically.

### O · the destination can have holes

A lending decoder needs the translated **byte sequence**, not every
post-RLE address. Keep the unweighted raw lap in the output buffer.
An accepted zero count makes one hole. Shift the short suffix before
the hole one to the right so the completed preceding loan has length
0 mod A. This costs <= A-1 bytes and works for arbitrarily close
deletions by starting at the previous open suffix. A one count replaces
itself in place. A larger count uses a separate contiguous patch of
the unfinished suffix, all its repeats, and at most A-1 succeeding
letters up to alignment. Merge further events until alignment recovers.
With A a multiple of eight the same no-carry u64 reader on the fragments
computes exactly the dense per-block call. The block's sole partial
word is still its last. The CRC state crosses loans. Check the **whole**
block before any loan is lent. No count positions/weights supplied.

Compare 0 dense on N raw, 1 N weighted contiguous, 2 N raw with A=8,
3 N raw with A=64, 4 D position-supplied, 5 N raw A=8 with a direct
choice of immutable literal vs already-written source, avoiding the
seed tail. Same group sizes, VM, schedules, seven paired rounds x4,
one fixed consuming thread. Charge view iteration at both ends. Size
and byte/CRC/fold accounting. Is an unweighted arm within 1.10x of
the weighted one and <=0.85x dense on both schedules? Pay the
placement branch or seed staging; credit no savings in advance. Include
exhaustive short binary words, count interactions and reference tests.

O result · STRUCTURAL PASS / TIME FAIL. Across all 431, the 12,029
counts comprise 10,752 deletions, 463 substitutions and 814 expansions.
A=8 moved only 43,834 existing bytes. Patch length 10,984, loans 12,806.
A=64 moved 384,079, patch 51,136 and 12,103 views. All checks pass.
Both cut versions were slower than dense. Mode 5 reached ~parity (1.0178
and 0.9941) vs dense, still 1.3434 and 1.2361 vs weighted. Body scan,
fragmented CRC and many slice reads are real. Root scan_counts uses
the existing four-load routine, distinct from the dense two-load
expansion. Investigation of weighted positioning still warranted.
No speed credit from the movement proof. See loans.log and loans.tsv.

Checkpoint as of 10:08 UTC: bfa9fbd8d in the shared journal explicitly
identifies the earlier five-round I direct result as a candidate for
independent and parallel reproduction. Before further variants of
the mathematical programme, test this premise on an end-to-end
unmodified-reader path. PR #3053 pin checks green and the independent
continuation ready as of 09:55. No queue signal or i9 measurements.

Checkpoint 10:32 UTC. The fully paid reader test is independently
reviewable at #3061. The matched point 0.9126 on Seq repeats the
direction. W3 and D8 inconclusive. The compact affine tape reduced
peak backing storage to 469,824 B per worker but missed the speed rule.
See a99cb348b on master and the trial branch. Both #3053 and #3061
remain outside the workstation until review and the usual queue.
The foundations contour result cb27b224f is especially relevant to
lowering the number of requests. Here first settle the missing clock.

### P · two clocks from one forward stream

N supplied post-expansion length and addresses. Retain ONLY the raw
plan. A record gives the fresh length, the subsequent earlier raw source
and raw copy length, and one bit to discard a dummy before this fresh
interval. Three 20-bit integers in one u64, plus terminal gap. Use the
same raw N seed, including the dummies, with q=colex,k=4. No weighted
locations or count positions supplied.

Read events from the seed once. Maintain a sorted list in produced
raw coordinates with the signed cumulative output shift *after* each
count. To copy [s,s+l), locate the first event at least s and the
cumulative shift immediately before it. That gives the post-expansion
source. Translate the events in the interval forward in order. Every
one is final and every nonfresh event is encountered once through this
loop regardless of its copy depth. This gives both the new target shift
and the copy's weight. The source is wholly in the past. Use a lazily
filled directory at grain 256 storing the first event at or after page
start. The page may still be empty when requested. Total work beyond
seed scan and spelling O(G b + e + n/G) for b records, e events, G=256
(or binary search in the indexed page). Storage O(e + n/G). Revisit
the per-copy search if costly. Also test the full unweighted plan with
an ordinary dense finish, and compact weighted spans (same u64 in
decoded units with expanded seed, evaluating the actual expansion).

Same N workload, thread schedules, reference parity, CRC and fold.
Seven paired rounds ×4, distinguish CPU quota from i9. Modes 0 N
weighted bursts, 1 D supplied cuts, 2 restored raw spans, 3 weighted
spans, 4 unweighted dense finish, 5 restored raw spans with ordinary
Vec extension instead of guarded bulk moves. Report sizes and event
accounting. Seek <=1.10x 0 and <=0.95x 4 in paired wall medians on
both schedules for either restored version, with <=35% encoded supply.
Otherwise isolate span geometry from discovery expense and reconsider
the need for any proportional search. Unit checks include long
backward chains, boundary events, partial page coverage, growth and
deletion, malformed seed and all count values. Preserve all attempts.

P result · SIZE PASS / TIME FAIL. All events and bytes verified including
all count values and marker propagation. 65,390,049 bytes per copy plus
24,136 headers, peak occupied event and directory 29,980 B per block.
4,917 seed hits and 7,112 copies. 2 vs 0 ratios 1.448 and 1.378, vs 4
1.042 and 1.032. Even 3 vs 0 costs 1.198 and 1.129 and 2 vs 3 1.222
and 1.248. Variable-length span interpretation and the recovery work
both matter. Vec extension also misses. See clocks.tsv and clocks.log.
The experiment still supplies the unweighted copy plan and fresh bytes.
Recovering the clock is not enough when we need every old address.

### Q · allow false alarms to beat the streaming diagonal obstruction

What if **the cheap identifier of a candidate is its F rank at birth**?
In L scan order the F rank of the emitted L byte is its occurrence
number plus a letter-dependent shift revealed at the end. A prefix
a^k occupies a single F interval even on a permutation with many cycles.
Let f(y)=C[a]+rank_a(L[0..y)). Start with the F bucket and iterate f on
both ends k-1 times. Membership is exact for cyclic k-equal starts by
stability, using the order of the successor bijection on the bucket.
The finite cut and RLE1 overlaps are still obligations.

Record maximal L runs owning occurrence numbers 0,G,2G,... for each a,
once per sampled run. Store (row, occurrence, length), already available
at birth. A threshold hitting a record gives exact rank. In between, use
the lower and upper bounds from the adjacent records, total, row gaps
and the 1-Lipschitz condition. Rank uncertainty <= G-1 as an unsampled
interval cannot contain G occurrences. Starting with the known F bucket,
iterate the *lower* estimate on its left and the *upper* on its right.
Each step can add at most G-1 to either endpoint error, since f itself
is 1-Lipschitz. Thus all k-equal cyclic starts and at most
2(k-1) sigma (G-1) extra candidate rows, for <= n/G + sigma records.
For k fixed and G about sqrt(n/sigma) this yields a sublinear **cover**
whenever the starts are sparse, despite obstacles to exact recovery.
On a short marked cycle the row guarantee holds, but the same candidate
may need to be inspected many times. No all-input sparsity claim.

Use k=4. Project **only the set of flagged command ordinals**, no
lane positions, onto A's 32-byte tape. For each, test candidate starts
using the command and up to three following bytes. In command order
advance a cursor past all accepted quartets and counts. At an accepted
start require the count byte to exist in the finite block, even if the
cyclic start is real. The evaluator knows no positions, weights,
primary length, count values apart from the tape, or alias relation.
The supplier pays, separately, for building the conservative intervals
and for flagging occurrences and turning hits into sorted commands.
No claim that alarm projection is free at Open's compressed handoff.

First census G=1,4,16,32,64,128,256,512,1024,2048,4096. Verify exact
prefixes, coverage, size bound and complete count images on every
binary column through length 10, all marks and repeated cycles, plus
all 431 input blocks. Charge 12B per sample plus alphabet offsets and
4B per flagged command. Select the largest G giving <=5% commands
flagged, <=5% n auxiliary work space (samples and flags), report
issuance prices separately. If none, pick minimum sum and look at
why. Use a second registered test before timing the evaluator.

Q census · NEGATIVE. All marked binary columns (18,434 mark choices)
and all splits of binary words through length 10 check out. 12,030
true cyclic starts, 11,610 flagged commands in the exact construction.
G=64 minimises sum of flagged fraction and auxiliary fraction, at
5.243% and 8.114%, missing both. 929,193 retained runs give 662,059
candidate starts and 472,541 flagged commands. G=32 2.80% / 11.01%.
All 431 output event lists exact even with coarser grids. See cover.tsv,
cover.py. These are structural costs, with dense projection and extra
verification outside the score.

### Q2 · enclose holes as well as letters

A region of a letter's occurrence graph with width W, mass H has
uncertainty at a rank query of at most min(H, W-H). Greedily extend a
cluster of complete same-letter runs as long as this minimum is <=G
and the gap to the preceding same-letter run is <J. Close it *before*
a run that would violate either test. Store a single u64 triple
(start row, past row, first occurrence number) per cluster. Its mass
follows from the next record or total. Outside every cluster including
the gaps the rank is exact. Inside, the first and last letters are
known and both endpoint constraints apply. Singletons and uniform
regions are exact no matter how long. A G-trigger requires adjacent
clusters of combined mass >G, so <=2n/(G+1) such splits. Each pair
is disjoint from all but its two neighbours. A J-trigger charges a
disjoint gap of at least J for that symbol, at most sigma n/J splits.
Thus <= sigma+2n/(G+1)+sigma n/J, or sigma+2n/(G+1) without gap
limit. The Q over-coverage bound holds with G in place of G-1.

Use Q census and tests. Grid G=32,64,128,256,512,1024,2048;
J=128,512,2048,8192,32768,unbounded. Charge actual 8B per cluster,
all vector, alphabet and interval headers, and 4B per flag. Distinguish
logical occupied bytes from allocated; working memory reused among
blocks. Keep the old <=5% simultaneous criteria. Select the fewest
flags among passing cells (break ties by auxiliary total); otherwise
keep the minimum sum and compare the best attainable Pareto cells.
Test G=0 and small gaps in unit checks. Time the earlier Q choice
and this distinct mechanism separately in the next evaluation.

Q2 result · NEGATIVE. No simultaneous pass. At the minimum sum,
G=64 J=8192, 1,095,749 clusters, 360,591 candidates, 280,488 flagged
commands (3.112%) and 13,863,488 B auxiliary (6.611%). Peak retained
allocation including headers and flags 111,272 B. At G=128 J=32768
the auxiliary minimum was still 5.631%. See enclosure.tsv and
enclosure.py. All 516,152 binary column/mark/parameter combinations
and event parity checks passed.

### Q3 · defer one rank step to the replay

The Q2 records need only cover *three* equal starts. At the inevitable
run transfer L[x]=a sends x to y=C[a]+rank_a(x). y begins four equal
letters exactly if x begins three a's. Thus intersect each L run of a
with its approximate triple interval. Flag the corresponding relative
offsets of this very transfer. The test is one interval intersection
per run, no sampling or search at individual visits. By monotonicity
the candidate y's again form an interval for each a. Total excess is
bounded by 4 sigma G rows and in practice only counts occurrences of
a in the two uncertain borders. Every false alarm pays a *known input
letter*. In particular even a large empty bracket costs nothing there.
No new global pass if attached to rank transfer, but the test,
sampling, obtaining the candidate output commands and actual
integration must all be accounted for.

Repeat Q2 grid and criteria unchanged, including all allocated bytes
reports and exactness guards. On corpus use an explicit run replay
of this new step. With 42 alternatives, record number of intersected
runs, repeated offsets and the candidate count. Choose fewest flags
among simultaneous passes or minimum sum otherwise. Compare against
both earlier choices in an economic test next.

Q3 result · PASS. 17 cells meet both declared criteria. G=128 J=8192,
750,403 clusters, 42,981 candidate rows in 17,240 actual run intersections,
38,531 flagged commands, 979,815 raw bytes in those commands (plus
lookahead), 4.8319% cumulative logical auxiliary, peak 73,960 B
allocated with reusable arrays. As in Q and Q2 the replay histogram is
already present in the transfer. The standalone implementation keeps
an extra 1,028 B copy on stack (can reuse the spent cumulative counts).
If charged for all 431 blocks separately this raises auxiliary to
5.043%, so also screen the conservative G=128 J=32768 winner with
45,303 candidates in 18,037 wires and 40,710 flags at 4.446% before
that extra charge. See replay.tsv and enclosure.py. Binary 516,152
checks and corpus parity pass. The figures exclude validation and
the dense assignment oracle. Storage is logical, with the input,
underlying rank transfer, actual F-to-output geometry and answer extra.

### R · economic test of coarse alarms

Deliver A's unchanged tape with the sorted list of candidate **command
ordinals only**. No intra-command mask, event positions, thresholds,
count classification, finite cuts, precompiled weights or expansion.
Scan the indicated commands and up to three subsequent bytes, require
the count and advance past it even across command boundaries. Apply
the actual edits in the ordinary fixed burst loop. Time seven paired
rounds on the full ×4 under both original schedules with real CRC,
loans and ordered fold, warm buffers, reference parity. Arms 0 F,
1 D supplied positions (splitting), 2 Q G=64, 3 Q2 G=64 J=8192, 4 Q3
G=128 J=8192, 5 Q3 G=128 J=32768, 6 exact *cyclic* hits collapsed to
command numbers. For 4 test <=1.10x D and <0.95x F median paired walls
on both schedules. Report all arms. Separately record one-time VM cost
of constructing the winning candidate transfers (Q3 chosen above)
from existing (u8,u32) maximal runs and dense positioning per copy
on all 431 blocks. Do not infer a full speed or add times. The reference
build and absolute assignment cost cannot be silently dropped.

CI checkpoint 10:48 UTC: #3061 rust job still active at watch timeout,
exact head unchanged, continuation intact. No independent review yet.

R result · FAIL. Q3 paired 1.298 and 1.161 vs D, 0.942 and 0.962
vs F. The true cyclic command diagnostic also costs 1.073 vs D. See
alarms.tsv, alarms.log. Large outliers, especially on 2 and 5.
Single x1 VM diagnostic sums 93.40 ms for Q3 sample and replay from
15,148,086 already formed runs, 2.22 ms map via a dense reverse array
after 593.31 ms for constructing that array, and a separate 15.27 s
dense reference. These are illustrations of missing costs, not addends.
At 10:51 both preparation PRs have green checks at the pin, pending
independent review. No signals.

### S · the position that observes a quartet is already a write cursor

Deliver false alarms in **command/lane coordinates of starts**, one u32
each. Circular hits crossing the tail need no new storage. During
emission advance by four raw positions to the tentative count. At
the latter, the preceding four bytes are *already* in order at the
destination if at least four ordinary bytes have been emitted since
the last count. Equality is then a single 32-bit word test against
its one-byte rotation. On success fill using the actual count byte
and restart the ordinary-byte clock. No lookup of later words, prefix
states, masks of accepted counts or second scan. Consecutive starts
may point inside a rejected overlap or the same command. Check the
final four ordinary bytes for a missing count, including when the
fourth is the last byte of a short repeated cycle. This works even
if earlier expansions end in many identical bytes. A guard must
exclude them. All coverage on arbitrary valid supplied tapes. No
proof by CRC, no assumption that the lap is full for the consumer.

Compare prices on the same schedules. 0 F, 1 D, 2 R original Q3
coarse command flags, 3 Q3 candidate starts with +4 paid during
emission, 4 Q3 rolled forward by four during the *supplied* ordering
pass, 5 unsplit A with exact accepted positions in command/lane
coordinates (diagnostic), 6 Q3 at G=1024 unbounded J with start
coordinates for a cheaper rank cover, as a sensitivity. All candidate
versions still need the equality test. Same seven rounds, parity,
fold and CRC. Require 3 <=1.10x 1 and <0.95x 0 on both, report the
other cells even on a miss. Check all binary split cases up through
length ten and synthetic counts with all alarms and every byte value.

S result · PARTIAL / misses second bar. 42,981 u32 start alarms, plus
the unchanged 75,157,027 B A tape = 75,328,951 bytes plus 41,376 headers.
38,531 coarse flags in R. 42,979 tentative finite counts. 12,029 true
counts. Parity passes including all split tests. Paired vs supplied D
1.0115 serial and 0.9535 workers. Versus F 0.8569 and **0.9533** so
workers miss the separate strict 0.95 test. Mode 3 medians 143.31 ms
and 95.15 ms. The 3-worker range 83.96–129.51 is wide. Within rounding
distance of the second gate is still a miss. See alert.tsv, alert.log.
Single x1 sample and replay 84.89 ms from already formed maximal runs,
dense position construction another 519 ms, map using it 1.36 ms,
separate reference 13.59 s. These diagnostics do not supply a paid
decoder. All input ranks, ordinal projection and order still supplied.

Interpretation. Timing the same kind of recognition at a different
causal moment made a large difference here. Earlier repeated bytes
are already settled at the point the count can change the answer.
Recognition can be a read of our *own most recently written* word.
The protected barrier is essential when count 0 makes previously
separated runs appear adjacent. A role for order is to schedule when
the consequence of an earlier action can be observed. It may not be
necessary to permute entire symbols to expose such an observation.

### T · every alignment before recovering the marked order

Respond to 9ca55362e (contacts and window origins), as sketched in
09a489e7b. Separate from pricing another fixed-width evaluator.
On a single cyclic word build the edge-centric de Bruijn graph of
the distinct k-windows. Vertices are distinct (k−1)-windows, one
directed edge per distinct k-window, regardless of multiplicities.
Every weak component contains a covering closed walk supplied by the
existence of the word. Write d_j for these distinct counts. Balance
positive and negative degree defects and cut open the added edges.
For one component b=max(1,sum of positive excesses) trails suffice and
are necessary, hence **d_k+(k−1)b** bytes of flat strips if every
distinct k-window is represented exactly once. More generally sum
the component bounds. A lower bound allowing duplication is d_k+k−1.
At k=1 a single empty vertex suffices. Every vertex has positive
outdegree and indegree. Distinct left extensions in each lexical
interval charge disjoint internal boundaries of L runs after the first.
Thus b <= max(1,d_k−d_{k−1}) <= r for one component.

Acquire from the run list alone with no mark. Sweep the (k−1)-intervals
with the L runs, accumulating same-letter intersections in one vertex
as one edge. Its target is the vertex. Its source contains its stable
first rank. Alternate these refinements in increasing depth, charging
O(k(r+sigma)+sum d_j) word operations through level k, no ordered
spelling pass before emitting edges and terminal continuations.
A trail spells its first bytes plus k−1 first bytes from *any* outgoing
continuation. Joint two-slice mapping at 2k: the first origin is from
interval containment; the second is inherited from suffix links along
the levels from k. Count each d_2k interval. No table constant on rank
intervals with one fixed slice pair per interval can use fewer than
d_2k entries, since equal slice pairs imply identical spelling. This
says nothing about a program deriving offsets by other means.

Build k=4,8,16,32. Compute dense lower and actual strip bytes, intervals,
imbalance, all-phase two-slice assignment and predictable origins for
16+16. Test whether the k=16 raw strip store is <=35% n and the same
plus 12 bytes per joint interval is <=50% n. If joint addresses dominate,
price forced continuations and look for an alternative to tables at all
ranks. Validate on arbitrary binary columns through length ten including
disconnected cases, then every rank of all 431 pinned blocks against
independent P steps and mark/corpus equality. Acquire without using P,
the mark or the expected answer. Capture single VM construction totals
separate from validation. No speed or practical all-input memory claim.

T result · RAW PASS / TABLE FAIL. The run-only sweep in assembly.md
(5 December context census) is the underlying interval enumeration.
Extending it by the trail cover and joint origin construction, every
rank checks for all binary columns through ten and every actual block.
All marked strings checked to full answer by P with real CRC in export.
d_16=25,557,033 and b=861,595. Universal 16B strip store 38,480,958 B,
18.350% n. d_32=38,108,489, b=690,929, universal 32B strips 59,527,288 B
(28.386%). For 16+16, 121,669,348 starts have a unique second half given
the first, but 88,037,209 are on just 1,606,396 ambiguous first halves.
64,316,058 have the correct continuation contiguous in this particular
16B trail order. A literal 12B pair table plus the half store is 495.78 MB
(236.4%). All levels from maximal runs 13.60 s on this VM before
validation. This supplies no cheap origin map. See spectrum.tsv and
spectrum.py. Although a linear literal spectrum is possible, most work
buys spellings that an aligned schedule need never ask for.

### U · refine only the unforced part, retire whole contexts irreversibly

The starting point is the 5 December assembly.md left-extension
test, with a new order recurrence. At depth k retain exactly those
F intervals of length-k contexts U whose L slice has >1 distinct
letter. All others have a forced predecessor. In the LF direction
one outgoing packet per (U,a) includes **every** occurrence of L
letter a at this source. Project these slots in their relative order
onto a single contiguous arrival interval in an active V. Prepend
the same spelling B (last LF letter first) to each. Carry a residual
T with
                       B U = V T,    |T|=|B|>=1.
The initial graph is the empty context, one loop per letter, B=T=a.
Handle a unary component separately once no active state remains in it.

At the next refinement, every arrival packet carries its own right
extension c=head(T). Incoming intervals in rank order group by c. This
is the true refinement, because context intervals are lexical and
the arrival spells Vc. Split the origin U into children Ud by the same
rule at its incoming list. Restrict its L slice and split every outgoing
packet stably by the children d where it occurs. Its arrival interval
breaks in the same order. Each part still has B, and
                       B Ud = Vc (tail(T) d).
The new packet never crosses a target child. Remove a monochromatic
child, whose entire mass has exactly one outgoing packet. Substitute
its ordered incoming list where that packet used to be. For a route
e then f both products concatenate in order f,e. Thus a complete
incoming forest can be pruned by one visit per arc. A cycle of unary
children is isolated by weight balance. Freeze it. Children of an
already retired class can never become active again.

Crucial accounting. Delta_k = d_(k+1)-d_k is the sum of degree minus
one over all k-classes. Skipped classes contribute zero. At most Delta_k
active vertices and 2 Delta_k packets. The next children of active
vertices number at most the old packet count; their total outgoing
parts are their number plus Delta_(k+1). Summed over k, the number of
packets, cut arcs and incoming substitutions is O(d_(K+1)), rather
than a charge for all distinct words at every depth. At fixed K fitting
a few words, retain just the first K bytes of B and U to answer later
cuts. Alternatively pop/append T, with an immutable concatenation node
at each unary substitution for full spelling. L slice subdivision still
costs: scan all but a largest child, keeping its histogram by subtraction.
Every internal boundary scanned in a non-largest child at most log2 n
times. Charge non-internal visits to the child. This gives
O(r log n + d_(K+1)) descriptor work plus bounded-width label operations
for fixed K, O(r + d_(K+1)) words, no ordering by the mark required
to build this graph. Check these claims and identify qualifications.

Test through K=32 on every binary column through length ten, all
ranks and disconnected cycles, periodic and homogeneous classes, then
the real corpus from runs alone. Verify packet invariant, spelling,
stable slot transport and cumulative accounting, compare T counts, and
restore marked parity. Price occupied activation mass m, L runs still
needed, distinct packets, storage of spells, contacts and a simple
direct 4-byte control per retained occurrence before paying lookup.
Seek some k with m<=0.08n, spellings plus controls <=0.45n, and no full
orbit in construction. If missed ask whether all ambiguous visits need
to be active. If passed test both representation evaluation and whether
refinement work can be avoided. No prior commitment to this form as a
decoder. Build time on VM diagnostic only, no extrapolation.

U result · STRUCTURAL PASS. Every k from 16 through 32 passes. d and
packet relations check, including all T spectra. 608,322 binary and
703,692 ternary full marked-output checks across the 33 depths,
disconnected cycles included. Every packet occurrence at k=4,8,16,32
matches original LF slots, all emitted bytes and the marked answer on
431 blocks. Cycles of forced cells freeze separately (197 at 32 in
7,710 bytes). The graph constructor never receives the mark. A bridge
for each removed unary child sends all its ranks by one translation
to the next active cell or frozen ring and records the spelling delay.
Project just the mark through these maps, charge the shift in the final
rotation. The audit retains every such map. With an initial mark it
suffices to update one pair while eliminating each layer.

At 32, 8,654,498 final visits (4.127% n) and 1,020,549 packets on
316,498 active contexts. 2,269,066 L fragments survive, 54,117,402 B
of unshared packet spelling, longest packet 2,074 B. With 4 B per
visit and frozen coverage 88,743,104 B before views, addresses and
headers. Minimum charge at k=18, 86,525,172 B. The 4B charge is an
initial valuation, not a claim the addresses fit in a single control.
The expensive part is at levels 3 and 4. Over the entire 32-depth
construction 69,483,612 subpackets, 56,695,045 scanned run pieces and
18,392,606 concatenations, 7.17 s by single illustrative VM sums.
The reference uses 44B per rope node (32-byte lookahead), 68B per
state, 24B per packet and 16B per late-mark witness, up to 9.44 MB
of occupied dictionary and 2.77 MB of witnesses for a block, with
temporary arrays and excess capacity additional. No acquisition win.
See branch.hpp, inspect.hpp, frontier_active.cpp and active.py active.tsv.

The head update uses the equivalent direct lookup of byte k of B U.
We never need to append then re-materialise T. Storing k bytes of U
pays O(K) per label for arbitrary K, constant for bounded depth. The
run-scan cost is bounded by one external fragment per non-largest
child plus the number of its internal run boundaries, each scanned
at most log2 n times. A more precise fixed-grid count includes every
multiplicity and addresses separately. Follow up on both price and
the possibility of skipping early contexts.

### V · buy only unsafe extensions, from lexical intervals

Answer the second question in 857eae07f via the sufficient all-phase
condition in 7183587ef. No deficit simulation or duplicate evaluator.
Keep the actual k-spectrum trails from T. Given W=32, s=W-k, a suffix
edge needs inspection only if fewer than s edges precede it in the
trail or a merge lies on those s joins. Otherwise the left extension
is forced at every step. At most s(b+2 Delta_(k-1)) roots. Extend only
these intervals backward, obtaining at most q + d_W - d_k distinct
final candidates for q such roots. Count actual mismatches to the k
strip, buying an additional W bytes for each. Exact strong repair
count d_W-d_k + sum min(s,trail edges) + f. Here f is the number of
fictitious trail W-windows. Each requires an ordered merge then fork
among its s joins, including the same join twice. Otherwise some edge
forces all predecessors on its left and all successors on its right.
Test k=16,24,28,30,31 against all binary columns through ten (all W
through 10) then the entire corpus from run records. Compare to an
independent d_32 reference only after calculating repairs. Seek any
k with <10% of full d_32 intermediate final extension classes inspected
and <45% n spelling even buying W per missing window. If missed,
identify the obstruction. Same scope as T, all phases without
ordering or placement. No performance claim.

Continuation next. Compare U packet retimings into positions in the
known k-byte contexts where the RLE1 parser resets. An objective
surviving the hardness of maximizing vanishing actions is the total
**unweighted** length of all packet spellings. It is linear in the
vertex potentials. Minimum closure may price the difference between
carrying a byte once and duplicating it. For an economical local rule
consider earliest or sliding minimisers of legal cuts. Endpoints cannot
reverse order when the selector shifts. Check marked seams explicitly.

V result · EXTENSION PASS / SIMPLE PRICE FAIL. All identities check.
For k=31 only 1,032,025 roots and 1,737,786 final extension classes
(4.560%) need inspection. Of 18,916 exposed windows that contain a
merge then fork, 10,551 were actually fictitious in this trail order.
1,416,103 missing windows (705,761 growth + 699,791 seams + 10,551).
Buying all separately gives 103,711,754 B (49.456%). No simultaneous
pass. At k=16 exposure already 68.24% and patch cost >4 times n.
See repairs.py repairs.tsv. The selectable all-phase criterion is
weaker, so this is not a lower bound against deficit-based repairs.

### V2 · splice only endpoints when lifting the spectrum by one

Take k=31. W=k+1. Existing trail adjacencies are distinct putative W
edges. Preserve the ones that exist, obtainable by V. Split at each
trail start and end, on both sides of any fictitious adjacency, and
at both k-vertex endpoints of every missing W edge. In old strip
order put one chain arc between consecutive surviving cut points p,q
on a trail unless p→q was cut. Its first-letter label is simply the
contiguous old slice [p,q). Missing edges have unit-length labels from
their prefix positions. Euler decompose this much smaller graph, copy
the head slices and append the terminal k-word to each trail. Internal
chain vertices were balanced, so the flat charge is the exact full T
charge without opening each W spelling separately.

Map W ranks by testing the sorted missing intervals first. Otherwise
take the old k-origin and translate by the constant displacement of
the chain containing it. No shifted rank or d_W table needed. The old
k lookup and its acquisition still count. Test all k=1..9 and W=k+1
on binary columns through ten. Verify W spellings and origins at every
real rank independently, compare widths, trail count to T. Price
compressed graph by total arcs and nodes relative to d_W. Require
arcs <25% d_W and literal store <45% n. Report 12B per explicit
interval and chain before/after adjacent displacement coalescing.
No consumer timing. No construction by the mark.

V2 result · PASS, conditional on the preceding lookup. All sizes and
rank lookups check. From k=31 to 32 on 431 blocks the compressed graph
has 1,764,361 vertices and 2,470,122 arcs (6.482% d_32). Euler splicing
gives 59,527,288 B (28.386%). The additional interval + displacement
tables cost 29,641,464 B direct or 27,471,600 B coalescing translations.
But the old lookup at even 8 B per origin costs another **299,221,824 B**.
See portals.cpp, portals.py portals.tsv. The literal store alone is a
poor account of the price. Next consider a construction without old
origin queries.

### W · reset cuts and economic vertex potentials

Use the graph U at k=16,18,24,28,32. A cut d_v in a k-context is legal
if 2<=d<k and the two successive adjacent pairs ending at d differ
within each pair. Even if the first byte is the last of a pending
quartet, or the second is read as a count, no count can straddle the
cut. The next byte starts a new token run. More generally allow 1 to
3 identical preceding bytes with both flanks different. A boundary
starts a fresh run (no incomplete quartet). The run state may be
nonempty but cannot affect the suffix. Test this on arbitrary incoming
states. For packet e:u->v along LF transfer B, re-time to
                 (B u)[d_v .. len(B)+d_u).
Require len(B)+d_u-d_v >= 0. In each occurrence this is the forward
word between the chosen cuts. The k-overlap guarantees agreement up
to the right cut. Total weighted length is invariant. With no legal
cuts in some contexts, the arm is partial. Report unsupported mass,
and price fallback at the full block. For a legal arc, independent
expansion is correct on the closed cycle. Marked linearization needs
actual incoming context at the start and final truncation check.
Account separately for any split packet.

First and last legal choices work by sliding the cut window to the
right. A minimizer of a local score (minimum hash of the three bytes
around a single-run cut, leftmost on ties) works by the same monotone
argument. For the broader legal set, ensure a newly available cut
cannot appear to the left in the overlap and that a cut left of an
available older one could not persist right of an unavailable one.

The minimum total *unweighted* packet length is a closure problem.
The objective equals the old price plus the sum of
(outdegree - indegree) * d_v. For decoded lengths replace the variable
part of d_v with the actual decoded prefix length p_v(d) relative to
the earliest cut at v. Expansion between successive legal cuts is
independent. Telescoping it through the arc bounds gives exactly
p_u(d_u)-p_v(d_v) on top of that arc's earliest length. A count token
expands to 4+count decoded bytes when its quartet is included. Integer
positions and the original raw-length constraints suffice. Encode
each threshold d_v >= j on legal values, chain higher to lower, and
imply d_u >= j-len(B) on each e and j. Charge the increments in d
or p times the local degree imbalance. A minimum finite s-t cut gives
the exact minimum for either price. The number of nonempty packets is
a different objective, see ../foundations/retime.

Measure first/last, local minimizer, raw and decoded closure. Check
every retimed label against the actual unshifted path, weighted lengths,
closed-loop telescoping, finite marked RLE1 output or failure and tiny
brute optima. On binary last columns through ten and all marks at
k=4,6,10 and 431 blocks on the above grid. Include homogeneous, short
and disconnected cases. Report coverage of each rule and any misses,
raw vs decoded price, visits with nonempty action, 32B chunks and
metadata at 4 B per visit plus 8 B per packet and circuit bytes.
Seek full closure coverage on >=99.9% of n with total price <=45% n
including fallback, or make the residual obligations explicit. Select
k=32 for evaluating a short ordering problem, and retain the least
price as a structural control. No inference about speed from this test.

A different exit from V2 for later investigation. Keep contexts special
on either side. A maximal path between such junctions consists of
distinct edges of identical weight. At the next depth only the first
and last edge of each path can become junctions. Its internal material
loses one boundary letter. Around each old junction construct exactly
the realised pairs by an L histogram in each right extension. Rejoin
1-in/1-out chains. Paths now carry disjoint material of total length
d_(k+1), with at most 3 Delta_k paths. Eliminate the whole old-origin
index, at the cost of retaining the right-special side until final
layout. Check the exact rules and the cost of producing origins for
the *requested* ranks.

W result · PASS. All broad and even single-run choices available in
every tested active context on the pinned data. Across the small cases
453,210 incoming-state tests, 5,940 independent brute assignments,
276,510 marked cases including 23,326 active retimings. The remaining
small cases included missing cuts or frozen cycles. Independent full
ranks in U and marked seam, weighted lengths and decoded telescoping in
W, all pass (potentials.log). See potentials.py potentials.tsv.

At k=32 both optima here give 37,047,027 B raw, 37,045,805 B decoded
dictionary, 14,381 B in 466 seam fragments with the 197 frozen blocks
handled separately. 79,835,899 B including the prescribed charges
(38.07%). Earliest costs 96,938,250 B. However minimizing bytes does
little for number of nonempty occurrences, 8,457,973 of 8,654,498.
Minimizing the three-byte hash locally costs 98,807,539 B but leaves
4,411,169 nonempty occurrences, or 8,654,389 32B copies compared to
11,766,337 for minimum bytes. The coincident size of the former with
the ordering is not an identity. k=16,18,24,28 closure charges fall
from 92.27 to 80.22 MB. General min-area retiming and threshold
encoding are established tools. The useful specialization here is
legal RLE cuts with linear decoded prices and stable lexical packets.
VM sums for the selection part alone 452.13 ms ×1 decoded flow vs
1.36 ms local hash, both **after** constructing the legal lists, graph
and label context. Do not confuse that choice with the delivery cost.

### X · measure the packet evaluator with the order and wiring restored

Select k=32 decoded closure and hash3. Export *only* arc spellings B'
in arc order, the first arrival slot and width per arc, L fragments
(width, arc), the projected marked slot and signed shift. Frozen ring
material comes from the unary graph with phase, not from the reference
decoded bytes. Test single-lap pinned blocks here. Check the lap while
constructing every paid order. General multi-lap and unsupported arms
remain on W's general audit and would need fallback. All modes on the
same grouped ordered-reader service as S with D direct as mode 0.

Factor the following six cells for each retiming. In the first
diagnostic supply a precompiled sequence of raw 32B slices including
the positions of accepted counts as D does. Obtain it by projecting the
packet seam and traversing the graph. Execute the expansions for real.
For all further cells supply no count decisions. Store one delimiter
different from both adjacent letters between arbitrary packet spellings.
Scan that **whole dictionary** once for RLE1 counts. The guard protects
both words and is never a count. Redirect only dirty labels to genuine
expansions, without charging their CRC in advance. Reparse both finite
seam fragments, reading the projected shift. The phase in forward order
is (shift - d_v) mod n on a full circuit.

Measure (i) a supplied ordered list of u16 arc IDs skipping zeros,
(ii) the list including zeros, (iii) supplied packed u32 links ordered
by a single walk, (iv) the same ordered by self-stopping parallel
lanes, (v) real link formation by depositing arc numbers into fragment
slots and advancing stable per-arc cursors, then the self-stopping
walk. Include guard, index, weight and metadata charges by arm and
price supply separately. The one-thread and 3-worker + reader ×4
experiment has seven warm shuffled rounds after full parity, all
bytes, CRC, combined, fold. Require supplied sliced hash3 <=0.95x D
on either schedule to call it an advance at equivalent obligations.
Require a real-count restored-order arm <=1.25x D on both to continue
the direct packet evaluator. Preserve the algebra if it misses. Seek
which term to eliminate next. All VM only.

X result · FAIL for both thresholds. See candidate.py candidate.tsv
and candidate.log. Paired hash3 precompiled vs D 1.263 serial and 1.176
workers. Absolute medians respectively 209.45/108.23 ms vs 158.12/92.11.
Precompiled closure 185.40/101.02 ms. Fewer nonempty visits did not
pay for a larger randomly addressed source. Over the two valuations
the ordered-ID vs supplied-slice double ratio was 0.921/0.864.
After restoring real classification, the fastest full order was
1.990x D with workers and 2.377x serial (closure parallel). Full
wiring, ordering and evaluation from 55,330,918 B or 74,302,598 B of
graph records cost 227.07 and 231.79 ms with workers. D uses 75,291,579
B. Prices exclude small headers and capacity, include guards for
dictionary scans. All fold and CRC checks passed. Single illustrative
VM acquisition at ×1 with no order or reference from maximal runs and
primary: 6.271 s shared U builder, 1.437 s legal options and material,
1.011 s closure plus export or 0.227 s hash3 plus export. These include
export serialization, exclude entropy, run formation and supply parse.
X timing setup also includes a reference check of the supplied tape.
None is a plausible full acquisition price for a new decoder yet.

### X2 · test an implementation disadvantage before leaving direct packets

In X, appending the front partial to out required truncation before
resize. This zeroes the full output even for an empty front, unlike D.
Use an auxiliary prefix buffer, resize on the *existing* length and
copy it in. This removes one bulk write. Compare paired to unmodified
X in one binary, on the closure order and wire arms, and the hash3
live-ID, parallel order and wire arms with D matched. Seven rounds as
X. If either parallel arm now passes 1.25x D on both schedules,
reconsider the conclusion. Also report the actual paired effect.
This is a sensitivity test, not a new structural claim.

X2 result · VERDICT UNCHANGED. After/before paired 0.986/0.944 for
parallel closure and 1.010/1.009 for parallel hash3 (serial/workers),
0.972/0.880 for hash3 live. Fastest restored order 2.399/1.855 of D.
See scratch.py scratch.tsv. Stop the direct X arm. A plain delimiter
return or a wavelet trie is also old (#553, Astra and trigram induction).
The shortness of an ordering matters little until evaluation is bulk.

### Y · change order without re-reading the spectrum

The object (unitigs of the cyclic de Bruijn graph) is old. See
c9262be5 and [Carbon C-4](https://github.com/lmmx/mibz2/blob/aee62455fe2634cfca48f7a05e84139455818490/research/carbon/c4-debruijn-unitigs.md),
[critique](../../docs/journal/2026-11-24-algorithm-level/reviews/carbon-cycle1-critique.md).
The question here is the cost of *acquiring* the compacted graph and
all its lexical addresses without k−1 whole-column scatters or an
address resolution per row. Do this for every multiplicity directly
from runs. No Q=0 hypothesis about addressed work.

Orient arcs along LF. At order k, vertices are k-words, edge aU takes
U to the k-prefix of aU, prepending a. Its image is a complete lexical
interval. Keep vertices with either indegree >1 or outdegree >1. The
number is at most 2 Delta_k, summed degree at most 3 Delta_k. Every
path between kept vertices has a common multiplicity on all its edges.
Carry its records in LF order. A record holds the first image rank and
first byte of its distinct (k+1)-word and a link. At a junction keep
the incoming paths in arrival-interval order and outgoing paths keyed
by their first letter. The L slice is needed only when outdegree >1.

Advancing k makes these edges into vertices. Only the **first and
last** edges of a path can become junctions. For a path with l>1 edges
use one connecting arc whose record list consists of the last l−1
records. Even their lexical addresses are unchanged: the previous
vertex of each step had exactly one incoming edge. The extra right
letter is forced on the whole arrival interval. For every old junction
v and each arriving path ending on interval v c, split by the different
L letters a there. Each realized pair gives one arc from v c to a v,
with first byte a and image one part of the old first record a v,
split stably by the c groups in increasing rank. Reuse that first
record for one part and allocate one per excess part. Then join
1-in/1-out paths in constant work per arc by splicing their lists.
Circuits of forced cells freeze unchanged for the rest of the process.

Thus only d_(k+2)−d_(k+1) births. Intermediate endpoints at most
6 Delta_k. Intermediate arcs exactly endpoints + Delta_(k+1).
In-degree and out-degree here count **distinct** edges. Only scan
non-largest L slices at two-sided junctions, retaining U's bound
O(r log n + d_(K+1)) word operations across all levels, now without
a factor for spelling lookahead for unbounded K. Even when the excess
goes to zero no more processing is needed except final extraction.
Live state O(r + d_(K+1)) words. No successive full-level indexes.

Two outputs. First, an arbitrary late mark lies in exactly one record
interval. A scan already needed to emit labels locates it and transports
it by the remaining path length to the terminal vertex at the same
offset. No bridge history. Complete actual order with stable wiring
on the remaining junctions. Second, directly Eulerize the contracted
graph for all phases. Within a path every (k+1)-word has a contiguous
origin by subtracting its ordinal from one path base. Extend the tail
of each reversed trail by k bytes from arbitrary incoming paths.
All-path origins suffice for path-relative queries. Random external
rank queries would still need a predecessor index.

Test binary columns through ten, ternary through seven, all primary
ranks, disconnected and periodic, through order 31. Real 431, check
all transfers and marks and all-phase stores at orders 3,7,15,31.
Cross-check T and U. Count per-level work, live storage, full material
and order relative to U. Seek at k=31 m<0.12n, 4 B per occurrence
plus 8 B per path plus d_32 <0.55n before headers, no predecessor
lookup for arbitrary late mark, fewer than 3 d_32 new pair transitions
(including reused). Report even if failed. VM acquisition diagnostic.

Y result · CONSTRUCTION AND WORK PASS / JOINT PRICE FAIL. All 589,888
binary and 682,368 ternary marked cases, including shelf windows at
every rank. 431 real blocks at j=3,7,15,31 check all occurrence transfers,
marked bytes, every distinct shelf origin and exact counts against T
and U. At j=31 there are 654,227 junctions, 1,359,988 paths with
38,108,489 B letters including closed circuits, 18,666,395 visits (8.90%)
and 2,623,501 L fragments. 123,655,549 B at prescribed price, 58.97%.
Computed shelves give exactly 59,527,288 B with one origin per path.
Across all 31 lifts 101,880,665 pair transitions (2.673 d_32), 56,574,157
histogram fragments, 135,550,367 temporary arcs including carried
interiors. At the last lift only 7,261 double-sided junctions, with
116,591 visits, induce nontrivial histograms. Illustrative VM build
sum 7.48 s, reference full reading 1.16 s at order 31. Occupied storage
up to 22.31 MB for a block plus excess capacity and output arrays. This
is a different acquisition with a bound, no speed advance. See
junctions.py junctions.tsv; the reference has spare members, asserts
and label placement coupled to explicit correctness checks. Try to
remove order work on groups of transitions, not on individual labels.

### Z · change the unit of order to exceptions to a prediction

On U pick at each vertex the most frequent outgoing packet as default.
Break each cycle, initially by making a minimum-width default exceptional
as well (stable tie by byte for packets, rank for sites). Every other
departure is an event. Removing event arcs gives a forest pointing at
roots. Aim to find the **next event for every event** without a single
successor probe along the marked orbit. Price the cycle tax separately.

Postorder rule. At v its slots in order are the concatenation of
incoming event packets and the survivors of default children in their
lexical arrival order. Each event packet contributes its ordered event
IDs. Remove the slots belonging to events by the L slice of v. A
removed ID i names the earlier event and the event occurring at this
slot is j, so write successor[i]=j. Leave all surviving IDs in order
to supply the default arc towards the parent. Only stable deletion,
concatenation and naming. No identity moves through a forced byte.

**Stronger static form.** List the incoming event IDs in the induced
leaf order of the forest. Traverse postorder, processing sites of v
in increasing *original* rank. If b earlier leaves outside the subtree
are still present, digit b+(slot index in v)−(previous deletions at v)
selects the exact ID to remove among all remaining leaves. The b's
are sums of the default widths and event widths in already processed
sibling lists of the current ancestors. Thus the routing is inversion
of a Lehmer code specified WITHOUT vertex list surgery. A whole event
run uses a single digit and consecutive removal count. Test a BIT
unrank against the direct stack of survivors, including the initial
mark. Cf. the separate MTF use of Lehmer digits in the synthesis
review. Count both run digits and event ordinals.

Along a default forest let P_v be the concatenation in forward byte
order of the words between the root and v. For event e:u→v, all its
occurrences, however they separate, spell **suffixes of P_v B_e**
until the next event. In fact if the next event leaves z, z is an
ancestor of v, and prefix P_z is removed. Length = depth(v)+|B_e|−depth(z).
For each e buy only the longest requested suffix and a length at each
event. This makes a flat one-slice packet soup even though endpoints
are variable. Repeated material is not free. To recover a late mark
within v, locate the leaf surviving to its slot at postorder v. Remove
the delay from the previous event to that slot from the projected mark
shift, or equivalently transport to the next event and add the delay.
Frozen circuits still need their own spelling.

Test U before any retiming at k=0,1,2,3,4,6,8,12,16,18,24,28,32.
Tiny binary through ten and ternary through seven, every mark, all
orders through 32. Real 431, every contracted step and mark, includes
both execution forms. Price H event occurrences, the extra ones from
cut cycles, number of event runs, spelling volume (full paths vs
trimmed), maximal stored and realized lengths, 32B chunks per use,
working space and acquisition separately. Seek some k with
H<=0.02n and 8 B per event + 8 B per exceptional arc + trimmed
spelling + frozen <=0.4n and <=1 command per 16 B. If passed price
the physical evaluation, otherwise ask whether prediction errors or
default cycles dominate. Investigate constructions that don't first
pay U. No VM timing as i9.

Z result · ORDER PASS / SIZE FAIL. Prediction.hpp (lower-case file),
predictions.cpp and predictions.py predictions.tsv. The deletion code,
stack of survivors, every contracted step and mark agree on the entire
corpus and 1,312,014 small marked cases. At k=32, H=3,360,596 (1.603%),
705,183 event packets, 1,638,042 run digits. Only 9,034 events from
breaking 1,132 cycles. At most 4,990 active slots on the stack in a
block. 4,272,706 survivor moves. VM sums ×1 from U, 64.33 ms construction
of the forest and static program, 32.96 ms direct compaction, 101.82
ms alternative BIT. Reference trimmed spelling creation 1,081 ms.
Longest path 5,697, realized 3,800. Untrimmed 248.56 MB, trimmed
67,434,989 B with 8,801,853 32B commands, prescribed price 99,968,931
B (47.67%). k16 47.25% but more visits. No full pass.

The Lehmer digits are a useful upside of the fixed-diagonal obstruction
(0842-independent-fixed-diagonal). Here an ordinary BWT computation
gives digits *without the permutation*, and can also unrank them in a
specific postorder. The local stack's dense traffic still counts.
Cycles or histories of misses alone do not explain the price. Next
reduce the cost of sharing the material of a whole family of suffixes.

### Z2 · optimize cuts at event packets after deleting defaults

Use the prediction forest and true event successors, before following
the primary. For event packet e leaving vertex u, form a cover A_e as
its longest requested forward spelling (length M_e) followed by the
k-byte context u. If the next event belongs to packet f, the old
spelling has length n_ef set by its exit depth. The right context at
that exit is its source vertex. Shift each event of packet e forward
by **d_e**, selected from legal cuts at u as in W. Allow different
event packets from the same vertex to select different cuts. The new
spelling is
                   A_e[M_e−n_ef+d_f .. M_e+d_e).
Only require n_ef+d_e−d_f>=0 for actual pairs. Intermediate default
edges may individually become negative. For fixed e the shifted
spellings remain nested suffixes, even if the longest member changes!
This is a constraint at event boundaries, not a promise about words
between events. Weighted lap length is invariant. A primary mark
uses the Z shift and subtracts the event cut in the final rotation.

Start with the earliest legal cut everywhere. Let c_ef be its length
(decoded for the actual objective), C_e=max_f c_ef. For any other
legal choice let p_e be the additional decoded displacement in u
relative to the earliest. Price exactly one longest spelling per e.
The objective is the sum of C_e+p_e−s_e subject to
                 s_e <= C_e−c_ef+p_f    for each realized f.
Raw and decoded displacement agree in order, and linearity across
overlapping safe cuts gives c_ef+p_e−p_f. A minimum closure again.
Use the union of candidate RHS values clipped at the smallest of
their maxima, chaining each s threshold. The constraint to f needs
only a first-exceedance implication for each f threshold. Equivalently
s_e has at most k+1 distinct values via its raw cut on A_e: an
original maximal suffix bounds the earliest start by k. Compare
earliest, hash3, minimum decoded per packet and a stricter optimum
tying all event departures of u to the same cut. All use actual
event-level nonnegativity only. These are material objectives, not
hard zero-action objectives or acquisition times.

Binary columns through ten at k=4,6,10 with brute small instances.
Pinned corpus k=18,24,32, expand and verify each suffix and the marked
seam. Charge 8 B per event + 8 B per exceptional packet and frozen
as Z. Include the true raw price before any local RLE scan and the
decoded price. Seek the same 2%, 40%, 1 per 16 B gate as Z. Charge
selection separately. If the longest member remains expensive,
investigate a recursion on the exception graph. For any fixed e the
survivors arriving at the same exit still form a contiguous interval
in the exception order of that vertex. Thus (e,exit) may itself be a
new stable packet. Count seams by the first default-vs-event split.

Z2 result · STRICT MISS. 12,700 brute prices for 11,228 closure
optima, 199,888 small marked tests with legal domains. 431 x3x4
real cells, all suffix inclusions, weighted telescoping, preliminary
and expanded finite words pass. See event_prices.py event_prices.tsv.
At 32 under independent event cuts the longest requested decoded
dictionary shrinks to 51,601,565 B, yielding 84,135,507 B (40.1206%;
raw 40.1212%). 8,395,688 copies. The longest exit changes on 713
packets. Tying cuts per vertex only costs 271,461 B more. Setup
and selection VM ×1 event 807/2392 ms, tied 567/729 ms, after the
old supply. The hash rule gives 7,710,637 copies but over 101 MB total.
Do not move a threshold post hoc. Try making routing itself cheaper.

### AA · a recursive decoder of exceptions using only intervals

Generalize from lexical packets. Each vertex has a linear order of
slots, a run list of outgoing packets, and an incoming list. Each
packet sends all its departures, stably, to one **contiguous** interval
at its target, and has an arbitrary positive word. This category is
closed under Z prediction. At every old vertex keep just its event
slots, in order. A packet e makes one new packet for each next-event
vertex z among its arrivals. At every successive default step its
survivors are contiguous at the receiving vertex (stable deletion).
Their projection on the event positions at z is again contiguous.
Its word is the old e followed in LF order by the default path to z.

No occurrence expansion is required. Use Z's postorder removal digits
in runs on the implicit sequence of arriving event packets. Keep the
surviving **ordinal intervals** of each as one global sequence under
rank erase. For each deletion remove a range and record every resulting
original subinterval tagged by (e,z); append or extend this one packet
in the incoming list at z. At most two splits per deletion, at most
one internal split leaving *both* old sides. Thus at most number
of event packets plus twice number of deletions fragments overall.
Sort these tagged intervals in ordinal order and consume a prefix
from each e for each old departure run of e to form new local orders.
A single mark queries an ordinal at the vertex before its deletions,
then lands at that ordinal's eventual removal site with the depth
difference. Event labels need just the earlier e, total length and
default forest. Retain as a path recipe. Never traverse words to
decide order. The proof admits O((R+E+V) log n) deterministic time
per level by balanced trees, linear input-sized storage; an executable
version may use a different structure. Scan the final order only
after all levels. Repeated all-default loops are cut as events; this
version need not converge rapidly or at all on a single self-loop.

Sharper bound: adjacent old occurrences in a run of an exceptional
packet that acquire different next vertices first separate at a
default vs event switch while still adjacent inside a surviving band.
Charge them injectively to these switches. Therefore R' <= R_E + B,
exceptional runs plus number of switches, at most R + R_D. Also
E' <= E_E + B, charging a first separation to each excess exit of e.
These control descriptions, not number of distinct bytes.

Test from actual U at 1,4,8,16,32 on all 431 at up to eight rounds
(or stop at unchanged mass). All ranks of binary columns through ten
and ternary through seven at 0,1,4,8. At each step verify every
induced successor, words, structural bounds, projected marked answer
and frozen circuits. At k=32 verify the first prediction against Z.
Seek <=0.5% n visits within four steps from k=32, no run explosion
over 1.25x input run count and retained recipe e.g. 8 B per
starting arc plus letters, 8 per new packet, 8 per last slot plus
frozen <=0.5n. Measure trims, joins, peak temporary and time. No
credit for order unless real spelling variant also checked. If it
fails, test the hypothesis that vertex count, not events, is the
residual bottleneck. Consider moving vertex boundaries.

AA result · FOUR-ROUND MISS. The AVL sequence kept ordinal intervals
only. 192,632 tiny marked rounds. 11,054 real marked rounds and
1,172,754,897 prior slots fully verified. Z matched at round one.
At k32 fourth, 1,420,794 slots (0.6775%), 1,083,960 runs (47.8% of
input runs of this U graph), 683,648 packets and a 99,131,648 B
ledger. At eighth 989,284 slots (0.4717%), 116,006,304 B and 146.90
MB for a *flat* dictionary. Neither is a complete pass. The ledger
can fit 8 B per level packet on this domain by retaining (<2^20)
previous ID, byte length and next-on-default ID. Level zero uses a
flat offset in place of the previous ID. 8 B per final control plus
frozen and material. The defaults column prices an additional per-
vertex table if the next default is not directly packed. The stored
verification graphs and scanner arrays are larger. Per-block inputs,
raw rows, pricing and counters in layers.py layers.tsv. One illustrative
VM sum from U, 1.392 s at k32 through fourth, 2.179 through eighth,
before final evaluation. k1 after eighth still 77.106 M visits: too
few states for a sharp prediction. The cycle tax is small at k32.

### AB · predict the next packet given this one, then discard the lift

Lift a stable packet graph by making each *arriving packet* a vertex,
in rank order, and taking realized consecutive packet pairs as new
arcs. Split the outgoing run list at incoming boundaries, collect
equal departing IDs f only inside an arriving packet e. They reach
one subinterval of f. This is a new stable packet graph in O(R+E)
with at most R+E−V runs. All slots at identical numeric addresses.
New labels alias the old departing packet f. Apply AA, choosing a
widest next f for each e and breaking cycles as before. Default
successors are now a partial function **on old packet IDs**. A new
exception label needs only the old f and a length, continuing on
that shared function. The much larger lifted graph can disappear
from the recipe. Count aliases by (old f, realized length), without
assuming they retain the same next default at the following level.

This changes boundaries *to improve prediction*. It can also enter
at order zero with one vertex and a loop per L symbol, using no
lexical levels of U. Compare the original grid 0,4,8,16,32 through
four lifts or no change. Same tiny cases as AA, every transfer
including the interim lift, direct old-packet recipe execution,
finite marked answer and frozen cases. Price 8 B per old and new
packet as above plus level zero spelling, final 8 B per control,
without an intermediate lift. Require <=0.5% n visits, <=1.25x initial
runs and <=50% n recipe within four rounds from 32. Additional
question: can direct from L reach 8% visits with <=1.25r runs by
round four? Compare work and time. Cost of readout still separate.

AB result · BOTH STRUCTURAL TARGETS PASS. 304,085 tiny marked rounds,
6,219 real marked rounds, 593,091,560 original slots checked in their
lifted forms. From L alone (k=0, one loop per byte initially) after
three rounds, 16,208,895 visits (7.7293%) and 8,606,610 runs. After
four 3,385,426 visits (1.6144%), 2,406,165 runs, 1,885,157 packets.
8,664,743 commands in flat 32B chunks, 98.74 MB flat letters. The
layer recipe however is 133.87 MB, with 6.67 M third-stage packets.
10.826 s to build on a VM core including the first, near-unchanged
run list. No full LF table or primary traversal in construction.

From U at k=32 after only two conditional contractions, 860,384
visits, 719,079 runs and 81,615,088 B recipe. Fourth 10,850 visits,
10,839 runs, 10,835 packets and **76,453,744 B**. From U at k=8
after four, **84,205 visits** (0.0402%), 83,845 runs and **63,000,609
B** (30.04%). Flat dictionary 209,292,578 B. Charges per copy excluding
headers, the U graph discarded upon keeping level-zero letters,
offset, length and next-on-default. Every path name, length and
successor uses at most three 20-bit fields, including sentinel. Code
and observations conditional.cpp condition.hpp conditional.py
conditional.tsv, stopped cases carried forward with zero additional
work. The k8 AB reference alone took 1.856 s on one VM core on top
of U, and k32 1.033 s. The representation is not an evaluation
timing. Next price the actual path expansion and alternatives that
avoid expanding one word at a time.

### AC · turn a path grammar into local hot and literal programs

Return from construction to the desired expensive action: one wide
read, one wide write, integer advance. Do **not** give a global sequence
of these operations. Retain AB's final packet permutation, mark and
shift. Each final packet has its own local program. Starting at the
top, select the first descendant of multiplicity at least q and length
at least l on each path as a flat dictionary label, once per label ID.
Emit it with consecutive <=32B chunks. Other leaves are literals.
Join adjacent literals *across ancestor boundaries* into one stream
per top packet, then chunk. This is related to the width horizon of
72374e6e, but the lifted prediction grammar, weights, ordering and
RLE contract are distinct. Also try the inverse marginal threshold
length*(width−1)>=c*width, with the length test and width>=2.
A simple decision ignores the future sharing and exact rounding, so
test a grid without claiming optimality.

Monoidal accounting without an ordered lap. A summary has length,
literal mass, command count, first and last literal stretch. To join
two summaries deduct the two touching literal chunk counts and add
the chunk count of their concatenation. Sum the command counts over
top packets to price supply, then separately with their multiplicities
to price execution. The supplier can mark a possible count byte if
the 4 preceding raw bytes available *within* the packet are all equal,
including positions with fewer than four such bytes. This uses no
cross-packet information. At execution verify using the actual output
and ordinary clock. Supply no accepted counts. Count candidates can
be composed across the grammar by carrying three boundary bytes and
accounting for crossings. For census use flat top words before actual
ordering. Also price local candidates and guards. The mark is supplied
as final slot and signed delay. Frozen circuits carry their own raw
period and phase. Never supply global program order except controls.

Use k=0,8,16,32, four conditional contractions or early stop as AB.
q=2,4,8,16 and c=2,4,8,16 with l=1,4,8,16. Include all-literal
diagnostic. 4B commands, 12B per top packet (op start, candidate
start, length), 4B per alarm, 8B per last slot (allow arbitrary
20-bit components), 64B header/guard per block and frozen bytes.
Report actual execution separately. Seek 40% n, <=1 command per
20 B, <=0.5% n visits simultaneously. Choose least total bytes of
passing arms with ties by executed commands. If none, minimize the
largest normalized overrun and record the failure. Also pick the
best direct-from-L arm by the same rule for a comparison. Charge
acquisition, seams, checking and real ordering in the next step.
Finite corpus census with checks on earlier recipe invariants.

AC result · MISS. No nonliteral arm met the full structural gate.
The minimum normalized maximum was 1.0489 at k8 q4 length 4,
87,981,303 B, 10,220,346 executed commands with 180,112 possible
count positions. 15.48 MB dictionary and 29.26 MB literals. The k0
direct winner by rule is q16 length 4 with 125,844,668 B, 15,397,501
commands, 6,240,809 possible count positions. The limiting normalized
factor for every direct arm was visits 3.2287. See cutsets.py
cutsets.tsv. No performance verdict. Try a shared ID per distinct
chunk (the unique chunks of both literals and dictionary) and pay
just two bytes per instruction plus the index where it fits.

### AD · carry possible sites through the order construction

The ~6.2M conservative head checks for k0 need not live in the
program. Project Q3's possible **cyclic starts** (G=128 J=8192) as
sparse marks at the same time as the primary. Initially position x
is the first byte of the forward label arriving at rank x. If an old
rank lands at a retained rank after delta LF steps, the original byte
is at offset delta in the new *arriving* packet's forward spelling.
This includes delta=0. An eliminated vertex can only reach the next
retained position. Thus this is inside the packet and its delays add.

At every projection use the ordinal lookup before deletion, one per
mark, then join these ordinals to the sorted segment tags of AA.
The transfer to the exiting vertex and its local offset are given by
the same label interval after stable compaction. No dense rank array
and no marked walk. At the final graph move forward four positions
from each projected site. A label may end, so use the inverse of the
FINAL small slot permutation for at most four transitions. This gives
a possible count position in a program occurrence. It is all right
if the step would cross the finite cut, since no count can occur
among the first four ordinary positions of the linear answer. Verify
true counts during the materialising walk. Include incomplete-tail
test, mark inside a packet and arbitrary zero counts. Handle pinned
singleton circuits via their actual period with no supplied counts.

For k0 and k8 selected AC, check projection on every real candidate
and all marks before and after each step, new occurrence position
against an independent dense audit on the marked full lap, coverage
of all 12,029 actual counts. Test all possible marks/ranks and their
successors on binary columns through ten (possibly disconnected,
verify each step in its own cycle). Include exact size of controls,
alarms and index. Aim for fewer than 0.1% n alarms without a global
text permutation. Use the AB interval tree even if it is slow, keep
full separate diagnostic cost. Evaluate these forms in a subsequent
×4 comparison. No hardware or acquisition win presumed.

AD result · PROJECTION PASS. Every step agrees through all real
contractions, small and disconnected. 163,440 small active projection
checks and 29,408 frozen, then 429,604 active real checks and 28 frozen
across both. All 42,981 projected alarms per arm (0.02050%) contain
12,030 cyclic starts, 12,029 accepted counts. In k0, 7,369 four-byte
advances cross at least one boundary. k8 only 331. Largest k0 block
30,013 slots and 25,945 programs. k8 at most 670 of each. Delay
inside the single arriving packet is verified. In k8 it can be as
large as 113,808 B. See projections.py projections.tsv. Timings for
the early U bridge join and AA projection are diagnostics: they
include acquisition and extra audit scaffolding, not pairwise
marginal prices. Much more expensive than the final small inverse
at k8 (2.62 ms ×1). Use a packed occurrence with two u16 IDs and
two u16 indices for its alarms. Keep the actual size counts in AE.

### AE · read only ordered local programs from an unordered graph

Compile the selected AC program for each top label using raw grammar
references, for k0 q16 length 4 and k8 q4 length 4, depth four.
Supply: byte pool with red zone; local raw copy programs per packet;
u32 program starts; eight-byte (next,id,alarm begin,alarm end) per
occurrence; Q3 possible count sites in program coordinates from AD;
projected primary slot and split in its incoming word. One contiguous
body for each literal island, one register-sized op per <=32B
subspan, one stored spelling per selected label. Compare direct u32
ops vs an indirect u16 index selecting a unique u32 descriptor per
chunk, including literal chunks. Count any wider fallback. The worker
must find the marked ordering. For a full lap the projected shift
lies *within* its first forward word. Emit the suffix, all others,
and then the prefix. Don't issue the split command twice for the
same bytes. Check alarms at the output cursor. Complete CRC, loan,
combined and ordered fold. Tiny frozen periods have no order left;
supply unrotated period from their actual grammar and phase, and
rotate and expand those at runtime.

Control groups are D, and (for each AC arm) preordered single program
with actual Q3 tests, local direct with real order and tests, indirect
with real order and tests, and local direct with dense unsupplied RLE
scan via in-place finish. Count parity including every candidate,
actual block bytes and CRC, all 1,724 blocks. Seven shuffled warm
rounds of fixed service 0,3 as before. Seek <=0.95 of D on either
schedule, record how much of D's service cost is recovered even if
missed. Require <=1.15 of D on **both** to proceed with physical
candidate review. Report paired interaction of order/control size,
and inline validation vs dense. Include the true one-copy generation
cost from runs and mark; no paid decoder verdict from supplied
programs. Measure alternative loop shapes if code shows a specific
defect, preserving this pass.

AE result · STOP at this layout. See programs.{tsv,py,log} and
programmed.{tsv,py,log}. Both binary spellings fit even the 16-bit
address space throughout the corpus. k0 uses 96,733,312 B direct,
93,295,816 indirect. k8 86,766,047 and **78,061,721** B respectively.
These include 36 B frames on the mixed scratch format (one length
can be omitted if saving only direct), controls, guards, tiny
rotations and alarms, plus separate expected CRC and stream metadata
as always. A single unoptimized dual-form export is 208,739,275 B
for both k and u32 use IDs. Cold parsing and conversion to both timed
variants 47/44 ms ×1, reference linearization including hard audits
736/599 ms. No parse in the timings. Each timed replica is distinct.
Starting at maximal L runs and primary only, per-block single VM
diagnostic sums, k0 and k8 respectively, shared Q3 111 ms, U 83 ms
and 5.73 s, projecting U 1 and 434 ms, Book 11.90 s and 2.89 s, local
program compilation 965 and 330 ms. No cost assigned zero by
virtue of being outside a timed replay.

All 1,724 blocks agree, 42,980 and 42,954 local possible counts
(the remainder are frozen tiny periods with ordinary RLE1). Seven
shuffled VM rounds in milliseconds, serial then 3+reader.

|k|program|ms|paired / D|
|--:|:--|:--|:--|
| |D|137.28 / 89.61|1 / 1|
|0|preordered|208.11 / 123.80|1.550 / 1.355|
|0|direct|704.74 / 374.86|4.675 / 3.437|
|0|indirect|683.50 / 296.01|4.921 / 3.331|
|0|dense finish|750.74 / 356.04|5.614 / 3.658|
|8|preordered|185.76 / 111.26|1.366 / 1.223|
|8|direct|269.59 / 143.16|1.966 / 1.576|
|8|indirect|255.04 / 150.24|1.839 / 1.528|
|8|dense finish|348.81 / 188.81|2.507 / 1.966|

Ratios, especially outlier ranges, do not sustain a close
ranking. k8 direct/linear 1.450 and 1.289 despite just 84,205
links per copy. k8 indirect/direct 1.019 and 1.032. k8 dense/direct
1.409 and 1.247, k0 dense/direct 1.054 and 0.961. Reducing the
role of the per-byte scan changes the price of the order. The
linear control simultaneously removes piece bookkeeping, supplies
order, splits the seam and makes the command stream sequential.
Separate those interventions before pricing a residual ordering
problem.

### AF · split the physical order from the information in it

Eight k8 direct layouts in the same randomized service, D and k8
linear as repeat controls. Cross three binary interventions.

* Oracle the short itinerary alone (same slot values in an array,
  skip link chasing and reversal, no cut changes).
* Lay out unique *command lists* by first use, retain IDs, all
  aliases and local cuts. No other field can infer the order for
  free. Each occurrence still has its own alarms.
* Lay out unique *source chunks* by first use, without changing any
  copied byte or length, including length of the guard.

The latter two are explicitly supplied WYSIWYG layouts. Report their
initialization costs separately. If merely ordering slots buys <10%
paired in the original and in the fully repacked case, look away
from the residual graph as an explanatory variable in the evaluator.
Otherwise revisit it. If either layout change is worth ≥10%, seek a
constructor that fuses or approximates first-use order without
writing everything twice. Check interactions by ratios of paired
ratios. Same seven rounds and parity gate as AE.

AF result · no support for attacking the last 84,205 links in
isolation. Skipping them gave 1.024, 1.007 paired in the original
and 1.091, 1.008 in the repacked layout. Changing source layout
alone gave **0.871 and 0.695**. Changing list layout alone 0.997,
0.961. Both jointly 0.760, 0.900. Enough to investigate source
layout. The 3-way multiplicative interaction ranges 0.53–6.22
and 0.42–3.91. D itself has 135–257 and 85–183 ms ranges.
The variation is too large to assign the interaction a sign.
One-time preparation of the four carts, 11, 21, 133, 81 ms
per copy including cloning and construction of oracle ready queue.
The non-reordered list here has the same ID space. Reorder lists
and the IDs change to keep the same two-entry bound lookup.

### AF2 · stability under a different shuffle

Repeat AF unchanged except for shuffle seed and 11 rounds. Add
a diagnostic for whole-process user + system time via /proc/self/stat
outside the wall interval (centisecond ticks here). Also read guest
steal deltas from /proc/stat for diagnosis. No trimming. Require both
source-only ratios <0.90 again for a persistent signal, report
interaction ranges. Timing is specific to this VM.

AF2 result · PARTIAL SIGNAL. Source-only 0.8574 and 0.9111
(process CPU ratios 0.857 and 0.906) narrowly misses the second
threshold. Every serial ratio below one, range 0.800–0.922.
Links alone 1.078 and 0.867 (CPU 1.083 and 0.971). Both
layouts with real order have medians 179.0, 104.33 against
original 224.98, 133.56 and D 132.5, 102.01. Interactions
remain too wide for confident interpretation. Steal5 is the
increment in reported guest-wide steal ticks in ms over the
interval for all five CPUs. Do not subtract that from the
wall time. Variation cannot be removed by inspection.

A practical improvement follows even from the partial signal.
Once all event pairs are constructed, walk only the small
final links. Visit each distinct packet in order of first
use and run the compiler then. Allocate hot chunks on first
use and stream literals at this visit. The compiler may visit
the within-packet pieces backwards (LF order), so literal
islands may be stored in opposite physical order within a
word. A reverse stack per long label or a pre-count of
space can buy exact forward order. Neither layout needs a
second copy of the whole pool. No claimed speed of this
constructor. The serious error was to regard the low
number of visits as an automatic price for evaluating the
long hidden labels. Use it to **choose an order of work**.

### AG · a sparse clock at a fixed point of lexical refinement

The earlier [diagonal](../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-0025-independent-diagonal.md)
already gets exact positions by intersecting equal-letter wires.
Another possibility starts from a different earlier obligation. If
order 4 of U is ever reached, is the **entire run-length clock**
already observable at that contact? Avoid an extra scan of all
wires, an approximate rank index, or walking new grammar paths
just to determine the local weights.

A nonconstant cycle containing aaaa has both a and a different
letter before aaa. The same holds for a and aa. Thus the context
aaa survives to order 3. The outgoing packet a there must arrive
immediately back in aaa, since it prepends a. Its target interval
is exactly the four-equal starts. At the U split into children aaab
the widths going into this packet are *already* the ordered lengths
of the intervals aaaab. Read its part list even if the child is about
to retire. For constant cycles the same argument holds whenever aaa
survives. If aaa does not survive but starts exist, every member of
those starts has a constant cycle. These are precisely the old
retired period-one circuits of this letter, at their original ranks.
Take old retirements only. New retirements in this very split can
include the aaaa child, duplicating its constant cycles.

With sorted access to the retained contexts, this costs at most
sigma searches and sigma² part visits beyond U, plus inspecting old
period-one circuits. A crossing interval supplies (row range, a, b)
for potential **starts** without finding the count row. Carry the
marks in AD to the short permutation. Evaluate its byte offsets once
and sort only the resulting sparse records by marked position.
Greedily accept a start at distance ≥5 from the preceding accepted
start if five bytes remain. Fewer than four remaining means a false
cyclic crossing. Exactly four at an eligible start is malformed.
Every marked position and output length is now determined, before
any expansion or spelling in the grammar. This still has to be
realized and priced.

Check exact coverage and values against F and Psi on all binary
columns to length 10 and ternary to length 7, all marks and cycles.
Check every projected offset against the actual dense single-lap
position on full-lap tiny columns and the corpus at k8 after four
rounds, compare all greedily accepted edits and lengths, including
repeated, overlapping and truncated cases, all count values. Count
the physical price and additional work of extracting the clock
from the already produced split. Require ≤0.1% n tags, no extra
walk or scan of L and full edit parity. Keep acquisition separate.
If available, price this alongside unsupplied evaluation of the
actual packed grammar. No cost credit for merely exposing a value.

AG result · PASS. At U3→4, scan 14,495 outgoing arcs after
797,902 binary-search comparisons. 1,939 groups, 12,030 starts,
12,029 greedy accepts and exactly 209,700,196 output bytes, 84,205
links at k8×4. All 39,758 tiny marked cases checked, 5,191
full cycles also projected. 524,288 all-value hand cases.
One-copy diagnostic sums in scars.tsv. Search, grouping and
expansion to individual tags 8.93 ms at this contact, after
3.704 s to reach it. Another 1.730 s to k8, 282 ms for late
projection through bridges, 3.129 s for the four contractions
including marks, 3.80 ms on final graph to resolve all positions.
The earlier trial after this contact was approximate. This one
has no quartet overcoverage or count value uncertainty. Neither
case is evidence of affordable delivery yet.

### AH · a surviving witness, even without contexts

Use k0 and the first conditional contraction. Its lifted vertices
are F buckets. A self transition s=(a,a) CANNOT be a default in
any acyclic predictor. If chosen it forms its own cycle. Therefore
all slots with L=F survive as error events, including all three
interior slots y1,y2,y3 of aaaa b in forward order y0..y4.
Let d be the new packet for s stopping at a. It has length one.
Indeed an acyclic default path starting at a cannot end at a
after a positive number of steps. The two links y3→y2→y1
are both d. In particular y2 has incoming and outgoing d, so
it too is an error in the second lift. **The converse requires
care.** Two d's give only three a's. The departure at y1 must
also originate at s, whatever its eventual stop. Obtain b as
the last predecessor vertex on the path into y3. Every packet
entering a has this colour even if it traversed many defaults.

Intersect ordered compressed departures of d with their own
arrival interval, and with the image/preimage of the two outside
conditions. No need for the original diagonal list. The middle
y2 is a surviving rank with zero shift through two levels. Mark
it and subtract two **cyclically after** finding its coordinate.
This is an acquisition for clocks inside an actual short-order
constructor. General invariant: k consecutive copies of any loop
packet guarantee k-1 consecutive retained slots and k-2 copies
of its length-preserving distinguished loop on the next graph.
After d passes at least k-2d+1 such slots survive for k≥2d.
The length-preserving step is guaranteed only between successive
self events. The case of an isolated constant cycle is included.

Use only the first graph, old-event and last-predecessor tags
on new packets. Count visits to compressed departures and actual
intersections vs the size of the whole graph and diagonal.
Check tags, following byte, two-level persistence and marked
position for all tiny and real cases as in AG, full edited lengths.
Retain raw comparison. If still a full scan of the new runs,
seek how to acquire the result in a zip during issuance.

AH audit correction before real data. The first tiny check
failed an arrival-slot assertion (selfloop0.log). Packets are
ordered inside each vertex, vertices themselves are visited
in forest postorder when the arrivals are assigned. The colour
zip must reset to that vertex's own incoming interval.

AH result · PASS after correcting local arrival order. In the
stitch of 17,379,465 pieces, 740,511 were self-origin. Coalescing
gives 658,198 source spans S and 613,388 one-step spans D. Intersect
D with inverse images of S, take the inverse image under D again,
then colour by incoming packets. Two filters took 740,137 recorded
advances/overlaps besides the two D scans, then 9,576 arrival or
vertex advances, 978 predecessor steps, 2,359 groups. All 12,030
starts, 12,029 edits, values and lengths recovered. The extra scans
are on self spans. No additional complete scan of L or the 14.38M
runs of this layer. Both span arrays logical 15.26 MB (max 211,680 B
per block), plus the temporary intersection spans, values and
projection state. This is not a claim of negligible overhead.
Original empty graph with only one letter is handled directly,
one pinned byte. All 39,758 marked tiny cases, 5,191 full projections,
79,056 zero-delay checks at level two plus corpus. Counter
'constant' sums lengths over the all-one-letter tiny mark cases.
Times collected in the full validation binary in selfloop.tsv.
VM ×1 first lift through stitch including observer 2.246 s, filtering
and value assignment 7.76 ms, further contractions with projections
9.132 s, final location and edits 56.45 ms. Audits and the initial
construction of Net over the runs are excluded.

Underlying proof. Let S(v) be the slots at v whose departure has
old origin (a,a). D(v) is the part of S(v) sent back to v, as a
stable partial map. D⁻¹(D⁻¹(S)) gives exactly the y3's. For any
such y3 the next two LF transitions are real one-step a's, and
then the first step of the outgoing word is a. Its F is a by the
vertex. Conversely every aaaa has three surviving interior
departures, forcing exactly these two D edges. All words in an
arrival to y3 end with the same lifted vertex transition b→a in
LF direction. Thus we see the count byte b. Two applications
of this argument to the pure loop edge (discard the outside
tests only when reasoning about survival) give consecutive
prediction failures. They are always charged in a constructor
that breaks every cycle, even for an otherwise isolated letter.

### AI · can small conditional recipes themselves afford to spell?

Supply a literal first layer and the compact conditional grammar.
One u64 per label stores 20-bit start, length and next
(no construction widths). Layer zero has a start in a guarded
byte pool, each later start names a word one layer below. Final
packed u16 next and u16 label, u32 cumulative endpoint of start
tags for each occurrence, marked slot and cut. Tags are AG's
**potential** quartet starts, each a local offset and two bytes
in one u64. No sorted word order or decoded address is supplied.
Derive ordering and edits from the sparse values at runtime,
including the truncated tail and exact count consumption from
the actual recipe. Use backwards emission into the final buffer
with a 32 B source guard. Divide just the seam word, including
arbitrary cuts within a leaf. CRC after every exact expansion
and same consumer. Tiny rings retained as actual rotations.

Recursively supply the frontier one level lower in the evaluator:
pre-spell through 0,1,2,3 at k8. Keep full prices, including cold
spelling cost and size, each time. At depth 3 this is nearly
all the raw answer and serves only as a **diagnostic** for
the final interpreter and output. Cross depth zero with dense
finish as well as sparse, and compare D as the main anchor.
Deep k0 remains a structural control (≥209M terminal visits per
copy irrespective of the early reductions without frontier
lowering). Do not use any supplied terminal output as a candidate.

Test full one-copy structural expansion, parity of unordered
positioned candidates and counts vs actual raw answer, all blocks,
all valued tiny synthetic seams including deletion and malformed
tails. Seven warm ×4 rounds on schedules 0 and 3. Measure all
the work at and below each lowering point, delivered size, actual
execution, consumption, wait and crossed effects, retaining raw.
Seek any setting below 45% of encoded material and 1.15× D in
both schedules. If missed use the gap to determine the necessary
extent of collective action on *unrepeated* words and which
construction facts might authorize it.

AI result · STOP. The directly packed representation is real.
No precomputed terminal order. At depth zero all layers plus
the first spelling store, starts, rotation, 8 B per final link
and framing take **63,122,037 bytes** (30.10%). Base body
26,185,737 B including guards and frozen circuits, 4,518,678
labels. 12,028 start tags at run time, two others handled by
retired periods. All branches agree with raw and libbzip2.
See leaves.py leaves.tsv and recite.py recite.tsv.

|frontier supplied|bytes|terminal visits|whole labels read|serial / D|3+reader / D|
|--:|--:|--:|--:|--:|--:|
|0, dense finish|same scratch|26,015,142|34,811,589|8.008|5.553|
|0|63,122,037|26,015,142|34,811,589|7.095|6.405|
|1|71,595,766|6,048,892|8,796,447|3.775|2.777|
|2|127,169,368|2,042,722|2,747,555|2.594|1.920|
|3, diagnostic|194,275,270|620,672|704,854|2.058|1.656|

Logical whole labels count one visit per instance, excluding
revisiting the seam and the additional top-level length accesses.
VM medians D 141.67 / 97.36 ms. Even the very expensive diagnostic
supply, more than 92% of raw, misses. Sparse/dense ratio 0.865
and 1.110. Largest lowering effect is level 0→1, 0.521 and 0.481.
The prices for the supplied frontiers are not negligible. At
runs + primary, per-copy non-audit times U 4.45 s, tag 6.93 ms,
late 238 ms, conditional 2.49 s, header 3.17 ms. Additional
literal lowering 48.7, 115.4, 248.1 and 403.2 ms respectively,
before serialization and parsing. The untimed scratch export is
456,162,441 B across four distinct frontiers. Parse times in
recite.log. This closes a gap in the earlier purely structural
30% forecast. Compactness by itself does not implement a cheap
reader or an economical compiler.

Shared checkpoint 13:00. Both #3061 and #3053 independently
reviewed with local parity and merged (033a2ecf1, 187b4fe6c).
The peer handling #3064 and #3066 has the queue claim for the
paid tour. 15/15 slots. Keep registration, queue, signal and
result distinct. No i9 result yet. The journal's 7df885c1b,
4ebde3435 and 6c1d8c047 sharpen the question. How can irregular
labels share action without spending a separate pass and a
recursive sequence of intermediate descriptions to group them?

### AJ · ask for store offsets on an unexpanded byte clock

A direction from the 7df885c1b journal. Instead of asking for
the shortest repeating sentence a graph admits, ask for a common
physical action that many nonrepeating sentences can authorize.
In D's logical raw tape remove the count locations and merge
source-adjacent spans. No comparison of bytes. A page ends before
the first copy that would exceed 4095 ordinary bytes and before
each count. For each command combine 20 source bits and 12 bits
of raw destination **relative to the page**. No length field.
Every action reads and writes exactly W bytes. Within a page
these addresses are independent. Preserve program order as usual
because the intentional overlaps are not commutative. No address
depends on the preceding ordinary copy. The next page starts at
the old base plus one supplied ordinary length plus the value of
a possible count, read from the actual source at runtime. That
value copies the preceding output byte even across a page break.
A deletion adds zero. Each page has one u32 command end and one
u32 with length and optional count location. A counterfactual
stores lengths instead of relative addresses in those same bits.

This is a different *physical action*, with an ordered oracle
at the same cut as D, not a decoder. It can also apply to
local programs. Relocation costs one extra group after each
count or each ~4 KiB. A page compiler needs only one running
ordinary length as it issues a sequence, with actual count values
deferred. The final decoded offsets and every character are
derived at runtime. Include source guards and loan buffer
growth, verify no exposure of scratch, long pages, closure at
all count values, valid arbitrary cuts. Detect all overflow
outside the pinned 20-bit range explicitly. The compact format
is not an untrusted wire format.

Cross W=16,32,64,128 and addressed vs length in seven paired ×4
rounds plus D, same 0 and 3 groups and reader. Also cross retained
initialized capacity (a large safe destination whose reported
valid end is independent of allocation) at W32 vs conventional
resize, both actions. Require <=0.90 paired vs D either schedule
with <=1.02 on the other and <=40% n logical supply. Look for a
>=5% address effect at the same W (separately) before inferring
anything about that recurrence. Price coalescing and compilation
starting at ordinary D. Count logical copies and actual overwrite
volume. No use of decoded payload in the compiler.

AJ result · BOTH retained W32 ARMS ADVANCE on VM. See paged.py
paged.tsv paged.log. 72.9103 ms ×4 median (70.41–80.11)
and 24.45 ms median inside receives with 3 + reader, on a host
with very large occasional outliers in the other arms. W32
offsets paired vs D **0.8355 serial and 0.8190 parallel**, W32
lengths 0.8309 and 0.8857, respectively. D 135.13 / 86.84 ms.
8,838,849 copied chunks, 60,580 pages, 74,943,959 B logical
per copy vs D 75,291,579 B. W64 uses 62,461,479 B and W128
57,361,983 B at costs of 1.744 and 2.705 raw volumes in
stores, slower than ordinary W32. W16 100,239,635 B.
W32 command arrays plus source capacity **118,989,033 B**
if charged the tested allocation, including excess guard.
Cold recompile from D plus count offsets at W32 56 and 58 ms per
copy. No economical origination yet.

At W32 offset / length 1.053, 1.055 ordinary, 1.006 and 0.877
retained; interaction ratios 0.899, 0.768. Other widths favor
neither reliably. Under the variation here the evidence does
not identify offsets as the gain. Grouping can make a tiny
block truncate an entire initialized vector, followed by growth
to the size of a full block. Charge and control that directly.

### AK · let each loan remember how much of it is initialized

Cross D, W32 AJ cursor and relative offsets, each with ordinary
truncation and with a retained initialized buffer; same group
choice as AJ. Count every byte of logical initialization and
truncation on matched uninstrumented schedules by simulation on
actual raw lengths and actual count values after verifying active
ends; keep simulation out of timed work. Retained D must expand
the exact same commands, receive a slice over the active prefix
at CRC and consumption, and never expose stale bytes. Also test
individual loans for D in both schedules. Interaction with the
retained choice is pre-specified; fewer runts in a group does
not automatically mean fewer initialization bytes.

Use a new shuffle, 15 rounds ×4, both 0 and 3+reader, wall,
CPU and guest steal ticks. Compare median paired elapsed
ratios, full ranges and distribution of paired wins, exact
two-sided 95% sign intervals for the median when independent
pairs can be assumed (otherwise a descriptive order-statistic
band). Desire <0.95 both and upper bound <1 for an AJ form
vs matched D, or a saving due to retention with these tests
on D itself. Count any change to capacity. If retention alone
clears this bar in D, find the corresponding allocation in an
actual paid construction and reader, subject to fresh claim
and queue reviews for shared production experiments. Real
thermal fitness and i9 performance remain open.

AK result · RETENTION ONLY, in this evaluator. All D, L, A
grouped retention pairs improve in the descriptive intervals.
D→Dkeep 0.8849 [0.8431,0.9337] serial and 0.8324
[0.7238,0.8560] with three workers, 14/15 paired wins each.
Dkeep median 110.49 ms and 74.12 ms. AJ offsets vs Dkeep
1.0138 and 0.9895, AJ lengths 0.9985 and 0.9620. Every matched
AJ v Dkeep interval covers 1. Akeep 71.91 ms, no evidence of an
address benefit. Keep Dkeep as the economical control. See
retained.py retained.tsv retained.log (100 CPU ticks/s). The
central 4th..12th observations give nominal 96.484375% assuming
independent pairs and a continuous common distribution. The VM
scheduler need not satisfy these hypotheses.

The exact last steady-state schedule initializes 680,433,650 and
680,436,499 B by resize in grouped D, zero with retention,
unchanged output capacity 1,799,952 and 10,800,480 B. Dsolo
with workers initializes 217,867,582 B and DsoloKeep/Dsolo is
0.972 [0.887,1.398]. Retention × grouping interaction 0.871
[0.642,0.912]. This is logical initialization by the API,
not actual DRAM or a count of retired memsets. The small
blocks and deterministic assignment matter.

Do **not** apply a discount to an actual reader. In the paid
parallel path src/parallel.rs POOLED_FROM = 64 KiB, small blocks
are intentionally denied a pooled output. In src/lib.rs the
runs path preserves prior length. The older 2026-12-09
open-slot-preparation and 2026-12-10-2145-seat-a-close-delimiter
also distinguish this cost. The frozen #3053 multi-block
direct arms clear each mixed loan explicitly and then resize.
Their relationship to a stable-length implementation needs a
separate interpretation; no change to the frozen test.

### AK2 · count this confound for the registered layouts

Replay the frozen 3acd4f7f job/loan routing from pinned exact
block lengths and raw counts, count logical zero initialization
only where the actual registered APIs request it in the inverse
output or temp. Cross-check the simulation against all observed
grouped and individual AK values. Include 12 post-warm rounds,
no wall or traffic inference. Read production pool qualification.
No change to physical recipes.

AK2 result · QUALIFICATION. The registered 3acd4f7f layout
has logical background initialization in all arms. In each of
the 12 rounds after warm-up, R, B and I ask for 509,413,519 B
in temp, G for 680,390,912 B in temp. C, P, F and S ask for
309,667,883, 680,495,843, 681,395,170 and 681,396,842 B in
the output, respectively. This model covers explicit resize
zeroes, excluding actual emitted data and other allocation
costs. The 16 matched AK simulation counters agree including
per-worker rotation of loans. G and P are very close in volume
despite different locations and timing. P vs C combines a large
initialization change with grouping. No independent estimate
of time per initialized byte, no sign prediction. This
qualification should accompany the actual result.

### AL · change the unit of irregularity in the actual tour

On a successful paid sentinel tour the ordinary code of a
single byte is its value, on both cuts. Extract lows for a
whole group, identify nonzero highs, then use one speculative
full-width vector store per gap up to a high code. Execute
only high codes as dictionary words. In each group, low-byte
lookahead never leaks through a high word. No compilation
into a new per-byte representation, no supplied order or cuts.
This is an application of overlapping writes to unequal values
that already travelled together. A failure will quantify the
value of scalar recognition versus the extra work per exception
and identify whether arbitrary word lengths remain the issue.

Compare 0 Open and 1 T from I, then width 16 unconditional and
skip-empty, width 32 both policies. A seventh skips the vector
path when 8 or more of 32 are high. Full serial entropy scan
to CRC and consumer, h in 8 and 16, seven shuffled warm rounds
×1 with stage times like I, count singles, long words and gaps
on the real ordered codes in validation, guard overreads, check
all word lengths, all fragment ends, tails and parity. Safe
Rust. Require a ≥10% reduction in production of the raw buffer
and ≥2% in end-to-end median vs T at matched h=16 before
proposing real reader validation. This is a route screen on
the VM, no physical or public reader result. If it loses, ask
whether the geometry of the action can be identified one step
earlier than decoding the high bits.

AL result · NEGATIVE. 21,677,139 literal codes of 26,571,866
on the ordered h16 path. Only 75,093 complete pure groups of
819,445 at width 32. 4,894,727 exceptions, 1,708,133 long.
At 32, 3,020,822 nonempty gaps inside full groups. Unconditional
32 produces in 0.993 of T's time (1.020 wall), 16 in 1.085.
Skipping empty gaps or switching high-density groups to direct
both lost. See plain.py plain.tsv and plain.log. 6 tests. The
structural advantage in literal instruction count is real but
insufficient.

### AM · the physical destination can be its own description

Instead of choosing a literal action before each word, write
**exactly** the same 16B slot for every code, advancing by the
true length. A long slot already contains its two u32 source
endpoints. Since its advance exceeds 16 all sixteen bytes are
owned permanently by the same word, unaffected by future
overwrites. Leave this description in place until the end of a
small tile, then realize it. It is never read by CRC or consumer.

Try a 128-visit append array (store every position, advance if
long), same with ID to avoid reading back the descriptor, and
an intrusive reverse list in the long slots' unused upper half
with a branchless select on each word. Also try 32 and 512 in
the smallest external form, and an immediate version using the
same paid u32 lengths derived once per dictionary code. No new
global per-visit buffer. This is related to the deferred-hole
schedules in the 10 Dec fold placement exchange, here applied
inside a paid online raw spelling with the words' own metadata
and without cross-segment donors. Test safety of reads after
speculative writes by parity with the full raw T and standard
bytes over all blocks plus small synthetic layouts. Use ordinary
T plus seven variants as described (one further control can
place a 64-bit range and destination in the log where they fit).
New shuffle, seven complete shuffled paid ×1 runs at h16.
Count length conversion separately but include it in the
comparison of stage times. Same gate as AL, otherwise examine
the number of memory-dependent observations and branches.

AM result · STOP. All layouts agree, including the dense raw
and all synthetic fill cases. The best stage pairing is
dest512/T 0.950 (including preparation), order + this stage
0.978, wall 0.9802 with 4/7 wins. Median wall even goes in
the opposite direction. The in-band reverse list is more
expensive at 1.386 on this stage. No credible qualifying
change. In this run T spends about 200 ms on Open construction,
44 ms on ordering and 75 ms on spelling ×1. The extra work
of acquisition we can afford is limited even if fast spelling
is already available. Reconsider the front of the computation.

### AN · name the range before it exists

Let U be retained rows in L order, and V=LF(U) in sorted
row order. The stable unshuffle of the retained letters is
A: V→U, taking the kth occurrence of a to its U rank. Write
B: U→V for walking Ψ over the eliminated strips up to but
excluding one final thin step A. These are *all* the factors
of the first return even for a marked singleton retained
inside an eliminated run. The paid induction already gives
B⁻¹ as disjoint interval translations in V order. Each
band carries exactly the forward word for B⁻¹(v), including
the final thin letter. The shipped wire computes AB and
stores the word at the source u.

Move to the **other end** of this word. Pre-name each u by
R[u]=addr(A⁻¹(u)) as its run is born. Then

    E[addr(v)] = (R[B⁻¹(v)], word(B⁻¹(v))).

Walking E from R[mark] gives *previous* words, starting with
the last. Reverse the order of whole codes on one marked
cycle, retain their internal byte order, repeat and take n
bytes. On a full cycle reverse the order and the content
of segments of a lane tour. A short marked cycle need not
divide the block length or even end on a word boundary at n.
Do not reverse a truncated suffix. The arrows cover all U
including unreachable cycles. No assumption of a primitive
or even valid BWT is required.

Even the target address on the arrow above is available
without the future histogram. Use one growable list of
K-slot slabs per letter with permanent physical offsets,
lease a new slab when the retained run won't fit. Mint
the w consecutive names at u by a single ramp store,
overwriting its harmless lookahead later. Thus the alphabet
buckets move from U ranks in queues to addresses in a
shared arena. Pay a flat u32 name list, slab tails, predication
and a sequential copy with OR per intersection of a slab
and a band. The remaining scatter is per slab. For comparison
use packed (local ordinal, byte) and add starts at copy time
to achieve a hole-free V control. The method does **not**
remove the second pass, return traversal or induction.
It changes the direction, address representation and the
accesses that remain dependent. A useful secondary property
is that R is available at the MTF/RLE2 boundary in flat
rank order even before a single spelling exists.

Verify all arrows and n-byte output against dense inverses
on short binary and ternary columns over all rotations and
five limits plus deliberate capped runs and periodic cases.
Check against shipped bands and real pinned output for all
431 blocks at h8,16. Count active and physical addresses,
slab splits, fragments, extra bits and tails at K in
32,64,128,256,512,1024 before timing. This is an exact
representation and traffic audit, not a paid speed claim.

AN result · exact. Run `./dual.sh names` then
`../../target/names-test --nocapture`, and run the binary
on the bz2 and /tmp/wiki.raw. 92,170 binary and 106,620
ternary (column,mark,h) cases verify 662,130 + 621,330
arrows with expected words and three layouts, plus 750
deliberate cases. The existing backward dense reference
in lap.rs fills a suffix on a short cycle, contradicting
the reader e.g. on an n=3 cycle of period 2. The test caught
this distinction immediately. An independent stable sort
and forward Ψ prefix is the correct reference. Every pinned
block at both h8 and h16 has a full marked *retained* cycle.
All 6,034 complete layouts agree on the raw bytes, followed by
one RLE1, CRC and consumption check per block for each h
(consumption on the second; identical decoded bytes on both).

For h16 there are 14,393,074 thin runs, 26,576,381 names
and just 831,049 bands. K128 requires 28,825,088 slots
(+8.46% including internal tails of 371,939); 1,010,927
contiguous fragments, 87.67% of names in spans ≥16.
K256 trades that for 15.67%, 917,418 and 88.81%. No
spill to wide codes anywhere, even reserving 96 labels
per block, including the 13-row ones. H counts address
space; tails need no write *unless* initializing an allocation.
See names.py, names.tsv.

### AO · buy the permanent names

Charge real entropy, run decoding, formation of R and strips,
image and endpoint induction, wiring, order, spelling, RLE1,
both CRCs and consumer. Compare shipped construction + T,
per-letter packed ordinal names + dense V (D0), and K64,
128,256,512 physical V in a safe scratch build, h=16.
Shuffled per round serial ×1, nine measured warm rounds.
Single tour algorithm except in V pay 96 permanent stop
loops after H. An anchor stolen at R[(mark+i m/96)%m]
now holds the sentinel and the index H+i, so a lane
arriving there can saturate and recover i without a reverse
table or div. Use the exact same U cuts as T. A short
marked cycle takes a checked whole-cycle fallback. No
slow or wide fallback may be hidden. First experiment
budgets R in a separate high-water vector and leaves
the common raw production path alone. Price resident
length. Measure first / induce / wire and total through
consumer, require ≥8% construction decrease and ≥3% wall
decrease by paired median to advance; no i9 inference.
Then reason again about the actual number of actions,
holes, inlining, and the dominant sub-stage.

AO result · NO. See back.tsv, back.log, back.py. The
9 shuffled serial VM paid runs (trusted streams, no pool)
have medians for baseline T of 63.71 / 105.12 / 23.42 ms
in first / induce / wire, total wall 452.31 ms ×1.
Dense ordinal is closest at 0.986 acquisition and 1.0165
wall by median paired ratio, even the fastest slab K512
1.052 and 1.034. Reverse spelling lost every trial against
forward T, ~9–13% more time despite valid exact reversal.
The 1,010,927 ribbons at K128 still took 31.74 ms, despite
nearly all rows supporting wide stores. Address ownership
alone didn't change this calculation. The stand-alone name
vector holds 1,056,848–1,089,584 allocated bytes including
metadata per context, plus the extra slots in the shared
edge arena. The 'resident' column is live length at stream
end, 'allocated' the retained capacity. Names have their
own vector instead of using the stock resize of 'buffer'.
7 tests including restoration under short and multiple
cycles. Zero declines on the corpus, zero short fallbacks
at m≥96, same 26,571,866 ordered occurrences as T, nominal
lane steps 30,744,320 vs 30,814,208 from the other end.
The checked slow path repeats the entire marked code cycle
on a short block. Failure of the tour's covered length also
takes it, even if all U are reachable. A disjoint thick
component may exist on arbitrary L.

The bulk of this cost is the common interval induction.
For a new destination we must reconsider its result rather
than putting cheaper names immediately above and below it.

AO prior art note · Earlier OpenLF experiments including
[inverse LF](../composition-probes/inverse-lf-open-wiring/PROTOCOL.md)
already reverse the cycle **in U**, as B⁻¹A⁻¹, including a
stream through retained records after induction. The AN
construction in V uses A⁻¹B⁻¹, pre-naming targets and
copying whole spans instead. No priority claim for reversal.

### AP · the displacement that advances several steps

The November Open ledger at h16 has H=755,025 thick strips,
831,049 bands and U=11,244,759 applications of a thick
translation if we trace the leftmost row of each band.
183,130,176 thick positions. 2,669,180 elimination steps
and 1,647,748 rules. One application on each future word
occurrence would be much worse. Could we obtain a burst
of labels **and** the whole routing effect of a burst in a
bounded number of reads? No generic predecessor search,
trace memoization or Rauzy step charged free.

For an input row x in a thick strip J follow LF at most W
times, stopping on a gap. A list of source strips and final
strip or gap specifies a *single* subinterval of J: pull the
target intervals back by the running displacements and
intersect. In it LF advances by a known constant, and
every step spells a known byte. One hit on [lo,hi)
advances W bytes or exits, and reduces the band's running
slack to min(slack,hi−x). A miss only takes a scalar step.
An exact cache can keep a slice of a spelling that was
already paid. These are routing certificates, not hashes
or predictions allowed to change the answer.

Test whole-strip successors and the length of chains of
those, central row for W in 2,4,8,16,32, greedily widest
successor at each step, and the widest exact joint class.
Only use complete classes, so the original band count
and lengths are invariant. An upper control picks the class
with the most reference band visits. Compare unbounded W
via one suffix per strip (last, first, and a perfect cache).
Build these profiles outside timing by coalescing consecutive
bands in **strip** order by their actual remaining path IDs.
Count visits under the induced traversal policy (skip
future visits after a hit), not just marginal hit rates.
Require ≤3M inspections (including misses) at h16 using
at most one entry per strip to pursue a fixed-size
implementation; study structural causes of any deficit.
No pricing inference until an actual constructive method
is charged. Run h8 and h16, all 431 blocks. Verify against
all n pre-RLE bytes, count unique heights and bound missing
mass before using the observer. This profile assumes a full
cycle, while the interval law itself does not.

AP result · a large structural separation. All AP counts use
the exact marked spine and checked all pre-RLE bytes. See
burst.py burst.tsv. h16. An unbounded suffix cache on **all**
5,442,550 suffix classes would still inspect 5,617,746 steps,
one-slot last 6,965,068. Centre 16 takes 3,026,838, widest
joint 3,060,180, trained by visits 2,915,206. By contrast
taking only a prefix **common to the entire source strip**
up to length 16 needs 2,203,345 inspections, length 32
1,651,923, unlimited 931,151. At h8 same unlimited policy
1,407,361 from 22,287,295. These are probes *after* the
jumps are known and visits still include one per forced
scalar move. Naively materializing all whole prefixes
would take 42,651,563 bytes at h16 (87,094,594 at h8). To
advance we must find them cheaply and represent them sparsely.

Independent audit trick. Inside a strip, sort its incoming
traced band visits by their current x. Check this tiles it.
Two adjacent visits with the same next part are still adjacent
when translated. Thus from the terminal gap backwards a
single integer per visit gives the remaining agreements to
its right, infinity if forever. Cutting at values <W gives
the exact W classes. This uses knowledge of the solved bands
only to count, unavailable to the next construction.

### AQ · close over the source of the last uncertain translation

Take **one more step** at every endpoint that splits. The
last translated strip may render the next part indeterminate
while still emitting one common letter with common delta.
For a thick source J let C(J) be its longest prefix whose
**sources** are each contained in one thick strip. Always
at least one. The final image can now hit many pieces.
Only source slack need be taken on a lookup for C(J) because
every smaller translation in this packet has already been
proved total on J. A partial terminal gap needs no extra
step. Reach a gap by an ordinary lookup.

There is a constructive recurrence with no known band as
input. Start at LF(J). While it sits in one thick strip K,
append C(K) and apply its whole displacement. When this
becomes false, stop. A packet of K may end before J needs
to stop, never after. If it has already been computed,
this is a jump. Otherwise do it recursively. Width cannot
decrease on the active stack. A revisit there implies
equal widths, so exact alignment and an isolated thick
cycle, harmless on a primary orbit. A separate guard
bounds looping over a sliding subinterval, and stack
depth must not cost native recursion on unbounded inputs.

Also, the images of whole prefixes inside one strip form a
**laminar** family. For LF^p(J), LF^q(K) meeting there and
p≤q, undo p steps using injectivity. If both are still
contained at their respective times, LF^(q−p)(K) meets J
and lies in a single strip, hence in J. Pulling forward,
the second image is contained in the first. This concerns
whole motion only, not its final split. Does it limit the
number of jumps needed to build all C?

Compute both eager and lazy stacks with no oracle, compare
all passages, slack and endpoints to the dense trace.
Store each packet as first letter and sequence of already
completed auxiliary packets. Price probes, incidences,
bytes and realized path lengths for h8,16, all blocks,
and distinguish a 64-row page directory from a direct
per-byte map. Bound claims need proof. Seek ≤3M combined
thick construction and thick evaluation inspections at
h16, recording terminal probes separately. Analyze adversarial
sliding cycles and closed islands before any reader claim.

AQ before data · a stronger accounting identity. Assume
every thick row can be reached from an entrance (as on
the full pin). Expand all the traced packets as grammar
trees, weighting each band by its width. A visit to a
thick row in K is the first letter of **exactly** one
invocation of C(K). Hence each K is used. Its invocations
as roots plus the invocations through each parent in
the constructed grammar account for all K. Writing c_JK
for the multiplicity of children K in J and r_K for
width of direct arrivals during the band evaluation,

    w_K = r_K + sum_J w_J c_JK.

The inbound dependency graph is acyclic and can be folded
from parent to child. Every call to a packet is a
translation over its incoming interval, including nested
calls. The actual subintervals inside K issued by parents
and by traced roots partition K. One can also see why a
properly nested arrival cannot issue a duplicate call:
when the narrower path passes through the wider source it
either starts the wider packet or crosses inside an earlier
packet that itself sits wholly in that source. In both cases
it must consume at least as much of the future as that wider
packet would. A moving interval can still use a large
1-step packet many times at different offsets. No universal
O(H) invocation bound follows. Verify the partition, not
just total mass.

AQ result · PASS. Iterative lazy and eager versions agree on
the pin. Eager is for a full reachable domain only. No dense
map during actual construction. A 64-row directory is built
from original pieces, and cases used the input generated from
maximal runs and the primary. See whole.cpp whole.py and
whole.tsv. 311,430 arbitrary short marked cases including
multiple cycles verified with the lazy algorithm. Independent
raw forward spellings, full strip sequences, order, widths
and *all* usage tilings checked on 431 files, both limits.

|h|definitions|child uses|direct uses|final construction gap|terminal band|
|--:|--:|--:|--:|--:|--:|
|8|1,285,970|1,664,110|923,700|878,479|1,243,213|
|16|755,025|962,673|622,247|518,424|831,049|

h16 initial + evaluation probes **3,170,994**, including
**1,821,521 thick** and 1,349,473 gap, plus 3,264,182
scalar page advances. Eager and lazy have identical counts.
3,276,910 pages written. Deepest explicit stack on any
block 654, max 12 children in a definition, zero consecutive
equal children at h16. Max jump length 8,692. Direct visits
only touch 293,710 distinct definitions totaling 6,355,839
letters out of 43,068,092 over all definitions. Direct
visits own 8,183,843 rows, parent calls own 174,946,333.
Even those 6.36 MB need not be separately stored.

### AR · the first demand is both the definition and its address

A cost was left in AQ. It built a word grammar and checked
against the known band shapes. Discard it completely.

Trace the entrance in LF order. On first need for a thick
jump write its literal to a growing array. **Define** the
jump by following its whole-width image recursively *in the
very same append stream*, in the exact order required.
On completion retain just the final displacement and the
range of bytes already written. Each subsequent visit
appends a nonoverlapping copy. The initial invocation is
never paid again. Thus one source lookup enters a packet,
discovers its steps, spells the answer and pays for all
future use of those bytes. No known path template or word
ID. A local stack, the original static coordinate directory
and one saved displacement and range per thick source suffice.
Any marked strip skipped as unreachable need not have a
definition. If starts are the V intervals, this writes the
band spelling pool and discovers placement edges. At threshold
**zero** the sole terminal is the primary, V is a singleton.
Begin the array with L[p]. Writing **backwards** puts the
whole marked rotation into the actual raw output. For a
short marked cycle, repeat its forward prefix to n from its
true beginning. There is no return table or permutation
traversal separate from writing this output. RLE1 and CRC
still have to be paid. This is a different formulation from
first-use spelling with an earlier DAG.

Use a depth-bounded-by-n explicit stack and audit every
range against dense bytes. No full-row lookup table in the
constructor. At h=0 elide singleton headers after the first
check: a width-one packet can only be entered at one offset
and cannot be reused on a marked simple cycle. Tail the
width-one continuation in its parent. Measure counts,
coverage and memory on all blocks and arbitrary columns,
including a direct test of the worst-case shift. Prove
what remains correct for several marked cycles and cycles
that miss the primary. Also check the degenerate cursor at
n=1. Include timed VM reference from actual runs through raw
output for primary-only and to band dictionary for h=16.
No end-to-end claim. Quantify extra work active at h0.

AR result · exact and very far from paid success. 198,790
pairs of small arbitrary marked inputs with and without
singleton frames, 431 blocks, all short cases, large shift
case, matched every h16 band on the pin. h0 writes
209,706,557 bytes with 431 primary literals + 15,147,690
literal discoveries + 5,413,900 nonoverlapping copies.
Of the copies **1,531,952** at length ≥16 cover **181,246,280
B**. Only 28,460,277 new or short bytes. No supplied
spelling or order. Each source remembers only the range
it created and the net translation. The h0 one-copy
diagnostic on preformed maximal runs took **215 ms setup
and 1,324 ms writing**, depth 2,661 with no singleton
frames (165,090 without the elision). 24.85M directory
lookups and an additional 105.51M linear advances, peak
8,403,026 retained bytes in the working vectors for that
reference; no time claim for a reader. The bad
L=255 followed by n−1 zeroes, mark 0, did n−2 one-letter
copies even though the warm jump always succeeds.
See firstwrite.py, firstwrite.log and firstwrite.tsv.

At h16 the very same algorithm wrote the **entire**
12,075,808-byte reverse wire dictionary (one entry per
band including its final thin byte and terminal singletons)
with 755,025 first literals plus 829,895 copies besides
the terminal letters. 200.78 ms creating the generic layout
and 90.81 ms doing the actual induction and spelling, with
counters; the second number is interesting relative to AO
but the setup is slower than T's entire construction and
there is no paid join in it. Need a matched implementation
before comparison.

### AS · send only the large placements from actual discovery

The h0 output-only computation above induces a grammar-free
programme at **first write**. Coalesce literal discoveries
and small requests into a single literal seed, ordered
as on the final raw tape. Keep only sufficiently long copies.
Send one (fresh length to right, donor position, length)
u64 per placement and one extra final fresh length. At 16,
before RLE1, this costs ~40.72 MB. There is no proof of an
economical acquisition yet. The question here is what its
evaluation can actually buy. Do not duplicate a placement
at the seam. Donors are disjoint and in the produced suffix.

A way to absorb the last clock: exclude from copies only
the five positions of a possible count (every quartet and
the following position), in both receiver and donor.
Normalize by clipping away contaminated pieces and merging
adjacent fresh gaps. Every accepted count and all four
letters that force it are now in the seed. Inside the seed
put a dummy different from both neighbours only when two
fresh pieces would otherwise join equal symbols. With all
five true positions fresh, no old count is broken, and
dummy separators prevent new ones. The ordinary RLE1 scan
on the seed is sufficient. A donor's phase is the **number**
of earlier true edits when it was written (counting from
right). The phase is useful even if the count values are not
available. Time an oracle with projected addresses and one
using this small integer. Also study how to do without it.

First export the unmodified first-write history from real
maximal runs and primary, coalescing only dropped literals,
recording exact direct source positions. Compare thresholds
4,8,16,24,32,48,64. Audit all raw and expanded bytes and
both CRCs. Check at every retained copy that no forbidden
place reaches either endpoint. Count dummy separators and
the actual number and maximum count phase. Seek a supply
≤25% of raw with ≤2M independent placement decisions and
≤18% new bytes. Price one-copy acquisition separately.

AS2 · apply exactly the AR rule to Ψ as well. Its translation
pieces are the images of original LF runs in stable letter
order with inverse destinations and unchanged labels.
Split out p on this side after sorting. The first byte
is F[p], the entrance Ψ(p), and emission now goes left to
right. Build the stable histogram and reorder for real.
The export uses AR's descending scratch addresses and
reflects them when serializing this second plan. A paid
implementation can instead increment the destination.
Compare both under the AS gates. Record all preparation.

AS result · PASS backward at 16 and 24. Minimum 8 has
2,004,564 retained copies. Keep the gate. On the same
definition the forward versions missed, Θ(n)-time sorting
included (ar_export.cpp). Every byte, CRC and accepted
count over all 6,034 layouts checked. history.rs also
checks all binary equal-copy layouts over source words
length 4..13 that parse correctly plus all count values.
See history.py history.tsv, ar_export.log ar_export.tsv
and the raw logs. Per-copy elapsed VM diagnostics,
LF setup 174.85 ms, first-use writing with recording
1,044.29 ms, reflecting the record order 2.38 ms. Ψ
194.98, 1,180.81, 88.40. The latter reflects positions
*and* bytes in this proof export. 11.13M copies vs 5.41M
before clipping. Protect and translate 316.93 ms at LF16,
plus 110.63 ms to compile the final seed and pairs.

At LF16 1,533,502 actual long copies, 28,579,407 B raw
seed including 39,347 separators. 12,029 counts, all in
the seed. 40,850,871 B with a u64 per copy and terminal.
3,473 exceed the *initial* 8-bit phase allocation, maximum
1,234. The actual max fresh length 10,270 instead of
20 bits admits 16 bits for it, 15 bits for the max
17,544 copy, 20 for source, 12 for phase and 1 for dummy.
No escape used after this repacking. The 16-bit fresh
size is for raw gaps; separately audit weighted ones.
32-byte bursts in the weighted clock need 60,638,523 B,
64-byte 48,079,299. Header accounted separately in replay.

### AT · fold all placements through one base

Compare grouped Dkeep against (1) weighted u64 placements
in LF order, (2) raw u64 with 12-bit count phase only,
(3) raw u64 without phase plus dense ordinary finish,
(4..6) weighted 32/64/128-byte bursts over one base,
(7) raw 64-byte bursts plus dense ordinary finish.
The weighted forms supply **output addresses and lengths**
only. All must discover and expand count positions from
the actual seed or raw stream. The phase form supplies
the raw address and number of counts to its right. From
the true count list in seed order obtain the post-expansion
address by 1 prefix lookup, and advance *unweighted* seed
ends until the next count crosses one. No separate count
locations. All earlier payloads still have to be acquired.

For a W-byte command write towards low addresses taking
the final W source bytes, shrinking the committed range
only by the true length. Place the expanded seed at −128
relative to the output start and reserve 128 more guard.
Source addresses in the two regions now share one base.
Unread seed lies entirely to the left of the frontier
minus the guard, since even the dummy before a fresh gap
has at least one remaining copy to its left to pay for
it. Spare bytes of any previous block are saved/restored.
Matched extra loan origin 256 for all arms. Include
discovery time, CRC, ordered handoff and reader fold on
×4, four distinct copies, cold validation then 11 warm
shuffles on schedules 0 and 3+reader. Require <0.95
paired median vs retained D on both or ≤1.10 on both
with raw addresses and ≤60% of its supply to advance.
Inspect interactions and service variation before drawing
any conclusion. Real i9 and paid acquisition still open.

Physical checkpoint · 14:01. I initially saw stale origin/evidence.
The checkout tracks only master by default. Explicitly fetching
the evidence ref resolves the discrepancy. The sentinel run
finished on the i9 at 13:11:54 UTC. Verified the exact receipt,
size and two matching SHA-256 references at 8ab109583, replayed
the scorer from the exact pin in isolation. Output matches
byte for byte. See physical-tour.py physical-tour.log. 9 byte
validation children, 108 measurements. **Registered STOP**.
Seq/W3 T/C 0.87842 / 0.87592, all 12 wins. D10 (actual eight
lazy workers, 32 window) 156.4591 ms vs C 158.4235 ms and S
158.7262, paired T/C 0.98711 [0.95773,1.00329] and T/S
0.98823 [0.97204,1.01046], 8/12 each. RSS ratios T/C
1.08993, T/S 1.10604. T/C process CPU 0.91078, all wins.
Median paired worker-capacity residual ΔCPU−nΔwall 3.52
worker-ms at 3 and 114.85 at 8, independently checked as in
the physical researcher's readback #3075. This is an identity
with non-worker time and idle capacity still confounded.
Their branch handles the queue retirement. Do not rerun.
The user question now includes whether the new formulation
can make an actual *next usable prefix* earlier, and what
must be in memory for its validation. All measured values
on historical builds remain comparators only.

AT result · earlier address availability doesn't save time
by itself. See placements.py placements.tsv. First validation
stopped before timing because the terminal record has
length zero and no donor, yet the phase interpreter attempted
to shift its placeholder zero by a negative total (see
placements-preflight.log). Skip the nonexistent translation.
A new regression with 1,800 consecutive zero-count deletions
and all 5 tests pass. All timings are after this correction.
11 shuffled rounds VM ×4. Dkeep 114.13 / 70.56 ms serial and
3 workers + reader. Paired ratios weighted 1.740 / 1.467,
phase 1.913 / 1.563, raw dense 2.502 / 2.125. Phase/dense
0.766 / 0.768. Ordinary weights help, but the same weights
on 64B bursts take just 0.707 / 0.817 times the variable
pair wall. Best fixed width 32 at 136.31 / 82.11 ms, ratio
1.167 / 1.164. No wins over Dkeep in any cell. Compiler
from the recording including protection 470 ms for one
copy plus 116 ms for creating all seven executable layouts.
Per-block test harness header **312 B** covering all layouts,
common values, pointers, lengths and capacities. The
per-layout payloads in placements.log exclude these headers.
For the most compact scheme 40.85 MB logical, 54.26% of D.
These results provide a negative time gate and a positive
representation result.

### AU · delete destinations instead of moving the dictionary

Given the *actual* protected earlier-copy plan from AS, keep
in place every original fresh position AND every position
used as a donor by any copy. Delete the rest. Any surviving
hole is the intersection of a copied target with the
complement of this set S. Its source is one contiguous
interval in S. Hence the receiver need not read a single
byte of its output. The request that proved the existence
of a placement can also be eliminated if the position has
to be retained for somebody else. Does this keep too much?

Store S once in original order, inserting a dummy only at
new joins with equal neighbours. Every true count still
has its four letters in S. No deleted or copied position
can be a member of a possible encoded count. The seed
parser is exact and the only uses of any count are its
identity requests in S order. There is no phase arithmetic,
no post-expansion address, no separate donor staging.
Every W-byte copy is from one flat **raw** source,
expanded only at the affected destination.

Two representations. Fixed AS cuts, identical logical
group sizes but every read served from S. Coalesced identity
spans and gaps, retaining each byte of S only where it
belongs. For the coalesced form order identity spans by S,
and for each page of the source store the command preceding
or containing its first byte in the identity subsequence.
Use this to project actual *freshly recognized* count events
to a small list of (command,lane) by local scans on only
touched pages. An earlier alias never matches such a position.
Admit a source-free prefix: forward materialisation begins
at the first command after the seed is known, subject to
checksum validation for release. Attribute #3075 as a reason
to measure the difference from a backward release schedule.

Count S, density, candidates, dummy tokens, total burst
addresses, event-list scans, size, compilation and actual
clock recovery on the 431-block pin at LF thresholds
4,8,16,24,32,48,64 and widths 16,32,64. Verify acceptance
and all edits including arbitrary count values at broken
boundaries, identity-prefix and final partial pages.
Aim ≤Dkeep input size with no more burst actions at 32 and
≤0.25M additional command inspections to restore the clock
per copy. Investigate any miss before measuring. Budget
only addresses earned from the real first-write plan.

AU result · MISS. Keeping all original raw source intervals
retains 69,930,543 B at minimum 16 and 63,912,600 even at 4.
Coalescence at 16 gives 7,547,483 commands, 316,411 extra
event inspections by the 256-entry sampling scheme, total
101,228,043 B at width 32 and 5.4 ms to find the edits.
The smallest W32 supply was 98,978,663 at minimum 8, also
over D. The smaller arm lost because it puts too much
previously copied material back into the seed. See
coverage.py, all raw counts and verified edits in coverage.tsv.
Rerunning after renaming the module to survivors.rs agreed
on all 18,102 nontiming rows. Three tests OK.

### AV · the active width is the whole future

At threshold zero the AR assembly writes a list of raw
positions, each a first literal or a range copied from
positions to its right. View those point copies as a
forest, directed to higher raw positions. Define
M(x)=1+sum of M(y) over all y copying x directly. This
counts x itself and all indirect beneficiaries. Neither
future exact frequencies nor assembly order appear to be
known to the online discovery.

**Law.** At the very moment of writing x, M(x) equals
the width W of the deepest active first-use packet definition.
If writing the first literal of a packet, that packet
itself is already active. For a copy it is the enclosing
parent, not the sealed packet being reused. Take root 1
if none active, including the initial marked letter.
This assumes a full marked cycle, and no deliberate dropping,
repositioning or clipping of copies. On a partial period
replace W by the reachable mass of the active strip on one
marked turn. Extra repetitions of that turn are outside
the law.

Proof. Every later direct copy sourcing the position x
must copy a range that was open on the stack at its birth.
A range that begins later cannot include x, and the earlier
closed ones ended before x was created. Fully expand the
tree of definitions including later calls to a closed
packet. Occurrences of its first letter are exactly the
rows of its strip, one invocation per such row, by the
tiling in AQ. The paths through x are in bijection with
the occurrences of the deepest active definition at this
fixed relative offset. Each such occurrence reproduces x
at that offset through a unique chain of copied ancestors
(including the empty one). Conversely no chain can leave
that relative offset, while a shorter source call that
also contains x would have been deeper at birth. Width-one
frame elision leaves this argument unchanged.

Two corollaries. As a threshold rises, no definition of
width ≥g changes after making every narrower piece terminal.
All source intervals along its whole translations have at
least that width. Keep the primary singleton and the same
pieces of its split parent. Merge newly terminal gaps with
care: a previously split landing can now be a gap, but no
extra thick source is available. And the original S without
clipping is just {M≥2} union literals. More generally
{M≥g} union literals is an *online* decision, and every
discarded position has a unique surviving representative.
Compress addresses through the already known donor use.
The positions reached through clipped-away or omitted small
copies need not keep the original mass. The original W
still supplies an upper bound on M after edge deletion.

Audit all positions on both short arbitrary columns and
the full pin (width vs reachable mass), true tiling and
threshold stability. Compare first-write widths, actual
residual mass and maximum depth when AS clips and drops
short moves. No timing claim. Seek a meaningfully
different supply-size/burst tradeoff on the AT and AU
axes. First publish the law and all caveats if it holds.

AV result · exact. 62,286 small marked inputs, of which
55,049 have a short marked cycle. The reachable-mass
version agreed on all 294,948 positions of one turn, with
24,644 strict disagreements if using full width. 154,884
pieces have no visit. On the pin all 209,706,557 positions
meet the full-width law. Summing the predicted weights of
the 15,148,121 literals alone exactly gives that total.
50,716,456 raw positions have M>1. Largest M=29,665.
Longest ancestry of an actual point copy in the first-use
assembly only **13** despite 2,661 simultaneously open
definitions. Same displacement, forward spelling and length
on 8,412,642 appearances of surviving packets with h in
1,4,8,16,64. The auxiliary export stores saturated widths
min(255,W) after checking the unsaturated identity. See
mass.cpp mass.tsv. This is an invariance of the defined
computation, not an acquisition speedup.

### AW · select one set of surviving instructions at birth

From AS choose any subset of copied positions to retain.
Fresh always survives. A non-survivor takes its donor's
flat source address. The donor is already available in the
backward assembly. A survivor appends one raw source position,
with the same dummy condition on the join as AU. There is
no need to chase the whole dependency chain: flatten it by
one pull from the just issued donor-address stream. Then
coalesce consecutive increasing addresses and break them
into 32s. The construction is allowed to read all its own
placements. The consumer reads only the compiled source,
a packed action tape and an identity page table.

Compare keeping active widths ≥t for t in 2,3,4,6,8,12,16,
24,32,48,64,128 or literals only, after dropping copies
shorter than 4,8,16. Compare after-the-fact actual mass
thresholds and distance-from-leaf thresholds as controls.
Whole census, read-only archive. Explore exact dominance
and interactions. Aim <75.29 MB, ≤9.01M actions with
≤250k extra inspections. Investigate page size, width and
affine coalescence if close. Keep a Pareto frontier.

AW result · sharp split. See hierarchy.py hierarchy.tsv.
42,669 layouts over the pin. Verify every action and count
under new positions. The new address model brings the
whole representation below Dkeep's size *and* burst count
(e.g. minimum 16, gate 8 at 70,293,704 B, 8,395,829
actions) but takes 496,387 page probes to recover the
clock. Gate 16, 68,020,407 B, 8,967,293 actions and
555,293 probes. Minimum 8, gate 12 gives 67,239,512 B
and 9,783,197 actions. No full pass. The dense reference
address compiler is itself slow, >3 s per copy in the
three concurrent diagnostic shards. Keep as a size screen.
All 15,516 block-by-minimum-by-width cases gave the same
pool length, dummy count, action count and scans using
the active width or the **actual** total after clipping.
This despite at least 1.39M positions having reduced
saturated masses in each minimum, 3.52M for minimum 16.

A structural reason to try to prove this: before
protecting counts, discarding copies shorter than L
changes *no* mass of an occurrence that remains a copy.
Any later range reusing such a position is an ancestor
and therefore contains that entire occurrence, so cannot
be shorter than L. This says nothing yet about clipping a
different occurrence's context. Check the pointwise version
instead of relying on coincident totals.

### AX · pass through the unrelated commands in one instruction

The seed page lookup in AW inspects many unrelated aliases.
A count can only have an identity occurrence. The first
anchor of the page is an identity-containing command.
Every command has 20 source bits and 6 true-length bits,
leaving 6 for a conservative jump towards the next
identity-containing command (maximum 63). Skip only
commands known to have **no** identity positions. One
lookup may land on another alias if the gap is large.
Within a maximal increasing address run, identity is a
prefix, because an alias always points to a surviving
position to its right. The next identity cannot sit at the
immediately following address of an alias. This also
protects the page directory construction of AW.

Test the page × jump rule including 64/128/256/512/1024
spacing and original control. Independently audit pointwise
post-clip mass over all positions that remain copies,
and check **every** cut pattern in short adversarial
constructions. Seek an explicit exception around a count
and a repair valid without looking ahead past the edit.
Carry any progressing schedule to the clock comparison.

AX safety amendment before testing. An arbitrary future
context could bring a count into a copied position near
the edge of a sealed word. Guarding that *actual* occurrence
as AS does is not clearly hereditary on the nesting tree.
Instead guard the relative positions that could belong to
a quartet and its count under **any** continuation of both
ends of the sealed word. For a length-five interval meeting
it, mark the intersection whenever the known part of the
first four letters is constant (also vacuously). Both
ends require examining at most 4 new starts. This is
computed once per definition independent of a receiver.
For an internal subword, a position safe in the subword
is still safe in the larger word: its possible exterior
completions only shrink. Every later parent placement
contains the entire selected safe fragment, hence passes
the same minimum length. Thus its incoming arrows survive
and the true mass of **every residual copy target** equals
birth width exactly. Test against AS, search honest small
columns for the proposed separation. Width still needn't
predict the mass of a literal after clipping.

Possible sharpening. Four exterior letters on a true
occurrence are also accessible through the ends of its
two intervals in lexical space. Can actual exterior
possibilities over all invocations be used without any
knowledge of the marked order?

AX result · see heredity.log, heredity.tsv, skips.txt. On
all pin positions remaining aliases, all three minima 4,
8,16, the two-ended actual guard matched the unclipped
birth mass. It does not generalise. Among valid marked
primitive inputs over two symbols through n=18 there are
32,338 conflicting layouts for minima 1..8. Example
L=1110000000111000, mark 0, raw=0000110001100011,
min 4. Position 9 stays a copy, its mass is 1 at W=2.
All 490,442 valid binary and 86,013 ternary (through n=10)
marks passed the wildcard law. Its expense at L=16 is
6,089,424 fewer retained target bytes across one copy.
All 25 packings passed map equality on every pin block,
20 pass all three screening thresholds. Use W=32 with
L=16, gate 8 and G=256 as main, gates 6 and 16 for
sensitivity. 70,293,704 B includes the trailing safety
margin (32 B per block), 8,395,829 commands, 496,387
→97,724 inspections counting hits, maximum 33 with jumps.
No clock price inferred from these warm single probes.

### AY · read all possible exteriors from four kinds of cut

A row x is the boundary with L[x] just before it and
F[x] just after. Let T_j = Ψ^j(union_a I(a^4)), 1≤j≤4.
A point in T_j marks a cut having j letters of the
five-position hazard to its left, 5−j to its right.
Use the cyclic definition at first. To match the *finite*
AS rule for one full marked cycle, remove starts LF^k(p)
for k=1,2,3 (or simply use an empty set at n<4), and
omit j=4 where Ψ^4(start)=p. This preserves an end
quartet and has no outgoing edge across the primary.
Positions near the end belonging to a shorter hazard
remain protected by capping at word end.

For a whole packet with source I and landing K, mark all
internal quartet-and-count windows in its one spelling.
Also guard a prefix of length max_{j:T_j meets K}(5−j)
and suffix max_{j:T_j meets I} j, empty max 0. Cap
both. These are exactly the positions affected in *any*
of its occurrences on a full cycle. Indeed all cuts after
the word are I, and all cuts before are K. Every member
of both has a true occurrence by the invocation tiling.
A hazard not wholly inside the word and touching it must
cross one of those cuts. A larger word containing a
known child has only a subset of the child's contexts.
So the proof in AX goes through for this least
occurrence-independent guard, even with minimum length.
The law concerns this particular local five-position
constraint. It doesn't assert the minimum guard for
*accepted* edits or the globally optimal interpreter.
Multiple cycles admit the cyclic conservative version
and still require separate treatment of truncation.

Compute the marks by histogram and the LF segments of
L_a intersecting I_a. These self segments suffice for
I(a^2), I(a^3), I(a^4) and Ψ^j, j≤3, in sorted order.
The last Ψ step is an ordinary select on a, for which
a final pass of all L runs in order can merge the queries.
Try this from runs alone including finite exclusions.
Validate against dense cyclic and marked views, every
definition and every copy decision on all full pin blocks
and hostile tiny cases. Count actual loss vs the per-pair
AS mask, relative to the 6.09 MB wildcard penalty, measure
segment reduction, queries, timing separately in VM. Seek
loss <100k target bytes at min 16. Store the protected
placements as the next cold input to a real clock test.

### AY addendum · two counters, one redirected unit

The last-use question in 1428-physical-last-use has a
simple answer even before sharpening the cut predicate.
Keep every logical arrow of the original unedited graph.
Write r(x) for the physical representative. At y→x,
look up r(x) once and **always** debit the *locator* of x
by W(y). Register W(y)−1 on the locator of y. If y is
retained, debit the payload r(x) by W(y), credit the new
payload y by W(y)−1. If flattened, set r(y)=r(x) and
debit its payload by **1**. The W(y)−1 future units have
stayed at r(x) even while x itself may retire. Proof by
induction: at each payload, balance equals sum of all
positive outstanding locator balances pointing to it.
This is exact for jobs which consult the physical source
for each original child event, even if that event is
subsequently clipped to an explicit occurrence. It is
not an exact interval for a consumer who consults only
final addresses. These jobs need their own usage measure.
For AY plus minimum plus gate, any *alias* y has the
extra property that all its descendants are also aliases.
Incoming mass is unchanged, and strictly decreases on
each reverse edge. Thus its entire descendant group can
be reserved to the same final address at first transfer.
A fresh root after clipping need not have this property.

AY result · exact, **zero** penalty. The diagonal
self-segments are just 663,939 of 15,148,086 maximal
runs, 3,736,745 rows. 12,030 cyclic hazards. One crosses
the primary illegally, no trailing quadruple needs its
last cut removed. Compare to 12,029 actual edits.
Immediate guard agreement was checked on all 4,291,207
sealed words over 198,849,643 invocations, via the
two fringes in the dense finite order. Verify full mass
on all surviving arrows at minima 4,8,16. There were
1,632 / 647 / 261 appearances needing a nonempty exterior.
No retained fragments differed from AS. This is specific
to the corpus. 159,847 small full marks (includes invalid
RLE1, all marks of primitive binary inputs through 16 and
ternary through 9) and cyclic mark checks on nonprimitive
columns. 52,133 candidate deletions by the finite split.
See exteriors.py, exteriors.log, exteriors.tsv. shape.bin
is an uncommitted AR-shaped diary containing only the
AY-approved fragments of length ≥4 in the LF orientation,
with raw spelling to check. g++ as cpp.sh, extra argument
../../target/floor/shape.bin. The deliberately separate
C++ diagnostic is expensive, 76.64 ms to mark and 129.54
ms to query all seals, VM ×1. Includes repeated histogram,
pass over runs and the allocation of a dense answer table.
It is evidence for the mathematical condition only.

### AZ · the evaluator pays the clock it infers

Use the cold AY diary and clipped mass export of AV
(saturated original width, with the surviving equality).
For gate 8, L=16, G=256 price reconstruction as follows.
A single forward sequence of 20+6+6 command words, source
position, conservative step to next identity, true length.
Move 32 bytes at every whole action under a checked
overrun guard, advancing by its true length. Compare
supplied (command index, offset) count locations, real
scan plus old linear search, real scan plus skips. For
sensitivity real skips at gates 6,16. Current incumbent
Dkeep has the count positions supplied. No specific cycle
time assumption. Target paired median under Dkeep, with
fourth/twelfth order statistics, CPU, group wait and
full-obligation controls as AK. Report paired cost of
count discovery, not a subtraction of phase timings. Use
15 seeded, shuffled post-correctness rounds ×4 on VM,
serial and three workers plus one ordered consumer.
No full-reader claim, as in AK. Confirm every byte in
the warmup, actual block and combined CRC, fold and
length every round. Stress arbitrary counts including
zero, collisions, multiple edits in one word and across
a page boundary. Establish costs to prepare and deliver
the oracle separately. Test further if the real floor
wins or an interaction dominates.

AZ result · MISS. See paidclock.tsv, paidclock.log and
paidclock.txt (paidclock.py). Five tests OK. An export
preflight caught an inversion within a multiply clipped
copy in the AY scratch diary before a single timing row.
See paidclock-preflight.log. Fixed exteriors.cpp to emit
within-invocation fragments backward before the whole
list reversal. Added monotonicity check. Recomputed AY
all blocks and diffed all 15 nontiming columns identical.
Original timing retained for the AY census. The corrected
diary and all widths, positions, edits and end-to-end
checks passed. Invocation after ./local.sh paidclock:
../../target/paidclock ../../corpora/wikidata.bz2 /tmp/wiki.raw 15 ../../target/floor/{shape,mass}.bin

Logical arrays per copy at gate 8 total 70,293,704 B,
with 118,423,073 allocated capacity before the clones.
Maps if supplied here are 192,464 additional logical
bytes. Dkeep 75,291,579 B (9,022,856 commands after
splitting). Additional programming after the diary is
expensive, 1.239 s common plus 0.933 s for gate 8, VM
×1 serial diagnostic. This builds dense proof and address
arrays. The repeated VM is unstable (system steal from
/proc/stat aggregated over all cores, median 70–90 ms
per serial run). Do not compare absolute times to AK.
Even the gate-8 *supplied locations* took 1.2223
[1.0588,1.4475] of Dkeep serial. Real jumps 1.3796
[1.1455,1.6537], pool 1.1059 [0.9568,1.3078].
No support for an advantage of jumps over linear in
these timings, and inconsistent secondary diagnostics.
Do not postpone new work for a less noisy outcome.
The incumbent supplied experiment still has the simpler
interpreter. A direct origin for that simpler tape is now
more valuable than saving a field in its alternate clock.

### BA · annotate the landing, or refuse to swallow it

AY answered a more general question than the evaluator
asked. One can acquire the entire sparse clock during
ordering, without computing four sets of cuts or testing
the exteriors of any definition.

Let D_a be I(aaaa). On the marked orbit the step
x→LF(x) emits a=L[x]. Annotate the letter itself if its
landing LF(x) belongs to D_a. Thus the position is a
cyclic quartet start. In L order, among the occurrences
of a, the marked set is just ONE ordinal interval.
Refine the original L pieces at its two boundaries, with
no change at all to LF. Over the block add ≤2σ pieces
before isolating the primary. The membership is now
constant on the source of every step of a whole word,
including the final displacing step. It is already the
same on all repetitions, regardless of exterior.

Two constructive plans. In one, transport the marks with
the definitions. A completed word has no marks, or it
has a contiguous sublist of the marks seen while writing
that word. Reuse by translating that sublist, exact even
for a first or last letter. No marker chase on literals
and no per-byte scan in a long word. In the other, refuse
an annotated source while discovering a whole word,
exactly as at the terminal, then cross it explicitly
at the outermost level. It may not be swallowed by *any*
definition, including a width-one one. Keep ordinary
successor LF. This makes every possible quartet start a
literal on the root trace. Pay all extra root moves. Both
plans work with the marked step itself annotated. Small
marked orbits repeat the event stream just like the
letters. Delete starts with fewer than four remaining
letters in the finite output. Traverse events in forward
order, accepting i only if i≥the last accepted i+5. An
accepted i must have i+4<n, otherwise fail. This accounts
for arbitrary count values and false positives.

Get D from diagonal segments, or ordinary prefix rank
iterations from L. Compare direct annotations and fences
on the same first-use LF motions. Verify all candidates,
accepted events or terminal error against dense marked
outputs including short cycles and hostile count bytes.
Measure all changes to the movements, fresh letters,
positions reused, clock copying, polling and action
coverage, on every pin block. Screen for <2% increase
in unannotated h0 first exposures and copies, <100k
extra visits in the long spells. Separately screen h16
if either version survives. Aim at a priced use on the
actual paid front, including split overhead. Test actual
advance before proposing any new physical comparison.

BA result · BOTH pass. 97 extra boundaries on 15,148,086
maximal runs. See anchors.py and anchors.txt. Bare control
matches AR every block. Carry 15,148,218 fresh letters,
5,413,803 copies, **one** more long visit than AR. Just
1,614 first exposures issue alarms and their 10,416
translated images restore the full 12,030. 11,395
annotated definitions and 9,591 positive copy requests.
Fence adds 10,513 first exposures over bare, 21,273 copies
and 7,015 long visits, 34,893 outer steps. Same sparse
clock and end-to-end raw bytes. 277,858 smaller arbitrary
marks, 248,219 with a short cycle, 11,110 terminal errors,
683,276 marked non-edits including cyclic ones. Tested
every count value, anchors.cpp in cpp.sh. In this build
the serial VM cost of setup increased from 171 ms to
249 ms for carry on ×1. It explicitly builds the diagonal
before a dedicated annotation pass. Separate h0 writing
is still over a second. Do not claim a speedup.

### BB · identify the strict letters before the order

Independent synthesis 81aa931ef shows the strict stack
can elide a fresh equal-width call. A geometric criterion
for all such calls follows by looking in the other
direction. Use the same primary split, on a full cycle.
Treat widths >1. For K put A=K. Pull the *whole interval*
back by Ψ, using the LF images of the pieces as partition.

* A intersects at least two images. K is strict.
* A equals a complete image LF(J). K is non-strict,
  with immediately preceding equal-width strip J.
* A lies properly in one image. Apply its inverse
  translation to A and repeat.

No marked-order query. Proof. A non-strict arrival of
width h must be inside a prior h-frame. Choose the last
h-wide strip J on this path. Between J and K all h rows
travel in single strips wider than h. On reversing, the
first two cases are impossible there. The first equality
therefore recovers J. Conversely any returned J advances
all h rows up to K. Any nested wider frame must have
closed by K since its width cannot fit in K. So on the
first definition of J, K is necessarily entered at exactly
h. A prior invocation of K by another path would consume a
row twice. The full-cycle condition guarantees termination
via the primary singleton. The equal-width predecessor
edges are chains since a next equal-width passage, if any,
is unique in both directions. Conceptually compress the
chains, leaving their intervening excursions into wider
words to pay for. No budget yet for finding the chains.

Test independently against the forward writer, including
exact *identity* of the prior h-strip, compare the number
of immediate, delayed and obstructed pulls. Verify all
small primitive marks. On the pin record the volumes
through h0 and h16. A short chain can be expensive to
prove. Seek a faster certificate starting from crossings.
Compare a chain-aware address or instruction scheme to
the present AR accounting if it reveals new structure.
Keep the BA h16 evaluation on the list.

BB result · exact. strict.cpp in cpp.sh. 283,701 short
full layouts. 862 pin layouts, 5,046,232 decisions.
At h0 the 2,321,366 equal joins include 693,554 with
wider words between. 562,462 of 1,969,841 strict are
also delayed. All 4,291,207 predecessor IDs or absence,
and exact prior spans agree before writing. Every join
satisfies start(J)=start(K), to(J)=to(K) on sealing,
len(J)=len(K)+delay. Longest chain 2,659. Naive inverse
needs 43,483,275 probes, 3,608,261 at h16. Dense location
used for counting those, never a paid price. See strict.txt.

### BC · a width sweep rather than the inverse row search

There is a much cheaper way to find **all** these
links and the displacements themselves. Run by width
descending. At h, for each K of width h start at LF(K).
If inside a **strictly wider** source, jump its completed
C and repeat. A complete h-source J gives next[K]=J.
A split or terminal gives the landing of this chain.
Stop in either case. No descending calls. The chain
predecessor of J is K in the former, all non-targeted
vertices strict. Scanning each chain once backwards from
its end supplies final landing and spelling length of
every suffix. Their spellings are prefixes of one
forward string. One probe per child plus one final probe
per strict vertex, since every equal join is a child
use and only the chain end needs the closing inspection.
All widths at least 2 in h0 should cost just 6,876,560
probes by the root/child count, far below 43.48M.
Root evaluation not included. Apply also at h16 with
the above caveat about primary shoulders of width 1.

Each width class has independent traversals once larger
ones are prepared. No recursion and no request order.
Compare precomputed spectra with both motions and true
spelling, including how many unique bytes would be stored
for entire chains. Need a price for finding, laying out
and using them. A gapless island can loop, so require
an explicit fallback outside the full-reachability domain.

BC accounting before measurements. Let d_i count the
occurrences of packet i as a child in all definitions
(one per use) plus the **unit** direct entrances (sum
widths of applications from the terminal layer). A chain
join has d=1. A strictly entered packet of width at least
2 has d≥2 by width conservation. Counting unweighted
spellings l_i=1+sum_children l_j gives

  thick volume = H + sum_i (d_i−1) l_i.

Thus storing just one longest spelling per chain costs
at most thick volume minus H, except for any singleton
chains at unit width (handle by omission at h0). The
first ordinary repeat of each strict packet in AR is
the disjoint witness on an expanded full lap. This
statement counts *unit* direct arrivals even when h16
will actually pack them into a single band. Test exact
identity and observed gap at h0, 4, 8, 16 and 32. Store
per-chain letter strings and no completed grammar,
and the nearest wider child list at current width only.

BC result · exact. See descent.*. In cpp.sh descent,
the forward sweep gives 6,876,560 probes at h0 and
1,302,473 at h16, including every variable jump and
closing inspection. Root band evaluation separate.
All I→landing maps, all spellings and lengths match
the unelided writer, 8,584,498 definitions at 5 cuts.
For each definition independently re-expand the list of
strictly wider children and ordinary equal joins. Check
the usage identity and width on all positions grouped
by strip. All 2,155 pin layouts. 249,144 smaller layouts,
65,948 detected for fallback, all on short orbits. A
failed sweep is a construction failure to be handled
outside this test driver. See descent.txt. Spelling
bytes once per strict chain, compared with naive full:

| cut | chain B | full B | direct-probe work still external |
|--|--:|--:|--|
| 0 | 68,341,879 | 486,792,248 | terminal unit walk |
| 4 | 22,984,723 | 152,293,647 | band evaluation |
| 8 | 13,733,321 | 87,786,827 | band evaluation |
| 16 | 6,879,727 | 43,068,092 | band evaluation |
| 32 | 3,607,763 | 19,121,734 | band evaluation |

One singleton byte in the h4 dictionary. 1,969,841
heads at h0, 339,800 at h16. Maximum links written
in one width class 11,632 and 984 respectively. The
auxiliary capacities in descent.tsv are shared across
cuts and do not include q.p or its directory. Serial VM
×1 h16 processing 15.13 ms bucket setup plus 70.99 ms
sweep and spelling after 149.68 ms Input→q setup.
This is not a direct comparison with actual acquisition.
The point is the absence of a need to decide an order
or retain a complete grammar before spelling these
independent dictionaries.

### BD · make the alarm an entrance, then place the chains

Alternate to carrying the sparse list through the strict
dictionary. At any terminal cutoff keep **every marked
source** as a terminal too. The added mass is at most
the number of possible starts. Now on the V side
(sorted by LF image), all the events of one letter are a
single interval, a genuine entrance. No event can be
hidden in a whole thick translation. Each ordered return
word contains at most one event, on the last letter.
Preserve that bit on the band. Every other byte of a
return is already a piece of an independent chain-head
spelling. Indeed a non-head consumed all its rows inside
a predecessor, and cannot be requested directly.

Build the above in C++ entirely from the RLE column,
plus a matched ordinary count of bands in the same
implementation. Keep the primary selection on the original
run before cutting. Compare h=4,8,16,32. Pay all wider
chains, even those never used directly. Evaluate the
marks while following the permutation from the primary.
Check the full string, alarm start positions, count validity
and values. Short cycles or exhausted sweep budgets must
be guarded. This study uses the full pin only. Measure
layout if only words of length at least L in 1,4,8,16,24,
32,64 stay as occurrences of chain addresses. Copy other
words into the same literal pool as the thin spelling.
Distinguish the retained dictionary bytes and the cheaper
hypothetical compacted direct-only supply. Include all
guards and prepare Dkeep-style count stops, with no
classification from raw. Screen ≤75,291,579 bytes and
≤9,022,856 commands together under either price. Require
separate evidence before claiming a price for acquisition.
If a close arm exists, carry its actual unsimplified output
through validation, delivery and consumption in the VM.

BD result · gate MISS. All h, all ordinary and marked
runs checked. See meridian.{cpp,py,tsv,txt,log}. Added
10,024 / 9,349 / 8,249 / 6,833 terminals. All 12,029
edits obtained on the thin letters alone. At 16 the
original 831,049 bands become 834,217 with 622,653
packet references for 8,199,136 ordered visits. At 8,
L=8, 80,302,613 B and 9,157,848 actions, lean price
78,561,560 B. No passing row at either price. Most
deficit vs D is the extra 4.55 MB of literals at this
cell. Even the bare count has expensive proof accesses.
At h16 the marked order with term creation alone is
512 ms ×1 on VM. The claim here is the exact constructive
link, not a timing floor.

### BE · group by actual width of the whole placement

The unit that can be addressed at one stroke is the
entire ordered list of direct chain visits in a band.
In BD its bytes are already derivable before permutation
order. Test paying for each such concatenation once,
even if equal to another spelling. Compare including
the terminal letter in the reusable phrase vs keeping it
in literals. Always inline one-use and pure singletons
in the main comparison. In raw lengths and absent edits,
inlining a sole reference keeps byte cost and cannot
raise the number of fixed-size actions. For a word of
length L chosen w times at most 2w additional actions
arise by separating from both literal neighbours. This
gives a sufficient threshold (w−1)L≥2wλ at action
valuation λ. A lighter rule uses half that threshold.
Include actual cursor charges for the screen regardless.
No claim about the optimality of a threshold.

h=4,5,6,7,8,9,10,12,14,16,24,32. Evaluate thresholds
1,2,3,4,5,6,7,8,9,10,12,16,20,24,32 both by literal
length and by saved volume per occurrence (w−1)L/w.
Full BD preflight with exact marks, raw bytes, **both**
censuses. Require ≤75,291,579 B and ≤9,022,856 actions.
Select least B among passing, and the least-action
passing layout, then select a matched h16. Reconstruct
physical instructions and compare with Dkeep as in AZ,
or isolate the obstruction and try alignment work. No
inline variable-length moves in the measured interpreter.

BE result · 0/720 pass. All cuts and alarm controls
agreed. See phrases.txt and phrases-all.txt, per-block
data phrases.tsv.gz (gzip -n -9 after cpp.sh phrases).
Including the terminal materially improves the frontier.
Best byte result h12, rate threshold 4 including the
terminal. 76,224,640 B, 9,442,462 commands. 933,061
too many bytes. Per-band identities could not capture
the equality of different colourings.

### BF · use the order already on the other axis

Number the return bands by destination in U (row order
at the cut *before* their spellings). Fix length k. On
the subsequence whose word length is ≥k, the first k
letters are nondecreasing. This follows by pulling F
letter equality through the stable Ψ steps. In particular
words of any fixed length k in this order are sorted.
Coalesce exact duplicates with one 'last of length k'
slot and one byte equality per band. No byte sort or
hash. If a longer word has a given whole word as
prefix the nearest strictly longer word to the left
or right will witness it. The same lemma applies to
the subset of already selected longer words. One
decreasing stack from each end suffices.

There is a further economical transformation independent
of equality. Issue the first surviving use of a repeated
word as **ordinary letters** in the literal pool. Name
their address for all remaining copies. The number of
source bytes is exactly unchanged and ordinary unedited
command count cannot rise. The dictionary location now
emerges during placement. When a whole word appears as
a prefix of a longer selected word, give it that longer
address, including the case of only one use and the case
where its donor will appear later (requires a patch or
two passes, to be charged). Keep any terminal excluded
from the reference in the literal stream. Distinguish
actual counts of class comparisons, reused identities,
and whether a forward reference is required.

Test exact coalescence with and without the literal first
placement. Also test covering selected words by any
longer selected one with first placement, and including
one-use candidates that fit a longer already selected
word where they pass a fixed ≥8 length floor. Same BA
markers and true count prices in each case. h6,8,10,12,16.
Gates 4,6,8,10,12,16,24 (length and volume per use),
both terminal settings. Compare to Dkeep's two gates,
report costs and check lexical lemmas against a slow
independent reference. Multiple appearances of the same
bytes need not share the event bit. Keep each band's
flag independent. Seek a causal mode passing jointly,
and investigate rank-only sharing if covering helps.

BF result · **269/560** pass, see lexical.txt, lexical-all.txt.
After cpp.sh lexical, gzip -n -9 lexical.tsv. Checked
27,825,226 decisions with independent ordered full-string
lookups. At h8 terminal-included, 533,141 non-singleton
band words visit 22,757,400 bytes of comparison scratch
before coalescence. One last-of-length slot gives the
262,986 exact names with 489,057 comparisons (14,612,265
B maximum requested). At rate 4, mode 1, 137,743 names
ever issue a reference and 34,258,724 B suffice as the
only source. **69,934,792 B** in all, 8,891,511 commands.
No forward patches in this or any equality-only first-use
arm. With prefix plus one-use borrowing (mode 3), 85,244
root identities cover 60,775 others including 8,276 used
just once. 29,564,209 B source and 8,955,666 commands,
**65,496,897 B** total, with 263,752 references occurring
before the chosen donor. Dictionary address and use
order are the purchase. Lowest commands while meeting
the byte gate, h6 rate24 mode2, 7,523,032 actions,
74,815,472 B. Causal h6 rate16 mode1, 7,637,934 actions,
74,928,510 B. No condition on byte equality can transfer
another band's marked RLE bit.

### BG · exercise the direct lexical programs

Construct actual instruction arrays from the RLE column,
with all BF stages and no raw text input. For mode 1 the
first actual occurrence assigns its own address. For modes
2/3 pay a preliminary location pass over ordered hits.
Use the actual count offsets from the terminal marks, no
scan of seed or output to recover edits. The interpreter
receives only initial n, payload, normal instructions,
count stops and compressed CRC metadata. No pre-expanded
bytes. Build all direct arrays, including fully fixed
guard space. No sharing across copies. Compare retained
Dkeep in a single process to BF h8 rate4 modes 1 and 3,
h6 rate16 mode1, h6 rate24 mode2, h16 rate8 mode1,
h16 length16 mode2. Primary h8 mode1 and h6 mode1.
Verify estimated counts from BF against actual bytes and
operations. Warm byte check, actual expansion and CRC,
retained output and fixed reader ×4 as AZ. Paired median,
15 rounds, CPU and steal as context. Seek median <0.95
in both organizations with order-statistic intervals
below 1 in either. With a miss, identify at least one
way to change *physical* evaluation, and a way of paying
less to acquire the representation. Report the time for
all constructor stages separately and do not credit an
unread scratch array as a monetary saving.

BG result · all programs realised. See quill.py, quill.txt,
quill.log, quill.tsv, quillpay.tsv and quillpay.log.
g++ as cpp.sh with third argument ../../target/floor/quill.bin.
./local.sh quillpay and ../../target/quillpay-test.
../../target/quillpay ../../corpora/wikidata.bz2 /tmp/wiki.raw 15 ../../target/floor/quill.bin

Sizes, actions, forward debts agree at every block. Only
programs and the necessary count addresses reach timed
evaluation, same keep.rs kernel as Dkeep and exactly
reserved arrays for all. Headers in this comparison
688 B per block shared over the seven arms, operands
disjoint. All array sizes match BF. 2,586 generated
programs, preflight, CRCs and ordered checks including
full fold. 15 paired warm VM rounds ×4. C8/Dkeep 1.0075
[.9624,1.0629] serial, .9361 [.8854,1.0267] threaded.
C6/Dkeep .9601 [.9416,1.0050], .9390 [.9016,.9930].
The latter is the smaller instruction count without
patching. Strict two-organization gate missed. P8 has a
more interesting *reversal*, 1.0399 [1.0080,1.0748] vs
.9204 [.8922,.9929]. The form using 65.50 MB thus pays
for its different access pattern. 120.11 vs 75.06 ms
median on this guest, never scale these to physical i9.

The C8 reference constructor after maximal runs pays
1,175 ms ×1 on a single guest thread: setup 397, sweep
148, wiring 118, names 45, order 273, placement 193 ms.
The P8 common construction plus measured branch costs
sum to 1,210 ms in this instrument. Same first stages
shared over each pair, timed only once. For both it is
the actual change of domain that needs work: order is a
scalar chase and setup explicitly forms the diagonal and
a thin rank table. No reader claim. This is the first
program here that addresses such a small immutable
pool by simple forward commands generated from runs
without a full lap of the bytes or any scan for counts.

### BH · bulk restores the damage of the short writes

New physical evaluator. Keep exactly the source, order
and count locations of Dkeep, C6 or P8. Split the ordinary
clock just before each count and after at most 4,095
unexpanded ordinary bytes. Merge adjacent source spans.
Within each page peel disjoint **exact** blocks of the
chosen bulk widths from each span, then use overlapping
fixed small copies on the remainder. A four-byte command
holds a 20-bit source coordinate and 12-bit page-relative
destination. Issue small copies first in ordinary order,
then all peeled groups, separately by fixed width in any
order. A small store can only overpaint larger destination
addresses; later small copies restore those regions, or
one of the exact bulk jobs restores them. No bulk write
damages any other position. Pages execute in order. An
eight-byte page header suffices including up to three
bulk group counts and a possible source of a count. All
final lengths are derived by reading the count bytes.
No decoded-address oracle. The stores into the last
partial tail have a 32-byte guard. This keeps the overlap
economy while avoiding any per-word size branch inside
the bulk classes.

Screen sizes and replay order, including hostile counts,
all three inputs. Small 16 or 32 and up to three larger
exact spans. Charge every rounded read and write in terms
of requested bytes even when two stores will share a
line. Screen ≤60 MB and ≤6M total instructions, no more
than W32 Dkeep traffic (9,022,856 ×32) for a candidate.
Test at least two useful bulk splits on P8, compare
with no grouping and unmodified Dkeep/C6/P8, serial
and full three-worker service. Try validation at bounded
intervals in an additional interaction test. Prefer paired
median ≤0.9 in either organization and <1.02 in the other
vs the same base program, preserving all obligations.
No forecast from the command count in isolation.

BH first screen passes. In stratify.* 25,860 layouts
including hostile tests separately. Four schedules of P8
pass. 32 + 64/128/256 produces 5,621,500 total actions,
52,561,337 B with pages, store requests 285,235,968 B.
Timing arms for P8: page-relative 32 alone, 32+128,
32+64/128, 32+64/256, 32+64/128/256, 16+64/128/256.
Also the 32+64/128/256 split on C6 and all three
unmodified Dkeep, C6, P8. 15 rounds. Primary P8
32+64/128/256. As before measure controls jointly.

BH time result · MISS. See deckpay.txt. Primary H256/P8
0.9996 [0.9150,1.0120] serial, 1.0043 [0.7221,1.1527]
at three workers. Holding the same source and count clock
the 13 MB reduction did not buy time. H256/Dkeep paired
1.0452 and .9104, the schedule dependence of P8 is still
interesting. C6H vs C6 1.0055 and 1.0563. ./local.sh
stratify deckpay, binaries with source, decoded reference,
[15 for deckpay], and quill.bin. Two tests pass.

BH2 · cross single-layer and H256 P8 on exactly the
same source. Update the real CRC state on already
settled output through complete multiples of 64 bytes
whenever at least 4 KiB, 16 KiB or 64 KiB has accumulated
at a page boundary, or once after the block. No public
exposure or fold before final check. Same 15 rounds and
gate as BH. Measure actual cost of multiple fixed
per-call CRC endings even on the aligned prefix.

BH2 result · STOP for these validation cadences. Same
arguments to settlepay as deckpay. Two tests and full
checks pass. None of the six changes reached 0.90.
H4/H serial 1.0570 [1.0186,1.2200]. The six interaction
bands all contain 1. See settlepay.txt and settlepay.py.

### BI · an unordered derivative of the landing

I's landing forest (bd9966c4a) reveals a different way
to obtain the two-order residual. Assume a full marked
orbit. Work in the same primary-split partition, widths
>k including the two primary shoulders only if >k.
Narrow rows stay unit letters. Choose distinct nonzero
names for heads H. The F list of *remaining* positions
is a function of absolute raw row r, erased at zero:
    
  · xor name(a) on the LF images of the narrow a pieces.
  · xor H on the entire landing interval B_H once.
  · whenever some whole word invokes a strictly wider
    head K at offset d with width w, xor K on
    B_K[d..d+w). Also subtract w from remaining[K].
  · equal joins need no such updates. Their members are
    not heads, and they share the chain's landing.

A wider call already computes that absolute start when
it jumps, so the operation needs *no receipt list* and
no decision about whether it closes an enclosing word.
A head is output at exactly its unpaid offsets. Indeed
calls into K partition a subset of slots. Each paid one
cancels K at its own terminal image. All remaining names
therefore live on disjoint ranges. Each is the suffix
start of its own invocation, and for an individual H the
order within its image agrees with its source. Thus the
nonzero function in row order gives the F list. Recover
the L list by width totals alone. Equal spellings can
be named by the BF lemma in F order. Usual handling
of global period and possible count labels still needed.

Fold the XOR differences of the interval endpoints. Use
a sparse touched-bit array to avoid clearing or visiting
the full register array on each block. Try a local-slab
alternative. Do not assume random-access writes are
cheap. Verify both lists, all positions, displacements,
and every byte against independent dense traversal.
Check 1/2/4/8/16 and short primitive inputs. Count
necessary ranks vs full receipt population and price.
Refine the support further if possible: call payments
in a head with zero residue need no events after the
fact. A head containing no other active landing needs
only *one* weighted event anywhere inside its image.
Classify which holes in F can affect any name order at all.

BI result · order exact, expensive dense derivative.
233,343 small layouts and 6,465 pin layouts (five
cutoffs, three backends). 118,002,585 stable matches
and 138,879,571 active dictionary bytes independently
compared. At k=1 the full-landing scheme issues
13,071,404 endpoint updates, 7,252,641 distinct, 6,117,473
noncancelling, 4,046,776 positive intervals in raw rank
order. At k16, 2,816,742 updates and 952,257 intervals.
Matches I's coalesced run counts 2,627,758 and 469,371
before equal-name compression, and all intermediate
cuts. See difference.txt. Slabs compact used addresses,
not reserved memory. All three use dense vector capacity
for the names. Full gathering still ~185 ms at k1,
84 ms at k16 in this reference, with placement later.

### BJ · collapse all labels to one shared coordinate system

The positions surviving in F are **the very same original
row ranks** as in L. A surviving invocation at x lands at
the source y of the next survivor. Mark the *source* slots
paid by all proper calls and equal joins, without names,
by one toggle at each end. They are disjoint by tiling.
The bits for neighbouring intervals cancel. A prefix XOR
across all bits gives a mask of surviving rows. Build
its exclusive rank R. Then every source survivor x at
offset d in head H issues one link, with both ends known,

  R(x) → R(B_H.start+d).

For a narrow letter use ordinary LF(x). There is no need
to produce a list of F names to match, collect receipts
or sort any of them. On each consecutive surviving range
within H the destination rows are also consecutive, so
only one rank probe is needed per range. The computation
pays two bit writes per proper call at the moment of
containment. Equal members can be omitted in an L sweep,
or charged two more toggles. A 900,000-row bitmap fits
112,504 B. Test 64- and 512-row rank sampling, all
cutoffs and the full raw lap, exact same identities and
ordered matches as BI. Count touched words, all probes,
fragmentation and memory including the rank directory.
Retain only the bitmap and width totals if useful. A
further version may avoid one rank query per narrow
letter by using the already grouped narrow LF entrances.
For an inactive head no offset queries are required. A
head with all its slots free needs one. Count the
genuinely partial remainder explicitly.

BJ result · one shared set, exact.
311,156 small layouts including carry checks through
900,000 and 8,620 pin layouts with two independent
index formats and two placements. 472,010,340 actual
matching edges compared one by one, 118,002,585
different cases over the five cuts counting occurrences
once. All orders and raw bytes exact. At k=1 the
15,655,302 placements use 2,066,268 head queries
and 1,980,508 ordinary entrances (plain would take
10,856,914), including 1,086,617 full heads, 576,655
partial. Only 3,080,572 words tested to enumerate
the partials. At k16 the 34,760,224 placements cost
431,134 + 521,123 probes. These are exactly BI's
positive intervals. The largest compact index and
capacity are both 133,600 B. Prefix conversion plus
rank directory ~10.69 / 10.49 ms VM for those two
endpoints, for one copy after toggling. The full
instrumented reference still costs hundreds of ms
even excluding setup: it writes two u32 per entry
and carries both tables and checks. A naive packed
edge by bit widths needs 33 bits at k=1 block 165.
The observer currently toggles *every* incidence and
carries one remaining count per piece. Counts simplify
whole and absent decisions, unnecessary for correctness.
See rendezvous.txt. Do not charge just the bitmap.

### BK · physical island readback

Exact registration #3053 and independent review 6312887068,
green at 3acd4f7f594d89ae4105f8dbb266320b400c1ae8.
Admission #3076, ready signal 48992616225, queue-only
#3088. No previous attempt found. One atomic attempt.
Use the original frozen scorer verbatim. Separately
compute the per-invocation complement of reader wait
and pair gains in wait vs its complement. These are
diagnostics only. Report per-direction idle-corrected
IMC readings conditional on a valid optional panel.
Compare source inventory and output volume only to
calibrate which complete physical transfers are
possible. Do not add timings, infer that every wait is
useful work, substitute B, change the primary contrast,
or assume transfer counters from a separate repetition
measure the wall panel itself.

BK result · NEW MEASURED DESTINATION. P 44.1778 ms on
the i9-10900K, P/I 0.71161 [0.70448, 0.71420]. 12/12
below 62.19, none below 40 or 30. The registered PASS
is at 62.19 only. Exploratory F 26.2079 ms (25.1320–
29.6872), S 26.4819 ms (25.4378–29.2523), both
12/12 under 30. C 28.8863 (11/12). I 62.4656, G
73.2014, paired multiplicative interaction IP/GC 1.30867.
The faster delivery eliminates real traffic: the separate
repeated panel reads + writes 0.4515 GB C vs 1.2640 P
and 1.9333 I median after idle correction, over 838.8 MB
final output. No F/S IMC. Wall panel F needs 32.01 GB/s
logical ordered consumption. No assertion about co-event
traffic or attribution to a particular cache. On C and P
receive medians are <0.8 ms. Even the non-wait interval
falls 15.645 ms between P and C. Grouped runs and the
original harness have the initialization asymmetry recorded
in AK2. F, P and S share this code.

Direct supply x4 has 301,331,820 logical bytes with headers
(156,415,692 pool, 144,365,696 operations, 384,928 cursor
bytes, 165,504 headers). A real evaluator from these bytes,
not decoded input. The supply itself through dense discovery
is enormously too costly. On the i9 at x1 console reports
dense 2.882 s, tape 237 ms, classify 114 ms, split 13.8 ms.
Do not add these times to the x4 panel. Both the public
reader paid STOP and this warm supplied diagnostic stand.
Exact receipts and replay: physical-island.py/log, evidence
742303ee207cb6ba6cdcfe37489931636061a626. Matched scorer
twice from the exact bytes. The evidence receipt's outcome
is the first line of outcome.txt, with pin in the started
and ended receipts plus commit.txt, host and complete.

### BL · make the obligation the boundary

After BK it is worth paying for order and the actual
greedy classifier in the *evaluator*. Seek a new object
supplied in lexical order, with no cursor destinations,
edited bytes, auxiliary order, cut lengths from the
decoded text, restart templates or CRC summaries.

A boundary x in row space has F[x] on the right. Let
Q be the union of I(aaaa), and put D=Ψ^4 Q. Then D
is exactly the set of cursors **before** every possible
count in cyclic order. We can put that count **last**
in a segment by retaining E=Ψ D instead. It requires
one additional sparse projected select (the first four
are AY). Make every member of E thin and a segment
boundary, including the original primary as usual.
These events are then on segments themselves and no
offset crosses or annotates any segment. The compression
has supplied the row membership and not which count
to accept. The segment with flag ends at raw letter
index d, starting at zero.

The entire RLE state is one integer e, initially 4.
Ignore a candidate at d<e. At a later candidate use
the *last byte itself* as c, overwrite it by c copies
of the previous output letter, and set e=d+5. Even
a zero count needs no search. A flagged d=0 tests a
different obligation at end of input: if n≥e then the
last four bytes needed a count that was missing. The
other three wrapping cases disappear. This restates
the greedy rule exactly, including a false positive
caused by an earlier count. An alternative retaining
D consumes its first byte at an outgoing flag. Test
both until one dominates. Separate the sparse phase
from the raw lap. Avoid a dense rank/select table,
use the AY diagonal and the sorted points themselves.
Test full and short marked cycles (no orbit proof by
assumption), binary/ternary smalls, all count bytes,
adjacent counts and overclaimed terminal errors.
Count all extra barriers in the pin, include their
costs even if repeated short-orbit events are ignored
in a later optimized full-cycle variant.

BL preflight refinement. The d=0 shortcut for the
missing final count requires Ψ^n(p)=p. For a non-dividing
short cycle, use D at the *actual* final row or E at its
successor. In particular evaluate the finite text from
Ψ(p) through Ψ^n(p) and test the alarm on Ψ^(n+1)(p).
The emitted raw bytes can repeat even when the RLE state
cannot. Check that case explicitly.

BL result · AFTER chosen. The first independent check
compared preceding letters starting one row too early
(use L[x] itself as the one immediately before x).
Corrected in the audit, no change to deriving D or E.
All 31,854 small sets, 276,054 laps including 169,296
nondividing short cycles, 13,414 terminal errors and
every count byte passed. 10,004 errors if the shortcut
tests primary for the final alarm in that generality.
On pin D costs 2,384 marked strips and six extra splits,
E 3,914 and **zero** extra splits. 7,107 additional
terminals at h8, 5,954 at h16. All 12,030 candidates,
12,029 accepted and the decoded bytes exact. See
endtags.txt/log. AY with one extra merge sweep still
costs 101.57 ms per copy on the VM in the reference,
a real acquisition obligation. The zero-split fact
might suggest a much simpler certificate. Test it
before making any assertion of generality.

Physical closure: readback #3090 merged under gates,
queue row retired and hold released. Remote exact
signal-retirement workflow 48994037127 dispatched
after the repository's positive retirement check.

Seat D 949c959a2 and the programme problematisation.
Read the critique and Glider alongside the verified
44.1778 ms threshold result. Workflow 48994037127
succeeded and the exact tag is absent, branch preserved.
Seat D's live window distinguishes C and P while the
reserved capacities would give the opposite order.
Do not duplicate its timing model. The owner extended
the campaign to 15 December 17:27:50 UTC. Maintain
continuity up to the actual session stop, currently
13 December 08:42:47 UTC, with a precise resumption.

**Falsification question.** A smaller completed wire
object is insufficient evidence of an accessible
destination. A short evaluator may be fast exactly
because the producer already executed the difficult
decisions. Abandon a fixed order of irreversible
commitments if a legal completion can overturn them.
Abandon the need to construct the whole island object
even if its evaluation is cheap if the paid coupled
motion beats it, or if an unavoidable communication
or delay cut for *that interface* is prohibitive.
Evidence about a conditional observation model will
not be promoted to a universal i9 lower bound.

### BM · is the first irreversible byte a late consequence?

A stringent obstruction would attach to *the actual
payload*, not merely an adversarial different shape.
Produce an alternative legal bzip2 payload, with
identical header including CRC, selector schedule,
primary, histogram, number of raw and decoded bytes,
run widths, bit length and following stream. A decoder
that has observed only their common prefix, even with
the listed side information, cannot commit the first
differing output at its final location. The same holds
for any individual final address that changes. This
tests the semantics of prefix acquisition only. Work
on stable substrings, reader lookahead, a different
query order or reversible provisional writes is allowed.

Take three singleton L rows whose attached predecessors
may be rotated while all other LF edges stay fixed.
Initially try consecutive rows, all letters different,
no merges with neighbours, all three right initial
letters equal and distinct from all three left ones.
Disallow cyclic D at each cut. Order them by *time*
at the cursor before the next forward output. Pass
the old edge ending at cut i to cut i+1 cyclically.
This interchanges the two intervening strings in a
single lap. Their external joins have unequal letters
and no outstanding four-letter count dependency.
The proof applies also to a family of reconnects if
the new traversal remains one cycle. Every item of
letter, raw length and decoded length is conserved.
A single rotation is unlikely to preserve CRC. Use
compositions, with a search respecting exact CRC and
payload length. Constructing a witness can be expensive.

First screen actual opportunities and round-trip the
unchanged entropy streams. Count MTF repair spans,
sets with separately restored Huffman bit length,
and disjoint compressed regions on disjoint output
halves. Explore additional small alphabet relabellings
if needed. Seek first any pin witness with a common
prefix over half of its coded payload and first
difference in the first tenth of its output. Then
measure coverage, how late and how many common
observations survive, including near-identical bit
access with selective holes. Require independent
native and reference validation of changed streams
before treating them as witnesses.

BM first census · exchanges.hpp, exchanges.txt.
Reconstructed all 94,839,464 file bits including stream
boundaries. Block CRCs and combined CRCs pass. Adjacent
singletons alone give 6,678,974 potential triples.
4,898,766 pass the seam and support checks. Stop each
repair at 128 runs, 30,517 rejected with different
remaining MTF state at cap. 3,098,103 others have the
same total compressed length. Of those 1,286,347 keep
even the width of *every individual code*. At most
five ranks change for one triple (the three moves,
then at most two more until the order is restored).
After 75 percent payload, on 220/233 large blocks
either half in isolation has at least 24 greedy
disjoint balanced repairs. This is an opportunity
count, not evidence of a CRC-preserving alternative.

### BN · indistinguishability on the pinned input

Use only triples preserving **every code width**
and re-synchronising MTF within their private spans.
Make 22 disjoint selections on each output half,
starting as late as possible in entropy rank. A
repair ending at EOB may leave the MTF state different.
First test blocks 1 and 270, also a high-prefix case.
For each of two sides enumerate the subset masks.
Keep only reconnects with one path from left to right
through every interval between cuts. These preserve
length. The CRC effect from zero at the very end
factors as XOR of the two effects translated by their
unchanged suffix lengths. Meet on that syndrome.
Try 20, 21, 22, then 23 as necessary. Do not assert
that absence under one search proves uniqueness.
Price the degree of freedom actually present after
all conditions. Try to reach 90 percent of large
blocks with a witness that changes the first tenth,
late in at least half the coded payload. Seek a
small observed support of changes. Verify every
chosen witness with both decoders plus an exact
symbol and position audit. Preserve controls where
the test might fail. Generate files only in scratch.

BN result · exact on ALL 233 large blocks. See causality.md.
The 20+20 subset grid found 5,501 CRC matches after the
one-path test, minimum four per block. No need to expand
the grid. Simultaneous whole-file SHA-256 36b906f22da1eb63722d65b34c20126907a56d0bf548b7ea499bb89b7d7b7b19.
Independent libbz2 and both BzReader decodes agree on all
209,700,196 bytes. No header, run width or actual
entropy-code boundary changed. 229 blocks witness a
difference in the first tenth despite at least 66.44
percent of each body being exactly the same. The late
events involve 11,835 incoming singleton edges. Their
12,068 intervening strings have *identical* spelling,
both before and after RLE1, while 186,263,580 bytes
move and 177,426,234 change value at fixed positions.
All original thick geometry survives. A single common
prefix cannot identify the tiny witness partition.

Initial screen with arguments '20 1 1 0 1 270 379'
reconnect.cpp and differentials in first-alt.*.
Full witnesses and adjudication: alternatives.sh,
replay-alt.sh. The independent loan-size pair 75c886bad
was seen after this search was launched. A distinct
proof fixes all bit actions in a small family and
changes the loan size. This programme fixes the size,
changes position on pin, and does not demand equality
on other incoming Huffman states.

### BO · the constructive dual of BN

Grant a fixed histogram, obtained from all labels
and charged as a separate pass. Given only a prefix
of completed L runs, F already supplies one outgoing
letter at **every** cursor. Assigning L[x]=a establishes
the connection from the next a-cursor y in F to x.
Maintain one fragment from each unseen x and the
finite primary to an unassigned y. Keep the primary
incoming incidence withheld. At each arrival connect
the fragment ending at y to the one starting at x.
For a full orbit there is no self-join. Only the two
outer addresses, a length and any carried state
survive. At a cut, its fragments spell **all n**
raw bytes exactly once, in a physical order that need
not be the output order. Unknown incidence decisions
can move pieces or concatenate them. They cannot
break them. No access to the choice of BN witnesses.
This is a model with local links. The prefix here
does not know the identities of the remaining L
labels. It knows the histogram, an expensive grant.

How large are the units that could already be final
storage under these observations? Freeze at completed
runs after actual coded-bit fractions 0, 1/10, 1/4,
1/2, 3/5, 7/10, 3/4, 4/5, 17/20, 9/10, 19/20, 98%,
99%, 99.5%, 99.9% and all. Wait for the next nonzero
code or EOB to be certain an entire run ended.
This underclaims a partially known run. Compute number
and mass of maximal fragments of length ≥4,8,16,32,
64,256,4096,65536. Charge the early consumer a new
location at each remaining cut. Measure how much is
already available as an *ordered prefix*, how much in
large movable pieces. Compare the ideal volume reached
within a budget of the largest 32,128,512,2048,8192
individual spans per block. An upper bound for a user
of the known edges only, carrying row identities. It
does not exclude additional inference or flat replays.
Track peak active non-singleton fragments, time and
number of joins and degree of consecutive transfer.
Check the partial graph from scratch using an independent
forward orbit. No hardware implication.

The grant becomes useful for materialising bytes only
if the packet can eliminate unknown incoming RLE state
and offer a usable early extent. Test separately.
Hope for ≥50% in ≥32-byte pieces by 75% of coded payload,
or identify which small links block collective activity.
Do not acquire a complete ordered plan as the answer
to a late address. Investigate a different cut family
if the readiness curve is poor.

BO result · miss already under the grant. All 16 ×431
partial graphs agree with independent traversal. At
three quarters of body bits (whole completed runs),
44.566% of L exposed, only 1,465 initial raw bytes
across blocks, 3,014,502 B in 65,470 segments of length
at least 32: **1.437%**, far below half. Even the
2,048 largest per block would give 4.998%. At 90%
of bits, 9.181% in 32+ and 10.04% in the largest
2,048. At 99%, 47.20% in 32+, 9,104 initial raw bytes.
The updater accesses two dense endpoint arrays,
lengths and a count histogram. Peak non-singletons
191,939 in one block, 42,174,143 summed. It is not a
production approach. Times include the observer, with
~2.16 s in joins and >500 ms initialization per copy
VM. The grant column is just the extra histogram from
runs, after already obtaining them. Adjacent transfers
179.54M out of 209.706M rows, but only 112.97M rows
in ≥2-row wholly parallel transfers. See horizon.txt.
Corrected a summary error before scoring: if maximum
was below 65536 the threshold cursor never started.
Retested all, added direct per-threshold checks, and
compared all unaffected counts including largest-k.
A fragment of l≥B needs l−1 edges. Even a perfect
rearrangement of the same *number of edges* bounds
the mass by revealed × B/(B−1). At 75% this caps
it at 46%. Need change what each disclosure buys.

### BP · a certificate for every disclosure schedule of a given class

Use a graph disclosure model. Inputs are paid groups
of identified links. A group gives all its edges, all
origins and all necessary F letters at once, even if
a real entropy decoder would need extra reads. A
retained byte needs its **identified row path**.
Permit arbitrary reordering and choice after complete
knowledge of the answer. Permit unbounded parallelism,
fragment storage and free joining. Forbid inferring a
missing edge or substituting a word with different
row provenance. This last assumption limits any bound
to this class, important in view of the geometric work.

An eligible segment [i,j) with j−i≥B needs every
interior edge. Give edge r an arbitrary nonnegative
charge d_r. The total charge per group must be ≤λ,
where a group costs one. With P[k]=sum_{r=1}^k d_r,
let V[j] be the largest total excess of length over
charge for disjoint eligible segments in the first j
raw positions, ignoring payment. It obeys the exact
recursion

V[j] = max(V[j−1],
           j−P[j−1]+max_{0≤i≤j−B}(V[i]−i+P[i])).

Empty candidate set gives just V[j−1]. Maintain
the inner maximum incrementally. For **any** K bought
groups, the mass available in such segments is ≤
λK + V[n], since disjoint segments can charge
a paid incidence only once. In particular evaluate
this for evenly divided λ on each group's interior
edges (omit the primary). Use downward fixed-point
rounding or tighter exact remainder distribution.
Compare the actual achieved mass by always paying
the widest groups first. For early 32-byte emission
seek a rule giving half the mass within half the
observations, then 80 percent by the same point.
Also publish the group fraction provably necessary
for 25, 50, 75, 90, 95, 99 and 100 percent, and
the achievable counts. Use a global budget over all
blocks and distinguish disjoint scheduling per block
from the oracle's optimal inter-block allocation.
For λ choose geometric powers of two plus half-steps
from 1/2 to above maximum raw group size. Coupon
unit: (a) maximal L run, (b) actual Huffman move or
RUNA/B digit, (c) one native selector group of 50,
(d) 512-bit physical payload line, charging all
complete transitions at their final bit. Count any
short residual terminal and file-level overlap.
All sectors use a histogram grant and actual starts.
No implication of independent Huffman starts. Test the
DP against brute force before full scoring. If useful,
seek a certificate tight enough to decide between
interleaving observations and going strictly forward.

BP result · the opposite ends almost separate.
12,000 small exhaustive tests of the DP for four
widths, and tested bound against each attained point
at all fees, 46 multipliers from 0.5 to 3,145,728.
Use B=32. 209,704,820 raw bytes lie in sufficiently
long blocks. One copy. Include only groups with a
non-primary link in budget fractions, denominators
and all non-paying counts in toll.txt. File-relative
64-byte lines pool across adjacent blocks. One group
of 50 is one selector cell; the raw incidences of a
zero digit have width (1+digit)×2^weight.

Only **0.768%** of informative maximal runs suffice
to expose half of this mass in intervals ≥32, using
width ≥256 after removing the primary. At 4.582%
(width ≥19) reach 75%. At 7.098% reach 80%. This
uses the actual widths. The complete revelation rule
is needed for the paid inverse. Even perfect arbitrary
choices require ≥43.32% of runs to reach 99% by edge
count alone, ≥76.19% by the disjoint interval bound,
≥90.04% to reach all. No price or search for a solution
in those statements. With actual entropy symbols the
corresponding latter two certificates are 83.06% and
91.46%. With selectors 82.13%, 90.87%. With file lines
81.16%, 90.25%. All of these grant true origins and
immediate arbitrary choice. At **half** the actual
selector groups chosen widest-first the mass is at
least 82.10%, and no schedule in this model can exceed
93.05%. Lines 83.89% and 93.62%. The upper endpoint
called actual_high in toll.txt is merely the cost of
buying the *whole next tie class*, not a result at that
budget. This computation has no measured time claim.
A general constructor might use different semantics.

## BQ · can a cheap observation choose the valuable links?

Test the BP disclosure model with a schedule chosen entirely
from the received header (selectors and Huffman lengths), in
particular the Kraft mass of the two run digits. Pay selectors
inside each block, floor 10,25,50,75,90 percent of **all**
declared selectors incl. last, assert exact count consumed on
the pin. Score H high mass first with earlier or later ties,
N high 3H+left+right first (edge clamp), controls forward,
reverse, deterministic random, shortest actual selector bit
span first (a further bit address grant, not just coalesced
addresses), widest actual L extent first (clairvoyant).
Also coalesced high H priority, whole equal-table runs in
order from left to right, as a separately priced alternative
at or just under budget. Sought: reach ≥50% of the eligible
raw mass in unplaced spans of ≥32 after half of selectors,
then ≥80%. Compare actual symbol bits, disjoint selected
regions, entries inside a digit chain, file line touches and
remaining components. A selection rule does **not** confer
the right to independently decode its selections. Retain
the address, MTF, carry, LF rank and coverage grants of BP.
No timing arithmetic. Use *one* block-local scratch, verify
full reconstruction and a second direct scan of the cuts.

BQ preflight · the declared count equality fails in 378
blocks, which have 1–7 unused selectors. Charge all of them
as promised, including for prediction, assign zero bits
and zero width beyond EOB, skip them only when charging
actual regions and lines. The whole rule takes the longest
prefix of complete coalesced groups that fits the budget.

BQ result · N meets the half-mass screen. At 250,613
of 501,448 declared selectors (499,822 actually consumed)
forward gives 4,269 bytes, reverse 7,118, random 1,943.
H 47.167%, Hr 53.098%, N **59.681%**. N pays in
40,839,003 selector bits of 93,636,008, touching 103,325
of 183,216 payload lines, with 27,424 nonempty separated
regions, 10,774 entering with a digit, 5,334 continuing
an earlier digit's exponent. Covers 88.25% of non-primary
links. 2,162,434 pieces hold 125,153,425 bytes, 24,643,809
pieces remain including 13,750,915 singletons. Only 10,556
raw prefix bytes attach to the actual primaries. All these
counts aggregate one copy, no rule has true bit offsets or
prefix state by virtue of its priority. N at 75% gives
91.68%. The shortest actual selector first is far weaker
(39.44% at half). The oracle widest first with fractions
truncated per block reaches 80.88%. Endpoints and direct
cut scan agree. See priority.tsv and priority.txt. No claim
that a decoder can buy a successful schedule at this price.

## BR · paying for what enters the chosen cells

Separate a sufficient observation at selected half cells
from one way to produce it. Decompose the selector chain
at changes of membership in N, whole or width (BQ). Bound
each piece by padded clock origins. Compare against fixed
K=1,8,32,128 selectors and the whole block. Use all declared
groups to assign, then stop at real EOB. Each real region
has first selector and count (u16 each), block-relative
starting bit and L ordinal (u32 each), incoming digit power
(u8). First selector known in BQ, other charges retained.
Entry count can itself be eliminated by a chronological
address array, don't claim an optimum. Histogram of used
symbols after expansion, u32 per used in the block header,
reconstructs F. Every distinct letter touched inside
a region needs just *one* seed, the F ordinal (20 bits)
of its first emitted L row, even if it starts mid-run.
d touched letters always occupy the MTF prefix [0,d).
On rank r>=d, take next seed, no incoming order needed.
r<d is local. Digit uses rank zero without consuming an
extra MTF move. Advance only the touched letter's current
ordinal at each action. Verify exact LF for each incidence,
letter and code, treating EOB, all padding and empty
regions. This supplies no position in decoded order.

To construct the seeds locally expand each region once
in **formal** names starting with an empty active prefix.
Record each fresh extraction r−d, total multiplicity
vector, final active prefix, outgoing power and whether
leading digits continue. A single prefix action removes
those ranks in order from the residual incoming list and
prepends the selected slots in final recency order, with
positive counters; untouched suffix keeps its order.
Unknown power P multiplies only the leading run contribution.
Two streams of residues resolve the absolute F origins,
one across regions and one across letters. Prove and
test paid production from real received bits (no clock
grant when decoded chronologically). Count active
prefix reads, seed entries, influence on local widths,
absolute and indexed bit accounting, partition effect.
Keep selection by true width a separately priced control.
Goals at half N <4 MiB of actual side information x1 and
<10% of 15.148M runs as first touches in the two halves.
A small state does not imply an economical builder.

BR result · one entry point per region, one F address
per touched slot. The deletion action is an application of
earlier symbolic MTF, including
https://github.com/lmmx/mibz2/tree/713ea1f733203ad028290357babd9671580eb77c/research/synthesis/anonymous
read alongside this work. The variant here needs **no
lookahead or ownership of a subsequent region's digits**.
Independent regions beginning with arbitrarily many pure
digit pieces are fine. A leading digit counts as touching
the incoming top. The first name receives lead×2^power,
with power becoming tail plus the old power if no move.
Final prefix comes from the recency action. For a new
name, the F origin includes all contributions at earlier
sites. A physical lookup recovers the letter by upper_bound
on cumulative totals, incrementing the F cursor on every
occurrence. No true incoming name lookup during the
independent local replay. See ingress.hpp and ingress.cpp.
Local names may be provisionally discharged but global
addresses currently wait for the histogram.

Actual encoded side: entries of 17 bytes (13 above plus
u32 seed pointer for arbitrary access), block u16 count
plus 4B histogram per used symbol, flat 20-bit seeds padded
at block end. Header subset, block beginnings and actual
coding tables still needed. Per-side tables have their own
histogram. Combined table shares. The descriptor knows
the declared interval including surplus selectors when a
piece hits EOB. Decode actual Huffman from first payload bit
in serial order to produce, then reverse region order on
each side to read, no true offsets or events for the reader.
Independent assertions recheck file bits, all true symbols
and offsets, every letter, every target, coverage of L,
full laps, CRC and combined stream checks from the dense
control. LF construction and receipt only. Double decode
here is real, and no ordered output is obtained from the
side alone. ingress_test.cpp additionally checks 736,846
synthetic small and wide (σ through 256) cases at 3,318,341
seams vs ordinary MTF, incl empty and pure-digit fragments.

N early actual side 2,038,081 bytes x1 with 590,633 seeds,
27,424 descriptors. N together 3,969,043 bytes, 1,178,815
seeds (7.78% as many as maximal runs). Two digit-only
pieces, 10,511 inside chains. The early leading figure
10,775 includes the block-initial digit omitted by BQ.
A simple deletion implementation shifts 79,529,814 bytes
of alphabet plus 3,645,907 tail, besides **all** symbols
and local active motions. It would be an error to count
only the shifts. Both size screens pass. The comparable
joint side for wholly coalesced H is 5.95 MB and for the
widest clairvoyant 7.88 MB. At fixed K1,8,32,128 cells
the charges are 24.76, 4.95, 1.72, .66 MB. One-region
.16 MB only reflects the intentionally retained histograms
and seeds even when predictable. See ingress.tsv. Small
ingress and extraordinarily expensive initiation can
coexist. This cannot yet produce BQ before reading EOB.

## BS · can unfinished components know their true sizes and letters?

D asks for the contribution carried by a tag across a
relocation. Read 1624-physical-extent, 1634-independent-carry,
1638-foundations-address. Keep the full marked orbit
promise explicit. For any cyclic candidate y in D from BL,
the count k is F[y], the character to emit is L[y].
At that exact vertex in Ψ order replace F[y] by k copies
of L[y] iff this event is accepted. A zero contributes
nothing, a one can still change the letter. To find out
without global order, omit events for which p is one of
y,LF y,LF² y,LF³ y or n<5. Introduce a virtual event at
the end if D contains p and n≥4. Link each remaining event
to its nearest remaining predecessor within four LF steps,
staying on the marked side of the seam. For the terminal
apply LF from p likewise. No cross-primary wrapping. Now
independently of the order of the resulting chains, first
event accepted, others accepted on accumulating distance ≥5
from the last accepted one. Accepted virtual means error.
A simple-path proof requires a full lap. D is only 12,030.
A local result over the **observed graph** must not use a
dense oracle to look up a letter or get through a gap.

Produce the sparse tags from L runs, compare weighted
vertices and a relocated concatenation of arbitrary pieces
including signed changes, real bytes, peak prefix, CRC,
nearby alarm chains, all count values, malformed terminal,
whole-run savings vs E (check the zero-split conjecture),
adversarial primitive binary and ternary columns. For the
pin, also examine if the actual bytes themselves provide
a simpler alphabet-dependent tagging certificate. Compare
all block sizes and early N pieces (BQ). Seek exact counts
and total correction for every piece without finding
addresses. The issue of unproved marked orbits remains.

BS result · **yes** including conflicts. View D as a
subset of F cursors. The nearer previous eligible candidate,
if within four steps, determines a chain, since being
nearest in a line is injective in this sense. Any prior
candidate beyond the break is harmless. Split at primary.
All tests for legal positions and these arcs are direct
queries in L via a run index, never a query for text time.
Only when y=p is already excluded do we reuse that node
for a possible missing final count. If valid, assign
(k copies of L[y]) or (one F[y]) once to every vertex.
Pieces are now ordinary words. For an unplaced piece
retain raw length, output length, maximum prefix excess
including zero, and CRC from zero. Compose excess by
max(h_left, Δ_left + h_right), CRC by zero-advancing
the left CRC by right output length and xoring the right.
This accounts for changing length within a piece, without
paying for incoming count state at *any* join. Full-lap
promise, ordered validation still required.

weighted_test.cpp: 159,847 full marks of primitive binary
through 16, ternary through 9. Then 10,240 additional
including every count byte. 57,642 trials with a near
conflict, 13,992 malformed endings, longest chain 23.
Cyclic E occupying whole L runs is special: valid raw
0 0 0 0 0 1, p=0, L=1 0 0 0 0 0 has E={0,5}.
A count zero after four zeroes is legal. E splits the run.

./payload.sh weighted, python3 weighted.py. Pin, one
copy. 84,203 LF queries besides the AY computation of D,
two run indexes, no nearby conflicts, D[p] irrelevant,
12,029 counts accepted, one suppressed. Form **all**
24,643,809 BQ N pieces in descending root order. Give
only selected edges, F and the sparse weighted correction
table to that step. Do not give unobserved edges or the
order. Relocate via one new select per piece, checking
real bytes, CRC by composition, peak and order against
the independent complete decode. Exactly 11,985 pieces
contain a count and 11,522 change size. The 463 other
pieces change spelling! 344 events at a piece's first
byte; the tag determines the letter without its predecessor.
Only 813 need temporary room, sum of extra 4,391 bytes.
All block peaks total 2,905. These are logical excesses.
1,013 counts in the 2,162,434 long pieces. Those
125,153,425 raw bytes become 125,153,352 decoded bytes.

This uses dense arrays of selected edges and a directory
for testing, and full L to generate the sparse certificate,
an expensive computation separate from the selected bits.
No early delivery or speed result. A new potential cheap
certificate is that all accepted counts have values below
18, and all appearances of these values except 10 are
accepted counts. 10 appears 15,730 times of which 111 are
counts. Never assume that property of an unseen input.

## BT · blind cuts from local recodings

Read D's 1639-physical-pieces. The BN proof found cuts by
knowing another *complete valid order*. Ask whether a
projection on **fixed entropy windows** can supply them
without learning a BWT phase, a text position, or a
particular completion. Hold an identical anonymous action
on every input MTF stack, and an identical bit length for
every code, but leave the first three consecutive singleton
letters unordered within selected windows.

Use K=4,5,6,8,12,16,24,32,50 codes, left-aligned disjoint
whole windows. At window start require four non-digit
moves (keeps the third a singleton), first three touch
different slots. Decode the window over numbered incoming
slots. Try all six orders of the triple, same subsequent
letters, moves strictly positive, digits identical, code
lengths at every position preserved. Retain the class with
the same exiting MTF order. The class can be computed by
local action before looking at incoming names. No arbitrary
search for windows around a witness. A canonical element
can stand for the class. Reapplying projection to any member
must select the identical class and window. Same action
on every incoming alphabet, same widths and local
multiplicities implies an identical set of L positions,
letters and LF origins for the unordered triple. Elsewhere
the LF graph is fixed.

Further require the three rows have a common F letter
distinct from all three left letters, exclude the primary
from the rows and verify that none can need an incoming
count. Use the canonical L runs and no text-phase test
for this. To see sufficiency, adjoining letters across any
unresolved cut differ. A quartet straddling any cut is
impossible. Four just before a cut can be tested via its
incoming port, unchanged as a set. Thus the same independent
RLE parsing inside every piece is valid for every full
reconnection. Resolve rejected windows normally. If a
canonical column has extra cycles do **not** trust a
traversal of this completion as proof of anything about
the marked order. Leave every selected port open.

Census each fixed window size on all 431 blocks and add
a blind cap of 64 windows per large block, retaining the
last opportunities in the entropy sequence, on the most
promising size. Record ambiguous windows and multiplicity,
post-filter capacity before CRC and lap constraints. Aim
≥40 independent choice bits at ≥95% of large blocks, with
≤193 loose pieces per marked block. Require invariance
under recoding. Next test whether this space contains
actual legal ambiguity, and render without the free order.
The classification experiment may compute and throw away
the order index, and thus learn the omitted data as a
temporary. That is a price, not a claim of causality.

BT census · every size passes the forty-bit screen on
every large block. See blinds.cpp, blinds.tsv and
blinds.txt. 50-code selector cells give at least 182 safe
choices of window, median 280, and 76.51 to 123.72 bits
of Cartesian capacity for the last 64, **before** requiring
one loop or a particular CRC. 4-code cells give 85,045
usable (min 120, median 324), all exactly binary. Every
ambiguous class checked by reprojection from every member.
The first implementation reads the true names for the
aggregate filter. Its invariance on full simultaneous
replacements still needs verification via actual projection,
together with rendering and completing.

Why K4? Let A,B,C be distinct initial touches. For the
exit to agree after only one more move, it must be one
of these three, and the other two names must retain their
relative order. It may be last in neither order (positive
moves). Only A,B can exchange. The last touch must be A
or B. The actual gap between their starting MTF slots can
be arbitrary under the bit-length restrictions. In one
tree, let p<q be those incoming slot numbers. The first
two move ranks must be (p,q) or (q,p+1), p≥1. A third
rank ≥2 and fourth 1 or 2 complete the pattern. Flip
the last rank also. In particular at q=p+1, both second
ranks are q and only the first and last move code change.
When their corresponding pairs are Huffman siblings the
unresolved bit is just a common inversion of two last bits.

## BU · can 193 blind pieces still need a choice?

Concentrate on the analytically simple K4. Withhold exactly
the **last 96** safe windows on every block having enough.
Only two ports move, under the identical predicates of BT
on all three positions. 193 pieces including the primary.
This uses more binary windows than the BT 64-window
capacity panel, same piece limit, one binary choice each.
The region is disjoint per four aligned arrivals. No cut
time, witness or CRC test for choosing the held set.
Build actual canonical tape, header and disjoint vector of
choices, re-derive every piece from this projection without
consulting an order. Require correctness even if the
canonical **completed** column would have many cycles.
Find a second genuine decoder-accepted assignment in this
same projection, keeping every transmitted length and CRC.
Aim for at least 95% of the 233 large blocks, assess all.
Also census the sibling subcase, differences in actual
bits and compressed locations. Commit compact alternatives
and independent replay.

Search is separate proof work and allowed the true phase.
For ≤21 pairs internal to each side of an interval cut in
the **circular** original order, enumerate switches via
Gray code; require one traversal in that side (contract
the other side to one fixed arc). No other switches.
Make [a,b) the inside, in linear order. A valid outside
permutation can move the whole inside interval even past
the primary, preserving its length. Evaluate outside CRC
with the old inside, measure the length t of the **new**
suffix after that atom. A proposed inside change from zero
must match the outside change shifted BACK by t bytes
to get the old CRC. Multiplication by x^8 is invertible
since the polynomial is odd. Conventional half matching
is the special case of an unmoved atom. Seek valid changes
with true differing bytes, independent libbz2 and mibz2,
piece equality and identical projection checked blindly.
Test the linear first/last half strategy first; if misses
let the second partition move. Report costs of projection
and discrimination honestly, including temporary access
to the deleted distinctions when forming the projection.
No claim about cheap physical delivery.

BU initial search · blindspot.txt, ports.tsv. K4 analytical
rule agrees with all local six-way classifications.
Canonical and simultaneous opposite assignment reproduce
the same known tape and held slots. Correct bits, exactly
193 independent pieces per large block, no empties. 4,136
under 32 span only 49,260 raw bytes. Earliest held code
at median 67.67% of payload. Just 242 of 22,368 held
switches are Huffman sibling-only inversions.
./search96.sh 3 tried midpoint then up to nine 96-endpoint
intervals preferring most whole switches. ≤21 on each
side, largest indices first then rotated. 2,234,166,528
side assignments, 69,095,850 single paths. First pass
solved 225/233 (96.57%). 92 midpoint, 133 circular, 124
with a genuinely moved atom in the selected valid
alternative. Search checks actual decoded bit pattern,
CRC and true differences. 40 51 278 377 379 383 388 389
without an assignment in this bounded sample. No claim
of uniqueness. End-to-end independent checks to follow.

## BV · exploit the graph of switches itself

For uncommitted binary switches identify the two root
ports as a degree-two vertex. Each emitted slice is a
labelled edge from its owner to the switch controlling
its successor (or the unit-degree marked break). A valid
choice is exactly one rooted Euler circuit of this directed
graph. By the directed matrix-tree and BEST theorems the
number is the cofactor at the primary of the row Laplacian;
all outdegree factorials are one. Equivalently, at every
other vertex choose its last outgoing slice, and require
these choices lead to the root. This applies without the
true order. For a partially fixed switch set suppress the
fixed vertices along their forced paths. Any orphan fixed
cycle kills all completions.

Use this as an exact count and a way of choosing promising
subsets of 21 switches on two sides of a circular split
for BU's eight misses, maintaining 96 hidden bits and the
same blind pieces. Rank available sets before enumeration.
For the tiny search determinants even floating-point
estimates are adequate **for ordering proposals only**;
compare integer determinants with exhaustive path counts
on the survivors. Use exact integer determinants for all
full graphs. A different L on a full orbit gives a
different raw block by BWT. To make the argument about
the final bytes too, verify independent canonical RLE
encoding within every standalone piece and unequal
expanded final and initial letters on every possible
seam, except primary. If necessary fix additional choices
for this proof only and price the loss. Quantify valid
traversal ambiguity prior to CRC, count consequences on
average and separate from true stored checks. Seek one
different proven valid answer in every unresolved family.
No physical time inference from information bits.

BV result · **all 233**. Full construction, distinction
between the selected CRC and information calculations,
receipts and exact formula in pivot.md. The first try
on six, second on 383, fourth on 379, every guided
determinant agreed with the actual permutation counts.
A graph audit accidentally started as the render export
was still incomplete, aborted at its row-size assertion;
reran on the complete 233 graphs. Exact local re-encoding
and every expanded seam test passed. log2 of the count
before CRC at least 72.1219 for each 96 binary switches.
The sum is 20,509.8888 bits. Projection-first rendering
actually from the known tape. Both candidate streams tested
with libbz2 and both BzReader paths. True checks, 26,662
changed bits, 183,717,548 differing decoded values. This
demonstrates a small *order distinction* after an expensive
observation, and says very little about the price of
getting the pieces. It supplies no excuse for forgetting
the ordered consumer's fold alignment across slices.

## BW · make the first spelling be the loan

The blind renderer still traverses every row. Test a joint
construction from known L runs plus the opened ports, not
a supplied itinerary, thin-root program, candidate timing or
raw dense column. Use BS to settle count weights. A large
graph here has 193 cuts, one primary (no withheld switch
needed there), and 192 guarded seams. Guarded seams have
unequal adjacent letters and no possible quartet ending
there. No candidate chain can cross one. Canonical
orientations can have many cycles. Every reached cycle
has either a guarded seam or the primary. Handle the
ordinary primary by the BS finite exclusions and virtual
last test. Reject any closed unresolved conflict cycle.
Require the marked ports subsequently to give one lap in
the actual orientation and all paths together to consume
exactly n raw vertices. This is a conditional constructor
with explicit rejection, not a validation waiver.

Push accepted D weights onto L[x] at LF(x) in a single
merge of each letter's sorted D list on the RLE column.
Split only for different **expanded spellings** and
isolated terminal cuts. Width may stay large even with
weight zero. From each open port in any order emit its
weighted L letter *backwards*, taking the LF step and
continuing to the next port, its actual start. At first
use of a repeated strip, spell aligned to its whole width
into that same growing loan while learning its displacement,
raw distance and expanded length. Later uses append a
nonoverlapping copy from the already completed portion
and pay the raw distance without taking the interior steps.
An empty copy is a real learned displacement. An ordinary
unit step needs neither frame nor memo. All terminals are
outside full translations. Thus it does not matter which
other provisional paths may already have been rendered.
No step needs to connect to a port whose switch has been
decided.

Validate sparse version on both complete inputs,
including all tiny pin blocks, comparing both possible
orders of the same rendering with the stock-verified
streams. Try primary-only ordinary order and the blind
set under ascending and descending terminal rank. Measure
raw charged visits, byte copying, frames, steps, actual
splits, footprint, VM constructive expense, and final
reader fold with seam carry. Seek <11% primitive literal
or learned call visits, <1% cost in extra visits for blind
rendition. This is a test of the inverse, not a new i9
comparison. Expansion must appear in the first and only
rendering, no subsequent edits or dense discovered order.

BW result · pass structurally, large physical debt. See
borrow.cpp, borrow.txt. Both real streams' full bytes, CRC
and folds agree. Each loan is written only once and the
reader carries 0..7 bytes at each seam, flushing at block
boundaries. The ports are processed in ascending or
descending row order, every path following LF in both.
On all 233 large blocks the canonical assignment has
multiple cycles, up to 18. Both valid assignments consume
the same weighted rendering. Just three additional splits
for homogeneous weights, 35 for peeling primary. Intervals
of weight zero are allowed and there is one learned copy
with empty output. One copy, 15,148,124 first emissions
(15,147,450 literal bytes) and 5,413,897 copies for
194,552,746 bytes. Total 20,562,021, 9.8051% of raw.
4,291,204 definitions. 24,853,225 predecessor calls and
105,514,000 extra comparisons within pages. **Exactly
the same counts** as the primary-only true column in both
blind arms. Stack peak can change. Every one of those
published per-block counts agrees under the two processing
orders. No claim of equal elapsed time.

VM x1 single diagnostic, one read per mode per block.
Ordinary known symbols→runs 328 ms, weight certificate
152 ms, setup 275 ms, first-spelling loan 1100 ms, scalar
CRC actions 750 ms, fold 15 ms (stream includes CRC
composition). Canonicalisation alone in the two blind
arms 1749 / 1630 ms. These times exclude entropy, the
other simultaneous checks and control and cannot be
added into a throughput forecast. Capacity in the
renderer alone (pages, output, wide index, etc., not
the weight or projection builder) up to 9.62 MB.
Expensive uncompressed proof machinery remains.

Reproduce after pivot.sh with
g++ -std=c++20 -O3 -Wall -Wextra -pedantic borrow.cpp -o ../../target/borrow
../../target/borrow ../../corpora/wikidata.bz2 ../../target/floor/pivot.bz2 >borrow.tsv 2>borrow.log
python3 borrow.py

## BX · which addresses are actually new?

BW's equal action counts are structural under changes to
the wiring of singleton slots that leave all wide mappings
and their uniform weights unchanged. A frame wider than
one cannot absorb a singleton. Cut anywhere in the set of
singleton sources and start the preceding path elsewhere.
Every wide rule is still first seen once, because the paths
jointly visit every vertex; sealed definitions only contain
previously encountered rules. Its aligned children, landing
and length are intrinsic. Collapse those definitions back
to the direct steps between singleton terminals. The
terminal steps in aggregate start at the very same set of
F slots. Every direct-entry offset and every offset of a
child in a definition is consequently fixed as a **multiset**.
Every call except the first copies the same length word.
The multiset of searches also includes one at each closing
frame base. Recursion depth, memo locality and addresses of
donors can all vary. This explains the invariant BW work
even if the provisional completion has many cycles.
Splitting an actual wider source changes the premises.

A first use always advances to the aligned base LF(x_i),
even when it was called at an offset. For every letter the
base targets are increasing; jointly disjoint and covering.
The run index and the offset in that next source can be
prepared by 256 monotone cursors during a scan, or by rank
in the already stored boundary bitmap. A later call at
offset d lands at B_i+d, B_i known from its closure. The
same address appears on return from the original use too.
For d=0 a cached base is enough. For a small positive
offset, all requisite changes may be visible in one
boundary bitmap word, or a short sequence of comparisons
from the cached base index. These ideas do not require a
second orbit to be told the sequence of requested offsets.

Investigate on the complete weighted pin:
* confirm call offsets tile every wide strip once, including
  visits as children, and that first use of every equal
  width, full-size child is its only use, so no frame is
  necessary there. Cost a constructor with no such frames.
* classify the static base transitions (S singleton, W
  wider) by successor width, offset bit cost, packability
  in 24 bits and incidence in the stream. Include K4 ports.
* count remaining dynamic landings after literal base
  prebinding, d=0 passage, source or target singleton and
  short strides. Test prebinding in the reveal order.
  Aim under 8M unresolved dynamic addresses, then 4M.
* test explanatory law on arbitrary tiny permutations
  with several terminal openings, varying assignment and
  invocation order, include no-op, single and repeated
  emissions. Charge bitmap and directory sizes as well
  as hot records per live block. Reconsider actual loader
  if feasibility is good, not an i9 price.

BX result · structural pass. 120,000 small arbitrary
interval exchanges, 69,715 covering every cycle with
a unit. Compared original and three random rewirings
of the unit images plus openings and schedules on each
success, 16,123,484 visits. Equal tiling at every address
and all the same dynamic bins and wide histories
(address_test.cpp). On the pin blind weighted source,
let S be width one and W wider. Cursor binding covers
all fresh moves. S→S 7,985,179, S→W 2,871,741, W→S
722,079 and W→W 3,569,125. Advances 15,102,735.
508,617 initial offsets ≥256. The maximum hot address
cost using a u32 per S, 24 B per W or overflow 256-row
chunk, and one 16 B rank cell per 64 rows would be
1,589,324 B. This estimate excludes the output, frames,
conversions, side registers and cold setup.

Drop 2,321,366 equal frames. Actual newly discovered
landing attempts 7,383,735 including 1,969,838 at
displacement zero, **exactly one per frame** by tiling.
5,413,897 positive offsets, 4,778,930 different landing
strip from the saved base, 2,621,398 crossing more than
one new boundary, 1,679,677 needing both a different
strip and a different 64-row word. No need to repurchase
a predecessor for every simple move. This alone gives
no price in cycles. See address.txt.

## BY · the type of an address costs no bitmap

For x in a source, set B[x] if x is a start, B[n]=1.
S[x]=B[x] & B[x+1] identifies exactly the singleton
**row**. W[x]=B[x] & ~B[x+1] identifies every wide start.
For y not in S, inclusive rank W at y minus one is its
wide index. Else exclusive rank S is the single index.
Store just 64 starts, one lookahead bit and two prefix
counts per 64 rows in 16 B. Address both arrays with
a single bitmap cell and one selected population count.
The input is a weighted column partition from BW and
the cuts. No itinerary, coordinates in the spelled
output, learned closures or source spelling supplied.

Try 4 B per singleton (including initial jump and
letter), 24 B per wide, cold exceptions for non-ordinary
singleton weights or terminal flags. Encode jumps as
singleton ID, wide ID+offset or raw escape. Preserve
raw mass, empty copies and unequal fills. Keep equal-width
elision. Test a rank-only variant and direct bound
jumps by the sorted cursors, with and without compressed
caching of zero-offset landing addresses. Count actual
peak working bytes and spills. Target <1.6 MB core
without output & stack, <3 MB peak live including those,
assuming block-local allocation. Include a prebinding
variant from the very same rank data. No virtual padding
without actual memory.

Check on the complete file including both orders through
the same rendered pieces. Tiny exhaustive offset/rank and
width/call tests, overflow explicitly rejected. Then
compare warm timings on the VM, same prepared partition,
seven serial x1 rounds with rotating order. Price driver
without CRC and delivery as a diagnostic for this
subproblem (the real CRC, fold and byte checks must also
run). Include converting from simple weighted sources as
well as an already delivered operand timing. Matched BW
baseline and raw/cursor/rank treatments. Screen relative
time through rendering (seek ≤0.65× BW), cycles/use
only if measured. Getting to the origin remains separate.
Do not multiply by a hardware ratio or price the inverse
as the sum of nonconcurrent parts.

BY result · PASS price screen, distinguish peak and
retention. C++20 via ./single.sh 7 after pivot.sh.
single_test.cpp covers 260,108,395 addresses in 132,098
partitions, three explicit overflow refusals, 98,732 tiny
weighted layouts. All 431 pin blocks through every arm,
ordered true and alternate bytes, checks, folds at preflight.
When closing onto S the needed raw coordinate survived
in the preceding W operation, since S cannot be taken
with an active frame. No inverse singleton address.
Escapes at displacement ≥172, 587,994. See single.txt.

×1 VM serial, weighted partition grant 243,172,664 B.
Median paired time for actual setup through rendering
relative to the BW detailed audit code, seven rounds,
second to sixth order statistics. Every movement via
rank .67963 [.65354,.68797], 256 forward cursors .67211
[.65827,.69822], bound by rank .59933 [.58487,.61570],
also cache displacement zero .57861 [.55567,.62494].
A direct cache / bound comparison was 1.00781
[.94120,1.13042], no evidence favouring it. Cursor
lost its render saving against raw to setup (.99967
combined). Bound / raw .88604. The interesting absolute
is still **468.655 ms** of rendering alone for bound
and 757.477 including setup. Much too slow. The BW
reference includes its routine counters, safety tests
and cycle tally. An outside consumer reads the output
after each interval; the timers exclude it, the new
preflight's CRC and real fold, building the entire
weighted supply, and all entropy. This is **not**
a service rate. Peak packed hot sizes 1,544,864 B
and 2,451,267 with used output, retained call capacity
and order, versus 3,437,912 actual retained capacity
after vector growth. Latter misses 3 MB. BW 9,622,464.

## BZ · the physical folding unit need not match a span

D 1658-physical-checks counts 191,735,268 table lookups on
the early N plus gaps segmentation in a path that finishes
each CRC call. I 1725-independent-fibres gives a much
larger space of anonymous words. No traversal-vs-gather
claim, and no D physical experiment. Investigate the
algebra of validating scattered emissions in one stream,
keeping exactly the same transmitted CRC polynomial.

Let Z denote the *unaugmented* message polynomial of the
bytes in big-endian order. Store a representative of degree
<128 modulo P. A pair of PCLMUL with constants x^(8m)
and x^(8m+64) modulo P advances a representative by m
bytes: xor the 64-bit halves' products. Any at-most-16
byte string contributes its zero-extended Z directly.
So process such chunks in four independent chains in
round-robin. For each lane retain its previous end E_j.
At the current end E advance just that lane by E−E_j
and xor the next chunk. **Any** mixture of lengths
1..16 keeps each exponent ≤64 bytes, independent of all
earlier fragmentation. At finish advance the four lanes
to the final end and xor. Start one with seed shifted
back by four bytes. Multiply the final sum by x^32 and
reduce only once. Check also the equivalent serial and
per-piece residue approaches and actual Barrett end.
Unknown lengths above 16 can be represented by a
single residue with separately charged shift lengths.
No irreversible publication before the checksum result.

Check dense byte recurrence, every short length and
chunk split, adversarial offsets, synthetic random sizes,
mask and padded access guards, true segmentations over
the pin, including BW's blind and both true orders and
BQ N 32+ with intervening gaps. Do not require D's RLE
trimming here: take true expansion on weighted vertices
as in BS. Include a D-trimmed control if possible.
Measure actual CLMUL, byte-table lookups, extra loads,
timing as separate diagnostic. Charge delivery via an
independent real byte-consuming fold. A joint trusted-sink
calculation can be a labelled control only. Under this
interface seek <100k scalar lookups per copy, <1.3× the
monolithic number of 128-bit chunk visits for the N+
gaps case, and a material CRC price vs finishing each
call. No throughput inference until actual composition.

BZ protocol · 9 cyclic-order VM serial rounds x1. Actual
CRC then independent byte fold after each block. No bytes
lent before CRC. Compare an independent C++ port of the
stock update-with formula at each span, the sequential
one-lane polynomial, the ragged four lanes, local
residue plus shift in logical order, then stored
unreduced 16B polynomials before order using physical
ends and logical IDs, reporting both computations and
the latter's binding separately. All have a 15B guard.
Capsule supplied. Measure the checksum problem with
fixed physical layout only, no gathering contrast.
Whole, 193 (both actual choices), N≥32 with full weighted
boundaries and separately D's inward trim. For N store
early pieces in descending root order followed by
chronological late gaps. Aim <.9 paired median CRC
against restarting the C++ port with second-to-eighth
ratios below one on both N arrangements, while preserving
the structural criteria. Compare fold as an interaction.

BZ results · **no per-byte CRC tables needed**. See
ragged.cpp, ragged.hpp, ragged.txt and ragged.log.
First preflight plus nine rounds. C++ comparator ports the
Rust stock formulas, including 16/8 tables and the full
64B table finish. No measurement of Rust vs C++. The
Barrett quotient for degree <64 uses
high32( high32(v) · floor(x^64/P) ), where · is
binary polynomial multiplication and P has degree 32.
First advance the 128-bit residue by four bytes then
reduce the high ≤31 bits with x^64 mod P. Four carryless
products for the final reduction after any lane close.
85,962 synthetic partitions with 713,993 prefix checks.
Absolute position and all scatter geometry granted for
this verification experiment. Covers every block including
both 193-piece orders with identical physical rendering,
N 32+ and gaps, and D-trim 32+ and gaps. Orders, CRCs and
folds match in every mode at every replay.

D's exact census reproduced: 3,992,660 calls, 191,735,268
stock table lookups versus 28,004 with 431 calls. With
ragged four lanes: 15,169,558 chunks vs 13,106,446,
15.741% more (correcting a preliminary 15.76%). Extra
loaded bytes incl tails 33,012,732. Logical ragged
CLMUL 30,343,426. 15B guard per block. The alternative
deferred case adds 127,765,120 B of physical-order
residue writes+reads and 31,943,004 B of physical ends
and indices in addition to 31,941,280 B of schedule.
The deferred calc may prepare without order, later bind
by powers of the actual next span length. Factor powers
by radix 64 so only 4,160 constant bytes plus masks.

Serial VM x1 trimmed N, same early storage and late gaps,
paired medians vs finishing the control at every call.
Ragged .4074 [.3870,.4678] CRC, .6158 [.5817,.6472]
including byte consumer. Deferred .3023 [.2881,.3179],
.5503 [.5433,.6009]. Deferred CRC median 51.35 ms,
with its two subintervals 38.16 and 14.02 ms. Do not sum
medians. Untrimmed N ratios .4065 / .2980 CRC. No
comparably large effect in the 193-slice case, and
nothing suggests beating a full contiguous check.
The ordered byte fold is now often larger than CRC
itself at N. That affects the next question.

BZ hygiene · GCC 14 with -mpclmul warned about vector
stores inside libstdc++ next_permutation on a three-byte
array when specialising the six-way BT audit. Replace
that call with the six explicit permutations in the
same lexical order. Both blind and CRC drivers then
build with -Werror. All 3,879 BT rows compare identical.

## CA · does the actual byte consumer need to assemble joins?

The specified little-endian sum on complete groups of
eight, plus byte tails, is a sum of individual bytes
with weights 256^((p+i) mod 8) until the last incomplete
group, where all weights are one. On an arbitrary full
8-byte load at logical offset p, rotating the integer
LEFT by 8(p mod 8) gives exactly that contribution.
Zero-pad a short load and mask it before rotating. This
is a rotation of **each word**, not of the accumulated
sum, which would lose carry information. Apply also
with pshufb on 16 and 32 bytes and an endpoint mask.
The real reader still visits every slice in order. No
prepaid summaries, physical reordering or early use.

Reuse the exact BZ partition supply including both actual
193-slice inputs. Provide initialized guard up to 31B.
Compare the carry reader to 8,16,32 rotation, timed after
the actual deferred-polynomial CRC on every block and
actual all-byte consumption. Cross with whole and short
partitions. Include diagnostics with an explicitly
different single trusted traversal, where the running
polynomial and fold are both obtained from a 16B load
before the checksum commits the result. It may not
release any byte early. No equivalence with a separate
caller. Aim under 0.7 in fold time on both N layouts,
under 0.85 combined for same verification contract.
Nine cyclic rounds plus preflight x1 VM, [2,8], also
every tail and rotation on irregular synthetic spans.
Keep any price of preparing 3.99M pieces separate.

CA results · observe.hpp, observe_test.cpp and ./observe.sh 9 then
python3 observe.py. 207,632 synthetic cases, 46,237,648 bytes in
1,806,912 spans incl all-255 and random. All 250 pin replays
correct over 431 blocks including the alternative order.

Both gates passed on short N. Trim W32/Carry .3932 [.3663,.4492]
fold, .6212 [.5634,.6692] including the same deferred BZ CRC.
Untrimmed .4130 and .6157. Trim W16 .4268, .6595. Trim W8
.5668, .6959. Extra bytes read at most 72,249,528 / 33,012,088 /
13,977,696 respectively due to short chunks, initialized after
block end where necessary. No comparable effect on either BV
stream or whole. W32 fold on whole 1.3113 [1.0266,1.7858].
Joint trusted sink .4868 [.4581,.5381] trim total, only a
diagnostic. In particular no gain measured on a paid decoder.
This algebra works even at a join that prevents an unaligned
word read. A consumer demanding each complete word retains
a distinct obstruction.

## CB · what late work belongs to the measured object?

I am putting the *exact* P representation under the two-order
test of BV. Grant every compressed distinction except one bit
per large block that selects which of its two valid payloads
was received. Even grant both full possibilities. There are
two distinct questions. Can I produce the actual *registered*
arrays in fixed storage now? Can I obtain the same economical
operation without fixing these arrays? I expect very different
answers. The output itself is a useful diagnostic control.

Fixed, disjoint arena per array, no aliasing or remapping or
selectable view. Ignore headers, truncate to common prefixes.
Any slot differing between A and B cannot be committed early.
Allow arbitrary speculative writes. For the same physical
address to differ between completions at least one branch
must change it later. With stores touching intervals up to
32 bytes, greedily cover the differences by starting at the
first uncovered difference. No first interval can reach
farther. Thus for ANY speculative state the sum of the two
subsequent store counts is at least this cover. With free
preparation it is sharp on the common prefixes, by preparing
one branch on half the disjoint intervals and the other on
the rest. Similarly count lines aligned to 64 (logical array
origins) where a last write cannot be common. These are
architectural conditional certificates, not DRAM counts.
The original pin alone need not pay a single patch, since
it can be guessed. The bound is worst-case and for fair
choice. Also count changed operation and cursor entries.

Use the exact Rust lap, tape and cursor modules from #3053.
Require exact canonical parity even for load guards, counts
and instructions in a C++ reconstruction before using a new
representation. Compute all 431 blocks x1 both orders. Test
whether >75% of the 32-byte writes to a full fresh P are kept
in the **sum** lower bound, and whether the fraction differs
by >10pp for the pool and the command arrays.

Counterfactual. A BV opening is at the end of a singleton
raw letter, hence at a thin letter. It cannot split or extend
any wide sequence of the (8,8) rule. For both orders even the
L widths on every emitted F incidence agree. Intern the
dictionary and place the literals in open path order, splitting
literal runs only at openings. This preserves exact pool size
even though first uses generally change. Each new cut can add
at most one literal command without count edits. For the
actual stop rule, a run split can change chunk alignment and
whether counts lie at edges. Count and prove the overhead.
Store each path's commands, its stops and fall-through, leave
only switches late. No final decoded bytes supplied. The
dictionary already embodies the route *inside* every open
path. Measure the size, delivery and cost of this dependency.
See also the expensive direct method BG. First use the
independent canonical dense extractor to establish the exact
identity. Then pursue an origin in which an early physical
operation already discovers these consequences.

CB measured. ./writeprice.sh writes local scratch via byte-identical
lap/tape/cursor.rs to #3053. ./late.sh && python3 late.py,
see late.tsv, late.txt. 862/862 blocks bit for bit, including
every offset, alias, count, load guard and output on both
orders. On x1 fixed arenas there are 58,830,521 differing
bytes, in 1,095,710 lines. Greedy cover is 2,188,051 32-byte
stores across both continuations compared to 2,353,427 for
one full initial write, .929730. First test passed, second
missed (.972934 commands vs .889759 pool, 8.32 pp). Even
with the entire precomputation free and speculative stores
one continuation needs ≥1,094,026 later stores (on the
whole ×1 family choosing the two uniform alternatives).
Output comparison .916656. This does not justify charging
any side with specific changes on the actual run.

Unexpected. In 229 blocks the alternate **reduced** the
number of instructions. In the other four large blocks
unchanged. Never higher. Reduction 1,730 for 233 large
blocks, maximum 17 instructions per block. No optimisation
of that quantity in witness search. Need explain direction
before using it as more than a fact about the witnesses.

## CC · a whole P whose dictionary and commands precede routing

Under the two-order test, do not grant both inputs to the
constructor. Give the BV projection with *all* 96 choices
removed per large block, no signal of final placement. Use
actual unplaced dense Ψ paths first for an exact control.
Compute linear array of commands in ascending start order
and maintain no permanent identification beyond absolute
cursor stops, piece instruction and cursor ends, and which
port follows it up to an unknown switch. Keep only forward
paths. Follow the 96-bit side vector while consuming the
commands to a single loan, validating, consuming and
comparing to both actual orders. No early expanded bytes
or order map needed.

For literal string length L and count positions M let
R(L,M)=sum over the consecutive ≤32-byte chunks of the
number of nonempty runs after deleting and *splitting*
on M. This is the cost after cursor attachment. It is
ceil(L/32)+d with |d|≤|M|, because deleting the first
or last byte loses at most one segment and cutting in
the interior adds at most one. Every opened boundary
ends after a thin letter, so wide pieces are unchanged.
For k extra literal cuts the instruction increase is in
[−2|M|, k+2|M|] using M only from actually cut literals.
A safer upper bound is k+2 times the count of all counts
in those literals, including those of the other order
if its image changes. Tests at both controls.
Aim for <1.5% relative increase in total supply including
piece headers vs canonical except 96 bits, and disclose
every physical extra read the path indirection causes.
Examine true gap profiles, switch-local jumps and instruction
deltas before counts, also vary chunk size 8..64 after the
surprising CB asymmetry. Avoid inference on other inputs.

CC result · ./sail.sh && python3 sail.py. Supplied P except for
switch vector under both 431-block inputs. A single construction from
the canonical symbols plus the same openings deduced again without
real choices, no final order and no expanded content. All 1,908,665
uses of 122,643 names reproduced in both orders. Dictionary 13,756,884,
literal 25,333,247, guards 13,792 B, **unchanged**. +16,454 operations
on original (+18,184 on other) with 44,414 literal cuts. Only 204
counts in the affected literals. 9,039,310 operations. 45,167
pieces incl small blocks. 8 B per piece end (absolute operation
end, cursor end and next slot), zero per-block sentinel, 4 B
primary index and 12 B switch vector per block. 371,680 B total
metadata. 75,729,075 B incl switches and arrays + 24 B vector header
per block if retained. +0.5811% before headers. Execution requests
two end entries per piece and 44,736 decisions (a second visit to
each switch). Also +526,528 B logical 32B requests each direction.
Passed all spelling, color, mark and dictionary identities, CRC,
full bytes and ordered folds for both orders.

The asymmetry is from a very specific geometry of literal gaps,
not the edits. Original has 3,753 more gaps of length 39,
1,713 more at 40, 390 more at 38. Instruction difference at
any width w is the sum over k≥1 of Δ#{gaps>kw}. At w32
+2,227 at 32 and −487 at 64, −10 above, total +1,730
before stops and unchanged afterwards. Width 35 reduced
on every block under the alternative. Width 14 increased on
every block. Any inference from this signal must manage
dependence on the format and the chosen word size.

## CD · issue from late payload bits, measure the cost of joint selection

Watch the scope. In BV a projected observation includes the
positions and meanings of all code slots except for the bits
of unresolved windows. Construct the open program without
them. Their bit addresses are known from the preserved lengths.
For an admissible completion the codes of the first symbol
in each window must differ between its two choices, so pick
one discriminating bit by leading xor. Charge the probe
during *both* executions of the switch. In a stronger guard,
extract all four codewords together and check membership
in the two allowed bit strings, pay for this before issuing
each decision. No count, cursor, command or placed dictionary
depends on the unresolved choice. The first probe addresses
valid alternatives in the fibre only, the second proves the
whole missing substring. Both are expensive projection
oracles elsewhere. Track physical size separately.

Compare Dkeep, 96 late bits packed per block, 96 packed
bit addresses applied directly to the actual payload, and
the stronger full-window guard. Actual ×4 byte parity,
real expansion and CRC, same service.rs, 0 and 3 workers,
15 paired warm VM rounds. Include original and alternative
preflight and fold. Measure original. Require paired median
≤1.10 of Dkeep under both schedules with no discrepancy,
and classify any additional price even on a miss. Do not
price construction by adding time to the evaluator. No
claim of a physical i9 result from these arms.

CD result · MISS. ./sailpack.sh && ./sailpay.sh && python3 sailpay.py.
371,233 of 93,636,008 payload bits in 22,368 unresolved windows,
max 33 bits in a window, 11 extending beyond four whole bytes.
Only 22,368 probes needed in the restricted fibre. Reading
a packed 64-bit window from its first byte and paying both
comparisons checks *all* unsettled bits (inside the projection).
Exhaustive one-bit corruptions on every two-way alternative against
the expected result at each ending. 7 B guard per block.
Per-copy arrays 75,813,375 B bit, 76,260,735 B guard, plus
11,707,701 B original payload slices and guards. Actual control
requests, 44,736 exits and 90,334 end records. Logical totals
946,352 B and 1,975,280 B. Header storage shared by all arms,
328 B per block. The projection recognizes canonical permutations
using a full expensive decode. Do not confuse elimination of
probes for the evaluator with a cheaper projection.

Both original and alternative byte, CRC and fold checks pass
at ×4, exact same projected program. Guard/Dkeep paired medians
1.37683 [1.32820,1.42509] serial, 1.22462 [1.04541,1.28907]
at three workers. Bit 1.38055 / 1.16601. Even Side takes 1.31389
and 1.13693. Guard/Side 1.03708 / 1.00341. CPU and wait differ
in the same direction on the pool run. Surprising given the
very small symbolic price. Need distinguish *discovery of order*
from *physical address order* in the materialised program.

## CE · a controlled crossing of layout and routing

Take the **same** 45,167 ranges from CD. Form the first-use
bijection on source positions, considering both ordinary and
cursor loads, and reorder the pool by this bijection. Each
command still spans consecutive positions. It is part of a
complete appearance of a dictionary body, or a literal. The
first appearance deposits the whole body in order. Count stops
visit the removed positions too. Cross original versus moved
pool with original versus logically ordered ranges of commands,
preserving every range boundary, width and all bytes. Supply
logical order as contiguous range quadruples (4 u32 per
piece). All four use one common machine code. Keep Dkeep,
the actual CD Side and Guard, and both moved-command arms
with the ranges entirely forgotten through keep::retained.
These last six controls including the layout crossing price
a grant of final order. No cheap availability assumed.

Require every fixed command and count address in the relocated
layout to map back identically, every byte/CRC/fold, ×4.
Same VM 15 pairs. Assess paired ratios for reversing *one*
grant at a time and multiplicative interaction, bound the
residual in the actual charged run beyond perfect layout.
Primary question. Does ordering either range or checksum
source positions ahead of time buy at least 10% in serial
without changing the program? Is the larger effect robust
to the other layout? Expose the role of a placed dictionary
in the registered result. Ask next what organisational change
can retain the benefit without the same knowledge.

CE result · ./cross.sh && python3 cross.py, cross.txt, same
sail.bin. Every moved address inverted to the exact source
position, both orderings commute, both assigned pools even
match #3053 bytes. Both streams all nine checks. Headers 808
bytes/block plus 722,672 B x1 range quadruples per layout.
Much worse guest steal spikes (series maximum threaded guard
364.86 ms). Keep every pair and do not use close differences
or magnitudes on the pool for forecasting.

Serial. OP/OO .92324 and CO/OO .91540. Neither single change
from the unknown layout reaches 10%. CP/CO .86471 and CP/OP
.88947. The more important of the two depends on the other.
CP/OO .80904 [.76229,.83239] with CP*OO/(OP*CO) .93970
[.89638,1.01032]. Combined advantage including the same virtual
joins. CP/OO .87417 [.80401,.91676] threaded, 15/15 in each.
FP/Dkeep 1.00513 serial and 1.08926 threaded. In serial OO/Side
.99261 [.95238,1.02563], OO/Guard .94384 [.82186,.96077].
All addresses granted in the crossing. Neither an attribution
to memory alone nor a predicted wall gain from implementing
an order pass is warranted.

## CF · move destination coordinates instead of source bytes

An economical operation could care about the order in which
the machine reads the commands and touches the source. It has
another variable. Given per-piece *raw mass* and the marked
stops, resolve order while placing only the output addresses.
In that pass check the actual compressed window and use its
bit. Accumulate ordinary byte mass plus the count values
actually read. The physical traversal of the commands can
now be uninterrupted, dictionary still in physical first-use
order. Emit a continuous output loan at the resolved addresses.
Afterwards one normal block CRC and ordered call including
the real fold. This buys the final location by a small
binding loop. No checksum effect, expanded byte, final output
address or location of a dictionary's true first use supplied.

32-byte overlapping stores across separately placed ranges
appear to require a per-instruction check. Instead preserve
32 bytes at the *true end* of a range before beginning and
restore them once after. The unguarded stores cannot damage
lesser addresses, and their maximum excess is 31 bytes.
Zero-length count actions cause no damage and growth or
shrinkage at any count cannot send the spelling head back.
This works even if one guard covers several complete other
ranges or their positions are unresolved. Extra two 32-byte
requests per range. One initialized guard at block end.

Test real Side and Guard for original CD, displacement with
raw length per path (primary comparison) and for diagnostic
purposes the exact expanded mass from all early counts.
Keep the full contiguous caller contract and Dkeep. Require
real byte, CRC, count and all alternatives checked and
adversarial overlapping tail tests. 15 VM rounds both
schedules. Target Guard displacement ≤.90 of CD Guard and
≤1.10 Dkeep. Remember the isolated serial and threaded
arms can see different competition. Measure costs of
deriving the length on live count data separately. Need
answer also whether this price can be eliminated by
changing the organisation of ownership.

CF result · partial. Gate MISS. ./displace.sh && python3 displace.py,
see displace.txt. 772,196 synthetic ranges incl 0..33, arbitrary
orders, zero and large repeats, pre-existing guard bytes. All exact
on both actual orders. Raw mass supplied 180,668 B x1 (can be counted
during discovery, here derived anew before timing). 361,336 B of
address pairs written then read, 1,445,344 B read and written at
overlap guards. Paid arm additionally rereads 96,232 B of cursors
and 12,029 count bytes. Housing diagnostic full masses cost another
180,668 B. Mixed headers 376 B per block.

Serial paired GuardRaw/Guard .78802 [.75076,.82759], but GuardRaw/
Dkeep 1.15702 [1.11902,1.22930]. SideRaw/Dkeep 1.06286. Granting
the full masses did not reliably buy time on this trial. Host
variation now severe with hundreds of ms of guest steal in the
noisiest arms. Three-worker GuardRaw/Guard .92704 [.68097,1.31735]
paired CPU .89189, GuardRaw/Dkeep 1.30843 [.94117,2.23134].
No robust pool inference. The opportunity is a physical address
change without the full late construction shown in CB. This has
not established equivalence of the resulting costs.

## CG · verify at the first visit with no output loan at all

Take D's distinction between a decision and its byte lifetime
seriously. In BW the first occurrence of an interval immediately
emits all the bytes so that later uses can copy. Can we close
the verification obligation at that first occurrence and **only
then** ask for the loan to spell into? Avoid a second geometric
walk. This also revisits AS, where the short copies had already
been materialised even to record the history.

Read the raw orbit backwards as in BW. Let H be the number
of expanded bytes scheduled so far, counted from the *right*
in the provisional physical concatenation. Maintain any
degree <128 representative S of the global unaugmented
polynomial modulo P. The next weighted letter a repeated m
times contributes

    a (1 + q + ... + q^(m−1)) q^H         q=x^8.

On opening a wide frame remember H0 and S0. On closing it
the contribution of the whole definition is Δ=S xor S0, at
physical offset H0. At a later repetition with current H add

    Δ q^(H−H0).

No inverse shift per donor. H−H0 is already the distance
between the two copy ends. A donor may itself have used any
number of such repetitions. No scan or spelling of that word
was needed. Save Δ in the displacement handover. The checksum
clock need never be fed a replayed byte. The same operation
closes an entire open path. After order is known (the block
check cannot finish before that), the path with physical
offset H0 and final right offset T contributes Δ q^(T−H0),
allowing signed exponents. Accumulate, add the seed at the
full expanded length, multiply by x^32 and reduce once. If
there is only the primary no relocation is needed. This is
a genuine validation effect only for a correctly functioning
emitter. It cannot catch memory faults like a check on the
returned buffer. No production validation contract change.

Pay polynomial advancement by two factors for offsets
<2^20. Split H into high and low ten bits. For a single
byte multiply the two reduced 32-bit factors, giving at
most 63 bits, then by the letter (or its weighted effect).
For a full representative multiply the upper half by a
factor whose low-table exponent includes another eight
bytes. Four PCLMUL in all. Elide singleton saved registers.
Larger displacements use slower powers. Test the identities
and cancellation on synthetic expressions before the pin.

Issue chronological fresh symbols, special repeat markers,
and back references at this first visit. No late output
loan even allocated until all checks pass. Test both
physical orders for BV and primary-only on the pin. Assert
all first-visit counts, verification of both inputs from
one emission schedule, no dense order or expansion in
the verifying construction after weighted grants, CRC of
every individual path independently at replay, byte and
ordered fold identity. Measure the extra live storage,
the price of later spelling with no second walk and
asymmetry of the clocks. Consider program sizes with and
without packing. Target ≤30% of decoded volume and ≤40%
late material for every large block under a fixed-width
pointer format, including all orders. Record misses. Accept
no false extrapolation from an early check to a cheap
decoder.

CG result · verified without any early output loan, volume
gate partially missed. ./position.sh, ./unwritten.sh, python3
unwritten.py. 200,000 shifts and pairs of inverses, all 65,536
repeat/letter combinations, 173,972 copied intervals and
281,221 reorders in 18,000 synthetic programs (32,148,312 bytes
of independent CRC). Pin, three modes, all paid before
allocation in the *verifier* on maximal L runs and primary
or on the expensive BV projection. Reference bytes belong
to the external harness. Closing the block still requires
the order. Both real streams pass on the same blind definition
schedule, every opening's single switch inversion and a
changed CRC rejected. Once subsequently emitted, all 4,291,204
frame residues in **each** mode, every path, byte, CRC and
fold agree. No second geometric walk.

20,562,021 actual visits. 15,148,124 fresh one-byte
representatives (3,670 with explicit multiplicities other
than one), 5,413,897 packed u64 copies including one
empty copy. Mark=8 bits of multiplicity plus literal rank.
Copy=20 bits of absolute chronological fresh end, 20 of
source offset and 20 of length. Absolute widths and
addresses constrained to <2^20, holds on this pin. Stubs
at provisional address, length and successor slot, 12 B
each. 58,480,876 B primary only, 59,020,504 B including
96 late order bits for each open block, **28.1452%** of
decoded. Peak 60.0544% block 165. 31 large misses of 40%.
Transport excludes common vector headers. The four-vector
capacity in this reused diagnostic reaches 789,364 B.
Beware retention after a large outlier.

New CRC state up to 833,496 live bytes on blind visits with
extra handover vectors, plus factor table 33,792 and scalar
registers. Reserved extra reaches 1,379,344. The geometry
alone retains up to 8.72 MB here. Expensive reference still
takes ≈2.09 seconds x1 from entropy symbols through verification,
excluding entropy scan, audit, alternative and projection.
The checked scalar later renderer 166 ms primary-only or
152/162 ms on blind using fresh vectors. No kinetic claim.
This is the first constructive method here that can
finish validation before asking for a loan and whose
history doesn't assume a hidden existing copy of letters.

## CH · when the verification effect is the spelling

A word of length at most four has Z of degree below 32.
Normalize a positioned difference by q^(-H0) and reduce modulo
P. It is **exactly the word itself** as a big-endian integer.
In memory on little-endian x86 the byte order is precisely
chronological for the reverse construction. Length preserves
leading zeros. For delayed use, store this same 32-bit
residue at *every* closing frame. Advance at destination H
instead of H−H0. Thus one register verifies any length,
also furnishing all short spells during discovery without
looking up any past bytes. The normalizer can use another
pair of ten-bit tables. No independent short dictionary.
For a longer horizon one can lift P to P² or P⁴ over GF(2)
with constant term one and degrees 64 and 128. Position
differences still work. A final reduction to P preserves
the exact CRC. Test the economic benefit rather than
assuming more proof width is better.

First do P at four. Also charge only frames strictly wider
than the caller (BX). Store the normalized 32-bit receipt
in a word freed at closure of the existing translation.
A closed non-singleton doesn't require cut, times or
letter. Do not enlarge the main record. On the stack,
keep 128-bit start snapshots only for strict frames. Derive
a packed history for late emission. Remove zero and ≤4
copies by appending their authenticated letters directly
to the chronological fresh stream. Coalesce gaps until
the next retained pair. Compare at threshold 0..4.
First keep 64-bit late records. Then pack gap widths and
copy widths up to a small cap with the source offset in
32 bits, and pay separate spill records. Optimise a fixed
format or allow a block-level format switch if its price
is shown. Need exact reconstruction on every completion
tested in CG. Check the 30% overall and 40% every-block
volume targets. Reject if below 25% only by accounting
tricks, and test if the larger-literal version is actually
cheaper to replay.

CH refinement before code. Implement P, P² and P⁴ in one
algebra. Over GF(2), for k a power of two put

    A = sum over j=0..k−1 of x^j A_j(x)^k.

A polynomial is divisible by P^k iff every A_j is divisible
by P. Thus use k ordinary 32-bit residue channels with
disjoint interleaved bits of each byte. A displacement by
one byte multiplies each channel by x^(8/k). This avoids
implementing two more reductions. After recombination
the ordinary remainder modulo P is obtained by squaring
each channel log2(k) times in the original ring and applying
the small factors x^j. In particular no irreducibility
assumption is needed. The normalized channels are also
sufficient to recover any word of ≤4k bytes, including
a word with leading zeros. In k=1 store the receipt in
the otherwise unused cut field. In k>1 keep a separate
array on the strict definitions only with the index
occupying that field. Keep the geometry fixed. Test
all k on the pin and on synthetic words. For k>1
compare also the limit using the full recovery horizon.
Pass the same gates on each, without post hoc omissions.

CH results · PASS structural. ./lift.sh && ./proof.sh && python3
proof.py. Every short width recovered in the 90,000 synthetic cases
per channel count (1,712 / 3,497 / 8,394 within the indicated
horizons). Identity updates on all 65,536 repeat pairs included.
In the pin all three inputs to the constructor (known, projection
in both physical orders), both real output orders, all scripts
checked after symbolic validation. Every normalized register checked
against the corresponding final word including direct unpacking
where applicable. Nine 32-bit formats g=2..10, fixed across blocks.
20 bits of donor, g-bit fresh gap, (12−g)-bit length less threshold
with zero escaping to one or two full words. Each compact script
was unpacked against the original 64-bit actions. Payload includes
4 B final size, 12 B per slot, 12 B per large block for the open
choices, and all gap exceptions, excludes vector headers. See
proof.txt. Packed execution not timed by this step.

Unchanged 20,562,021 visits. Omit the equal frames leaving
1,969,838 strict definitions. At k=1 their verification belongs
in an existing cut field. The extra active registers including
path checks peak at **260 B** primary only (16 deep plus one
check), 996 B open ascending, 1,012 B descending. Additional
constants 67,584 B shared. Larger working geometry still present.
Open ascending k1, threshold 4. 2,908,406 copy actions recovered
from proof residues, 4,753,239 extra literal bytes, 2,505,491
references left. 40,506,495 B with fixed 64-bit references,
32,827,947 at g4, maximum 32.1287%. At threshold 3,
32,562,995 B, max 32.1127%. Even zero with g4 just reached
the structural goal at 39,011,736 B, max 38.70956%. At k2
threshold 8, 1,962,331 references and 33,953,273 B at g6.
At k4 threshold 16, 1,481,555 references, 38,257,396 B.
k2 / k4 cost 148,168 / 296,336 B extra active storage in the
open ascending trial. The affine gain from reducing strict
frames is independent of the algebraic lift.

Serial diagnostic from placed weighted strips, open ascending.
One timed observation per mode per block with reference controls
still allocated. K1,K2,K4 compile only 1112/1135/1213 ms x1.
Order+CRC bind 0.94/1.05/1.32 ms. Only the bind moved from
CG's tens of ms due to normalized positions and factor tables.
Later scalar uncompressed execution with fresh buffer
79.81 / 75.72 / 63.04 ms x1. Interleaving all thresholds
0..4 in the 5-arm audit version changes these times. No
matched scheduling evidence yet.

## CI · a short word is already in the literal stream

There is a cheaper answer to CH's lift if the placement
has the following property. For every repetition of length
≤H use literals. At closure of any interval of length ≤H
**all** its content is at the very end of the current
chronological literal stream. Each constituent action is
entirely contained. It cannot be a retained reference of
length >H. This inductive claim works for any threshold
in expanded bytes, holds at the instant of first encounter,
and only needs that the weighted symbols be expanded in
the actual seed. It does not require a labelled prefix for
every frame, any knowledge of future uses, or the decision
to use all short spellings in advance of the first use.
It *does* require this specific policy for each already
issued action. Zero multiplicities are allowed. It would
fail at an arbitrary non-nested cut inside a retained copy.

Further, suppose one register is 64 bits. Through 8 bytes
it carries the exact word taken at that moment from the
literal stream, also its unaugmented verification effect.
For every longer word use I's idea (1816-independent-
representative) of a free address field, but **obtain the
address in the terminal reduction that already has to be
paid**. No separately compiled register.

Let D be any 64-bit dividend at the end of the positioned
normalizer in CH. Write m for 32 bits of arbitrary desired
copy command. Seek Y congruent to D with high half m.
In the Barrett quotient use

    Q = floor( (D xor (m << 32)) / P )
    Y = D xor Q P.

The high half of D alone determines the quotient and
high(Y)=m. This costs *exactly* the same two final
carryless multiplications as the ordinary remainder.
The low-level change is an XOR into the dividend high
half, a high placement and retaining the full result.
This works with a reducible generator too. In particular
the next use needs only the same single CLMUL by a
power product of degree ≤62 whether the operand spells
its own eight bytes or embeds the address to use.

Proposed word. If length ≤8 take the entire spelling
without a normalize. Otherwise at closure put the donor
end and (length−8) in high ticket bits. Leave a zero
gap and use length zero as an escape for larger spans.
On later request use the unchanged 64-bit register for
the check. Inline from the same register or output its
high bits with gap inserted or an escape. A single visit
prepares each actual 32-bit packed instruction and
performs its verification. The final literal contents
include genuine expansion from count and label during
discovery. No occurrence of any retained long copy is
materialised to discover another description. Delivery
will have to spell them. Strict activation at all widths.

Compare actual charged creation from prepared weighted
strips with CH/4 and CH/8 under identical exposure. First
check the Barrett identity on random dividends including
arbitrary high halves, all 0 and all 1, and on fixed
positions. Check all prior pin invariants, with no early
output and normal control. Require exact identity with
CH/8 after the real multiplicities have been deployed
and the fresh positions advanced, including ordered and
alternative CRC checks and the 32-bit packed stream at
g6. Seek an actual late program below 17% of decoded,
every large at most 35%, with no more new auxiliary live
state than CH/4. Expose an obstruction or follow through
to physically reviewable delivery measurements. Do not
attribute a speed change to the algebra in isolation.

CI result · structural PASS, no robust speed finding. ./badge.sh,
./joined.sh, python3 joined.py. One million independent long
divisions and positioned controls. GCC 14 at the given flags
emits 2 carryless multiplies for either last operation, one more
XOR for the chosen field, 9 for each full normalization.
No assertion about instruction scheduling on the i9.

On all three placements 1,405,979 of 1,969,838 strict definitions
obtain their actual eight-byte-or-shorter word directly from
the seed at closure. 563,859 longer words require a normalizer.
Identical 64-bit object used for verification of every copy
and for supplying its literal content or high-half instruction.
Check all against CH/8, including after deploying the first
multiplicities and adjusting the chronological seed ends.
True CRCs and both byte orders on both orientations with the
same placements. Late packed interpreter exercised for real.
Separate address control generates identical bytes.

Primary 33,380,967 B including its guard and stubs. Open ascending
33,941,355 B (16.18566%), maximum 32.1355%. 23,073,335 B
seed incl 3,448 guard, 1,962,331 length>8 references in
2,580,374 u32 words, 186,630,309 B only promised until delivery.
New live registers max 996 B ascending excluding shared table
and ordinary geometry. Retained decision capacity 553,840 B
in this diagnostic. Extra array headers excluded from the
transport. Actual block checksum binding x1 ~0.90 ms on this
VM from these ready registers. Earlier geometry walk through
weighted strips ~1.06 seconds open. Comparison with a separate
address field, median paired build ratios .98735 / .99853 /
1.00999 by mode (rotated per block). The address can share
an operand. The time to obtain that operand is the live issue.
All construction from earlier payload obligations remains to pay.

## CJ · the byte length itself can schedule the machine

An additional consequence of CI. Use H to measure from the
right, in the chronology of first discovery. For retained
copy j its donor interval I_j was written at a frame opening
through closure. Both are **boundaries between actions**.
If any prior positive-length copy i writes even one position
of I_j, it writes a subset of I_j. There is no partial
intersection. In particular n_i ≤ n_j. This condition
distinguishes the present construction from arbitrary
nonoverlapping earlier copies. In general the intersection
can be a single byte of a much longer writing action.

Deposit all fresh bytes at their true positions first.
Append each retained copy at discovery to any one bucket
chosen by a nondecreasing function of its length. Replay
buckets in increasing order with **no further sorting**
and preserve issue order within a bucket. Every read is
ready by the containment lemma and disjoint writes. Exact
for arbitrary stationary thresholds, including zero-weight
relocation and unknown order between paths. A dyadic bucket
[w,2w) permits two w-byte loads and stores at opposite
ends, within the bounds of the action. No overlap between
donor and target even when two writes overlap each other.
The true order between *adjacent* lengths inside a bucket
does not matter provided dependencies keep their original
chronology. If there are effectively no costly dependencies,
even shorter clocks might be chosen.

First interrogate CI's already issued script. Parse the
real packed data and measure actual dependencies. Verify
containment mechanically against every interval by both
endpoints and by a complete direct ownership array.
Reconstruct all output bytes by lending a ready output
and executing length groups. No independent commands for
interior spelling. Count unavoidable requested bytes for
various physical profiles. One u32 per 32-byte fresh
write (destination and consumed length, next seed position
implicit), guard 32 bytes. Stable grouping on power of
two lengths. Charge u64 per retained copy including both
addresses and the true length, plus actual group headers.
Compare a further partition by fixed 32-byte increments,
overpaint or exact head+tail. Seek ≤25% of output in
late control and source before common headers, ≤1.65×
logical bytes each requested direction, at most seven
groups including a variable long group. Use the actual
width and stores of each option. Check a counterexample
outside the domain, small valid heterogeneous cases and
all primary pin schedules.

If feasible, evaluate against the exact Dkeep and the
same CI chronological control (all four copies in
memory). The real weighted expansion of fresh symbols,
the true marks and the first-visit checks have already
been charged at creation in CI. Distinguish this
service boundary. Require a matched replay including
block CRC from actual output, combined CRC and ordered
consumption. Also give late-only diagnostics without
the additional CRC for scripts with verified producer.
Compare gap schedules and body width. Price the actual
conversion as currently organised. Aim ≤1.0 paired median
of Dkeep with output recheck and ≤.9 in the separately
sealed case, one and three workers, 15 warm pairs.
If the joint price loses, investigate whether late
scattering, workload amplification or ordering constraint
behaves as predicted before leaving it.

CJ structural result · PASS. ./grades.sh && python3 grades.py.
All 15 stable schedules shifted exactly, 2,507,784 dependencies,
149,810,023 requested copy bytes previously made by a copy, 22
equal-length dependencies, maximum height 11. A 57-byte ordinary
nonoverlap history where a copy takes only nine bytes from the
preceding 24-byte copy gives the expected failure under sorting.
1,015 equal-length cases and all group controls tested. On the
pin width 32 fresh plus seven dyadic groups takes **46,264,235 B**
and issues 304,950,972 B in each direction (1.454224x). Of the
1,962,331 retained references 58,484 are variable (≥512 B);
751,840 dependency pairs remain inside a bucket. 16-byte fresh
also passes with 48,525,511 B and 1.354904x. For comparison
a hybrid with groups at 8,16,32,64,96,128,160 (final variable)
takes the same command bytes but 1.264209x and 1.164889x at
32 and 16. Here the power-of-two choice changes the internal
work without changing the number of operations. Includes 32
guard bytes per reversed seed and four bytes per group end.
One final 32-byte low guard at the output loan, saved/restored
once per block, to be accounted for in replay. No obligation
removed from the chronology control except orientation of
literal storage, also priced at conversion.

CJ timing choices. Primary dyadic seven groups (32 and 16)
and hybrid seven groups at 32. Additional 16 hybrid, four
groups (8,16,32,64), single chronological bucket with
separate 32-bit fresh placement list, and unmodified CI
u32-literal-gap chronology. Controls Dkeep, full fold,
and diagnostics without a second CRC for chronological
and dyadic/hybrid 32 (preflight always rechecks). Keep all
rows including any scheduling spikes, charge the difference
between padded and retained header prices. Record paired
CPU ticks as well as time on the VM.

CJ timing result · MISS matched, PASS only for a sealed
delivery interval. ./gradespay.sh && python3 gradespay.py,
retained storage and controlled guard. D32 fixed dyadic x1
1.454× bytes issued. H32 at 1.264× has fewer excess
bytes per output byte and 327,690 variable copies
versus 58,484. Both supply 46,264,235 B, common allocation
416 B per block across all timed controls. All timings
here are VM x4 measurements with counters
in gradespay.tsv. Also charge a 32-byte low loan guard
read/write per block for every fresh-placement schedule.

H32/Dkeep 1.03752 [.97454,1.11933] serial, 1.08885
[1.00721,1.21903] pooled with actual recheck. H32/Chron
.53360 [.51605,.56429], .73512 [.66121,.87422].
SealedH32/Dkeep .69119 [.67481,.77467] and .88800
[.80889,.97157]. SealedH32/SealedChron .43572
[.40786,.51394], .76680 [.66988,.87618]. D32/Dkeep
1.12270 / 1.28787 with recheck. SealedD32/Dkeep .77561
and .94561. Thus no win at the same CRC boundary. The
sealed cases rely on CI and move all fresh expansion,
order construction and verification out of the late
interval. They save no such work in a complete decoder.
The effective price of keeping the check on the early
side has to be measured with an actual implementation.
CPU and wall results are confounded by large steal spikes.
Replay with no extra issue pass is a next question.

Actual x1 compiler for H32 between CG-style CI output and
these arrays took 9.27 ms load and reverse, 28.84 ms parse
into span vectors, 9.07 ms fresh program and 21.50 ms group
formation. This is separate from building from runs. The
length lemma allows direct issue at first traversal.

CK · Make the execution order at the origin (before comparison).
A first-use frame closes with its exact size and right coordinate,
before its first reuse. It already knows the placement in the
provisional tape given the BS size. On the first walk issue all
retained requests into CJ's hybrid groups. Three possible loans.
S defer the loan and emit a backward-growing seed with 32-byte
gap placements, all groups generated online. G touch the actual
loan for every fresh byte, defer the grouped copies until after
verification. W reserve the loan and also write copies immediately,
using their verification operand as address, so **no** program
exists at all. The W arm does not even consult the length groups.
Cost the writes already done if the check rejects. A bad loan
cannot be offered to the caller. The provisional open layout
will still have to be consumed in segment order.

One marked and both provisional modes. Require exact same
segments, verification before deferred writes, rejection of
corrupt checks, both alternative consumers and all bytes.
Require identical CJ requests, gap placements and payload in
the marked S arm. Preserve current CI as the chronological
control. Primary outputs are measured useful/reserved bytes
including the loan, early write requests and deferred work,
wall of init plus construction plus check plus delivery from
prepared weights, interleaved serial x1 VM descriptive only.
Separately check every occurrence by exact comparison and
CRC on output at the audit boundary. No i9 claim. Explore
whether the direct method dominates CI end to end, and how
much late work one can remove at what *measured* joint cost.

CK result · all three controls pass, no robust joint wall gain.
Run ./arising.sh && python3 arising.py. A premature secondary
reader was separately tried while the file was still being
written and rejected the partial record. Completed reader
e9bcf45a… passed. All 23,069,887 seed bytes, 1,867,029
gap commands and 1,962,331 requests equal CJ in Rust.
W writes 229,390,279 bytes including 19,690,083 deliberate
extra stores from 8-byte short inlining. G deposits 42,759,970
including the same overpaint, then holds 15,712,440 B and an
early loan. The 32-byte low pad and eight-byte high tail are
private, and the high read shifts out. A fresh donor can never
contain a hole by the short-containment lemma. A mixed partial
donor would invalidate the construction. Additional explicit
loan resize in this schedule 170,085,038 B across the primary
episodes and zero in the open modes immediately reusing their
sizes. All early requests including resize are wasted on
check failure. These are logical requests, not DRAM totals.

Largest occupied scratch (script with per-worker vector
capacity plus loan capacity, primary) 1,453,840 C, 1,545,732
S, 1,197,572 G, 902,660 W. Add up to 5,984,188 actual hot
strip bytes including page and active verification charges
but excluding allocator slack, weights, ownership, parser
and harness. W has 0 primary script bytes; an open W still
has 542,424 logical bytes x1 of nontrivial paths and switches.
The latter price omits the trivial port in each small case.
C 33,375,795 B primary is the 8-byte guard convention,
plus 24 B/block for the 32-byte reversed CJ version.

Instrumented VM serial paired block medians S,G,W to C
from prepared weights through delivery (independent order
consumer and audits separate), primary 1.02778 1.01556
1.02447, open ascending 1.02933 .99611 1.01571, descending
1.02933 .98133 .99793. No reason to infer a robust gain.
Prior CK inference of an execution policy from a recursion
invariant survives. The compiler as an independent phase
is dispensable; its decisions, storage and placement are
only moved or reformulated. 1.06–1.18 seconds of first walk
per copy after preparing weighted strips dominates questions
about the late schedule here.

CL · Is the serial origin intrinsically dear on a given cache?
Preregister a conditional obstruction and relaxation. Compare the
actual primary page→strip route family (CI/CK unbound) to BY's
already-bound Cached. No prices for spelling, check, consumer,
binding, construction, scan or receipt. Distinct line spaces
across concurrent jobs, 64-byte aligned arrays, at most k serial
chains active, one per job. Demand only, no value prediction,
future prefetch, advance binding, speculation across the route
or interleaving that refreshes arbitrary lines. Explicit known
free refreshes in the trace, arbitrary initial placement at
each job's start. A line may bypass every cache. One fully
serialized opening per charged address, no cycles for using
its value. Question whether such a class can meet 83.88, 44.1778
and 30 ms at all. Count every possible escape from the model.

Optimise private misses offline in inclusive relaxed unions at
512 and 4096 lines per active chain. Check variant 576/4672
giving extra buffers and noninclusive union. For shared space
do **not** divide capacity by workers in the main screen.
Build intervals between the previous possible observation of
a line and this demand, including first uses from job start.
Each short-of-DRAM response needs residence between those
events. Its occupancy in line cycles is at least the serial
work separating the events. Grant flexible unequal allocations,
charge either the extra latency or that minimum occupancy with
a common shadow price. Bound the resulting wall for all such
schedules. Include union variant with 20 MiB plus private
spaces and a no-shared-cap limit. Compare a segregated cache
as a separate restriction only. Audit exact integer quantities
by tiny exhaustive search. Assumed latency tiers, never a
hardware lower bound. 4,12,36 cycles and above for a sensitivity
screen, 4/10/24 as a favorable case. Use 4.905 GHz, 5.3 GHz
sensitivity; k=5,7,9,10,18,20. 81 ns chase and failed PMU
qualification must not be used as mandatory hit prices.

CL result · the route misses are substantial; this test cannot
exclude 83.88 ms at five chains. ./trace.sh, ./intervals.sh
and python3 intervals.py. Both layouts reproduce all primary
outputs and 20,562,021 actions. Grant all failed boundary tests,
zero-displacement revisits, intermediate scans, crossing lines,
metadata, updates and the root. Charge one first line for each
admitted decision and one directory dependency on page routes
or uncached point queries. Optional accesses may refresh lines
for free at their precise trace positions. Perfect removes
the point queries too. This is a specified serial primitive
model with aligned distinct arrays. Every removed restriction
requires reconsidering the conclusion.

×1 serial events and optimal private misses (512,4096 lines)
Page 39,703,746 / 16,396,845 / 5,159,575
Cached 25,161,922 / 11,457,653 / 2,575,469
Perfect 19,851,873 / 9,381,128 / 1,734,910.
72,289 tiny optimal prefix profiles by exhaustive resident
subsets. 271,303 independent checks of lifetime bounds.
At 4/12/36 and 4905 MHz, T≥67.494,41.447,31.983 ms
×4, k=5. At k=10 the bounds halve. At 4/10/24, 5300 MHz
even Page at 5 requires only a conditional lower 49.725.
Across every test a shared occupancy price of zero wins
the stated relaxation, though fixed partitions do incur
additional misses at very high concurrency. Short reuses
and free reobservations matter. No shared contention claim.

CM · Inverse cut budget (before experiment).
Move to a class where every retained position costs one
serialized, aligned, 4-byte dense packed successor. Independent
preloaded cache contents per job, all other costs free.
Real forward and backward marked order at the pin, 431 blocks.
Grant perfect suppression of arbitrary positions at no obligation
to rejoin; first let even a suppressed demand refresh its line.
Exact break-even numbers of suppressed positions under the
private models above (unlimited LLC). Use nested offline
optima, not uniform averages. Then disallow refresh from
suppressed events. Test the conjectured equivalence between
the Lagrangian relaxation and a unit-capacity recurrent
cache interval network. Prove every bound and check tiny
cases. Include a fixed 20 MiB/k partition as a secondary
observation only if needed. Seek a specific condition for
inaccessibility, plus a useful escape, rather than a claim
about unconstrained decompression or a nominal machine.

CM first result. ./densecut.sh and python3 densecut.py.
Four nested miss streams checked on forward, reversed, and
reverse shifted to the primary on all 431 blocks. Exact
direction invariance in this class, change at most 1 per
block on a rotated terminal, actual 65 and 104 x1 at 512
and 4096. Worst challenge is favorable 576/4672 at 20 full
chains and 5.3 GHz, single 4-byte dependent edge per raw
position, unlimited LLC. 107.044 ms conditional bound before
any other work. 12.1963% oracle skips required at 83.88.
Main case 4/12/36 4905 MHz 10 chains takes at least 331.667
ms and requires 40.2479% skip; even granting free refresh
at every skip. Proof and limitations in residency.md.
The no-refresh dual follows in a second part.

CN · Can the promise occupy its own future output?
D asked about storage ownership before an address is known.
Every delayed operation in CK G owns ≥9 as-yet unwritten
bytes in the chosen destination. At creation write a 64-bit
command there, including its displacement to the next hole.
Patch only the preceding node of its own length group. Start
each group with one retained end. Use right-relative coordinates,
so the eventual length is not needed. Chronological fresh
overpainting never reaches an earlier command. Stable length
order sees every source entirely produced and overwrites only
its own command. No cost for allocating a second script or a
separate dictionary. How expensive is the dependence? Test
grouped chains vs single, CK G vs immediate and preferably
a method for multiple independent chains with no speculative
route. Cross-check payload, explicitly reserve storage and
account touches, integrated time, both orders, adversarial
tests. No claim that reserving storage or checking completion
has disappeared. Revisit this after the no-refresh CM screen.

CM2 · no hidden refresh, first screen registered.
At one private tier C, charge d for a miss and 1 for suppression.
Miss-led runs have to retain an actual first occurrence.
Relax the occupancy constraints at each boundary by integral
tolls. Theory predicts a capped-token recurrence, sharp by a
single-tier min-cost flow dual. First try deterministic equal
spacings, d=1..8 at both capacities, several geometric steps,
unit tolls only. Check d=1 never exceeds the previously measured
optimum. Exhaust all short inputs including subsequences. Add a
feasible no-refresh upper witness from deleting complete episodes
of full optimal nested hit histories. Do not assume simultaneous
sharpness of independent lower curves. Compute bounds for every
CM target. If informative, investigate a tighter adaptive price
or a joint-tier programme. The cap-free and the fixed private
model are mathematical devices. No hardware price.

CM2 first result · PASS. See residency.md last section and
toll_limits.tsv. Periodic tolls already raise ten-chain 4/12/36
at 83.88 from 40.24785% to 46.61372%, whole episodes give a
52.49021% upper. 5 chains 62.24651…70.33717. More favorable
20-chain case exact by isolated episodes. These are minima to
fit total serialized work with no cost for the erased answers.
The single-tier optimum theorem was checked against every
subsequence in the tiny tests. No optimality claim for the
tested pin tolls or combining separate tiers.

CM3 · Price the two simultaneous obligations (before measured
screen). For penalty per erasure at least the second response
latency, an erased event will never hold the line afterwards
in any optimal priced history. Both last-post-observation hold
state costs collapse. Can a joint recurrence give a sharp
certificate, and can the choices implicit in the certificate
also construct a feasible suppression schedule? Primary 4/12/36
unlimited L3, prices 12,13,14,15,16,17,18,20. Divide time into
256-observation bins. Toll integer units of 1/1024 cycle at
the starts. Try projected updates and retain the best bound.
Charge actual misses on the surviving subsequence independently.
If the upper and lower approach within 2 percentage points at
83.88 ms k=10 this may be a useful diagnostic for comparing
new layouts. This is a search for rigorous bounds, no inference
from wall or repeated testing.

CM3 result. ./together.sh && python3 together.py. PASS
predeclared proximity at ten chains. Per-candidate lower and
upper gaps .117–.268 cycles/position. λ=16 yields ≥401,100,783
deletions and the choice list obtains service 4,114,239,280
cycles (71,720 below its total budget) on retained addresses
after 410,559,120 deletions. Interval 47.81691…48.94448%.
These are work bounds in the CM3 model. The selected subsequence
is allowed to cross a hole of any length for free. Additional
checks included unrestricted temporal prices in short cases,
all subsequences compared with a full recurrence, and the
12-block pilot recompiled after exposing arbitrary bin size.
The initial header used literal 256. No parameter or arithmetic
change on the pin.

CM4 · independently recover all 1,724 choices of the primary
ten-chain target and the dual calculation at λ=16, using a
second cache optimizer and separate dual. Count maximal
erased runs, on the marked linear path, lengths and adjacent
pairs. A high price in separate pieces would make the witness
a poor guide for a constructible schedule. It will motivate
a constraint on how many runs a decoder can actually erase.

CM4 result. Independent value and witness replay agree for
all 1,724 jobs. ./corridor.sh && python3 corridor.py. See
residency.md. 55,890,864 erased segments; 26,118,992 of
length one. A specific witness does not give a necessity.

CM5 · Does approaching the oracle require fragmentation?
New theorem proposed before experiment. Fix CM3 rents
at λ=16. Cost on any retained subset of a line is a monotone
submodular coverage of intervals in occurrence order. A
modular lower bound using the principal sequence can be
sharp for every uniform price of a skip at once. Construct
these weights by per-line DP and convex hull for m≤16.
Check the coverage and every inequality on small cases
and independently minimum violation on the pin. Then use
path order and only these weights to lower bound the
number of erased runs. Main test s ≤ floor(n/2), W within
the 83.88 k=10 model, same 4/12/36 and unlimited L3.
Count linear runs separately by block. Also 48,49,52,55,
60,70,100%. Include an explicit cost per run as a separate
model. If practical recover witnesses. An obstruction
inside a priced family is useful even if a different
decision variable escapes it. No physical inference.

CM5 results. ./pricing.sh, ./islands_bound.sh and python3
islands_bound.py. At 48/49/50% suppression caps minimum
separate gaps 17,872,709 / 1,308,009 / 559,603. The last
is a weak certificate relative to the 55.89M in CM4.
512 extra serial cycles per rejoin would require 52.1348%
skips; 16 cycles 48.85456%. Exploration should ask whether
the sharp drop in the certified number of gaps indicates
a viable route. Per-line minimum violation nonnegative
on the entire pin including rational prices. 9,408,906
explicit small-subset coverage tests. The price tape is a
consequence of a fully supplied computation, not decoder input.

CM6 screen · Take 12..18 cycles per skip with an additional
gap cost of 0,1,4,16,64,256,512 and 1024. Construct the
paths optimizing those principal prices, plus earlier CM3,
full and empty options. Rerun the actual joint private miss
minimum in the CM model on each resulting retained trace.
Mix whole choices by block to minimise number of linear gaps
at s caps 48%,49%,50%,52%,55%,60%,70%,100% and the primary
ten-chain work budget. Include any failed targets and verify
integer witnesses exactly. Use also work + γg at selected γ.
Results give feasible patterns, not minimum counts in general.

CM6 result · ./pathpick.sh and python3 pathpick.py. All 56
priced path optimum sums matched the independent vector
sweep. Private optima recalculated on the kept positions.
No 48% witness in the pool. 49% 52,924,362 erasure runs.
50% 21,094,052. 52% 2,045,916. 55% 645,779. 60% 226,100.
With 100% cap, omitting entire blocks is cheap and this is
an uninteresting solution (660 runs). 16 cycles per rejoin
has a witness at 51.77661% and 8,043,367 runs. All figures
concern granted omissions. Earlier minima bound some of
these witnesses loosely. Summary and all whole choices in
pathpick.txt and pathpick_choices.tsv.

CM7 · If every pointer is magical, how far must it reach?
Grant arbitrary holes, but force an address at least every
w raw positions on the marked linear order, w=1..8,12,16,32.
No restriction on which positions (including first),
each answer names all suppressed positions at no cost,
free re-entry. Precommit two questions. First, can the
universal position prices from the ten-chain optimisation
rule out a particular maximum w? Secondly does the
price-minimising position set meet the service budget under
actual offline misses? Evaluate also strict phases starting
at the primary (every w positions) and best separate phase
per block as references. Charge one dense address per retained
position, unchanging dense 4-byte line layout with arbitrary
content. Same private capacities, unlimited L3 and zero price
for acquiring anything, successful operation or output.
A phased requirement and permutation stride with gcd(w,n)>1
need closing controls explicitly outside this test. No claim
of pointer construction. Relate any threshold to the amount
of spelling available in a charged record.

CM7 result · ./radius.sh and python3 radius.py. A variable
jump of maximum four gives a legitimate work witness at
78.8054 ms (k=10 total service converted to wall by perfect
balance), beating 89.9727 best fixed phase per block and
90.0222 phase0. Its 53,255,691 demands x1 exceed the fixed
52,426,724, yet cost 18.146 vs 21.056 cycles each. At w=3
the bound is 60.0537 and the witness 106.109. At two the
same bound rules out the goal at 105.1768. The special
case w=1 has exact optimum from CM. This says nothing about
a cheap producer or output. Try to resolve w=3 before using
or rejecting it as a target.

CM8 · Can all interval rent certificates possibly answer w=3?
Grant arbitrary nonnegative private tolls, even independently
priced covering constraints for every full 3-window. This
class may have an exact finite barrier. Assign every query
and every ideal cache interval 1/w of the full trace,
allowing w times the ordinary private capacities on that
trace. Test whether this valid fractional relaxation already
fits the target at w=2,3,4 and at the other presets. If
so, need a rounding obstruction or a construction using
the corresponding uniform phase. Audit a one-sided bound
from the direction of the Lagrangian before optimizing it.

CM8 decisive obstruction to the *method*. ./capacity.sh and
python3 capacity.py. At w=3 the full trace with 1536 and
12288 line caches costs 2,836,594,356 cycles x1. Divide by
three, multiply by four, k10 at 4905 MHz gives 77.10756 ms.
Price cells and full demands can each be taken at weight
1/3. Every full consecutive 3-window has fractional coverage
one. This bounds from above even nonnegative tolls plus
arbitrary separate window multipliers, and all modular
supports derived at fixed tolls (each of the three phases is
feasible, so use their mean as a comparison). At w=2 the
same ceiling is 134.84865. A stronger obstruction at w=3
needs more than independent prices and fractional constraints.
The first generated capacity.sh omitted a quote. Corrected
before producing data.

CM9 · Does synchronizing the phase across repeated substrings
recover enough of this fractional allowance? Scan a marked
rotation in reverse. Force primary and every chosen reset as
an anchor. At all other positions include each w-th predecessor
of the most recent anchor. Each monochromatic F interval can
then share the same phase through nearby copies. Compare fixed
and content-based phases w=3, plus 2 and 4 as checks. Resets
from an F letter, an LF letter change, a local strict inequality,
rare k-prefix hash thresholds, and a local minimum of the
actual rank. F and hash only use bounded forward context.
A single primary cuts every full lap. Price the exact
private service on dense current-rank and compact selected-
rank addresses. Give away the formation and ability to spell
everything beyond those steps. Dense is the main test.
Compact rewrites all links, changes the conditional problem,
and its success will motivate paying for the ordered rank
translation separately. Do not confuse these cases. Identify
whether any legal w=3 witness fits on either layout. Explore
stronger rounding tests if necessary.

CM9 results · ./phase.sh and python3 phase.py. Controls use
the right endpoint as phase origin, plus the primary. This
differs from CM7 left phase on lengths not divisible by w.
First check that compared them literally caught this. Counts
must still agree. Left fixed w3 119.1334; right fixed 119.1320.
Compact fixed 88.8551. At all x<n/64 force an observation,
then take every third predecessor backward. Dense 85.4981,
compact 79.7414. Density .339175 with 5,296,229 maximal
selected rank segments x1 instead of 46,341,775 and
6,329,000 active 64B lines instead of 13,025,214.
Best w3 compact F=P 78.6120, dense 87.3734. No w3 dense
witness fits yet. At w4 low32 58.4653 dense, 54.4406
compact. All conditional. Access to the actual ranks and
positions in this census is expensive.

CM10 · Synchronise near divergence. Test (1) changes to
the low-rank window, full anchors vs only shortening 3
to 2; (2) reset a rank class where Ψ expansion or a single
translated discontinuity separates close ranks; (3) short
natural content resets and minima. Use a deterministic
pilot, one in 10 large blocks by ordinal, for broad choices.
Then test top fixed rules on all blocks, including guards
for primary and fully marked small jobs. Keep complete grid
and sensitivities. No timing or sample inference, an exact
upper witness is the question. If unsuccessful try actual
cost-aware dynamic repairs. Analyze the representation
of the resulting pointers after this structural question.

CM10 pilot 24 × 390 rules on the complete selected jobs.
Best low40a, 4.93382 cycles/raw. low44a 4.94482. The full
set is registered by taking first eight, first two per
family and first four of the shorten-to-2 per signal type b,
plus low64a and low32a. See align.choice. Earlier partial
head was printed to a closed pipe. The pilot and its
file-based reducer completed. The unaligned discontinuity
test treats descending Ψ at a bucket edge as a break.

CM11 · Dual of the dual. Use a current route to give an
additive UPPER cost to each possible query. At each cache
tier split the current accesses to a line into hit episodes.
Charge 1 as a constant for any miss-led episode containing
a later hit. Grant free access anywhere inside the occupied
interval, and from job start for a preloaded hit. Charge
1 per query elsewhere, including the isolated misses.
A new route can delay the first miss of an episode until
the first new query in it, or drop the miss if unused,
and use bypass elsewhere. This is feasible. Bounds at
different tiers need not use the same schedule because
the new trace's optima are always nested. Add the base
price of 4 to every candidate and combine with 8 and 24.
This is tight on the generating set. Minimise this upper
charge by the CM7 shortest path with maximum advance three.
Inductively the actual service cannot increase. Inspect
five passes from low40a, low64a, low16b, and regular
right phase. Require explicit equality at the incumbent,
predicted improvement, true replay, and all coverage.
Ties use the earlier predecessor. Aim for a dense w3
service witness below 83.88 at k10. Like CM before it
has no producer and cannot by itself be a decoder floor.

CM10 full result · see align_full.txt. Low40a at n/40
84.88935, low44a 85.01497, low16b 85.10035. Per-job
oracle picking among all 20 rules 84.62436. The aligned
line-divergence signals and unaligned Ψ breaks were poor.
CM11 joint upper result. ./incumbent.sh and python3
incumbent.py. 196,324 tiny all-subset upper checks. Low40
84.88935 to 83.96385 after the first, 83.90716 after five.
Mixed initial rule at each job **83.84510**, so there
exists a dense radius-three *total-work* witness. Other
costs and wall not claimed. The test harness allocates
room for at least seven mock line names on short cases;
original real line count does not change.

CM12 · Can a single initial rule satisfy the work budget?
Use the reversal theorem for the UPPER schedules. Make an
independent choice of orientation for L1 and L2 and alternate
shortest-path corrections. Main cycle both forward, both
backward, smaller forward, larger forward, repeat three times
or until fixed for all four. Compare to paired alternative
both forward then both backward. Require the primary query.
Full spelling will require servicing a terminal as well.
Separate admissions, select one consistent rule, and test
how well nonpreemptive assignment to ten equal workers
can approach the full work bound. No legal producer yet.
Always compare full marked outputs.

CM13 · Can one real 64-byte response actually answer it?
Deliver real 20-bit next addresses and the necessary 1–3
raw letters in the **same line** as the current 4-byte rank.
One 64 B line per 16 original ranks. Freely recode the slot
number if necessary, never the line. Unused slots and the
prefix shared by neighboring rotations are both available.
No extra dependent fetch of a spelling dictionary in the
target representation. First measure actual line occupancies,
distinct spellings and pressure. Try keeping each 32-bit
pointer independently readable. Track payload bits and every
exception. Require exact expansion, CRC, consumed output
and explicit accounting of the as yet supplied origin.
Do not presume a dense record can carry an arbitrary
spell, or a free physical latency for the other words.

CM12 result · single starting rule and mandatory primary
pass in this cost model. ./reflect.sh && python3 reflect.py.
CM11 fwd correction only with primary 83.964302. Reverse
upper too 83.734293. Four orientation cycle after twelve
passes 83.681412. k10 FIFO ideal dispatch 84.015646 ms,
instant ordered take peak 28 jobs. Longest-first alone
84.14591, longest-first grouped in windows of 320 83.81943.
The budget advantage must survive all other obligations
including credit restrictions to have physical value.
No i9 wall claim. Source for CM13 is the four-way rule,
sha256 in reflect.log.

CM13 initial pressure · ./pressure.sh && python3 pressure.py.
6,710,412 active 64 B lines x1. 5,932,756 share one full
triple of unexpanded cyclic letters across the selected ranks.
6,598,938 share two initial letters. 2,730,067 lines need
all 16 slots. Even an optimistic six-bit coding scheme tried
as a diagnostic only overflows 672 lines; delta lengths
drop to 78. This heuristic isn't the actual encoding.
The pilot followed compile corrections for an ambiguous type
and the unsigned argument to std::bit_width.

CM13b · Exact four modes. 20-bit pointer, 2-bit length minus
one in a single readable 32-bit word per selected rank.
Recode low four address bits only, monotonically within line.
The other 10 bits can be used by other slots on the same
line. Mode in first word top two. M: common triple; D: full
triple base and 8-bit differences; E: at most 10 pointers
and the first letter each, two residual bytes behind each
of those via ten remaining pairs; P: at most five distinct
triples per line and a shared rise bitmap. E also works
on a full 16 when each advance is one. Repair lines fitting
none by activating the very next step of any longer action
in that line. Primary fixed and all existing positions
remain. Iterate to closure. No need for fallback since every
repair strictly enlarges the selection and a full lap uses
one-step actions only. Recompute the absolute addresses in
their final within-line order. A producer from L, primary
and selected *ranks* is required. Chronological selected
bits from CM12 must be converted on the oracle side and
excluded from that input. Actual materialiser receives
only table, block length, start, normal checks and output.
Pay the second lookups *inside* the line conceptually.
Measure receiver membership and route misses separately
from a VM combined implementation. Include consumption,
no inference from apparent room in the latency budget.

CM13b · exact empirical destination. ./room.sh then python3
room.py. CRC checked from bytes, corrupted expected values
denied, independent positioned reference and exact consumption,
fold 2207528678264994632 ×4. 28,267 extra positions and at
most four sweeps. 71,751,214 actions, 68,274,767 emit three.
6,713,291 active lines, 429,650,624 B x1. Full provision
838,836,792 B x1 with length and start but no framing checks
or headers; physical file adds index and CRC, 8 B per block.
1,718,602,496 B active x4. 26,213,421 B x1 rank mask granted
on top of L. Actual work metric 4,107,137,888 ×4 / 49,050,000
=83.73370 ms, FIFO 84.06825, span320 83.87187. Even one
extra dependent cycle per step gives 89.58497. Instrumented
×1 VM scalar 6.212 s producer from dense L plus granted mask,
1.690 s generation including expansion and check, 16.34 ms
reader. Those times are not i9. Table file 4545977f96e1554d5a65eb5d86f662577304f9bf760d48b5b323206d4c8e11ba.
Need independent parser before publication.

CM14 · Does the address machine have free instruction bits?
Direct 32-bit factor-four indexed addressing on x86 discards
two top bits when the effective address computation itself is
32-bit. Restrict working set to low addresses in a single
bounded Linux process. No fixed mappings over existing state.
Test the exact instruction with controlled register and memory
cases, disassembly and VM diagnostics, no physical conclusion.
Can the selected words of a real line make do with 2 bits per
occupied slot and all bits of every unused slot? What are the
exceptions? A single freely chosen bit of address could also
use two *views* of one physical 4 MiB table, with effects on
logical and physical storage, translation, execution time and
operating-system requirements. Price as a separate diagnostic.
First audit occupancy and spelling lengths. Check the prior
file using a second implementation with stock bzip2 CRC and
stream checks before moving on. Investigate tighter placement
or freeing the pointer from coordinated spelling if necessary.

CM14 a · The independent receipt, including a second
bit-addressing implementation, is in singleline.log (see
three.md). Journal 61ccc46cb. ./credit.sh counts the CM13
physical lines and their simplest word budgets. This is a
screen, without a joint decoder assigning the modes. Among
2,730,350 full lines 2,607,375 have a unique word and length.
1,432,400 of the 2,353,835 visits beyond the basic packing
budget have one usable word and various lengths at k=16.
This immediately suggests moving the lengths onto the slot
number. For any full or padded line of a common word there
are only 153 pairs of cuts into consecutive groups 1,2,3.
One byte suffices. Scatter this byte and a common 24-bit word
in the 32 discarded bits across the sixteen words.

CM14 b · Check x86-64 addr32 actual. CM13 trace comparisons
for pointer alone with normalized plain, addr32 plain,
top two bits arbitrary, top two and one view arbitrary, and
CM13 needing a mask. No emission for any of these diagnostic
controls. Disassemble, assert equal final pointers, all
addresses. Use a short repeated all-L1 synthetic control.
Three repetitions on same VM with randomized within-block
variant order. Inspect time, page occupancy and control. A
different path to 4-cycle addressing is to use a 32-bit
absolute low-address byte pointer, prebiasing at build and
getting rid of both a base register and multiplication.
No top bits then. If effective address generation has
latency ≥5 for the other forms at L1 the tight packing may
not help at all. Keep this as a separate diagnostic.

CM15 · Try an actual zero-alias construction with two spare
bits. The line has 32 bits independent of occupancy, then
30 bits per vacant slot. Keep length groups and monotone
spell within each. Measure redundant requests and price of
**splitting** lines in two for the exceptional cases as a
diagnostic, where the original address test is relaxed but
identity of every old line otherwise preserved. Seek a
second solution: choose which address to turn on or off,
subject to the same three-step rule, so the old line
identity survives, and price exceptions and orientation
jointly. Can also allow one extra bit via aliases, test
direct access, and handle a rare overflow by reducing all
steps to one inside the line only if the new budget fits.
Keep comparison with deliberately redundant metadata load
inside line as well as coordinated next address. Later
test physical schedule feasibility or reject on evidence.

CM14 b · ./locate.sh && python3 locate.py. Disassembly exact
67 8b 04 87 repeated for the addr32 response. Low private
reservation 8 MiB, two MAP_SHARED mappings of the same
anonymous memfd-sized 4 MiB object inside that reservation.
All installed views and computed addresses checked, exact
terminal word compared after unrolled runs over every block.
8 KiB permuted cycle checked at every prefix then repeated.
VM median matched ratio for index plain, index32 plain,
addr32 with carrier bits populated, view chosen by CM13 low
length bit, pseudorandom view, masked CM13, absolute byte
pointer: 1, .996, .982, 1.013, 1.048, 1.054, 1.013 for large
pin jobs, 1, .991, 1.018, 1.019, 1.052, 1.179, 1.210 on tiny
artificial. Noisy. Larger evidence is in the addresses,
203,163 page touches counted once per 4 KiB page per block
with single view; 307,410 for length, 403,906 for hash.
View2 used only 1,405,802 times on length, still half again
as many translations. Cache model needs a translation price.
No physical claim or integrated output in these controls.

CM15 · ./carrier.sh then python3 carrier.py. Two free bits,
one physical line per original group except 38,518 which
split. 46,040 / 71,751,214 visits moved to new lines. Exact
load via addr32, complete bytes, checks and drain. Position
within line changed on 3,401,999 visits, length cuts and
direct/common-prefix run-length spelling codec checked.
100k synthetic groups too. 83.807612 ms of aggregate service,
3,550,608 cycles of slack x4. Tested plain list schedules miss
the budget, including width320 and global LPT. This is a
different address test, and still far from a physical decoder.
Instrumented VM x1 time 1.832 s packing *after* CM13 computes
a dense table, 2.144 s spelling/expanding/checking, 14 ms
drain. Physical storage x1 841,303,668 B plus index and CRC,
432,115,776 B active lines. File sha256
97b6155ec253d522874a2d2b7b868f94abe5a5a945801778584ef41dc3d3160d.

CM16 · Recover slack in a different currency. Equal length
and word visits form groups, and can be permuted arbitrarily
without changing spelling or line address. k such pointers
are distinct. Hence up to log2(k!) extra bits in the choice
of permutation. Can the old split lines be made to fit? How
many could use only next-line ordering? Within the same
target line we need slot order, which is not guaranteed
acyclic. Test capacity after extracting all acyclic cases
and withholding order among tied targets. Across different
symbols, pointers may also be used as a carrier over the
full set, subject to encoding *which* symbols own which
pointers. Account for that cost. Preserve line identity.
Identify strong cyclic obstructions or construct. Separately
close the split dispatch bound with work-neutral pair moves.

CM16 (dispatch) · python3 dispatch.py. Transfers and pair
exchanges give a 160-span witness below target for each of
CM13 and CM15. But 109 and 95 live loans respectively even
at instantaneous consumption. Try actual workload grouping
(stop after 450k decoded in a group), two loans per worker
and ordered release recurrence. Keep prescribed cyclic
lanes as one control, use greedy and local swaps as separate
oracle policies. Queries with a consumer occupying 1 cycle
per 64, 32, 16, 8, 4, 3 and 2 bytes serve as sensitivity to
bursts and loan reuse, assuming unlimited execution on one
additional lane. The trial is about the cap on delivery
work with these fixed service vectors. It does not model
CRC or claim a bandwidth rate on any physical processor.

CM16 b · ./handoff.sh initial 933 jobs x4, two loan credits per
lane, group release after ordered consumer, ten worker clocks.
Immediate success with 3 swaps from FIFO for both, CM15
tolerates 32 B/cy but missed with 16 B/cy. Motivation to
isolate exact threshold. For any subset J of jobs, completion
time D leaves at least sum of the k smallest consumer suffix
lengths on J unused between every lane's last job of J and
D. Occupancy lower certificate follows even with unlimited
loans. Maximize efficiently via top-k suffix. Test reverse
scheduling from terminal consumption using this certificate.
Screen integer consumer bytes/cycle around threshold. Verify
cap/precedence independently from a saved assignment including
the tiny final job. Count each wait once only. No comparisons
of isolated costs added to hardware.

CM16 c · Exact **integer** consumer rates 7 and 14 via
last.py reverse.py verify_reverse.py. Width four, zero
waits, 9,588 / 340 cycles left. Proof, sensitivity, timing
qualifications and exact receipts in delivery.md. The result
belongs to the service vectors. A single different recurrence
can invalidate either threshold. Next continue CM16 on
permutation grants and obstruction from a cyclic component.

CM16 d · Exact permutation screen. Sort each old split line
by length, then spelling. Form t maximal identical groups.
Code t=2 by 0, t=3 by 10, higher by 11 plus four bits.
Then rank the composition of k into t positive sizes and
the nondecreasing list of t lengths in one alphabet of
binom(k-1,t-1) binom(t+2,2). The first three unused bits
above tag 248 are payload. k=16 takes one bit, smaller takes
five. Residual including slot permutations
floor(log2(product size!)) bits. In the t=2 case just put
literal group spellings. k=16 has 26-8=18 bits plus at least
30 permission bits (8! squared), which suffices even for
two independent triples. For t≥3 screen the shortest common-
prefix encoding with fixed bytes and compare to a sorted
combination rank after removing the prefix. Keep targets
with same destination line and phase fixed when measuring
a conservative second budget. Check all dependencies on the
actual input. If this solves most cases implement exact
same-line codec and address remaining exceptions separately.

CM16 d · ./factor.sh then python3 factor.py. 19,253 split
lines with t=2 all fit *if* all factorial bits available.
114,288 spelling groups across 38,518 lines. 25,135 repeated
target groups but just 19 unsolved after topological removal.
Raw payload still misses on 10,228 lines. Sorted combination
rank estimate saves 929 more, with substantial code burden.
Tied permissions by destination high rank alone would miss
on 33,689. Test an actual direct codec with exact raw rates.

CM16 e · Monotone local repair. Start with room.bin plus
L and primary (i.e. the room choice of starts). Keep ordinary
CM15 where possible. Next use exact permutation including
the full target. Where still insufficient, try changing d of
just one observation to a shorter value, then any two, then
reduce to a common prefix if possible and finally all length
ones. A shorter advance always adds a new marked position,
which may invalidate another line. Test to fixed point. A
cyclic group uses no permissions if that fits and otherwise
forces local repairs. First test total overflow, number of
new positions and resulting prices. No fallback to splitting
in this original address test. Preserve all corrections,
including any irreducible overflow. Try optimizing repair
counts after inspecting the costs.

CM16 e · ./shorten.sh then python3 shorten.py. 63,467 extra
positions, 5 sweeps. 19 irreducible lines (one due to
dependency, 18 due to capacity). Each entirely length-one
and inside one consecutive bin of size 11. Proposed extension
to all bytes: nondecreasing values of length 16 in an 11-byte
bin give binom(26,16)=5,311,735 possibilities, with 24 bins
under 2^27. Pad short lines with their final observation.
Six otherwise unused singleton mixed-mode tags plus 243
and 244 give eight high patterns. Apply as independent
ordinary mode. Keep a strict rerun and a second repaired
choice deleting as few jumps as found. In that second try
keeping up to two original identical groups and clipping
the others to a common length (1 or 2) where possible before
resorting to prefix clamping. All local candidates tested
directly for fit. Report full cascade and both service prices,
no comparison of timings. Implement exact codec for the
cheaper feasible construction and check final order.

CM16 f · ./tight.sh first run. Missed on line 355 of block
5. Sorted 32,33,34 spans the bin boundary at 33. Saving
reduced additions from 63,467 to 27,315, a large difference.
Keep the failed data under firstbin/ and add one overlapping
25th bin starting at ASCII space. The existing capacity fits
it with room to spare. Check recurrence and all costs again.

CM16 g · Corrected ./tight.sh closes both on the selection
test. 27,315 extra steps under saving, maximum four sweeps
and eight slot-order levels. 35,310 permutation lines after
repair. Aggregate 83.787188 ms. Check actual program from
L plus primary plus the rank mask e1bf8aa5164365344d347d486bbbb6622e886bf01285b1845cc54dd1809ab79b.
Rerun the two-loan test on the verified service vector.

CM16 h · ./reorder.sh, python3 reorder.py, python3
verify_reverse.py reorder_dispatch.tsv, ./permread.sh.
Full program fits. Every instructed group permutation
verified, 815,608 payload bits in the order of distinct
pointers. 35,310 physical lines use the convention, 556,647
visits. 17 cyclic group repairs. 77 use 11-value bins.
The service work 4,109,761,584 cycles x4 fits and 11 B/cy
is necessary and sufficient with 2 loans. Earliest certified
finish at that rate in the tested swaps 411,428,117 cycles.
The separate safe Rust receiver checks raw and decoded data,
block and stream CRCs and fold. No economical implementation
claim. See permutation.md for proof and pricing.

CM17 · Can complete response construction coexist with the
serial service certificate? Use an optimistic design with
at most h independent table instances and completely free
initial contents through all four copies. Any assignment,
any order, no reset price. In a fixed word index count
distinct demanded successors. Stronger relaxation: in each
64-byte source line, and for every target **line** t, take
the maximum multiplicity of t required by any one job.
Sum these over t, subtract 16h, clamp at zero and sum over
source lines. Even arbitrary within-line slot permutations
and arbitrary unused data must create at least that many
new numerical word values (including repeated instances
for simultaneous equal requirements). A store of width
≤32 bytes intersects ≤9 words even unaligned. Give every
body one such store per cycle. Service is waived for no
visits. Applies if each table is assembled before its job
on the same clock as the service, with no overlap between
that worker's assembly and service and common table bases
relative to slot zero. Check h=0 zero base policy separately,
1..32, 40, 64, 128, 256. Count the actual max multiplicities
directly from L+grant by independent formula, compare file.
Seek tighter bound using entire-group simultaneous demand
and prefix or cache pressure. Explore escape via in-flight
handover and quantify minimum fraction that must overlap.

CM17 a · ./compulsory.sh ; OPENBLAS_NUM_THREADS=1
python3 compulsory.py. Across *all* four copies at least
49,771,916 changed positions with h=20, any slot permutation
and free initial values. 5,530,213 aggregate issue cycles
at 9 each. For h through 30 even neglecting the reader
this exceeds the 4,552,416 slack. The h=0 row in the table
is an empty logical initial state, not a gift of zeros.
Consider the first copy only. All supporting stores occur
before release group 234 (0-based 233, incl following
large if tiny block at boundary), hence before every
price in the ten-job terminal charge by deadline. Insert
these early costs into the last-job proof even if carried
out by other workers. Compute necessary overlap curves.

CM17 b · Even if all later issuance can overlap freely,
is independent compilation before each job compatible with
the minimal whole reader rate 11? A second cut at the
beginning. Start without prefilled tables (even zeros can
be gifted). Before j workers first start serving large
jobs, at least ceil(j/4) different large programs must
have been established. Give away simultaneous reuse of a
repeated table. Count lower bound on compulsory stores
for any subset of 1, 2 or 3 via job sizes and maximum
overlap of line-target multisets. Divide by ten, round up.
Charge resulting worker idle times in addition to the
tail. Allow launch of any job including the last, absolute
or per-worker deadlines, arbitrary interleaving of stores
even under occupied service. For no cross-reuse charge j
distinct tables too. Then explore partial acquisition in
flight. Keep all assumptions explicit, including sharing
across copies, number of store ports and physical identity.

CM17 b · ./opening.sh ; OPENBLAS_NUM_THREADS=1 python3
opening.py. For nonzero target-line multiplicities 1, 2, 3
different large blocks need 306,620 / 601,201 / ≥899,918
first establishments. Largest pair intersection 12,467.
At 90 simultaneous word locations per tick for the ten
workers the sorted lags require 60,352 lost worker cycles
with x4 sharing. Allowed 52,417 at B=11. Distinct own paid
locations would need 187,383 even letting position writes
overlap to this extent. No whole-program prebuild fits with
zero-initial tables at the earlier minimal B. This remains
true with unlimited overlap of all other writes.

CM17 c · Find an actual upper construction for B=12 at a
stated additional grant. Blank tables. Pay two aligned 32B
stores per active line (use the real program). Two such
tables per worker, each covering one entire 450k+ group,
separate bases for each block. Each of ten workers may
issue one such store concurrently with its own service or
while waiting. Redeem earliest first launches by all ten
workers on one first group at a time. Then require that
the same worker prepares its own next group before starting
that group, in a separate table. All values supplied at t=0.
Keep two output loans per worker, independent read clock,
ordered consumption. Optimize dispatch and check explicitly.
Compare required initial delay and peak working set against
a second design preparing only demand prefixes. Account for
writer lookahead separately. No inferred production cost.

CM17 c · python3 stage.py ; python3 check_stage.py. First
ten whole group programs via striped 32B stores before
their own services, then service-stage overlap for next
program in second table on each lane. 53,740,616 aligned
stores. Start loss 301,741 worker cycles. Finish 411,420,966
ticks on chronological-first startup, span 2, B=12, no
loan waits. Upper includes real deposition of every
required line in the model and two loans and two tables,
grants all the values at t=0 and arbitrary coissue of one
such store per lane tick. Output writes unpriced as before.

CM18 · Partially paid evolving programs. Grant the contents
of the lines but release just the activated destination and
value of the next line at the instant the *current request*
starts. Initial line costs two stores. At new demand time
one line of lookahead was available for at least four ticks.
If available only at its own request, price two extra cycles
per new line. Keep worker-aligned delivery through each
program and charge actual placement of all output bytes on
the same port, one width ≤32 per tick, exact counts and
expansion from response, after it returns. Build a checked
schedule with real route periods from optimal nested cache
states and all 933 jobs. Compare B=11, no claim acquisition,
letter work, CRC or consumer speed are physically realized.
Consider how few early-granted lines could replace full
lookahead. Quantify sorted-order preparation requirement.

CM19 · Re-price an overlap which changes the service itself.
On each line distinguish the first hit from later uses.
If it arrives warmed with producer placement, first contact
can have L1 service without requiring residence throughout
the preceding history. Costs of intervals between consecutive
real visits have the same optimum in CM (drop exactly
max(0,distinct-cap) misses for each cache size). Compare
4-cycle first contact, 6-cycle, and 0-cycle forwarding as
a diagnostic, then charge only per fresh delivery. Constrain
the order of the producer. Recheck what can be proved at
w=2 under this altered assumption. Try deriving an exact
bound or activated choice. Central question: can one
actually acquire first-needed responses in this order?

CM18 / CM19 · ./just.sh then python3 just.py. B=11, original
span2 dispatch, receipt 411,428,800 ticks, slack 2,600 with
one issue lead. Serialized late materialization and all
output stores priced at shared 32B port. Peak live data queue
19 B / 4 operations including count bursts. Active table
53,740,616 and output 560,086,168 stores x4. Under the separate
instant first hit hypothesis the same assignment completes
in 68.481146 ms. Even per-block best cyclic lexical rotation
in either direction needs at least 47,530 original model
ticks lead per full block if a single one-store producer.
Check exact profiles with an independent implementation.
Investigate how to remove all future-address notices, and
the critical distinction between first-charge supply and
knowledge of discovery order. No machine time inferred.

CM20 · How much advance information is really needed? Fix
CM18 output priority instead of table notice. In the canonical
no-stall route, at first request for line j (numbered by
first use), A(j) free store slots have passed after honoring
every available output store greedily. Start s slots early.
A fixed global list of lines can be deposited with no notice,
no induced miss or wait iff its rank for every j (1-based)
is <=D(j)=floor((s+A(j))/2). Consider fixed and first-warm
latency. Measure s in 2,4,8,16,32,64,128. Open 1 interval
from j through min(D(j),m) with arbitrary order within,
repeat on suffix, monotonicity suggests minimum number
of consecutive groups. Price classification by these group
labels and actual worst completion. Also count compatible
permutations exactly and derive a minimax message lower and
upper under arbitrary assignment of this prescribed profile
to fixed line labels. Explicit distinction from pin entropy.
Account for first prefix needed to determine this order,
miss conditions and source. Independent replay of output
priority, actual labels choose lexical inside each group.
No future notices. Also investigate a fixed speed reserve
for table acquisition and alignment, and a producer with
only an ordinal bound on an early prefix.

CM20 · ./front.sh && python3 front.py. At s=2 no missed
deadlines, peak startup universally 2. Independent replay
uses fixed list and output priority, check all bytes,
counts, CRC and first-use, no notices. Under the fixed
service 1,942,296 steps (2.706%) precede the last nontrivial
deadline, 980,135 lines. Warm slightly harder 4,178,513 steps,
1,784,209 lines. The nominal log message of greedy groups
about 1.06 / 1.60 MB x1. Uniformly arbitrary assignments
of the profile to active labels give minimax lower
0.370591 / 0.779014 MB and random cover ≤0.371142 / 0.779565
MB without constructing lookup machinery. The profile is
granted. Tighter message and constructive relationship next.

CM21 · The forward greedy may unnecessarily include
unconstrained labels. Grow the largest last batch backwards
instead. Compute exact optimal message among contiguous
batches, proving greedy where slack allows, correcting where
needed. Need actual serialization including group sizes
and identifying selected ranks, clean generation from rank
mask and only chronology of a *short prefix*. Check whether
unknown future expenses in Belady prices affect the prefix.
Important hypothesis: online interval maintenance (take
earliest next hits) may need the future to choose current
hit latency, whereas prefix-optimal *counts* have a causal
schedule of increments even though residency is offline.
Characterize what information is needed to price remaining
placement occasions. Do not use final ciphertext labels
as a grant of arbitrary identities. Explore a real codec
for the limited permutation and job setup causality.

CM21 a · Use ascending finish-time acceptance of intervals
with range min-slack and decrement, plus first observation
as interval from time zero unless warm granted. Compare
every returned price to CM20. Construct the activation
prefix *directly* from L, primary and full granted rank mask.
Terminate when s+A >=2m without waiting for another new
line. Record exact chronology length, separately from
disclosure of a full selection. Reverse batching pays
factorial encoder cost and compare to its monotone
capacity-envelope upper certificate. Where needed solve
the residual partition DP. Actual dissemination as absolute
line addresses in Elias-Fano groups (use the first member
of each temporal group as a deadline, display sorted labels).
Send total groups and group sizes. Last group implicit
complement on active lines, whose identities are obtainable
from the original mask. Count whole bytes. Encode, decode,
run the program with the recovered fixed writer sequence.
Tests from raw compressed file plus granted rank mask and
existing CM16 full values for replay only. Measure VM
construction and delivery throughput as diagnostics.

CM21 a · Exact prefix read. ./early.sh, python3 early.py.
Both first-use price profiles reproduced causally, first
one in 1,945,428 steps (2.71%), second 4,186,993 (5.83%).
Recovered lists and replays match all. Active universe
given by rank mask. Conditional grouped information 5,799,754
and 10,262,463 bits, realized streams 960,570 / 1,701,986 B
including group counts, sizes and padding. One capacity
dip (block 40 warm), no gap in monotone envelope upper
certificate. File bf187431c3f5c333af0dff7116f70ac54e4d4befa2ccb26146462156725ec562.
Instrumented x1 VM init 1.24s, fixed prefix screening 2.08s
(includes dense-sized instrument setup), encoding 72.5ms,
decoding 48.0ms. Opportunity for simplification is large.
CM21 b · Replace optimal prices, output counting and per-
step notices by a deterministic reservation: two stores
per request guaranteed for program if available, additional
capacity for every new line beyond first 512, 4096 in
the fixed service. Give spare port to real output in
FIFO, check drain and peak and placement. Use number
of visited steps, then only number of new labels before
each new one (fixed model). Cost, maximum inspected raw
prefix and all timings. Recover all lists with at most
one pass through actual L for Ψ. No chronology beyond
the needed prefix. Optional direct directory of runs.

CM21 b · ./reserve.sh then python3 reserve.py. All lists
give the exact same clocks and claimed issuance, including
the peak of four operations and 19 pending bytes, because
two dedicated slots plus further available time cover
demand. Once table fills all new output stays in order.
Rule with visit count and number new only, no knowledge of
later reuse or spelling, needed 2,134,415 steps / 6,238,654
raw, ~2.975%. Message 1,112,903 B. New-line count alone
2,399,144 / 7,011,684 raw, 1,297,063 B. Warm ignoring all
misses needed 19,630,567 raw and 2,233,441 B. VM time to
derive the first two lists after Ψ fell to 268/253 ms x1.
Script precomputation and spare resources remain major
obstacles. New question: can deposition itself buy warm
service with finite retention? Investigate live producer
sequences next. Maintain a second direction, an early
prefix already serving output before the rest of a program
is filled, not a replay before the real materialization.

CM22 · Finite early storage. Partition the chronological
first-use order into groups of g. Give away only the order
of groups and use lexical order within each. Stage g lines
to begin (two ticks each). Every time a pending resident
is requested, spend two slots during that response to place
one more item from the list. No future notices. Hold the
g waiting lines plus one in-flight in a reserved part of
both capacities. All first costs 4, subsequent hits use
the remaining capacities and real interval test with no
preload. Compare g=1,2,4,8,16,32,64,128,192,256,320,384,
448,480,496,504,510,511, exact original B=11 dispatch
and other consumer rates as separate test. Price conditional
message for arbitrary assignments and actual allocated
ranks. Check effective warm startup, allocation and terminal
conditions, all output stores. Compare latency elasticity
of partial supply. Later CM23 ask how choice of a power
changes permission and issue deadlines. D's independent
2026-physical-square read, including full acquisition data,
also I's 2028 arms and 2036 last. No duplicate paid claim.

CM22 · ./waiting.sh then python3 waiting.py. 2 waiting slots
total (g=1) 68.51778ms at B=11 and same two-loan assignment,
34 lines would cost more, g=32 69.0992ms, g=128 71.0978ms,
384 80.31ms, 448 already too slow in aggregate at 84.4899.
All through 384 fit at B=3, B=2 excluded by full reader
price. Finite controlled replacement and one credit per
first use change the trade: g=32 groups ~8.145MB/1,
g=128 6.536MB, vs 11.232MB conditional at g=1. Counting
lower allowing more general displacements than batches
7.035 and 5.360 MB. Requires full first-use order access,
one job-wide table in backing storage, port, knowledge of
which are first contacts. No timing or economy claim.

CM23 · D's square and the price of a comparison. Keep the
verified CM16 selection, three-spell group partition and
payload bits. Mark as live those equal-spelling groups with
>=2 members on a line needing permutation overflow. Require
P^k instead of P in the pointer fields, with k rotating
starts. Because groups occupy contiguous slots, exactly
the comparisons landing in one live target group need its
choice. For any lag d in cycle coordinates let H_d count
ordered live pairs at that difference. Then over all powers
the number of such comparisons equals sum_d H_d² / 2.
Count including power zero, check brute force and k ↔ −k.
Compute #pairs, graph arcs, unresolved groups and depth
for positive powers 1..64 then powers of two to 4096,
and their negatives. Find the first tie-free and first
cycle-free positive power after one, and mean number of
collisions (exclude k=0), and a rigorous bound on the
fraction of good powers. If few, build exact real k=2 or
other low-power variant maintaining the slot assignment
channel. Study proofs for a compiler needing no chronological
grant apart from the mask, and its joint issue price.

20:42:48 UTC deadline refresh. The active runtime now ends
2026-12-13 20:42:48 UTC unless superseded. Honor the user
extension only as far as authorized and stop no later than
2026-12-15 17:27:50 UTC. Continuation on existing evidence.

CM23 · ./powers.sh then python3 powers.py. 20,000 direct
small checks and 1..64 both signs and powers of two to
4096 cross-checked on real. Solved every power by taking
differences of starts at equal lags. Of 71,775,258 nonzero
power choices across 233 large jobs, 2,444,004 have any
comparison ambiguity, 81,748 have cyclic group dependence.
81k pairs at P (82,161), 70,009 at P², 28 unresolved groups
in 23 blocks at P² where P was already repaired for order.
First acyclic after one: 2 for 210 blocks, 3 for 17, 4 for
2, 5 for 3, 9 for 1. A cycle may be a poor solver rather
than missing information.

CM23 b · P² only. Inspect every unresolved group. Every
fixed group permutation rank gives a map from tentative
target choices to actual source choices. A source needs
only the relative order of the subset in each target group
reached at least twice. Subsets coming from different
sources are disjoint, because the links are bijective.
Every assignment of these within-subset orders has a total
order extending it. Hence, with fixed payload digits, one
can settle existence exactly by testing the product of
these factorials and checking a fixed signature. Try
iteration first only as a witness. On failure, allow
unnecessary higher digit bits for the same spelling, and
if needed alternate coding of order. Prove feasibility or
an exact obstruction, not a timing claim. Test a full
compiler for P² if possible. Investigate whether ordering
inversions can be confined to real pairs and guaranteed
to terminate when two trajectories eventually separate.

CM23 b · ./signature.sh and ./cycle.sh exact cyclic cases.
22 of the 23 problems at k=2 have exactly one consistent
choice, including an exhaustive test of 518,400 signatures
in block 3. Block 376, line 27278, 7-slot group, four
internal targets. Neither 387,799,319 nor 1,461,541,143
has any consistent order (the latter is the only other
legal rank giving the same 30 payload bits). See both
maps in cycle.tsv. Holding the current labels, placement
ranges, convention and these bit assignments fixed, this
program really cannot be acquired at all.
CM23 c · Is it enough to make a different global choice
of numbering? Reverse the numeric comparison of targets
for every permutation (no extra bit), or rank the low
payload after a reversible fixed map e.g. complement, Gray,
rotate by one. Keep all label groups and starts untouched.
An even weaker relaxation: the two-length-three-group
case always has the same low three header bits, allowing
one unused header tag to select a different comparison.
Can a generic assignment rule avoid requiring a new
convention specific to this one exception? Try changing
the successor assignment to reverse address order
throughout or by line and composing it with each of the
two admissible ranks. Test and report each. If a whole
solution, build the two-chains from L plus mask independent
of truth order. Investigate an analytical no-solution
certificate for a family of such self-couplings.

CM23 c, before any trials · Better fit within the existing
code. In the t=2, both d=3 case, literal values are sent
in full. The receiver never requires ascending spelling
between these two groups. Exchange the two entire groups
on any failing line, recomputing lengths, header and rank
digits. The boundary is explicit. This is a different
spelling assignment within its old convention, without
a reader or capacity change.

CM23 c · ./numbering.sh. Original only fails block 376.
Complement low bits fails 54; Gray and rotate fail both.
Global reversal of target comparison succeeds everywhere.
Exchanging the two spelled ranges in 376 (literally
6059363 and 6059364) without touching the decoder gives
a fixed point with the short rank, not with rank+2^30.
Construct direct P² keeping CM16's unchanged spelling
receiver. First attempt all original ranges. If canonical
code is impossible after signature exhaustion, reverse
two whole distinct length-three groups on the offending
line(s), verifying all numerical assignments and materialized
bytes from L, primary, grant only. Charge the two active
starts, count, CRC and fold. Inspect iterations before
requiring exhaustive search, no paired timing conclusion.

CM23 c · ./pair.sh && python3 pair.py, ./pairread.sh, ./permread.sh.
With the same mask, no independent successor or spelling
oracle after L. C++ and Rust receipts agree, 225 odd jobs.
No post-processing lap to acquire P². The one group-order
swap pays by reconstruction. VM only, timings in nanoseconds.
The initial result summary priced two starts, n and k in
the same style as CM16. The file has two more fields i, CRC.

CM23 d · Seek a stronger, label-independent exclusion. In
a single live group of s nodes the internal part of P^k
typically consists of chains ending at different external
targets, with no closed cycles. Prescribed permutation
digits specify the order of outgoing targets by slot.
Enumerate which slots are the internal targets, in at most
binomial(s,floor(s/2)) or 12870 trials per group (maximum over s≤16).
The path lengths ending at each sorted external endpoint
must be exactly the original lengths. Conversely the
distances to distinct endpoints uniquely label the slots.
Test the exact block 376 digit pair and its exchange.
Independently enumerate every one-exit group up to size 9
to see whether order restrictions actually eliminate
payloads for long paths. Seek an infinite explicit family.
Use the symmetry to turn the negative into another positive
construction and quantity. A complex code chosen to exploit
the factorial choices of routing can carry no more information
than the image of its order map.

CM23 d analytical, before the long census. A single exit
smaller than all internal targets. Let p be the digit as
a permutation listing target ranks by slot, starting at 0.
Omitted target h is the path start. Close exit to h. Then
the resulting permutation is rho_h p, with rho_h(0)=h,
rho_h(i)=i−1 for 1…h and all others fixed. It must be
one s-cycle. For i<j with p(i)=i+1 and p(j)=j no h works.
The first impossible p at s≥3 from quick lexicographic
search just swapped s−3 and s−2. More strongly I predict
that the fraction of feasible digits tends to zero like
1/log s. Conditional on one s-cycle at h, advancing h by
d multiplies it by a cycle on an interval of d+1 slots.
The chance of returning to one cycle is 2/(d+2) for
even d and zero otherwise. Reducing the big cycle to
relative cyclic order on that interval suffices. Earlier
and later events are conditionally independent since their
slots share just h. Thus successive solutions form a
renewal process. If r_j is chance of no earlier solution
within j given one, then sum_{i=0}^j u_i r_{j−i}=1 with
the above u_i. The fraction of feasible digits equals
mean r_0…r_{s−1}. Check fraction, full histograms and
earliest counts for all s≤9 by permutation enumeration.
Compare n≤16, bigger abstract s; report result even if false.

CM23 d · python3 exits.py checked every size through nine,
all 7! digits at the three exits of 376, full independent
enumeration. Predicted renewal law holds. 3,780 reachable
of 5,040 there. Even allowing both ranks, 929,220,747 of
2^30 possible low bit strings in the isolated line under
this digit convention. It is a marginal alphabet count,
not a distribution of real text. Next ask about the
choice of observation itself.

CM23 e · The terminal targets used in the proof identify
real vertices. An actual reader can see which target slots
in the current group were hit. It can also follow adjacent
edges within its 64 bytes. Order distinct vertices x first
by distance to an edge leaving the group and then by the
actual external target of that edge. A permutation of slots
always expresses the prescribed order of these names,
because the names do not depend on their slots. With
external observers fixed this restores all s!, no local
cycle. Test all 7! for the failure. More generally follow
links up to the line edge (not just group), recording
the groups traversed, and rank by path length, sequence
of group ids, terminal slot. The only moving comparisons
are with identical shapes and targets in one moving group
in another line. Compare incidence, ties, SCCs, every
assignment orbit and obstruction for both conventions.
Try using a global receiver rule (no line tag) or, if
a prescribed local rule recognizable from the raw line
suffices, a fast selective solution triggered only by
an in-group address. Keep spelled order canonical and
the two-step policy. Validate independently at full scale.

CM23 f question · If a cycle remains between different
lines, consider the observable subsets of destination slots.
A source assigned in s! orders can choose any digit after
the targets are fixed. But the target knows the external
slot *subset* each source would observe even though those
sources do not know who else is arriving. Can a code
chosen in advance protect payload from the ordering of
a subset and still carry the full digit? In particular
an address choice can alter which of several local rules
a remote receiver chooses. Bound possible reductions and
retain explicit obstructions.

CM23 e · ./pathsense.sh then python3 pathsense.py. Both
versions recover all 5040 digits, no matter which digit,
on the seven-node obstruction. Of 74,323 groups, 54 have
any internal link on P², only 88 such links, longest
additional look-through two. Both path versions reduce
the remaining cycles to four blocks with two nodes each,
each solved in at most three orbit trials incl. the test
of the actual solution. No whole-group exchange needed.
Compile the simpler version and verify it and the control.
Also check the full-line extension, even though it does
not further reduce pending groups on this particular pin.

CM23 g · Are the four cycles even ambiguous? For a fixed
digit the relative rank demanded of the target of each
slot is fixed, hence also the slot *set* for each tie.
Only the order within it varies with the external names.
Propagate constraints smaller than groups. First replace
each group by the individual subsets whose members' final
slots depend on the same incoming comparison (equal path
shape and same target group). A dependency through a
group may arrive at other slots than those of its own
dependencies. Remove fixed singletons. Then propagate the
intervals of allowed positions. Even for variable targets,
if ranks among an incoming subset are known (disjoint
hulls of possible slots), the needed comparison is already
decided. Conversely cyclic pairs may need nonmonotone
exact state. Inspect all remaining cases on the P² and
original P graphs, and ask if this can remove the need
for changing any masks to fix cycles earlier in CM16.

CM23 e · ./walkpair.sh then python3 walkpair.py and ./walkread.sh.
Both local path conventions succeed with the shorter digits,
the same headers and the original spelling order. Direct
compilation also converges within three map tests including
the witness. Its starting positions are the F-rank positions
before local sorting, hence different iteration counts
from the power study that starts with the already-permuted
one-step positions. Same solution counts. Running the
second reader while the file was still growing first
produced an expected short read. On both closed files the
Rust reader agrees with the C++ materialization and all
earlier checks. Mask grant charges 26,213,421 payload bytes,
26,215,145 B including the scratch file's 431 u32 lengths.

CM23 g · ./domains.sh && python3 domains.py. At P² all
pending positions fixed in five rounds with group paths,
at every strength. With ordinary comparisons, interval
propagation leaves only three positions, all in the
impossible group. It makes no false impossibility claim.
Thus interval pruning is sufficient to solve every
solvable case tested. But it uses the actual digits.

CM23 h · A universal result is now testable. Draw a
variable edge from x to every target in its unresolved
comparison subset including its own target (only sets
of size ≥2). If this is acyclic, the final slot of x is
a function of settled positions alone, independently of
the prescribed digits. At a given level only one
permutation application per group is needed. Check all
variables and account for the number of individual
comparisons, chains and scheduling depths. Prove total
factorial capacity and uniqueness wherever this succeeds.
Run at every power of every large job, using only lag
events. Begin with observations 0,1. For mode 1 an equal
depth >0 event implies a whole sequence of internal
direct ties terminating in an external tie. If no group
self edge exists, variable ties coincide exactly between
modes. If no ordinary group cycles at all, a second test
is unnecessary for mode 1. Also test the two powers
on masks before CM16's cycle changes. Can the
variable-level construction eliminate empirical changes
to the masks and fixed point search completely?

CM23 h · ./variable.sh && python3 variable.py. Repaired
mask, P² group paths: all choices work, ≤5 rounds (slightly
higher volumes than the particular interval propagation).
All first 14 powers work. Of 71,775,258 nonzero powers by
large block, only 278 retain variable cycles, and one has
a closed local orbit. Straight comparisons leave 14,682.
5,000 independent small spectra checked. Before-cycle mask
question remains open.

CM23 i · Is a failure to resolve a real loss of universal
capacity? Variable cycles need not be. If the observer
receives a whole cell, counting its slots suffices for
ranking another vertex even with all its names changing.
Here is a candidate full criterion for ordinary comparisons
of a permutation f, including inter-group cycles. Any fixed
positions have singleton groups. Start with fibres B, the
partition by group and successor group. Each S(B), the
set of positions assigned to B, is known from the digits.
While f(B) is a union of current cells split the original
fibre B by the preimages of those cells. This identifies
their position sets too. Iterate to stability.
Claim: every choice of independent group digits can be
implemented, uniquely, iff all cells reduce to singletons.
For small examples enumerate *all* possibilities through
n=8 at least. For every group size partition and permutation
of n vertices, classify by the multiset of cyclic group
words (the orbit under conjugation by group permutations).
Count distinct digits observed per orbit. A full orbit has
the full product of factorials distinct digits. Check both
directions, including any counterexample. Any unresolved
layout needs a constructive collision certificate.

Proof attempt for the converse. Every surviving cell A
is either mapped bijectively onto another such cell C,
or a whole original fibre with image meeting another cell
in a nonempty proper subset of that target. Draw these
edges (all partial choices). Choose a shortest directed
cycle. All bijections: transport a permutation commuting
with their product around it. Otherwise contract each
run of bijections, leaving partial injections with at least
one vertex without predecessor at each stop. Select two
vertices in each stop, exactly one with a predecessor,
such that every selected vertex with a predecessor has
that predecessor selected. On paths take a primary of
longest remaining length, break ties by eventual endpoint.
The longest incoming option is the image of the previous
primary. Pair that incoming vertex with the primary if it
has no predecessor, or with any start otherwise. On a
closed orbit making one turn choose that orbit as primary;
on a longer closed orbit a full turn rotates vertices
inside their groups and commutes with f.

Now exchange the two selected positions in each cell,
lifting through the bijections. Each partial edge sees one
moved vertex v, and the image z of the other selected
source vertex. Place v, z, the moved vertex outside sight
as a consecutive triple; swapping endpoints exchanges
exactly the two target ranks. The third vertex cannot be
one of the other movers by shortestness (a chord) and
injectivity. No external predecessor observes a change.
Thus two different assignments give exactly the same
digits. Test the whole argument before extending to path
names, where images across distances need not be disjoint.

CM23 i · Through 8 the test is exact on every orbit.
collision.py verifies every failure constructively and
on 30,000 additional random cases through 70 vertices.
Extend enumeration through 9. At size 8 there are already
two orbits where the coarser variable test stalls despite
full freedom. The criterion also covers any immutable
extra tag used before comparing the f(x) targets if the
tag can be computed under arbitrary relabeling, changing
its location along with x. Split initial fibres by it.
Changing from f(x) to end of path is not in general
injective and needs its own analysis.

CM23 j · Retain the injective target but change names
to (distance to exit, immediate target) for paths
within a spelling group. Also try distance from entry,
and both. Mark cyclic distances with a sentinel. Unlike
a final target, this costs the reader no need to pick
an outer reference. Test the exact new refinement on all
powers by filtering the same lag events. Include ordinary
comparisons as control. Measure full losses versus
variable-level stalls. Audit reduced problem witnesses.
Investigate a potential nonmonotonicity: splitting a
fibre by a more informative immutable label can create
a new partial intersection, making it harder to carry
arbitrary digits. Try to find the smallest concrete
reversal, even for a single true successor cycle, and
compare both directions. No change to attention to the
earlier masks.

CM23 j · All counts and proof in choices.md. Real reversal
of adding entry after exit on one case. Reordered reader
first loses abstract capacity at size eight under a more
refined key, demonstrated by a single cycle. Every real
negative witnessed on original target addresses for all
four alternatives. No shared hardware used.

CM23 k · Return to CM16 before its 17 order repairs.
Turn them off at the source. Apply the independent
group-exit test to P and P². Separately ask if the reader
can be sufficient to make assembly *not even require*
the graph. Starting from arbitrary identity assignments,
one round assigns all groups in any order, consistently
within a group, by current physical targets. At most the
dependency depth rounds are sufficient when the individual
test passes. Try compiling both programs by synchronous
passes without any graph, facts about SCCs or search.
Test convergence and independently verify the result, with
the earlier expensive selection mask still granted.

CM23 k · Before order-forced edits: 62 fewer visits ×1.
P and P² with group exits have dependency depth 6 and
5 and no unresolved position. Ordinary comparisons would
have 9 and 16 unresolved. Try the graph-free synchronous
construction with exactly that many rounds. Test identity,
reverse and permuted initial slot assignments, verify
agreement, full output, independent reader. Record real
compiler time but no paired performance inference.

CM24 · Stop preserving the old rank lines. In 2106-physical-
issue D showed the liability of requiring a complete
line at first use. Four address chains even lost on the VM.
Keep the idea of naming by destination, change what the
arrival of a pointer means. Let a line have a homogeneous
answer. At its head reserve one 32-bit word spelling the
actual one-to-three bytes and their length. Other words
are links. The header and the current link suffice for
emission and issue. No requirement on any later link.
These two operands can have very different origins. No
transaction for unpacking a line permission.

CM24 a · Compare the ordinary 16-slot F layout of CM23k,
an eight-byte record per selected slot, aligned batches of
2,4,8,16 slots, reserving the first for the descriptor and
running following handles in the other slots. Compare:
one class per (d,word) in each block, sorted by d then
lexical by word, preserving F order inside each. Also
prefix-compatible in F order with local tagged lengths in
the incoming pointers (greedy compatible prefixes) and no
need to sort by d. Include dense selected F-index ordinary
4B and 8B controls. Time prices single dependent chain only
as a service diagnostic: 4/12/36 labeled intervals at 512
and 4096, perfect preload and bypass, 4.905 GHz x10.
Active and allocated bytes, padding, classes, chronologically
distinct lines, revisits, mandatory word writes and service
in one test. Start with CM23k bare grant vs reset at 40x<n,
fixed right stride3, compare before taking a cheaper selected
order. First question: does a regular noninterfering code
ever win under 83.88 in the same single-chain calculation?
Can the economics of selection reverse? No P^k or timings
in initial screen. Full reader, RLE, actual clocks and
delivery to be addressed after.

CM24 b idea before measurements · x selected, y=P x, W the
d-letter answer. Within one spelling class the x order
is exactly the y order because the same d-character
backward extension by W is increasing. On a scan through
L each position y first exposes LF y by a counter indexed
by a=L[y]. Within each a these images x are in exact
rank order. A second independent cursor on L[x], plus
a counter for (b,a), gives the letter and LF² y, etc.
Ranges of L run observations split at real discontinuities
only. Potentially write the actual destination at the
next position of W without computing the last inverse
rank. Investigate alternatives that do not buy a full
mask or a preparatory traversal, and what joint ordering
can actually be inferred. Distinguish paid passes, unknown
content of locations, late choices and immutable metadata.

CM24 a · ./shelf.sh && python3 shelf.py. Control prices
agree with prior per-block fixed and low40a. Bare selection,
free letter 4B compact 78.434ms, bare rank 83.787ms. Actual
jointly spellable (one d,word per 64B line) 83.11ms,
403.196 MB ×1, including 90.88 MB padding, packed roles.
Compatible prefixes, carrying length in incoming address,
82.88ms and 395.634 MB. Low40a still 84.89ms, fixed 94.24.
8-slot shared words cost fewer bytes but more service in
every rule. No paid admission or speed inference.

CM24 a2 · One address can use two different words. Let
the high bits dropped on the link path index one of 1…4
descriptors at the front of a 64B line, each (d,W) in
four bytes. Read it independently from the incoming name.
Each additional descriptor takes one of sixteen positions
from links, so a full single-word line still carries
fifteen. Compare greedy maximal prefixes with 1,2,3,4
classes in selected F order (including interleaved d),
in d then F order, and the latter after separating all
full constant runs into their own 15s and keeping the
residues in d,F order. Measure all three selection rules,
within-line collisions, padding and active capacity,
header changes, single service charge. Check the known
controls. In a separate case compare a lower count:
each answer class with n occurrences requires at least
ceil(n/15) headers, so count all pointers and that minimum.
The key virtue of F grouping is the physical address can
be acquired by a single forward advancement across y
even before arriving at its own predecessor.

CM24 a2 · ./rack.sh && python3 rack.py. Greedy choices
1 to 4 in F order under low40a cost 85.37/84.13/83.64/
83.43ms x4, at 317,133,376B ×1 for cap 4 (3,464,548
empty). Low40a now fits without oracle edits. Independent
addresses assigned before a line fills by using ascending
headers and descending link slots. Other controls complete.
Earlier bare d-ordered full-then-tail achieves 81.37ms,
with much more laborious marking. No schedule yet.

CM24 b first real source · Construct cap4 F-order low40a
(no bare or dense oracle) from L and primary. Start by
obtaining the colours c(x)=0 at A={x:40x<n} union primary,
else 1+c(Psi x) mod3. This marks c=0 endpoints with gaps
1…3. Calculate by multiple backward paths from the anchors,
L and ordinary LF only. Each path may stop at the first
anchor previously or subsequently processed, never crossing
it. Write fragment metadata along the way and obtain
addresses in increasing rank order. P and P² as direct
applications, independent register verification, expansion
including counts, CRC, consumption. Separate this control
from the following alternative constructions. No selection
grant. Establish size and VM price. Compare schedules
including 933 jobs, ten workers and two loans at B=3…11
to the sharp earlier test.

CM24 c · Can the mask be the consequence of intervening
range work? Propagate backward the *whole* anchor intervals
on L translations at once. Measure no-merge transported
pieces vs those merged by exact depth. Compare to runs of
three colours, ternary differences and marker runs.
Planned successor proof: if neighbouring L letters coincide
and their two LF images are not anchors, the difference of
their colours is preserved exactly. Explore implications
for charging acquisition to where the low endpoints,
spelling or its necessary differences are observed.

CM24 b · ./rootline.sh && python3 rootline.py >rootline.txt
&& python3 verify_reverse.py rootdispatch.tsv >rootverify.txt
&& ./rootread.sh. Same 71,819,967 visits and 4,955,209
lines, both input streams and all expanded output checked.
Two independent readers for both P and P². Single-chain
model without paid creation, 83.43377ms (sum basis) and
feasible at B=3 in 83.77069ms. Actual literal construction
from L far too slow here. See rootline.txt for individual
phases in ns x1. Correct final tail in generic verifier,
formerly hard-coded for the 20-visit last job. The old
witness still verifies with unchanged transcript.

CM24 c result · ./payload.sh frontiers && python3 frontiers.py
>frontiers.txt. Carrying exactly equal depths, 21,691,557
translated intervals vs 58,001,950 with separate paths,
15,148,086 L runs. Peak 6,704 live, 998 levels. 4,642,174
of 11,517,839 nonzero colour differences propagated. Dense
access to interval endpoints charged separately later.

CM24 d · Compare two ways to inherit token order directly.
Both use A=[0,ceil(n/40)) on the rank circle. No forced
primary, represent as start within a word and follow its
suffix then whole words then its prefix, d−1 saved in a
register. Backward spacing 3 from A leaves short tokens
at low starts. A short token can interrupt other prefix
orders. Supply d of each start in A and sort the
words separately by length, stably on ties. Forward
spacing leaves short tokens at low ends, so EVERY
shorter prefix sorts before the longer. Thus ordinary
stable lexicographic ordering of the words in selected
y order exactly recovers x order with no interruption
label. Try also the backward low40a rule with forced
primary, giving just its selected index and d beyond the
other low labels. Check stable permutation, whole output
and interval structure (#colour runs, #transports,
#token runs in y order, contiguity in x and y,
#exterior d runs) and cap4 case cost on each. Verify
claims on arbitrary primitive circles in a small
exhaustive range. Investigate whether either sorting
operation is necessary for a joint computation.

CM24 d result · ./payload.sh inherit && python3 inherit.py
>inherit.txt. 484,227 primitive checks with all byte
extremes (alphabet 0,255 or 0,254,255). Raw positions,
selection, ordering and emitted raw word stream exact.
Forward spacing has zero interruptions, but 32.95m
translated intervals vs 21.69m backward. Backward with
primary 7,012,394 identical-letter runs in the new
column, just 164,228 interruptions of their destinations.
327,834 runs of low-start d values. 83.434 vs 84.324ms
sum basis in the same line model. No expansion timing.
The frontier suggests a stronger question than sorting.

CM24 e · Make a depth a naming event. Every x that is
not a reset and is selected at depth t from A points
back to a y of depth t−3, including A itself for t=3.
When a path stops in A it points to a y already known,
provided A members are named in advance. Thus an
on-line construction without the column sort by W
looks possible. How much does giving the physical
addresses to x in that order cost? Compare to cap4
in rank order, then cap4 in (depth,x), then cap4 for
non-resets and fixed direct pairs in A locating the
spell by low 3 bits in a special page region (8 per
line). Try improved case: assign permanent cap4
addresses to A in *order of return* to A, patch
answers going to A. Compare to just allocating
cap4 in arrival order and every page halted by special
A versus ordinary. Measure also the unconstrained
1-answer mapping with 16 entries, no header, in
each order as a diagnostic. Correct for the
unpriced operand issue separately. Examine translated
runs at layers. Full x1 line model first, independent
of actual implementation.

CM24 e · ./payload.sh waves && python3 waves.py >waves.txt.
None of the on-line candidate orders fits 83.88ms here.
Rank-order cap4 83.43, then depth, depth with direct
A pairs, depth plus separate return A region, mixed
return order, then mixed with separate pages for each
transition of type at 84.71, 86.02, 84.80, 84.81, 84.83.
Unspelled control only 80.55 to 80.94. A real streaming
execution would change exposure and residency.

CM24 f · Build immediately from the compressed runs. Store
LF shift and end+letter once per run. A small directory
at each 64th rank with the mask of run ends permits
random location. Advance frontiers in increasing depth,
emitting the completed permanent words immediately.
Regular visits have their simultaneous predecessor names
in the previous multiple-of-three layer. While dormant
assign each anchor a direct pair at once. Test all
oriented visits, CRC, output and cost. Account separately
for run directory, frontiers, names, live peaks, return
depths, and whole output table. Determine how much
preparation (depth, translations, link stores) a single
forward or branch-jumped reader needs before launch,
even with confirmation of all addresses and ordering free.
Question whether it is possible to eliminate the regular
table entirely once the anchors are treated as the
objects the computation is generating.

CM24 f result · ./return.sh && python3 return.py >return.txt.
Ordinary table direct from compressed run lengths, index
using the same masked POPCNT navigation as other work.
No oracle answers or phases. Program, words, links, expansion,
CRC and fold matched. 23,216,251 translations, 7,739,181
ordinary ranges and 571,540 resets. 0.100s index and
1.093s constructor on VM ×1 plus untimed evaluation.
Temp is a logical proxy for active and delivered interval
records plus names (not reserved capacities). After first
8 anchor answers on each path have all appeared, 93.925%
of translations have already been processed. Under full-
depth barriers this is an obstruction for an immediate
forward reader. It does not rule out jumping across a path
by means of a different representation.

CM24 g · Whole return maps and their derived columns are
established. Read prior frontier/atlas/products receipts
2026-11-30-return-band-sparse-limits, 12-01-return-band-
consumer-witness, 12-06-induction-band-correspondence,
12-06-derived-column-routing and 12-06/07 wavefront
constructor STOPs. Seek a *different* level operation.
For low prefix A alone, every raw x has a nonempty
string W(x) to first return or first hit, including
the first outgoing letter. The intervals of equal W
partition all ranks in lexicographic order, ties by
arrival y in A. If one such string is a strict prefix
of another, it sorts earlier by the same end-at-A
argument as CM24 d. Count how much work is caused
by preserving W along all translations, distinguishing
that from just distinguishing A successor coordinates.
What if the only information first propagated is a
block ID in A, or a residue/reusable subword, and
the order is recovered by stable refinement? Count
distinct equal suffix words and the cost of peeling only
until width 1,2,4,8. Then use the lost structure to
look for a new way to treat the singleton stretches.

CM24 g result · ./suffixes.sh && python3 suffixes.py >suffixes.txt.
Low prefix only. Of 34,917,486 interval translations for
complete exact suffix sharing, 25,641,524 disappear by
stopping at the first singleton continuation. Covers
184,065,033 raw positions, 644,628 disjoint residual paths.
At threshold 8 reaches 170,464,502 in 5,142,143 translations.
Full return dictionary 45.73 MB, including 37.51 MB one-use.
This reproduces the earlier sparse prefix volume at a
slightly different boundary (no forced primary).

CM25 a · Exact subproblem after a one-sided stopping rule.
Let U be the processed ranks (all low anchors A as
sources, plus the non-A groups larger than threshold).
Every x in U outside A has Psi(x) in U. On S=U^c the
residual column is L restricted to S. It acts by stable
sorting onto D=LF(S) = unresolved starts in A followed by
S minus the stopped seeds B. D and S have equal size,
their increasing orders suffice, and the residual is a
collection of paths from the unresolved starts to B, with
no cycles on the one-lap pin. Check its exact size, runs,
holes, order, XOR and length of paths for thresholds
1,2,4,8,16. Does the complement compress further? Explore
second induction on an additional prefix of S, or a
representation directly on this smaller column. Compare
cost of delivering the two subproblems to ruling out
this acquisition by its explicit minimum obligations.

CM25 a result · ./aperture.sh && python3 aperture.py >aperture.txt.
The residual partial stable map works literally. However the
25.64 MB singleton residue contains 10,108,475 L runs, including
8,618,926 singletons. Nearly 2/3 of original runs. Interval
work plus residue runs is 19,384,437 vs r=15,148,086. Cost
cannot be projected by volume alone.

CM25 b · Give up at most some shared coverage to avoid
splitting L runs across uses. In the family with no splits,
all A active, all U closed by x→Psi x outside A, and
U contained in the previous pooled support, calculate the
*largest possible* U. Whole L-run implications are overlap
of each source with F-band images of the runs it requires.
Each new exclusion forbids all upstream ancestors under
LF until A and all members of its run. Also classify a
weaker rule allowing x→Psi closure but no propagation by
whole run except for original disallowed mixed runs. Report
mass by threshold, comparisons with and without forcing
all members of all runs touching A (allow a free cut at
the single right endpoint), and compare with number
of transitions inside L runs for untampered support.
Cross-check all adjacencies against raw Psi in this
structural census, then pursue a priced split tradeoff
if closure is damaging. This question is about the
starting partition, not avoiding other work inside U.

CM25 b · ./avoidance.sh && python3 avoidance.py >avoidance.txt.
With one free cut and h=1, 184,065,033 originally pooling
positions become at most 63,140,071 on avoiding the mixed
runs, then 22,963,946 allowing splits after exclusions,
19,178,434 permitting none. 2,635,698 internal changes
in the original rule, in only 513,443 runs. Without a free
cut, only 193 blocks have a feasible full closure including
all anchors. Initial width array must label unvisited
continuations as one (fixed after an assertion with zeros).

CM25 c · Maximum-flow certificate for a trade. Grant every
eligible position its own choice within the pooled support
U0 for h=1 or h=8. Require A included, a free split at
its boundary and x in U outside A implies Psi(x) in U.
For price p minimize |U0 minus U| + p times the number
of splits inside L runs. Start at p=1,2,... powers
of two to 128. For every p verify a simultaneous directed
flow of that amount using only capacities at positions.
Check tiny primitive cycles, all low prefixes and small
subsets against exhaustive optimization. Prove the p=1
price at any eligible width. Explore implications of
pricing only mixed runs (each may split arbitrarily) if
this changes the conclusion about indivisibility. Avoid
confusing this exact tradeoff with a decoder timing bound.

CM25 d · While the dual is computing, quantify a constructive
alternative. Propagate the names of terminal anchors only
when a parent receives two different next letters. A split
at the single low boundary can keep two adjacent subranges
of a common reduction. In a unary parent nothing has to
reorder. Can processing on the compressed rows determine
the identities of all next stops and their spellings? Track
total branching mass, unary mass, split length, largest
children and their complements, changes in order for
classification vs reusing a subrange, and actual dense
permutation by stable distribution. The total number of
non-largest child moves with ties resolved consistently
is at most a floor(log2 a) per block. Even that cost can
be lower by not moving any order-preserving child.
Keep one temporary array recycled throughout and one
modified array of original ordinals. Produce and compare
exactly every arrival y, letter to it, raw length and
stop at A or B, all residual paths. Can complete material
be formed on emission of the final extension? Make the
acquisition price explicit and test what order the residual
really requires. For h=1,2,4,8,16 measure structurally
and time controls. The free decoder projection in the
dual does not assert the original width still available
after every such partial deletion.

CM25 d result · ./confluent.sh && python3 confluent.py >confluent.txt.
At h=1, of 6,166,257 nodes, 5,798,049 are unary,
covering 160,356,812 positions. Only 108,280 nodes see a
letter in two different runs. Rearrange exactly this
18,037,687 mass, with two arrays size |A|. At a child
with actual terminal positions emit its reversed path
as one shared spelling, all corresponding links to y
using only token number and y. Other ranks handled by
direct LF of the residual restricted column with terminal
holes already filled. 147,194,691 B ×1. Checked every
landing, message, expansion, fold and CRC for all five
thresholds. Sole VM observation 797ms x1 from runs,
556.6ms at h=16 (larger program), measured concurrently
with three max-flow shards. No physical comparisons.

CM25 e · At h=1, 25,641,524 residual positions plus
20,086,851 dictionary bytes represent almost exactly the
full return dictionary of 45,728,598. Explain and prove
this conservation, including the discrepancy of 223.
Every completed early word belongs to a contiguous
subset of A. All positions stopping at B share one
suffix word for that terminal group, reached by a path
from a unique unresolved start. Equal whole words enter
the very same B group, or end early together. A group
of m arrivals with k distinct residual paths pays for
each such prefix with its multiplicity, plus just one
suffix (possibly already an early word). This should
enable exact *continuation* of the computation. Price
a new intermediate step upon producing the shared word:
collect a whole direct answer at each anchor, using
only the remaining dense paths and lexical adjacency
of equality. Test compressed interning, output, entry,
CRC and costs versus flat routes. Investigate if the
residual bytes can be placed and expanded into their
eventual addresses instead of writing the dictionary.

CM25 e result · ./joinwords.sh && python3 joinwords.py
>joinwords.txt. All five yield the identical 70,280,714
byte program. h=1 zero repeated prefix bytes, seven
mixed suffixes explain the 223 bytes. Multiplicity equations
hold everywhere. h=8 8,579,261 repeated, 5,884,227
additionally shared suffix bytes. VM diagnostics concurrent
with max-flow work. h=1,2,4,8,16 take respectively
973,897,826,820,910 ms ×1 from run records through
the complete program (ordering of x, not traversal).
Every raw position, spelling, order, expansion, CRC,
fold and marked wrap exact.

CM26 · New boundary family. For each possible preceding
letter b choose a head or tail in the y-ranks with L[y]=b.
Put a boundary at y iff it is in that set. At a strict
prefix comparison the final letter of the shorter spelling
is b in BOTH rotations at this seam. Thus its
continuation always sorts first for the chosen head,
last for a tail. A lexicographic trie with a local
end position per last letter suffices for all first-hit
words including those from non-anchor starts. The
projection of all continuing b occurrences from a parent
interval is still contiguous under LF, as is the root
set in each fibre.

Physical use: take the head H(b) no larger than C(b),
so all boundaries are strictly descending letters.
No quartet crosses. Also limit H(b) to the earliest y
after four equal b's in the circle, if any. Thus no
count can be pending at a boundary on any valid parse.
Every dictionary spelling has its own RLE1 action
independent of its occurrence, except at primary where
two truncated words are evaluated explicitly. Test
the weaker head H=q, min(q,C), and the certified
min(q,C,first) for q=ceil(n/40); analogous tail at
ceiling. If no admissible anchor, fall back to one
whole raw block as a diagnostic, counted separately.
Investigate less restrictive choices to keep the economic
origin, including row conditional head or tail selected
for each b. First prove and exhaustively test, census
volumes in the semantic order, then build from runs.
No assumed W, rank lap, command stream, end labels,
count positions or preexpanded spelling. Time real
reader against island Dkeep with matched obligations.

CM25 c result · ./membrane.sh && python3 membrane.py
>membrane.txt && python3 frontier_cost.py >frontier_cost.txt.
166,112 exact finite checks, all 6,896 pin certificates.
Under h=1 and eligibility unchanged, 99% coverage requires
at least 1,477,482 cuts in L, exhibited in 1,499,550.
Under h=8 at least 1,186,187, exhibited in 1,194,199.
Bounds concern the exposed partition, not cycles or CPU.

CM25 f (following c) · Seek exact attainment of a global
fraction with adjustable penalties. Examine h=1 at p=1
and p=2,3,4 for 99.9% and 99%, including maximum removal
sets among minimizers. If an exact tradeoff at the
threshold requires a rational penalty, refine only the
graph still undetermined by the two bracketing cuts.
Explore conditions permitting simple unit changes or
the stronger requirement that every mixed run pay once.

CM25 f first · ./extremes.sh && python3 extremes.py >extremes.txt.
Price 1 brackets the 0.1% removal budget with optimal
solutions, ambiguity SCC size ≤2. For 1%, maximal removal
at price 3 is 1,704,159 and minimal at price 4 is
2,036,522. This leaves only 332,363 eligible choices
in the bracket. Continue by constructing the restriction,
rational slope search and integral attainment if possible.

CM26 first · ./fibre.sh && python3 fibre.py >fibre.txt.
64,822 distinct choices, 63,902 nonempty, 16,314 safe
profiles. All lexical assertions hold. Safe head and tail
both give independent word parses. ONE one-byte fallback
on each only. Unexpected: all 12,030 cyclic candidates
of the original low reset are AT a boundary, zero
interior. 12,029 at descending cuts and zero interior.
Certified head excludes pending counts by moving nearly
a million boundaries, from a 70.28 MB product to 76.89 MB.
Before choosing it, test whether all actual count positions
are a union of full F letter groups or even a single low
prefix. What information does a reader need if the next
anchor already identifies that the first raw symbol is
a count? Seek certification without the dense order.

CM26 b · ./countsets.sh && python3 countsets.py >countsets.txt.
A pin result. D = ranks immediately after a cyclic quartet.
All 12,030 land in A on all 431 blocks. One wrap suppressed
in a one-byte block, all 12,029 remaining have distinct
ordinary execution. 417 blocks have D a prefix. The other
14 have exactly two runs of ranks. The first interval
contains 11,993 accepted counts, the second 36. Only
newline has mixed membership within F classes (111 counts).
No F letter above 17 occurs as an accepted count.
Counts of values below 32 other than 10 are always used.

CM26 c · Let f_b(t)=C_b+occ_b(L[0:t)). The number of
cyclic candidates before t equals R(t)=sum_b(f_b^4(t)
−f_b^4(0)). Test exhaustively including multicycles.
Try guessing a certificate from histogram and the single
number Dsize. d = Dsize less the frequency of control
bytes other than newline. Guess [0,C10+d) union
[C11,C32). Treat n<5 separately. Check whether all D
are covered exactly using only R at these endpoints. If
there is disagreement, seek the true two-interval
certificate by rank inversion or a better rule derived
from the readings. A decoder still has to test acceptance
and reject an unmatched tail. Preserve all these
obligations for a later reader.

CM26 c first · ./intervalcount.sh && python3 intervalcount.py
>intervalcount.txt. 62,289 unrestricted columns, 676,945
positions. R(t) exact, two-interval inversion succeeds
in exactly the permitted cases. Histogram guess confirmed
on 430 pinned blocks. The remaining n=1 has one cyclic
quartet and no finite one. Endpoint tally 7,748 single
letter ranks after the fourth extension is known.
The direct cyclic listing is only a checker.

CM25 g · Price once per mixed run even if interleaved
arbitrarily. Free cut at A and same h=1 support. A
hyperedge from each set of raw positions within the
remaining L runs, all constrained by the previous path
closure. Any explanation assuming a single issue per
conflict can use this weaker trade. Try whole-number
2,4,8,16,32,64,128 prices and p=1. Seek bounds on
99%, 99.9%, verified by a flow of the same price and
per-block choices. Large-run memory, residual letter
work, routing within the issue and interference remain
additional. Contrast amount of splitting accepted by
each of the two rules.

CM25 f second · ./sandwich.sh && ./pricecut.sh &&
python3 roundcut.py >roundcut.txt && ./roundcheck.sh.
Exact 2,451,633 splits at 99.9% and 1,482,239 at 99%.
Crossover 7/2. Whole-block ties missed by one split.
Adding six removed ranks in block 32 reaches it. An
independent eligibility construction and unabridged
flow at capacities 2 and 7 certify 2*removed + 7*splits
>= 14,056,968. Original full-rank placement rechecks
every actual dependency, bound and changed adjacency.

CM25 g result · ./hyper.sh && python3 hyper.py >hyper.txt.
At 99% coverage between 289,182 and 293,689 mixed
runs. The exhibited policy uses 1,899,886 splits,
substantially higher than the exact 1,482,239.
At 99.9%, 423,332 to 426,625, 2,524,286 splits.

CM25 h · Is there ANY assignment with both the exact split
minimum and no more than the exhibited mixed count?
Compute a joint dual P=4*removed+7*splits+48*mixed. These
give 3.5 and 24 as the separate per-unit prices against
two removed terms each. If P exceeds 4*1840650 +
7*1482239 + 48*293689, they conflict provably. Also
check 99.9% at 2*removed+1*splits+5*mixed near their
individual crossover prices. Test tiny primitive cases
against exhaustive objectives. This can only establish
a joint obstruction in the stated contract.

CM25 h result · ./jointcuts.sh && python3 jointcuts.py
>jointcuts.txt. Both conflicts proved. At 99%, simultaneous
bound 4M+7C+48H >= 33,195,282. Any split minimum has
H>=322022, greater than attainable 293689. At the H
minimum C>=1676516, greater than attainable 1482239.
14,474 exhaustive checks on small primitives. Similar
conflict at 99.9%. See partition.md and returns.md.

CM26 d · Once f_b(t) is known, all further applications
take place inside the one F-letter bucket for b. Make
the sparse diagonal records during the ordinary run-index
build, including counts up to entry to each bucket. From
the endpoints 0,n determine the active quartet letters
and Dsize. Confirm the histogram certificate using the
remaining steps only in diagonal sections of the index
and the first a raw ranks of L for the uncomputed first
step. When n=1 use [0,1) for the repeated cyclic
candidate. The evaluator handles suppression at raw start.
One t=8 construction from maximal L run records to whole
return words, compressed links, primary start record
and three u16 endpoints per block. Verify the earlier
program hash, count grading, no chronological scan or
count positions from an oracle. Repeat the direct limited
rank iteration on arbitrary columns to challenge it.

CM26 d result · ./seal.sh && python3 seal.py >seal.txt.
739,234 small prefix values, 11,909 accepted covers.
Recreated earlier wire exactly plus 2,586 bytes of
certificates. Diagonal records 663,939 including partial
pieces, 3,736,745 cells; endpoints require 2,397 further
run examinations. Additional receiver check needed.
VM ~798ms from runs including building the whole index,
148.7ms in that preparation with histogram and diagonal.
Final endpoint certification alone 0.416ms, not a price
for obtaining the inputs it needs.

CM26 e · Safe Rust independent checker and economic run
for the 70,280,714 B + six-byte certificates. 32B
red zones per dictionary and logical output extent.
Fully pay expansions via raw count at the start of
a word, link traversal, materialisation, CRC and
ordered consumption. Eagerly grow initialized space only
when needed. Unused guard copies always overwritten.
Probe actual raw and decoded messages independently.
For arbitrary supplied words with complete candidate
coverage, reject missing final count. Include synthetic
all binary inputs through length 12, all count values,
interior primary, short cycles. For the fair reference
Dkeep: same retained-buffer convention, original
initialized loan sizes, all actions once per job.
Seven paired rounds after correctness round with
full ×4, warm 0 (serial),3 worker fixed-reader with
two loans and 933 groups. Measures VM only. Compare
arm 1 supplied direct 4B labels, intervals and exact
copy. 2 as 1 with 32B overlaps. 3 as 2 prelabel
one bit in each actual descriptor. 4 & 5 use expanded
8B link-length-offset records instead of indirection,
prelabeled, exact & overlapped. 6 as 5 with actual
conversion from supplied 4B/intervals inside the clock.
7 control decompose traversal into two lanes using
P² and independent start, paying the same unroll in
a one-lane control 8. Compare to 0 Dkeep. Check if
any arm beats 0 in both. Retry observations trading
setup and resolution only if supported by evidence.

CM26 e result · MISS. ./sealread.sh && python3 sealread.py
>sealread.txt. Single-cycle and primary assertions, raw
and decoded matches every block, CRCs, combined, bytes and
ordered consumer fold. The synthetic test caught a final
closure check that incorrectly swapped square lanes again
on odd sizes, fixed before the workload. All eight lose
to Dkeep in every pair. Direct 4B and intervals with
guard at 2.621 and 1.943 times Dkeep, supplying an extra
bit did little. More important, in both VM schedules,
converting 4B to 8B and reading the new wider values inside
the clock beats getting those values directly in advance
(.7660, .7660). Some of the work we excise for an oracle
may actually help. P² vs P with the same level of unroll
at .779 and .797. Steal ticks and scheduler material.

CM26 f · Is recent use sufficient? Fully paid within the
evaluator, a read-only 64B stride across all needed link
lines just before use, a real copy to the same reusable
local Vec used by the conversion, and a separate compact
P to fresh P² version. Keep guard, unroll and count
checks. Map versus supplied and copied values, no
subtraction of phase costs. Against Dkeep and same
.2/.3-style comparisons as e. Seven paired VM rounds,
one full correctness round, 0 and 3 workers. Independent
residency recency via a reversed refill starting from
the last link line. Same downstream code function for
all versions using wide, another for all using square.
For the major tests, require corresponding signs for
both schedules, retaining all data.

CM26 f result · PASS limited to first power. ./sealstage.sh
&& python3 sealstage.py >sealstage.txt. 64B stride forward
.658 and .748, backward .662 and .778, copy .660 and
.704 versus supplied 8B P (7/7 in all six pairs).
P²/P .752 .789 without touch, .911 .919 with, .980
1.093 when actually building from 4B compact links at
use. Dkeep wins throughout. Full proof in fibre.md.

CN a · Independent groups in the first-use weighted walk.
Synthesis I has already tested linked holes by patching the
previous tail, so avoid repeating that part. Seek a strict
order for *all* direct and nested copy dependencies.
Conjecture under complete coverage that every repeated call
targets a strictly wider strip than its active parent, and
all declarations have exactly their strip widths as expanded
multiplicities. Thus if copy R is needed inside the physical
donor of copy T, w(R)>w(T), even for equal lengths. Use
a changing stack maximum at declaration and closure to
measure the exact minimal level of every physical hole.
Include every embedded declaration's **contents** but
never its extra use. Store this level in the original
verification tag. No dependency listing in the producer.

Test arbitrary interval exchanges with unit cuts, marked
lap, both provisional orders. Compare every declaration
against full grammar expansion and every height against
a second method examining actual copy containment.
Census the exact level, same widths, same log widths,
max level, and number of active groups for different
partitions. Check whether a width-only decreasing
coarsening into ≤16 bins can avoid ALL internal edges,
per block and for all pin layouts. Compute the optimal
interval hitting set with an exhibited matching. Do
the same for lengths, isolating equal-length conflicts.
What is the price of finding this width threshold before
observations as opposed to tracking the level online?

CN b (conditional) · If confirmed, eliminate the patch
with LIFO commands **in** the destination. Keep multiple
independent heads per level and length class, constructing
directly in the verification walk. Links to the next hole
as a right-relative address in a word already occupied by
the current source. The level comes from the verification
operand. The only other storage for copies should be a
bounded number of heads. Include actual integrated held
storage, paid writes, delivery and full correctness,
against immediate, grouped and one-lane. Do not claim
that physical loan space is free. Continue with comparison
registration after a.

CN c · Which local attributes of a copy suffice to infer
a schedule without the dynamic observation? Merge all
copies sharing an immutable key then compute reachability
and the longest strictly increasing chain on the quotient.
Each edge means genuinely required strict precedence.
For any order-preserving simultaneous group assignment,
that longest chain gives an exact obstruction and a recipe.
Compare width only (including arbitrary nonmonotone),
unexpanded duration only, expanded length plus a bit for
zero initial weight, width × expanded, width × raw ×
expanded, prior two plus landing represented as destination
interval (where available). Also width × expanded when
requiring monotonicity in width and length. Quantify
per-layout per-block, actual marked union and union of
all three over the pin, relaxing advice freely within
the chosen set. Seek dimensions where even a bespoke
mapping to 16 antichains is impossible. For the monotone
case use an independent best path in coordinate dominance.

Equal length along a copy dependency forces the first
raw step of the containing definition to have weight zero.
Then the next step must be a literal, so the copy inside
cannot have zero initial weight. A tie bit removes all
such conflicts on these bzip2 layouts. Arbitrary weighted
exchanges need not have this property. Inspect every
equal case and any first literal where the provisional
cut could interfere. No implied physical timing.

CN a result · PASS strict widths, MISS 16 intervals.
./levels.sh && python3 levels.py >levels.txt. 61,830
complete random interval exchanges including 304,910
dependencies, then the pin in 3 layouts. All 1,969,838
declarations in the marked lap have flow exactly equal
to width, 5,413,897 repeated calls, 1,962,331 long uses.
All 2,507,784 dependencies obey strict width, of which
152,088 within the same binary width order, 22 equal
expanded length. Minimal exact dynamic schedule has 11
levels, width-only interval advice between 13 and 39 on
the large blocks, 309 jointly, 321 for the union of
all three layouts. Stabbing restricted to differing
lengths needs 747 in marked order across pin and still
misses equal-length dependencies. On line exact height
checked at every closure contributing a long use.

CN c result · PASS separation already on the marked lap.
./attributes.sh && ./advice.sh && python3 advice.py
>advice.txt. Keys (width,raw,expanded) require 21 levels
across all 431 blocks, even with arbitrary matching advice
on identical keys. All three orderings together need 27.
Monotone width and expanded needs 46 then 50. Adding
the exact landing brings these optima (arbitrary map)
to 11 and 14. At most 16 monotone needed per individual
block with no price for bespoke advice. All 52 distinct
definition-level equal-length arcs across three layouts
have a parent beginning with zero and dependency beginning
with positive literal. Exact graphs and witnesses checked,
including independent rolling grid for all four unions.

CN d · What would suffice between full landing and none?
Assign 11 or 16 ordered antichains. A free dictionary
from only width and expanded length permits one fixed
level per key. With a variable bit per definition we can
allow two. Seek exact minimum max number of possible
levels per key. Lower bound per key from disjoint feasible
windows [longest path ending at v, L+1−longest starting
at v], strict inequality for successive levels.
Sufficient by partitioning the exact dynamic height by
all contiguous cut patterns and residue classes, looking
for a fixed grouping. If necessary optimize the levels
adaptively using windows. Estimate overall number of
extra decisions if only a few entries need freedom.
Per-definition advice can depend on the whole graph,
so separate a schedule with advice from an online bit.
Also test the low b bits of the actual permanent landing
for b=1…20 at L=16 and the joint sharp landing target.
Use the exact graph heights, same controls and unions.

CN d first · ./choicelevel.sh. Min low landing bits
for L=16 / full landing result, marked 2 / 5, union 3 / 9.
At L=11 only 5,13 independent window conflicts force two
levels per key on marked and union. Allowing only a
function of exact height, two by a contiguous split or
parity have optimum heights 17 and 22 among these trials.
Full integer split results in choicelevel.tsv.

CN e · For a table of sets T_(w,n), one bit stores which
of at most two possible levels a closed definition needs.
The actual schedule can be obtained online at closure from
the first allowed slot strictly exceeding every child.
An exact test is that every directed path embeds as a
subsequence in the availability columns. A failed prefix
gives a positive clause over L−m+1 entries where m is the
number of vertices it visits. Can this reduce the required
advice from 7 or 8 simple measured classes to 2? Test
both directional greedy sweeps choosing the extra slot
for feasible intervals considering the entire remaining
path length as free, then a clause solver if needed. Seek
optimum at L=11 and 16 first, then live-key concentration,
sparse opportunities and constructive interpretation.

CN e result · Exact two options for every layout, even at
11 stages shared by the union, vs best fixed 27. No SAT
needed for existence. ./twoslots.sh && python3 twoslots.py
>twoslots.txt. Tables of one or two levels per (width,n).
In the chosen example 9,811 keys actually need both
levels and the less common assignments affect 82,809
definitions. Marked alone at 11 levels, 14,493 and
32,942. The full exact-launch decision uses the maximum
among physical dependencies, as soon as a source closes.
The table itself is advice prepared offline.

CN f · Can this advice be concentrated? Unify all declarations
sharing (w,n), except at selected keys allowed arbitrary
levels. Every path of L strict edges that uses some
identifications is a positive clause on the keys whose
identifications it uses. Multiple disjoint such clauses
give a lower bound on the number of keys needing freedom.
Preregister marked L=16 first. Measure critical support.
Attempt exact minimum including a recheckable certificate
against every smaller solution. Inspect L=11 then union.
Compare unrestricted number of levels at each free key
with two, and the physical cost of holding only bits of
resolved definitions as opposed to a whole dictionary.
Use exact qualification for whichever instances are
solved, and separate broader witnesses from time prices.

CN f marked L16 result · EXACTLY 47 of 38,052 keys
must be permitted to vary. ./minor.sh ./paths.sh
./greedy.sh then ./bargain.sh. Python bargain.py,
integral.py and forkproof.py on the marked target as
in the coming proof note. Replay with python3 keycheck.py.
1,229,929,047 violating chains of length 16 when all
keys are fixed. A 47-key solution and integer lower
certificate. If key (10,66) fixed, 101 forced path
clauses total weight 3058, max per other key 66. If
flexible, 99 clauses total 1088, max per other key
24. Both force ≥47. This is for arbitrary flexibility
at each exception. python3 restricted.py shows at
least three disjoint time windows on three specific
keys if restricted to the exhibited 47.

CN g · Seek the exact ONE-BIT exception count at L16.
For any key k and definitions x y z of it, combine a
path out of x, into y, out of y and into z. Assume
their other key identifications. If x must occur strictly
earlier than y, and y strictly earlier than z, k needs
three levels. Thus for binary choices the union of
the other forced identifications is a new positive path
clause. Generate these when necessary, seeking a feasible
47. If windows suffice but the basic solver stalls, try
solving the remaining choice problem by direct assignment.
Also seek how many EXAMPLES at the selected keys must
actually deviate from a fixed assignment in the binary
schedule. Can these exceptions be induced at zero
declarations of additional types? No universal claim.

CN g result · EXACTLY 48 keys at two options. See antichain.md.
The 47-key freedom optimum cannot also give the binary optimum.
356 integer witnesses, including two that force three different
times unless another key is allowed to differ. All 31 leaves of
the pricing tree require 48. A set of 48 reaches 16 with the
earliest available level assigned at closure on every definition.
Only 3,241 eligible and 79 late. With these exact 48, 77 forced
high by local windows and two more by disjoint residual switches.
63 changes with an arbitrary preferred slot per key was also
feasible in assignment search, not an online result. Separate
bounds at marked 11 require between 609 and 756 flexible
keys with any number of slots, joint 16 needs 195 to 265.
All certificates replayed (keycheck.py, bitcheck.py, bitdebt.py,
bandproof.py). Optional search recipes in reprice.sh.

CN b implementation choices, before timings. Use the actual CI
walk from weighted preparation plus the three arrangements. Let
each declaration track the largest level spent by its interior
in one stack byte. Replace the tag's high four length bits by
level−1. Low 20 source from the provisional right, next eight
low length bits, actual length already available. On each
long repeat the verification operand therefore tells which
level and hole chain to join. Write a single u64 command in
the first eight bytes of its own output destination pointing
to the previous head of its class. Drain in reverse issuance
order with K independent heads. Chronological overpaint only
into unclaimed space. Variable length and seven groups by
length, K=1 or 4. Common typed 32 B low, 8 B high pads for
loans. Keep only occupied length separate, retaining the maximum
initialized extent itself over jobs in all arms.

VM interleaved comparison. Arm 0 immediate and 1 prior grouped
without a level. 2 and 3 variable within levels, 4 and 5 with
length groups (K=1 or 4). 6 contiguous graded records in LIFO
order by level and length. Charge whole from shared weighted
preparation through arrangement, actual route, expansions,
CRC calculation, proof bind, emission and ordered consumer
on the provisional segments. Startup preparation of weights,
runs and open decisions supplied as before. Per-block order
shuffled, seven marked rounds, at least one each for both
provisional orders. Both alternatives checked in the latter.
Require exact births of every command versus external audit,
occupied storage, no link patch, expansion, every output byte,
all block and stream ends. Negative and synthetic exercises
including repeated equal lengths, zero and maximum weights,
mixed slots and resulting overflow condition where possible.
No physical claim. Compare whole runs and within the same
phase for all variants, no adding components. Can the footprint
win also improve the whole over both 0 and 1?

CN b result · [Occupation of future destinations](occupation.md).
No-patch chains: peak 4,692 B for the four-head grouped writer
outside the 900,040 B loan, versus 436,396 with separate
graded queues. 0.5448 write-phase ratio vs one head local,
0.9634 total 7/7, 1.0158 total versus stable ordinary groups
2/7 lower. No overall improvement over both controls. 84
complete passes and checked edge cases. Further work should
attack the dependency of the **production** of the holes.

## CO · concurrent discovery without a completed graph

Can independent paths issue first visits together, sharing
the same in-progress translations? Unfold the grammar with
a strict width test **before** consulting the memo. A step
that exactly fits a whole strip of the same width is always
a primitive. Calls go to strictly greater widths. A blocked
stack must point to an owner with greater current width,
so cycles are impossible. Need a proof justifying this new
equality rule independently of the order of first service.
Proposed proof via the acyclic precedence of equal aligned
strips along paths avoiding a cut. Then an owner holds the
entire physical first appearance, possibly in a different
lane. At closure normalize effects in that lane. No prior
knowledge of output order or path lengths.

CO a structural preregistration. Singletons, counting in L
order starting with zero, every s = 1,4,16,64,256,1024,
4096 plus primary. Ascending cut order, lanes take a new
path as soon as free. K = 2,4,8,16,32,64 slots, conflicts
serialized in lane order. Every round at most one action
per live slot. One action to start a cut, primitive or
first-open at a fresh strip, use a sealed translation,
close one frame or detect a terminal. If already busy
at a required wider strip, count a lost slot even on the
first such probe. Recheck in subsequent rounds. Separately
charge inactive tail. Seek the fewest extra cuts allowing
>=90% of the ideal K-way throughput of these actions,
relative to a **single cut**, on summed pin rounds. Give
no credit here for suppressed memory accesses or exponent
operations, price costs of cuts in later embodiments.
Measure maximum, empty and full calls, lane payload skew,
other-lane donors and dependence stalls. Require fresh,
sealed, scalar work, all translations, raw and expanded
length, counts and order identical to sequential single
cut. Validate path equality against direct walk. Also
try irregular schedules on arbitrary small exchanges with
several cycles and zero weights. No timing inference.

CO a result · [Concurrent discovery](convergence.md).
Coverage + strict width controls equality and excludes cycles.
All 42 parameter cells per block matched exact translations
and lengths. Small tests 111,111 random interleavings.
For K=2,4,8,16, s=4096,1024,256,64 largest tested strides
at ≥90% of 22,532,290/(K * rounds). 32 and 64 below. No
cycle price. K8 s256 put 75.02% of all long calls on a
different lane from the source. Over 144.55 MB in all such
reuses. Stalls only 2.81% yet a single wait of 4,194 rounds.

CO b · Bound a shared growing loan before timing. Give each
lane one partial page. The next page comes from a common
pool with a link to the previous page of this lane. All
older pages are full. Capture every source or completed path
by its left end at publication. Older pages remain where
they are. The grant is the 16 B weighted strip from BY in
marked order, no supplied terminals beyond primary, complete
body, call order, owner or storage location. Require dynamic
cuts from singleton IDs during setup. Preserve its 4 B
single, 24 B wide, 16 B per 64 raw rows. Overlay the normalized
CRC action carrying the physical end, using the high weight
field and spare length bits for state and raw mass. Short
effects directly supply bytes in that arm. Also test later
PCLMUL scan of real emitted bytes (Four). Pay through stream
CRC followed by the ordered fold with all seams. All arms
reuse the actual peak output allocation.

Try 4 KiB pages, K1 no additional cut, K1/2/4/8/16
stride 256, K4/8/16 stride 64, K1 no cut & K4/8
stride 256 in joint CRC mode and direct one-cut BY bound
control. Seven within-block shuffled VM trials after one
validation per arm. Compare paired totals, route,
verification, consumption and resident costs separately.
Can any interleaving improve total over K1 page or direct?
Check every byte, terminal, fold and CRC across all blocks,
compare round and wait counts to CO a in corresponding
arms, exercise page, zero width of output and weight extremes
with small artificial exchanges and run sanitizers. No
extrapolation to demand or CPU cost. Time occupancy on the
tested VM only.

CO b result · [Bounded joint loan](growing.md).
P8s real peak allocation 930,716 bytes incl guard and links
for stream containing 900,000 B loans. All 104 folds, all
schedule counters, raw and decoded checks, small tests
including 40k raw mass and empty outputs. P2s / P1s .97936
7/7, P8s / P1s 1.04546 0/7, J8s / P8s 1.02006 1/7. Best
median vs D 1.17237, none wins. No physical claim.

CO c · Isolate cost of two choices in CO b before timing.
Same BY grant, scan CRC, ordered read, direct and 4 KiB
pages versus fixed flat lane buffers in the same dispatcher.
Flat is a diagnostic reservation of 1 MiB per lane (guard
after the pool), fully initialized before timed repetitions.
No per-block advice or page splits. K1 single cut and K1,
K2 and K8 every 256th singleton. Check all round counts.
Second intervention K8 with both storage policies. Yield
on *arrival at next wide name* rather than after each
action, optionally prefetch its 24 B record, or keep going
until the path ends or a conflict arises. For this last
policy allow others to run at terminal even without a wait.
Seek whether the high apparent lane cost lives entirely
in the pages, whether reduced switching gives value and
if deliberate stopping and prefetching reaches direct.
Separate retained storage for each policy, same interleaving,
real preflight, seven paired sums on VM. No price transfer.

CO c result · [Dispatcher and layout](growing.md). All 120
complete passes correct. Flat8s/P8s .91668 and Flat8e/Flat8s
.92086, both 7/7. Flat8e/D 1.03289 0/7. Prefetch alone
5/7 versus identical wide stop. K2 again wins over K1
with same cuts. No median wins over direct.

## CP · How many *different observations* can one output require?

The BN pin alternatives show one late distinction matters
even given all widths and CRCs. To infer many compulsory
observations, find many alternatives with pairwise disjoint
**input** perturbations, every one changing most **outputs**.
For an exact local writer on the pin, adaptive or otherwise,
the probes for one output must meet all its witness supports.
Work with explicit probe widths. A bit price is not a line
price. An unrestricted reusable summary invalidates this
argument as a per-output cost. No physical lower bound yet.

CP a. First count the raw material. Swap any adjacent positive
singleton moves with each other. Require both orders positive
and no run merger, and both cuts safe in the actual raw
word under both possible wirings (different adjacent and no
pending count). In MTF the difference is an adjacent pair
until the next use of one member, not necessarily nearby.
The first such use toggles its rank by one and ends all
effects. Require every code width unchanged. Many such
outstanding differences can coexist if the two initial
positions and that one repair do not intersect any other
such triple of positions. Verify via full joint redecoding,
no full-cycle promise in this census. Price supports by
8, 32 and 64-byte aligned words using exact changed bits in
the file, collect candidates inside half-spans in raw output
order for later CRC reconnection. Count disjoint in code
support, then in single line, no quantitative gate. Compare
equal-lag crossings which would exchange two short words
without shifting the entire gap. Do not manufacture pin
speed estimates. All data here on 233 large blocks x1.

CP a result · ./payload.sh twins && python3 twins.py. Every
candidate preserves individual widths. 2,736,724 candidates
across all 233 large blocks, up to 55,335 per block. In first
run order greedily independent 1,384,599, including 1,229,454
wholly in one file-aligned 64 B input line. 677,680 in one
line with both endpoints in one raw half. Every joint change
reparsed, all widths and run boundaries intact for all five
orders. This alone does not ensure a single lap or CRC. 20,391
pairs of equal raw lag crossing chords within those accepted
in first order. Only 3,204 exchange words at most 128 raw
bytes long. Pursue actual CRC-preserving influence first.

CP b · Seek spatially separated supports in the real body.
Price contiguous probes up to 32 bytes, any alignment. For
each successive intervention require the first changed byte
at least 32 file bytes past the preceding last changed byte.
All other coded bits are public, as are headers, selectors,
widths, run boundaries, both CRCs and all other blocks.
Use exact changes, including remote MTF repairs. Count
affected output tiles of 1, 8, 16, 32, 64 and 256 B relative
to each block, last clipped. A fresh independent tile
procedure then needs at least the number of witnesses that
change its bytes, even adaptively, on the real input. A
shared answer invalidates that direct sum. Report also
per-tile quantiles and affected prefix. One group probing
once may affect many outputs. No actual chip timing.

First spatial screen before the expensive CRC matching.
Take earliest-ending compatible twists in file byte order,
allowing crossing alphabet lifetimes. Choose a decoded
partition into one interval and its circular complement,
m switches within each. A window of half of the endpoints
gives equal counts on both sides. Find a dense one. End the
support when the two budgets allow m=20,22,24 pairs each.
Check m binary switches against an exact tree count of
complete orders in the proposed halves. Measure possible
groups/block, require no single-lap or checksum success yet.
Aim ≥45 candidate groups/block median at m=22. Then choose
an actual bounded witness extraction. Report every failure.

CP b result · ./payload.sh separate; gzip -cn9 separate.tsv
>separate.tsv.gz; python3 separate.py. At m=22 there are
17,842 disjoint groups in all, 48..317 per block median 65.
Exact numbers of complete orders per side can be *one*
or exceed two million. Median log2 product 33.49, only
7,368 groups clear 34 bits. At m=24 median 37.14, still
only 12,905/16,365 clear 34 bits. Need actual matches.

CP c · Actual witness search plan. A pair of chords crossing in
a single lap may be switched together, preserving a single
lap. Record other crossings after performing both as a
binary Schur update. Decompose all complete rewires by least
chosen switch and its least *chosen* crossing neighbor. No
open subproblem has a dead subtree. Verify theorem and
enumerator against direct subsets and exact spanning trees.
At each complete order, accumulate zero-seed CRC effect.
Inner interval and outer including it as one atom have to
agree after normalizing by the new suffix after that atom.
For spatial groups try a growing earliest-ending selection
as in CP b. At each score ≥20 check exact tree counts before
deciding how many switches to test. Aim at least 2^34 pairs
of valid circuits when available. Internal subsets/pruning,
CPU limits and match policy to be fixed after a pilot. Public
projection grants all unchanged bits. Use arbitrary precision
bitset or small m. No performance claim for the search, which
produces counterexamples to grant restrictions.

Pilot zero-based large blocks 1,3,5,7,9 and 270 (if large).
Can a few central moves and a few dozen toggles suffice in
one spatial horizon? Check the enumeration with completely
arbitrary tiny chord patterns, transmission identity through
the parser and the unchanged CRC in the real selected pieces.
Report nulls, group horizons, fraction of every width with
changed values, and use timings only to set resource limits.

CP c result · ./spatial.sh; python3 spatial.py. 5,117 small
graphs, 8,225,066 assignments, 595,555 single, exact kernel,
traversal and tree equivalence. Six pilot blocks 539 groups,
527 distinct original-CRC full-length alternatives, 12
unsolved. 298 in block 270 alone. Median 22..24 flipped
twists per success. Changed 32 B tile counts first five
blocks 1.145..1.293 million each, 7,967,458 on 270.
Original streams restored after every run. See spatial.txt.

CP d · Freeze pilot choices on all 233 large blocks before
any full extraction. Charge all misses, no escalation. Sort
by latest changed byte, earliest then L run. Require 32
file bytes from the previous last through the next first
changed byte (distance >=32). Accept disjoint code triples.
At successive horizons maximize count in the half-endpoint
circular window. At 20 or more internal per side take all,
above 26 shorten to up to 26 highest positive crossing
degrees per side. Stop when both tree counts ≥2^16 and
product ≥2^34. Restart the current group without emission
when failing at score 40. At most first 130,000 full inner
orders into a table and 260,000 outer, stop on a nonzero
exact match. No bias correction, no redo. Three CPU shards
on the VM. Commit the run indices for every successful
witness, recording every attempted group and failed horizon
count. Do not commit altered files.

Replay from pin independently of the choice search. Require
the original every header, selectors and bit widths, RLE2
digits and L boundaries, actual single complete lap and
stored block CRC, decoded length, stream identity and exact
unaligned 32-byte support separation. Cross-check with
libbz2. Verify generation of the canonical P wire against
the #3053 stand-alone reference on the unmodified pin.
Price affected aligned tiles relative to each block and P
field array (pool, operations, count cursors), widths
1,4,8,16,32,64,256; at the P boundary include mismatching
end lengths explicitly, no free prior growth decision.
All tiles in the pin, even if results do not establish a
high price. Joint writer and reusing a prior answer are
outside the independent-tile model. Report exact access
counts. For scale only, ten 4.905 GHz clocks with a relaxed
two probes per tick throughput or at most one completion per
four ticks per core; report 83.88 and 44.1778 crossings and
obligations conspicuously. These are conditional clock
conversions and not target measurements. No conclusion about
payments for repeating identical data within one invocation
without a no-reuse premise.

CP d replay details, search in progress. In addition to
the fixed groups compute 4 KiB and whole blocks as reuse
controls. Separate the subsets preserving all three exact P
lengths. Otherwise compare pinned tile values including their
defined suffix if the other array ends earlier, never charge
its excess beyond the pin. For a lower bound even without
fixed tiles, require only that the committed value of each
pinned byte has a set of sufficient payload probes on that
transcript, and that a single probe can cover at most b
such bytes. Assign each differing byte to a probe intersecting
the corresponding witness. At least sum of ceilings of the
differing byte counts divided by b probes. For this version
conservatively use only common positions. Sufficient sets
can overlap without limit other than b. The model can also
cover adaptive independent emitters with a maximum output
size and no retraction. Arbitrary pin-dependent advice is
a very different question. No separate component timing
can be added to a converted clock bound.

CP e · What if P array sizes are public? First analyze the
cost of each reconnection without compiling P or its letters.
The thin singleton step before every pivot ensures the thick
partitions never change. Put a reset before each qualifying
thick island, just after it and at the start of the block.
All reset positions belong to the raw letter after them.
In each stretch the number of literal-spelling launches is
the number of 32-byte chunk starts that are not count bytes,
plus each in-chunk byte just following a count. Thus only
the incomplete first and last parts of any joined slice
ever require a new phase. The reset list, count locations,
original launch counts between consecutive resets, and raw
cut ranks suffice to determine the length exactly. Check
against every successfully compiled CP d assignment and
adversarial joined slices before selecting by this condition.
No inference yet about the price of making this information.

CP d search · 15,597 certificates among 15,934 attempted
horizons plus 579 exhausted growths. 40..298 median 57 per
large block. Extraction source probegrid.cpp and probegrid.sh.
The running scratch executable initially used a temporary
basename also used by an older screen. Restored the older
sources byte for byte before any commit and recompiled that
tool afterwards. The running trial continued from the same
binary and command and only its completed receipt names were
moved. See probegrid.txt and raw indices. Verification in
progress separately.

CP f · Preserve sizes at the *switch*, not just at the
full checksum solution. The predicted full CP d histogram
is strongly asymmetric, mode −6, only 1,065 equal. Suppose
each affected gap of literal commands sees just one port.
Switching that pair exchanges the ends of two gaps. No
other active switch can affect their inside. Test first
that neither gap contains a count (relax later), then
require the same sum of ceilings at 32 bytes after the
exchange. Stronger: preserve the multiset of gap lengths
itself, hence all physical chunk widths simultaneously.
Classify by equal suffix length, prefix length, residual
phase, zero-net command and non-neutral. Also allow two
unrelated switches balanced by *opposite* signed effects.
Measure before full solver. Greedy code-disjoint switches,
gap exclusions within each attempted spatial horizon.
First census on the full pin and each CP d witness. How
many perturbations can leave every array length fixed,
possibly with unchanged physical word inventory?

CP f census · ./samegaps.sh; python3 samegaps.py. Of
2,736,724 switches, 2,682,221 distinct count-free gaps,
1,898,517 zero-net, 771,359 lose and just 12,345 gain.
1,019,748 preserve the unordered length pair itself.
991,194 have the same right extent. At fixed score 22,
spacing 32, greedy separate gaps in each proposed group,
this last constraint leaves median 29 groups, range 17..104.
No CRC test in these censuses. Across CP d, exactly 6,166
of 15,597 have no gap interference, forbidden count or
within-gap switch. All agree with the local sum. 591
assignments switch only equal right extents.

CP g · Can we give away *all the spellings*, even in literal
regions? Require equal raw extents from the switch to the
next island and identical raw bytes over this distance.
The literal segments must then survive as fully spelled
atoms in the output order, even though they are separately
packed in P. Try admitting repeated hits in a gap since the
remaining spelled tail at every port is invariant. Consider
granting, separately, all prefixes of length k+1 at every
rank. If a switch identifies two starts with k equal
letters, arbitrary additional such switches should preserve
the entire family of these local observations by induction.
Price the census for k=0,1,2,3,4,6,8,12,16,24,32,64,128,256
then select economical feasible strata for full CRC proofs.
No target timing or general claim.

CP g census · ./inventory.sh and python3 inventory.py.
399,064 switches with exactly matching suffix through
the next thick island or finite end, 194,239 nonempty.
At least 16 shared upcoming raw symbols leaves 377,373
switches, 3,343 score-22 groups. With 128 it leaves 139,971,
1,195 groups on all 233. With 256, 113,097 and 921 groups
on 232. These are candidate groups before valid orders.

CP h · Freeze three full spelling trials with k=16,128,256,
using CP d horizon and budget on exactly those candidates
with identical literal gap suffix and additionally k identical
**annotated** cyclic steps (raw, thick membership, count
status, true output byte if emitted and expanded length).
Require the same spelling atoms at *each original beginning*,
including their count lists, every receiver's first k+1
annotated steps unchanged even on joint assignments, every
P array size, p, selectors, code widths, CRCs and same
coverage. No reset tag in the cyclic k-step grant. All real
certificates validated independently. Price actual input
observation counts and retain failures. Need not assume that
all witnessed alternatives can coexist where the full lap
or CRC is concerned. No target timing.

CP d replay and e complete · [Proof and limits](separation.md),
[extents](extents.md). All 15,597 full alternatives survive
separate bit, position, lap, libbz2, expansion and block checks.
Equal sizes in 1,065 on 233 blocks. All length predictions
verified. Check scope correction for a moving initial boundary.
Per 32 B independent tile ≥63.14866 probes for output and
65.19509 for canonical P, rounded means. For propagation
limited to b=16 committed bytes per probe, even if locations
change, P requires ≥258,893,151 probes x1 on shared positions.
One per four ticks per worker on ten 4.905 GHz clocks makes
84.45037 ms ×4 if no reuse across invocations. Throughput
cap of two per tick makes only 10.5563 ms. Conditional.

CP h · ./viewgrid.sh 3, ./viewproof.sh, python3 -B viewproof.py.
Initial replay added an extra full-word annotation check
to the promise and failed on block 93. Differences exactly
bit 8, the thick test inside the literal region, not the
classification it induces. Retain observations and require
explicitly that both starts are literal and each difference
lies beyond promised depth. Also report the stronger subset
preserving every full-word flag. Never add across depths.

CQ a · How much local spelling would actually suffice?
Consider only raw cyclic words with all (d+1)-grams given as
a multiset, all rotations sorted, and a common primary.
Drop external header, checks and expansion conditions for
this converse. If at least one edge type (d+1)-gram is unique,
choose one fixed such occurrence as *last*. Vertex types are
d-grams, visits increasing toward this cut. Conjecture an exact
criterion for a unique cyclic spelling. All but each vertex's
last exit must have a common type. Whenever a vertex has
multiple exit types, no vertex visited strictly between its
first and last visits can have a later visit after that last.
Compare with all binary necklaces through 15 and ternary
through 10 and every permitted anchor. Independently implement
the final-exit tree exchange test. Treat no-anchor cases as
out of scope unless covered separately. No timings.

CQ b · Use this to search for the shortest unique window on
every pinned block, binary search from the first unique edge
up to distinct rotations. Retain the obstruction at the
preceding length when available. Compare to longest pair
overlap and CP h grants. Check by constructing a different
complete cyclic order with the same prefix multiset at the
preceding length and decode back by the changed BWT using
that same primary. This last check concerns unrestricted raw
words only. It need not be legal under the compressed header.
Seek a direct converse constructor without supplied order.

CP h complete · [Observations](observations.md).
1,885/1,938, 501/515, 341/354 at 17,129,257 annotated
steps, covering 233,209,175 of the large blocks, respectively.
The stronger full internal flag grant removes two at 17 with
no coverage loss. Independent replay with the strengthened
exception assertions reproduced every row exactly.

CQ b correction · First large run stopped on the upper endpoint
assertion. Distinct d+1 words make every **edge** unique,
which does not force the cyclic order. Two interleaved
repeated vertices remain possible. Use d=max_lcp+1 where
every vertex is unique (clip d to n−1 in the singleton case).
Record how often the weaker upper fails, and check a smallest
example exhaustively.

CQ a,b · ./unambtest.sh, ./unamb.sh, python3 -B unamb.py.
Both detectors equal exhaustive truth for 1,325,935
choices. Three tiny widths exactly 1. Every other
preceding window length witnessed by a changed complete
raw lap, all sorted windows checked. Large 254..10,527,
median 3,665. Unique vertices at the threshold 209,330,655
on 209,697,662 raw steps on the large blocks, only 481
branch vertices. Every constructed preceding witness differs
in 2..6 L positions. Weak upper fails on 11 large and
71 small including tiny words. Re-read counts from unamb.txt.

CQ c · Is ambiguity witnessed by a bounded change in L?
Take every primitive binary necklace through 17, ternary
through 10, all lengths, not just anchored ones. Classify by
the unordered multiset of length k windows. Price minimum
Hamming distance in L from each original to a distinct
primitive necklace in that class. Also price connectedness
of the class under edges of length ≤2, ≤3, ≤4, ≤6.
For k fixed, equivalence means L labels can be shuffled
within each (k−1)-prefix interval. Conjecture four suffices
to witness ambiguity or connect the class. Require complete
original occurrence ranks and one lap. No compression or CRC
conditions. Retain the first obstruction at each step.

CQ c · ./lchange.sh. 102,859 ambiguous occurrences
in 14,967 primitive classes, every class connected by
Hamming ≤4 in L. 12,539 disconnect at ≤3, binary length
six already sufficient.

CQ d · Strengthen. Conjecture every class is connected
by edges consisting of exactly two adjacent transpositions
of unequal L letters in the given (k−1)-intervals. The
intermediate L has two cycles, then returns to one.
Test same exhaustive scope, plus beyond where feasible.
This would make the exact threshold a maximum over pairs
of nearby or crossing gaps at L run boundaries. Seek proof
via paths through columns, eliminating high cycle-count peaks.

CQ d · ./adjacent.sh. 459,828 ambiguous necklace and
length pairs from 61,491 classes, binary through 19, ternary
through 11, quaternary through 9. All connected by two
adjacent swaps with equal requested contexts. Removing
overlapping pairs isolates 46,814 members.

CQ e · Prove connectivity by eliminating high peaks.
Height is LF cycle count. Two adjacent unequal L swaps
connecting distinct pairs descend compatibly. If their
three overlapped letters are u v u, follow the two u
occurrences through stable LF until the first disagreement.
This exposes a third descent in the same orientation and
disjoint from both. If all descents connect the very same
two cycles at height at least three, a third cycle must be
an identical copy. Commute the original descents to the
opposite peak and use that copy to bypass it. Verify the
local argument at every peak of every binary column through
14, ternary through 9 at every relevant k, including ties.
Derive and cross-check a direct exact primitive threshold
from overlapping triples and strict crossings among
adjacent gap chords weighted by rotation LCP. Test on the
pin against CQ b, construct minimal witnesses as changes
to the actual L. No claim on a fixed compressed header yet.

CQ e scope correction · The first local peak checker also
demanded a bypass on disconnected supports. Binary 010111010
at d=3 has one isolated constant cycle and two ways to join
the other two. No one-lap completion, hence no such bypass.
Check that support is connected as it must be on a path
between one-lap completions. Retain this exception.

CQ e additional checks · For each maximal gap witness choose
overlap first if tied with a strict crossing. Check the old
versus new raw word at the actual primary, all changed L
cells, all run boundaries. If the boundaries agree, measure
how many also retain every coded width when re-encoding with
the real MTF and books. Any failed obligations disqualify
direct use as a compressed alternative. Require no changed
input or magic bit in this raw existence study.

CQ e · [Proof and recovery](gaporder.md). Verified 475,396
peak pairs of descents at height at least three,
including 117 opposite peaks with identical copies.
Direct weighted crossings and overlapping triples agree on
all tiny classes and all 431 independent thresholds.
Large preceding witnesses use exactly two swaps, 2..4
changed cells. 67 preserve all run boundaries, 12 also
match every MTF width, finite parse and CRC unpaid.

CR a · Allow variable-length or completely nonlexical-in-the-text
choices of order information. Retain only a partition into
contiguous ranks, the multiset of L in each interval and
the primary. Also grant that this is a single primitive lap.
Assume for each interval and preceding letter, every occurrence
in it maps by LF to a single interval. Are small such objects
capable of specifying a unique message? The two-swap theorem
suggests nearly all rank gaps must be kept as boundaries.

Each gap with equal neighboring L letters maps injectively
to another gap by LF. No circle for primitive input. These
chains partition all gaps and each ends at a run boundary.
Every free gap forces its entire suffix free by the assumption.
Two free terminal chords cannot cross. Weight each by its
whole chain length. Upper-bound the total free weight by
partitioning cyclic phase with a complete repeated bisection.
Assign each terminal chord to the first split separating its
two lap positions. At one split a noncrossing subset has
opposite monotone endpoints. Price an exact maximum-weight
subsequence allowing equal endpoints. Drop interactions between
splits. Use the minimum of four such bounds for marks at
quarter-lap spacings per block. Validate at every partition
on all primitive binary necklaces through 11 and ternary
through 8 including non-prefix partitions. Price a raw upper
bound on possible free gaps on each of 431 blocks. No
unconditional cost follows. Classification cost of discovering
the partition is free. Do not infer one physical action per
interval. No clocks.

CR a result · [Selective rank information](uncross.md).
./uncrosstest.sh, ./payload.sh uncross, python3 -B uncross.py.
All 389,213 partition cases checked, 67,130 closed and
30,405 closed and unique. Pin 431. At most 76,152,244 free
gaps. At least 133,554,313 intervals and 14,115,309 fixed
L-run boundaries if these closed histograms alone determine
order. The objective is a conditional description count.
No cost per interval, no actual timing and no claim of
tightness. This completes the preregistered CR a check.

Owner-requested overnight pause received 2026-12-13 00:40 UTC.
No follow-on cycle started. See README.md for the exact
resumption point, validation priorities and readback status.
Wait for explicit owner resumption.
