# LF samples for independent output

## Entry, 24 December 2026, before measurements

Claim `decoder-composition--lf-text-anchors`. Freeze at
b48edda38aa1e0ad51d221862831153ac2708dcf, shipped default features, locked
release, same executable and target per pair. Research only. The old ideal
matrix is stale. Use the shared cost map (0.5.35, 10t_direct, default
composition correction) for scale, never as physical confirmation.

Starting points are [Kempa §5.1](https://arxiv.org/pdf/1712.04886) and
[#3872](https://github.com/lmmx/mibz2/pull/3872) at ecaa416b42f140911c8e5e1849ad7215b77502ec.
P scatters after ranking each retained visit, Q takes n hops before copying
phrases, S pays per-piece CRC. K constructs bands. Preserve those stops.
Here a sample is a row *at a specified time* and segment order is given by
time. No per-row offset, dictionary repacking or assumption of one cycle.
Compare psi-closure-decay (powers on retained rows), segmented-inplace-lfk
(dense table), section-slice-projection (context trie), selective-partial-contraction
(pruning), chase-lane-drain (more row-spaced sentinels). The first test uses
full-column powers built on intervals, with independent positions in text
space, a different operation from all five.

Budget through 09:15 UTC 25 Dec, at most 6 local CPU hours of experiments,
12 distinct designs, 12 paired screens of up to 16 rounds each, no new
machines, no production changes or unearned queue. Repair void instruments
and record reasons. Use exploratory checks, retain code, raw results, pins
and disassembly checks. No physical screen unless a paid exact contender
earns one and all queue rules hold. Stop a mechanism when measured costs
consume the available room or a prespecified optimistic screen fails.
Continue different mechanisms while there is a credible way to pay.

### Contract and decision

Control is the fresh contiguous whole-output attempt underlying
`decode_parallel` with ordinary fallback. Never compare against the stream
route when quota would select it here. Measure from compressed slice to
returned fresh Vec, all block routing, construction, queries, RLE1, first
touch, output, CRC and final validation included, destruction and external
byte comparison outside. Primary ×4, 4 workers on this VM, 10 on target.
A 5% reduction in median paired wall is material for this study. Any viable
smaller gain is separately reported. Require exact bytes, lengths and block
CRCs against independent bzip2, stream checks and unchanged errors on
malformed differentials. A declined fast path must restart exactly. Keep
peak scratch, persistent state and fallback work visible. No CI or VM
result qualifies production. Physical screening requires paid median ≤0.95,
at least 8 wins in 10 balanced pairs, no reversal on unseen blocks, a
credible i9 account and no known safety, memory or guardrail blocker.

Inputs from bench-data 21f17ee6f953542e4b5af5fb3642739f47c90245,
bench/wikidata.json and bench/wikidata-distinct.json with verified SHA-256.
Explore on first 117 Open blocks of the primary file in stream order.
Predict separately on last 116 and zero-based blocks 3276..3531 inclusive
of the distinct dump, outside #3872 c00. Freeze designs before those tests.
No aggregate feedback tuning. Test arbitrary small columns and every mark,
periods, tails, expansion across cuts and malformed cases. No routing by
corpus, block number, CRC or compressed bytes. Oracles may use supplied
data only with explicit accounting and labelling.

### First screen

Give LF sampling perfect output and free interval setup to establish
whether there is budget for an exact reference. Removing even just chase
at fixed output saves up to 170.57 core-ms ×4 in the planner (control
146.81 ms wall, kappa 0.104), more than the 70.6 core-ms needed. A full
replacement can also replace pass 1, elimination, wiring and word dispatch,
but must pay for its own consumer. This licenses the interval reference.
Count translation pieces and labelled pieces at powers 1..256, dense and
singleton widths, probes, and input runs. Include the cyclic remainder.
Predict exact labelled powers exceed retained row count by step 4 and
exceed half n at 32. At each power compute break-even per final record
and per serial probe granting all other work free. Also price a deliberately
optimistic explicit table at 0.294 ns per interval (provisional wiring price)
and 1.33 ns per probe (#3872 L2 MLP), one final layer only, then actual
construction layers, queries, emission and checks. These are sensitivities,
not universal lower bounds. Reject an explicit design failing even with
output supplied for free. Separate construction from query failure. Try
adaptive or shared construction if the free-consumer envelope survives.

## A. Exact interval doubling on training

Source 0bfdf10034aa927bcf57a766a647d4172add31ba. The moonshot feature
only exposes the run records. The attempted trace build kept them private,
and a missing /usr/bin/time prevented a first launch. Neither produced
census data. The successful instrument used shell time, 53.497 s elapsed,
50.039 user and 3.308 system, one thread, on the shared VM. Each step
validated emitted input to RLE1, final bytes and CRC. No dense reference
data enters the constructor. Timings are component diagnostics, not
matched whole calls. The oracle preparation outside the clock includes a
plain inversion for comparison. The 117 inputs total 105,298,817 rows.
Both size predictions failed. At 4, K/n is 0.1089 versus m/n 0.1239.
At 32 it is 0.2764. Even forgetting labels only reduces that to 0.2689.
The gap between the final-only and full-doubling estimates merits a
different builder. Explicit two-sweep squaring with per-byte predecessor
emission stops. Even its cheapest sum at 4 costs 33.99 ns/B, 9.97 setup
alone. Keep separate the VM and the target prices. The latter permit
0.585 ns/B if spelling stays or 0.919 ns/B for a complete replacement
including stores (first touch, RLE and CRC reserved). The composition
correction raises the 5% savings requirement to 84.38 core-ms.

## B. Freeze a sparse cut builder and a consumer before their counts

A cut born at a run start can be moved backwards until the preceding cut
or a horizon. No sort or repeated doubling. Unlike #2561 and #2576 the
target is a fixed number of text steps on the whole domain. Derive the
length-t translations and shared tokens by following newly cut paths.
Test widths 4, 8, 16, 32. Predict the direct builder will beat the time
of squaring at 16 and 32 but neither will afford the 5% envelope. Require
the same interval count, entry/exit rows and emission. Test a more
generous oracle first: supply all mapped row/token pairs for just those
pieces that the marked trajectory uses. If even the smaller information
product costs too much, avoid additional generality in the paid screen.
One bounded training pass per instrument and one reserved confirmation,
component times diagnostic only. Scalar run-space walking (#ground-up)
is not a sufficient consumer. Use the jump to get the entire token.

## B. Training readback, then C and D registration

0678386705e3ec3ec6a218773f738814f5d9cfa2. One pass, 13.53 s elapsed,
13.16 user, 0.31 system. All counts agree. The sparse builder costs 14.57
and 28.56 ns/B at 16 and 32 against 27.68 and 44.70 for doubling, on
separate runs. Minimum complete component sum 14.52 ns/B at 8. Stop the
unconditional token map for performance, retain as the exact reference.
At 32, only 0.0169 n of 0.2764 n tokens are used. That difference warrants
a construction using only aligned subqueries. The oracle of touched
tokens is a structural opportunity, not an executable saving.

C. For a lazy binary decomposition of a 32-step jump count distinct
labelled subqueries at every level and mandatory leaf calls with perfect
memoisation. Also measure an oracle of free *top-level* position queries
versus the actual output writer and a free token table with paid queries.
Any real lazy split must discover both halves of every first-seen token.
Test a stronger alternative allowing nonuniform binary splits via a lower
bound on visited subproblems. A recursive pointer implementation requiring
at least 0.9192 ns/B just in serial lookups at an optimistic 4.45 ns
(#3872 serial random price, sensitivity only) will not be pursued. Compare
also 1.33 ns, diagnose headroom if the serial dependence can be removed.
One count pass per split, up to two alternate constructions if justified.

D. Paid reference and position oracles in the direct call. Use a disposable
archive overlay at the base pin. Change only large run blocks after
front_compact; use the guarded contiguous plan, normal fallback, RLE1
plan and destination writer with CRC intact. First use T=8 from the
training screen, plus T=32 testing relative reach. Oracles supply T=32
tokens and/or sampled indices by input block index (oracle only, never
paid selection). Precompute only before the timer, retaining distinct
block tables, never sharing lookups from a prior call for the paid arm.
A tighter oracle keeps the real constructor and supplies post-edit
contiguous segment starts in the current topology, testing whether
eliminating page scheduling, sentinels and the intermediate global tape
can give positions any value with the current backend. Keep output
writes and validation real. No timing claim on a supplied arm.
Freeze ten paired rounds of fresh ×4 vs control on the direct route per
comparison, including complete byte checks and direct use witness.
For training-only tuning use a training prefix and reserve the full grid
for the locked arms. Keep reports of VM timings descriptive. Any mismatch
voids the instrument, investigate and repair. No physical claims.

## C. Readback and E. Adaptive extension

885a702ae, training. All marked periods n. Counting aligned keys,
perfect memoisation of uniform binary splits gives 0.353108 probes/B.
For every parse of the separate ≤32-byte segments, including different
choices on different occurrences, even a fractional relaxation requires
0.226184 probes/B (lower.py). At 4.45 ns/probe these alone cost 1.5713
and ≥1.0065 ns/B. Stop serial binary discovery at that price. At 1.33 ns
they are 0.470 and ≥0.301 ns/B. This is not a bound on a batched builder,
a packed multiple lookup or a variable-length covering parse.

D initial screen at d3cb7dcf5 and harness 0ad7681bf. Controls vary
substantially with the VM. The supplied-address writer (4) is promising
but noisy (median 0.8795, 8/10 wins, second to ninth 0.6696–1.3145).
Restoring just rank queries (3) loses all ten pairs, median 1.9369.
Supplying addresses at 256 retained codes after edits (5) loses 9/10,
median 1.1641. Keep those controls and all thresholds unchanged. This
points to variable-step queries and removing the dependent rank.

E, freeze before adaptive data. Do long extensions only on repeated
pieces. Split an interval's translated image at run boundaries and
continue a child if its width is at least w. Merge consecutive narrower
siblings into a single jump on their parent, omitting the last step.
Allow a second policy granting each narrow child the next step at the
price of a record. A row is never duplicated, decisions use no knowledge
of phase. Contrast #2576 and monochromatic-composed-jumps (section hits
and derived-column spelling), the delimiter-return containment forest,
and selective-partial-contraction (fixed context). Here the consumer
is a variable stride, time-ordered sample path directly on raw rows.
Also test the dual direction (backward on closed marked tours only).
Horizons 8, 32, 128; widths 2, 4, 8, 16, 32, 64 and unbounded (one
action per base run). Oracle first. Estimate at 4.45 ns per serial
jump, 0.294 per built record, 0.294 per examined child (optimistic
provisional lower scenarios, not proofs) plus 0.10 ns/B as optimistic
store charge. Include the entire history of construction, even work
discarded before output. Predict narrow-child extension lowers probes
but fails at 4.45. Compare free construction and a 1.33 ns alternative.
A cheaper point earns a run-fed implementation with arbitrary-mark checks.
If both fail, test nonuniform covering or a move-table consumer before
shelving the opportunity. Choose per direction by least total training
cost (ties smaller horizon, larger w, prefer merging). Freeze before
held-out. Cap at 30 CPU minutes for this census, and 40 for related
paid kernels. Full calls remain the decisive test.

## D continued, F. A variable-length covering relaxation

At stride 8 including all work the paired whole-call ratio is 5.7979,
0/10 wins. Direct use on 932 blocks per call, same 838,800,784 bytes.
The reference is a scoped stop. No scalar implementation of eager
all-row token materialisation is justified by that arm.

F, before new data. Is the E policy the obstacle, or is it building a
prefix trie in the first place? On a primitive orbit, for a start at text
position i, let W(i,j) be the width of its labelled translation at
length j. Even an oracle allowed to divide text into arbitrarily spaced
segments of lengths up to H must pay at least 1/W(i,j) of a prefix
extension for each j up to the segment length when using a prefix trie
with one extension per distinct labelled *source interval and depth*.
No two occurrences in a primitive traversal use the same row. Also
charge 1/W(i,k) for the terminal record at length k and one real query.
Minimise over *all* segmentations by shortest path. Give it the phase,
all intervals not touched, and the choice of cuts for free. This is a
relaxation, not a decoder. Direction reversal on a primitive full orbit
has the same full-window widths but different prefix costs. Separate
prices for root posting (0.294), terminal (0.294), store (0.10), probe
(4.45 or 1.33) and non-root extension (4.45 or 1.33), ns. Also test
8 ns for both dependent operations. H=32,128. Downward fixed-point
rounding. Scope excludes suffix sharing, jumping an entire unary chain,
and computations that do not construct every prefix. Predict 4.45
sustains room under 0.9192 ns/B on training but 8 does not. If so,
identify a way to share lengths or batch the dependent operations.
Check toy against exhaustive segmentation. Budget 30 CPU minutes,
training then unseen, no physical spend.

## D final and G. Overlap support and direct addressing

The fully charged 32 arm finishes at 10.7372× control, zero wins.
The same direct branch executed 932 substitutions per call. Machine
code audit in data/code.txt. Both arms enter the same attempt_budget,
shared front and checked output. Current default generic x86-64 does
not select hardware POPCNT for Rust count_ones. Neither scalar
candidate nor control has a special compiler target. Program::emit
and independent call the same AVX2-dispatched spell_program_page and
CLMUL CRC. The supplied-only controls are for opportunity, not a
time subtraction. Peak RSS includes the expected output and all
untimed supplied tables. A true optimizing effort must remove both
the serial rank cost of 3 and the setup of 2.

G freeze. The full entry word volume at 32 is 8.846 n bytes on
training. The existence of a continuous word path in B suggests a new
representation: save each newly born row only once in short gap lists,
chain them by the base cut reached, and slide the t-byte window into
one shared path. A component of k starts needs k+t−1 bytes. Training
therefore predicts 0.4184 n bytes at 32. One gap pass plus tail
initialisation should replace B's two passes of K rank probes. Keep
the tape exactly t−1 bytes longer per seed, including wrap on cycles.
Unlike derived-column-move-structure this is the full marked column
and token addresses are not first-return band IDs. Test two consumers,
rank by cuts, then direct dense addressing of only the jump and tape
offset, charging its n stores and no input row walk. Test 8 and 32
under the same sparse output contract. Include an explicitly tagged
matched POPCNT compilation if the generic software count dominates.
Oracle admission: 32 needs ~0.423 n random base probes, 0.276 n record
posts and 0.03125 n queries. At 1.33, 0.294 and 4.45 ns respectively,
plus 0.10 for output this is ~0.883 ns/B, little room even before base
setup. 8 is close to the boundary too. Predict product shrinkage and
failure on paid time. Stop direct density if its construction outweighs
query savings. Same 117 training and two unseen sets. At most 20 CPU
minutes, one paired 10-round subset on training for timing parity, no
claims on hardware from it. Only advance a sub-1 ns/B result to another
whole-call grid.

## F, G readback and H. Prune by width at birth

F training, 53c2611b9. At H=128 the optimistic charges are 0.56585 ns/B
forward, 0.58713 backward with the 4.45 tariff, rising to 0.93485 and
0.97269 at 8. Both predictions hold. This does not prove a machine
price. The stronger reason to change mechanism is how many depth
extensions are billed even if the final table is small.

G, 059363cac, all 117 and ten rounds of the subset with id <24
(14 Open blocks). Both generic and explicit +popcnt builds (paired
within each). The compact tape has 0.19259 and 0.41838 bytes per row,
including seeds. Dense direct posting and query together lose to
rank in the paired median by factors of 3.77 and 5.33 generic, 4.46
and 5.92 POPCNT at 8 and 32. Stop the dense variant and eager G
at both horizons. Check overlap-code.txt. Generic sample loops have
two software masks in each rank version, hardware variants use the
instruction. Same build for both sides. No causal cache inference.

H. New construction, before its data. Use E's narrow-child extension
policy. Instead of traversing all active prefixes, propagate only cuts
backwards in generations, ending a chain when its previous-generation
parent width is below w. Test whether the pruned set, adjacent birth
depths and shared variable windows are sufficient. Prove and check all
starts including malformed/multi-cycle columns. Predict equality to the
E extra policy including exact children promoted on the same generation.
Oracle: F's 4.45 model has room, E's partial counts favour (32,8) and
(8,4), and G shows full overlap reuse. Compare both of those and a
long adaptive horizon (128,16) to the frozen E choice. Do not alter
the E scoring or retune H. Predict fewer base calls than the E child
count at 32 and 128, but too much serial index work. Measure construction,
actual queries, complete output, RLE1, CRC, scratch. Independent contiguous
pre-RLE segments with bounded overhang by a token. Use P from the mark.
Advance an exact result under 1 ns/B to another paired fresh grid.
Otherwise test the surviving component separately if justified.
Limit 30 CPU minutes. Reuse these configurations without change on the
disjoint split and the distinct tail. No timing credit for a lower bound.

For the remaining unseen screens, keep every input pin from the initial
freeze. To avoid re-decoding 3276 unused blocks on each diagnostic,
use a bit-preserving suffix from the original dump, verify its decompressed
bytes against the tail of the hash-checked reference. The last 116 Open
primary blocks are reserved for per-block predictions. They participated
in D's aggregate whole-call grid. The distinct tail has never been used
to design or time an arm in this study. E evaluates only the winning
training policies on unseen blocks to keep its CPU cap.

## E, H training and unseen protocol

E used 584.5 CPU seconds at c7b8a0fbd. At 4.45 the training charge
passes on both orientations, a failed prediction. For P the selected
policy is 32,8,extra. The charge is 0.8303 ns/B for 0.11676 probes,
0.21208 records, 0.50456 examined children per row. At 1.33 choose
8,4,extra. With free setup choose 128,2,extra. The reverse selections
are identical. Freeze those six plus H's third P check (128,16,extra)
in data/choices.tsv. Retain the same budgets, thresholds and input
ordinals. E's reverse arm is still closure-conditioned.

H passed all marks of all binary columns up to length ten and ternary
up to seven including nonclosing examples, and bit-directory boundaries.
It matches E's counts exactly on all three policies on every training
block. H needs only 0.230 and 0.312 base probes at caps 32 and 128.
Including all work after receiving runs, the 32 diagnostic costs 26.79
ns/B. Even query alone is 4.92 and emission 1.65. Stop this implementation.
Narrow records are still costly and the table is larger than B's table
of *used* entries. Do not promote. The next question is avoiding the
run-partition posting requirement itself.

Lock A-H. Start the held and distinct checks in the background. The
future designs do not use their counts or timing for design decisions.
Raw times of these concurrent assertion passes are particularly noisy.
Only correctness and counts are predictions. D on the second dump is
a validation call per arm, no wall claim. The dense oracle, arbitrary
binary bound and cover DP may run independently with no pairing.

## I. Repeated adaptive jumps on shrinking images

The two directions in E have almost exactly the same query count.
In text order G(i)=i+k(i) is nondecreasing, where k is the extra
policy's first narrow length, capped by H. Two predecessors can land
on the same row. That is impossible with a fixed power of a permutation.
Check the inverse-count identity below. After b individual hops the
only possible starting set is R_b=image(G^b). These sets decrease.
Can we discard the other phases *before* sampling the mark and compose
only on the surviving rows? This would attack the dependency depth
without B or G's fixed-power explosion. Contrast the full retained
permutation of psi-closure-decay, affine-gap-doubling's distance map,
the fixed maps of move-pointer-band-squaring, and per-trajectory
adaptive probes in E. The grouped Φ port construction already missed
its 0.8r test (10 December 10:45 meter) and phi-literal-chain-units
would still have to order its literals. Do not charge that unit chain
as free. Here the primitive can discard transient states precisely
because it is many-to-one.

Oracle before constructor. Use (8,4) and (32,8), b=0,1,2,4,8,16,32,64
and j=1,2,4,8,16,32. For G^j, count all canonical interval keys that
intersect R_b even in holes (allow queries anywhere in the same full
piece). Charge first b probes and ceil of remaining probes divided by j,
including final truncation. Check every row of arbitrary small cycles.
Predict the forward multiplicity at e equals 1+k_rev(e-1)-k_rev(e).
Predict at least a halving of the table for j=8 and b=8 vs b=0,
but failure once restriction and powering are paid. Charge H base
calls at 1.33 and postings at 0.294, 0.10 ns/B for stores and 4.45
per serial probe. Each additional squaring requires at least one
lookup and post per retained child in this scheme (1.33+0.294).
Show a separate cheap-addressing sensitivity at 0.294+0.294.
Compute both free restriction and a sufficient list of charges:
one bulk range insertion per contributing piece per image iteration
and a scan of n/64 words, both 0.294. Use already constructed binary
powers for faster descent to R_b where available. Keep copies, scanning
the limit, hole tracking and the base cost outside these optimistic
tariffs and visible in any execution. Select by training minimum with
restriction and 1.33, break ties by H,b,j. If even free restriction
with 1.33 fails 0.9192 stop that method. If the cheap case survives
look for a proof/way of avoiding lookups. An optimistic paid point
passing the normal tariff earns a reference kernel subject to having
a credible way around H's high constants. Thirty CPU minutes including
unseen. No new full call unless <1 ns/B. Use generic small-cycle
identities and the same unseen splits independently.

I implementation detail, before queries. For every b up to 64 count
intersecting whole keys and also actual covered fragments separately.
One bitmap update per fragment (two partial words and one full-word
range as needed), one prefix scan per restriction. Use dynamic programming
over (b,j) beginning at (0,1). Square at current b, or advance b using
any already built power ≤ j. Retaining earlier tables is free in this
oracle. All prices fixed above. Choose on training, replay the winning
sequence unchanged, no reselection. The independently checked peeling
histogram is just for pricing and would read n cells in a decoder.

## CI route control

At b137aeb4e upstream, #3911 stops an explicit linear system for offsets
and #4005 stops prefix-closed links. No change to the base src, Cargo
files, AB harness or general-dispatch workflow. Compare the available
fresh whole-output controls on the free CI runners using the existing
general-dispatch.yml, six rounds per runner, at this investigation's
pushed head. Look at the matched general and older whole call and hashes,
plus shipped route. This diagnoses the significance of route choice on
a small runner. No selection or performance transfer from that number.
Use the shipped workflow unchanged. It has no standalone arm, and the
similarly named exploratory-check is a queue validator, only after
admission. Do not trigger workstation machinery for these VM screens.

## I training and J. Pull back a whole adaptive schedule

I oracle de7f641c0. For eight composed jumps after eight steps, the
retained shares are 0.6211 (H=8, failed prediction) and 0.3134 (H=32).
Reachability really shrinks. At H=32, 64 steps leave only 0.1213 n
rows compared with 0.1168 n probes. But the best paid 1.33 lookup
path is no restriction or powers at all, 0.98746 ns/B. Stop this
restriction scheme. Giving all restriction away buys 0.83845 at H=8,
b=64,j=4. At lookup cost 0.294 the best with restriction charged is
H=8,b=0,j=4 at 0.80583. No reselection on unseen. To be useful this
tells us to eliminate lookups between layers.

J before data. For a fixed schedule of four jumps (H=8, W=4) use I's
adjunction in the opposite direction. Starting at every base cut z,
walk backwards doing the *same four greedy jumps using reverse width*.
Stop at a base cut or just before the full reverse schedule ends.
Conjecture: precisely the required composed cuts. That buys no
intermediate layers and one LF call per final record. Link the
surviving paths, share a variable window as in H, compute widths with
a four-bit left-offset mask per step and find all needed local strides
with shifts. No multilevel queries. Contrast H which uses generations
of near-neighbour tests and cannot perform even two resets to rare.
I's census gives K=0.26748, q=0.04628, one base lookup per key plus
posting, serial sampling and stores cost 0.74035 before seeds. At
1.33 ns up to 0.13447 n further probes might fit. First count exact
seed lengths on the dense oracle. Predict <0.10 n forward probes.
If forward probes exceed 0.13447 n, stop this schedule. If they fit,
implement it from the run input, match all training counts, toy
trajectories and boundary words. Test held and distinct without
retuning. Stop unless complete <1 ns/B or a separate viable bypass
of a priced stage emerges. Maximum 30 CPU minutes of J including the
oracle. No hardware promotion on counts.

J seed oracle 79381cf01 (for this run the equivalent first encountered
D on a closed component, then standardised to minimum D, zero such
components). K/q match I on every training block. Extra forward probes
0.117203 n exceed the prediction but fit the cutoff. Even optimistic
setup, query and store total 0.89623 ns/B. Proceed to check the exact
single-pass proposal. Also preserve I's first finite tests and proof.

## J measured

The exact schedule has the predicted 0.26748 n records, 0.11720 n
initialisation steps and 0.04628 n queries. Training passes all
identities, pre-RLE, final bytes and CRC, and toy all-mark tests.
The concurrent VM assertion run totals 57.73 ns/B, setup alone 48.19
excluding base. No timing comparison with other assertion passes.
Stop this mechanism on performance. Retain the direct cut identity.
I and J locked for the same two splits without any further policy choice.

## K. Independent final output, using sparse edit positions

K is the downstream question. Even with correct pre-RLE positions,
which segments can be materialised in the *returned* Vec without
reading the preceding segment? The T7 count-candidate route already
uses three backward extensions to locate a^4 in row space. T7,
psi-tagged-stateless-rle1, count-seam-relative-fragments and the
12 December sampled-quartet experiment still need count-row joins,
seam state or segment order. Here pull each potential start backwards
by 0..31 raw LF steps, flag its possible time-sampled token IDs,
then verify only flagged words with up to four bytes of lookahead at
the actual samples. No count-row navigation, source stamps, prior tour,
byte scan of every record, whole pre-output, or per-piece CRC. Assign
the edit to the count byte. Sparse edits fix each final destination
slice for a group of 256 tokens. Write the slices in reverse and CRC
the actual destination. If candidates*32 > n/4 use a dense token
parser, charging all work. Clip cyclic hits at n, skip hits inside
a completed count, refuse a missing count exactly. Verify every mark,
short periods, nonclosing cycles, seams through a quartet, count zero,
count equal to the run byte, 255, and high density.

Admission. D4's supplied writer has 12% median headroom albeit noisy.
T7's 12026 on the Open primary imply less than 0.002 n LF probes at
32, together under 0.01 ns/B at 4.45. Test two conditions under D's
same ten balanced whole-call pairs. Supply the base map, table and
sample IDs (mode 10), separately supply also the plan (11). No timing
claim from these arms. Predict under 1% flagged words and mode 11
below 0.95. This is the remaining opportunity after doing *all* output
work, including first touch and CRC. Restore the fully charged map,
positions and edit handling (12) to validate and price the whole fresh
call as well. Its ancestor D2 already failed badly, so use only one
validation call per direction for this restoration unless substantially
new evidence overturns that. Include damage comparisons. Use identical
direct routing as D. No physical qualification from an oracle. Budget
40 CPU minutes across that comparison, 20 further for correctness.
These observations test an information contract, not a search for
optimal storage.

## K toy, training and CI readback

All marks and targeted independent seam tests pass, including isolated
sparse marks on dense tiny columns and multiple edits per boundary.
Training 6,448 cyclic quartets and 6,448 physical edits. Only 0.19288%
of the 3,290,596 sampled tokens were flagged. Reverse final placement
and actual CRC match on every block. Plans peak at 34,544 live
allocation bytes (capacity, not including the actual B index, tags,
per-call control or destination). Standalone join 0.617 ns/B, write
1.081, CRC 0.156 under concurrent diagnostic load. Preserve the
precommitted D and K split. No tuning from the later runs.

Free CI route diagnostic, [run 51564541264](https://github.com/lmmx/mibz2/actions/runs/51564541264)
at 8c133ddaedcaf320187289be100beef21e547a26. Both legs passed. These
are whole ×1 harness walls with their own hash and verify passes. On
two physical cores and four CPUs, general/older Wikidata 1.1886
[1.1192,1.2624] on Xeon 6973P-C, 1.1811 [1.1446,1.2186] on EPYC 7763.
Identical hashes. Keep these separate from ×4 fresh API wall and the
i9 planner. CI records are the corresponding whole.jsonl lines taken
from both digest-checked artifacts and excerpts from the job logs.
The signed artifact redirect failed in the shell. The GitHub connector
recovered both ZIPs, SHA-256 in data/ci-artifacts.jsonl.

## L. A clock set by run lengths, and a policy-independent check

The last distinct acquisition question under the entry budget. The
phase response in I and J lets us choose a different clock. Charge a
step using just its run length, and jump until a budget is reached
or a raw cap intervenes. The inverse comparison is still exact,
with the same weights on the reversed steps. Try unit charges on
runs of length at most 1, 4, 16, and the fractional charge
ceil(16/length)/16 on every run. Budgets 1,2,4,8. Raw caps
8,16,32,64,128. Also include the corresponding pure fixed steps.
This is motivated by D's concentration in thin runs. It lets width
regain credit after an isolated narrow edge. There is no alignment to
a character or requirement to return to a section. In the limit of
one charge without a cap the thin version would be a first return
after the first query (Open). Contrast #4005 (layers in the already
induced graph), delimiter forest, return-aware band doubling,
connection-halving and heights, which use different events or
construct another product.

Measure all contenders by the same direct discovery and window
tariff. Include 0.294 ns per input run for base metadata, 1.33 per
base probe including all seeds, 0.294 per final record, 4.45 per
dependent query and 0.10 per row for stores. Also show base probes
at 4.45, all other prices held. No credit for MLP on serial queries.
Select by aggregate first tariff, ties by shorter cap, then lower
rule number (fixed,1,4,16,fractional), then smaller budget. Predict
a thin charge beats the best fixed horizon, but neither fits at
4.45. If the first tariff fits 0.9192 ns/B, implement the winning
builder from records alone. Check the reverse schedule and forward
times including periods. No 4.45 tariff claim from a structural win.

In parallel derive a lower bound for *any* monotone stopping policy
implemented by the cut-and-seed procedure on a primitive lap, counting
work in interior occupied tiles, choosing every start and length free,
shortened final tile allowed. It should distinguish broad timing
freedom from roughly regular spacing (horizon bounded above and below).
Scope only the stated builder and price assumptions. Compare 1.33 and
4.45, caps above, also [H/2,H]. Check against small columns and
fixed schedules. Predict flexible coverage still has room at 1.33,
while regular coverage with H=32 fails at 4.45. Keep all policy
selection and lower-bound calibration on train. Score choices without
change on both reserved sets. At most 65 CPU minutes on L, including
all oracle, correctness and diagnostic passes. Advance to fresh pairs
only at the same <1 ns/B threshold. Otherwise record where a different
mechanism would need to save, subject to the common budget.

## L oracle, paid design and final K discrimination

L timing screen c92ea8545. Corrected a checker off by one before
reading the score. A omits the supplied primary as a query. L
queries every token, including the clipped one. Same raw counts and
decisions. Of 85 clocks, fixed 16 wins with 1.33, 0.83951 ns/B.
The fractional 16-capped threshold of one wins with 4.45, 1.59321
ns/B. No 4.45 survivor, and thin charges did not win. At H=32,
regular spacing at 4.45 requires at least 1.52733, arbitrary
spacing only 0.69994. Execute only the selected 16 builder under the
first tariff. Preserve selection and score the second tariff winner
and all five fixed comparators unchanged on both splits.

L paid mechanism. The **one** index lookup already needed for LF
also tells us if we reached D. That happens exactly when the current
row is an L-run start. Carry the corresponding F ID in that edge and
omit the second lookup. Put 32 cuts and their prefix rank in one
word. Batch independent forward seeds eight at a time, store compact
links instead of G's ranges, then post 16-step shifts with one
shared tape. Check cost including sampling, full output, RLE1 and CRC,
and scratch. Use hardware POPCNT (explicit build, exploratory only)
beside all-mark and per-block checks. This is a standalone absolute
screen. No comparative compiler inference from it versus prior
screens. No further tuning or aggregate feedback. One survival
decision (<1 ns/B), then the unchanged whole gate if earned.

K ten AB/BA results. First launch of the pause helper failed before
starting a comparison (unreadable process link). Used the two known
child PIDs, restored both after. K10 0.7749 [0.6645,1.0011], eight
wins. K11 0.6718 [0.6094,0.8225], ten wins. K12 restored with the
full B32 route 21.877 s against 1.437 s, **single validation, no
timing estimate**. All direct. This leaves a concrete ambiguity:
would eliminating construction *alone* make this consumer viable?
If the L paid pass does not earn the final paired screen, spend
that screen restoring exactly the serial token queries to K10 at
otherwise supplied tables (13). No production claim, same budget
and comparison, verify the same landing and sample operations in
the binary. Predict the supplied-table-only route loses even after
eliminating the pre-output. A pass would motivate a lower-query
builder. Either way charge all of K12 when reporting a decoder.

L implementation. Train pinned CPU 3, other own probes paused,
fast16.rs, opt-level 3 +popcnt. Every mark and every marked block
passes leaf and aggregate checks. Same counts with 0.28193 n pooled
bytes. Base 1.416, builder 9.578, sample 2.403, pre-emit 0.385 and
RLE1+CRC 0.734 ns/B. Stop before integration into a fresh paired
screen. This licenses the final K13 comparison as recorded above.

### Validation and data repair, frozen before rerunning A

The assertion passes on both reserved inputs measure structure only.
One overlapping A pass in particular was suspended during block 3428,
step 32, while protecting the comparison. Its original elapsed field
(488,330,150,012 ns) is invalid. Preserve the whole original file and
repeat the same A tail once, same executable, pinned to CPU 3 after
all comparison jobs. Check id, n, m, t, labelled, plain, singleton,
queries and bytes on *every* row. Use the repeat only for A's tail
duration diagnostics. No new selection, performance comparison or
change in stopping rules. Cap 600 CPU seconds.

Also strengthen correctness at the public boundary using constructed
large columns with explicitly chosen marks and CRC, including a
non-closing mark with a valid forward output. Run only the already
built paid executables in validation mode. No additional paired
screens or promotion. Check the disassembly of the final modes, the
single-rank builder and the variable schedules, the independent
count identities and all stored direct outcomes.

### Locked outcomes

K13 (cda316618) took 1.7688× control [1.2341,2.0751], zero wins.
All 22 calls including warm-up used the direct route. All eleven
candidate calls had 932 substitutions. Even if the map and words
are already resident the serial index acquisition in this design
does not buy the required improvement. In data/late-code.txt the
two table sampling calls in prepare are the paid and supplied-table
branches. Both make the plan. Pages::finish and Program::emit both
call clmul_update. The POPCNT build has the expected instructions in
Table::new, batch and sample. These are static checks, not counter
claims. Keep construction and queries together in any successor test.

Primary holdback then distinct tail, fixed T=32 K/n 0.27885, 0.55178.
The independent clipped binary-parse lower charges 0.22693, 0.39552
lookups per input byte. E's trained 32/8 forward choice 0.8447, 1.2921
ns/B at its optimistic extension tariff. F, 128 forward at 4.45, 0.56764,
0.97749. I with charged restriction 0.99470, 1.68198. J setup probe
fractions 0.38960, 0.71534, queries 0.04614, 0.06093, seven closed
components on the latter. L fixed 16 at 1.33 costs 0.84264, 1.32117
in its tariff. Regular H=32 at 4.45 bounds 1.53772 and 2.82095.
K finds 5,578 and 20,156 edits. The one excess cyclic candidate on
the distinct side is block 3385, n=1, which also forces K's dense
check. Repeat A took 202.305 wall, 198.841 user plus system in total.
All 2,304 count records agree exactly including the singletons.
No timing inference drawn from concurrent assertion passes.

Five additional compressed successes and four specific refusals
per paid mode pass. The non-closing swap, repeated triple and
quartet-with-count streams match libbzip2. The invalid mark, missing
count and mismatching block and stream checksums agree on error kind,
block and bit with decode_parallel. Every case except the invalid
mark reaches the candidate. Details in data/marked-*.tsv.

### L proof check, shared prefixes

The unconditioned tile bound at the end of THEORY.md grants an empty
tile zero construction cost. It also ignores how a decision to pass
a prefix in a tile forces *other* rows with that prefix to pass it.
Sharpen the same L tariff and proof, keeping the same policy selections
and no new design, pairs or eligibility. For the subclass with
k(x)>v decided by the v-step run itinerary, every entire v-step
cylinder containing an in-tile prefix must extend. Assign its split
cost uniformly to the starts in that cylinder, always rounding down.
Charge compulsory base cuts separately. Test both the cut-only charge
and base-probe ownership by nearer D (ties towards the next D), where
a previous D can cover an interior position through forward seeds.
Use both old base prices with fixed query charge, H=8,16,32,64,128.
Check all primitive small columns and all admissible clocks on tiny
cycles against direct activation and exact exposure. Compare to the
old lower bounds and all L observations on all splits. Predict this
closes the 0.9192 room at H=32 and 4.45 but not H=128 and 1.33.
Do not add the two bounds or change the registered policies. Up to
2,000 further CPU seconds inside L's existing 3,900 s allocation,
one pass per set and one repair if invalid, no fresh timing claim.
Checker note: balance C's subqueries through ceil(n/32) full trees,
so counts at d < 32 can include up to (32/d) ceil(n/32) − ceil(n/d)
more keys than B. Checked exact equality at d = 32.

L proof training at a593a46fe. 1,513 marked primitive columns,
56,722 clock checks. The H=32 bound with the 4.45 price increases
from 0.699938 to 0.805887. Prediction that this closes 0.9192 fails.
The 1.33 lower charge remains 0.417979 at H=128. Both can exclude
specific costs without excluding every adaptive length rule. Validate
unchanged on the reserved sets. Serialised the CPU-intensive scans
after the initial chunks to stay within the allocation. These are
count-only passes. Shifted unused train time to the tail within the
2,000-second cap. Lean 4.37.1 checked positive-horizon cuts and
prefix transport, forward and reverse stopping, sampled flags and
non-overlap. No toolchain or production additions.

### L accounting check on the recorded census

Current master 552d93e69 includes #4009's free per-block selector
and #4011's separate visit and emission bills. Extend only L's
mathematical accounting to an arbitrary upper horizon, even chosen
independently per block. No new timing, policy, data collection or
change of the frozen gates. The gap formula makes K concave in t.
Interpolate **below** K from the archived dyadic counts. Examine all
even caps through 256 for [ceil(H/2),H], and grant all larger caps
free queries with K at least its known lower endpoints. Charge the
same run and store prices as L, and waive one query for the supplied
mark. Also show the six preselected clocks scored on both splits.

Allow free refusal on any primary block and free choice in hindsight.
Assign stock stage costs using exactly the planner's unit counts.
Reconcile to the aggregate credit in price.py. Reserve first touch
proportional to Open output and separately give this reservation away
as a sensitivity. Report wall credit under the original overlap rule.
Predict less than 5% selectable saving for every roughly regular
clock at 4.45 per base probe but room at 1.33. Preserve any reversal.
No target-machine inference or new selector from this calculation.
Check interpolation against all integer gaps on toy examples. Bound
this accounting to 60 CPU seconds within L, using only stored counts.

### L accounting and proof readback

The census-only selector frozen at a1b3a28cf gives the predicted split.
At 4.45, even among all regular spacings only five blocks have any
room and the optimistic saving is ≤0.065% (≤1.152% giving first
touch away). None of the six frozen clocks can save even on a single
block at that tariff. At 1.33 the regular upper bound is 17.790%,
with a 9.026% hypothetical saving for a free choice among the six.
The initial aggregate reconciliation caught that pass 1 includes
6,020 runs outside Open. Leave those 0.05093 core-ms out of the
per-block credit. The corrected check reconciles all seven stages.
Lean checks the gap chord inequality. Original plans and thresholds
unchanged. Under the unrestricted prefix bound with H=32 and 4.45,
the reserved primary costs at least 0.811264, the separate tail at
least 1.364632. All 2,445 horizon/block rows verified against the
retained clocks. The tail scan used 852.270 CPU seconds.

Another check on **the same lower bound**, within the 60-second
accounting allowance. No new design, clock, measured comparison,
target or corpus. Could an oracle fold the queries into work already
done along each cut chain? Grant a free query (including discovery
and alignment) at every time within H of any base cut in either
direction. Discovery of final cuts and initialisation of all seeds
lie inside this set. Keep the existing base and posting charges and
the initial free query. A gap of g leaves max(0,g−2H−1) consecutive
uncovered positions. Each disjoint H-window in them needs a sample.
Bound this from below by max(0,g−3H)/H. Use a concave **upper**
interpolation for K(3H), crossing every possible regular H including
the cases with no charged queries. Test algebra on tiny laps and
against the original bounds. Predict <5% at 4.45 with first touch
reserved. Report the waiver as well. This can price sharing only
for this particular exposure, never for jumping unknown gaps or
a primitive that returns several unvisited ranges at once.

Fetched facca4332, a 0.5.36 release bump. The only root Cargo diffs
from the frozen control are the package's own version. No decoder
source, workload, general-dispatch workflow or input price changes.
Keep all pins and reported baselines as measured on 0.5.35.

### L exposed queries and independent replay

With all queries inside the exposed ranges free the ceilings at
4.45 are 0.94167% with touch reserved and 4.89851% without. The
latter margin is small relative to price uncertainty. At 1.33 they
are 21.98232% and 31.77979%. This is still a conditional obstruction.
Lean verifies the integer window charge. Exact and relaxed counts
checked on all nonempty cut sets and sampling subsets containing
the mark through length eight. Upper and lower interpolation have
opposite directions here.

Rebuilt each of the three binary overlays in a clean checkout, using
the pinned stock export. The three source trees agree byte for byte
and the compressed adversarial comparisons reproduce exactly. The
clean standalone checks, separate suffix extraction, independent
census alignment and proof checks pass. As a final integrity test,
enumerate decoded-block SHA-256 digests in input order using the
archived output lengths. Report any whole-block repeats, including
very small fragments, without resplitting or retuning anything.
No performance measurements in this check.

Result: 687 different decoded SHA-256 digests for 687 blocks, 431
on the primary file plus 256 on the tail. This excludes identical
whole blocks in the comparison, not shared substrings. All quotas,
reservations and choices unchanged.

### Disposition

STOP as scoped in the report. All twelve design questions and all
twelve paired screens allocated at entry are accounted for (five
whole D, four within-build G, three whole K). K12 and the unseen
and seam pairs are validation only. The entire cgroup used under
14,700 CPU seconds through the experiments, including builds, setup
and unrelated processes, below the 21,600-second experimental budget.
The targeted i9 reduction was never earned on a paid arm. No request,
adoption or claim on the physical machine. No claim of a cache or
branch cause. The only hosted experiment was dispatch control.

Checked #3872 still at ecaa416b4 and followed master through
4eb72781b. #4013's single owner for two orders can change how an
induced product is posted, but does not supply the missing timed IDs.
The surviving conditional gain requires avoiding serial work on
unseen gaps as well as paying for setup. Preserve the distinct
nonclosing witness, reverse schedule law and count-position plan
for other constructions. No production or shared pricing edits.
