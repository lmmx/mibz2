# What does bounded-space BWT inversion cost?

20 December 2026 · [Proofs](Bound.lean) · [233 blocks](blocks.tsv) · [Prices](price.py) · [Previous floor](../decoder-floor/README.md)

**Sorting suffices on arbitrary columns, deterministically.** Two linear
record buffers suffice to rank just the primary orbit, including when it
doesn't cover the block. The algorithm below uses sorting-order record
transfers and O(n log n) word operations. A requirement for n random row
loads would be false. Even a two-run column can force almost n transfers
on a particular direct walk while admitting inversion by scans.

**The gap left open is scan versus sort.** For packed byte input we prove
a read bound from the shortest period of the returned string, an additional
worst-case information bound at small M, and operation and space trade-offs.
These do not give a general sorting lower bound. On Wikidata the period
argument forces all but at most **eight** aligned column lines across the
233 Open blocks. At ×4 the raw-column ledger starts at **19.293 active CPU
ms** for transfers and reaches **23.540 ms** with an additional scalar
register charge. The latter depends on how a decoder delivers words.
Neither number is a whole-decoder prediction.

## Contract

Take the inverse in isolation. There are n > 0 independent bytes L, primary
p < n and no free histogram, alphabet mask, certification or index. Sort
indices by (L[i], i) to obtain Ψ. Starting at p, advance by Ψ then emit the
L letter there, exactly n times. Equivalently emit F at the current row
before advancing. This is the pre-RLE1 [cyclic convention](../../foundations/packed-inversion/README.md).
The output is required even on multiple cycles. A bzip2 implementation that
can prove early rejection, or obtains the answer without this interface,
need not pay for this interface. RLE1, error checking and CRC remain the
obligations of the [outer decoder](../decoder-floor/README.md).

* **External memory.** Count blocks moved both ways between initially
  empty private fast memory M and slow storage, including scratch and final
  flush. B = 64 bytes. Use 32 KiB L1, 256 KiB L2 as the central case, and
  2 MiB as a sensitivity case (a nominal tenth of LLC). Separate aligned
  arrays, full last lines, streaming output with no read-for-ownership.
  Use explicitly addressed fast slots. Any directory or tags needed for
  replay count against M. Grant the direct walk optimal replacement and
  free tags as a relaxation for its separate fill bound. No destination
  alias. An I/O says nothing
  about dependency latency. The input is immutable. Output is append-only.
* **Space.** For input size I bytes, allow I + n bytes for the two endpoints
  and 2n 64-bit scratch words, plus line rounding and M. At n = 900,000
  and I = n this is 16.2 decimal MB before cache and rounding, including
  14.4 MB scratch. This is a stated research cap at block-buffer scale,
  not a production RSS claim. Reuse between blocks grants no free state.
  The uniform algorithm, constants and control are fixed. All lookup tables,
  directories, spills, recursion and setup must fit and be charged.
* **Word RAM.** Charge one operation per aligned word load, store, branch
  or scalar single-result operation (including shifts, bit operations,
  parity, leading-zero count, arithmetic and literal materialisation).
  Use 16 data registers and at most four more words of control including
  PC, with no free control-to-data channel. Input words are little-endian
  with zero fill. Write one word at a time, masking the last if necessary.
  No implicit string copy, gather, unaligned splice or free memory-to-memory
  operation. Values start with zero, n and p. Cache fills are invisible to
  the RAM program. Byte stores and SIMD change the word bounds below.
* For scaling, use a word large enough for three row fields plus tags,
  Θ(log n) bits, two n-word scratch banks, and at least a constant number
  of buffers and O(log n) control words in fast memory. Let b and m be B
  and M measured in **records**. Here b = 8 and m = 32,768 at L2. Write
  Sort(n) = ceil(n/b) max(1, log base m/b of ceil(n/b)), with m/b bounded
  away from one. A byte scan costs ceil(n/B). The distinction matters when
  word length grows. At fixed hardware parameters one must also compare
  constants. Logarithmic factors alone cannot classify latency as random.

## 1. A bounded deterministic upper construction

This is a paper algorithm. It uses stable sorting and list contraction
as in the [external-memory literature review](../../../docs/journal/2026-11-18-astra-d-memory/literature.md).
The following details avoid an assumption about a sentinel, a lucky
random sample or a ranking oracle.

1. Sort (letter, original index) and enumerate the result. Store each
   directed edge (source, successor, distance) = (i, Ψ(i), 1). Labels
   remain original indices. Keep p throughout. Drop self-loops off p.
   If p becomes a loop its weight is the orbit length d. The other
   components need no ranks.
2. On the current non-loop permutation select at least a quarter of the
   vertices with no two consecutive. Bucket edges by the highest set bit
   of source XOR successor (one sort). Build a mask from low bits upward.
   In bucket j all higher bits agree. Setting bit j either way gives
   complementary crossing counts for the colour parity(mask AND label).
   Keep the better choice and never revisit that bucket. At least half
   the edges cross. There are equally many crossings each way because
   the edge endpoints are the same multiset. Complement colours if needed
   to put p on the true side. Delete the sources of false-to-true edges.
   This needs one mask and two counters while scanning buckets.
3. Sort kept edges by destination and deleted edges by source. Merge
   (u,v,a) and (v,z,c) into (u,z,a+c), logging (u,v,a) in this level.
   Each deleted vertex has exactly one kept predecessor and a kept
   successor. Splicing preserves all distances between survivors along
   the original walk. A disjoint two-cycle can now disappear. It cannot
   contribute to p's answer.
4. Stop when the remaining records fit comfortably in M (say m/4).
   Sort locally by source and follow from p back to p using binary
   search, accumulating offsets starting at zero. Equivalently stop at
   the loop of step 1. Reverse the logs, sorting by predecessor and
   joining to live offsets. Recover offset(v) = offset(u) + a for each
   logged live u. No wrap is needed since p survives and v precedes
   the next return. Missing predecessors belong to discarded cycles.
   Finally join the ranked rows to L in row order. Sort letters by
   (offset + d − 1) mod d, because the first emitted row is Ψ(p).
   Repeat this period to length n, truncating the last copy. Retain
   the period in scratch, buffering it in M when short. This also
   handles d not dividing n without reading the output back.

Each level uses a constant number of sorts and scans. After dropping
loops the next size is at most 3/4 of this one. Sorting by comparison
with buffered multiway merging gives **O(Sort(n)) I/Os** and **O(n log n)
operations** in total. Charge levels at the original per-record logarithm,
sum at most 4n active rows, and stop before sub-cache recursion so rounding
doesn't add a logarithmic number of tiny external sorts. The mask takes
one pass over sorted buckets, including empty-bucket bookkeeping within
the same bound. All nonresident permutations are effected by sorts and
buffered merges. A stable counting constructor and direct T-vector walk
instead give O(n) work and O(n) transfers for fixed byte alphabet.

**Space audit.** Three 20-bit fields plus flags fit a 64-bit word at the
bzip2 limit. Use bank A for the current records followed by one log record
per removed row, and bank B as sorting and merging scratch. To make a
new log, end the partitioned sort in B, then write survivors and log into
the old active extent of A. Unused space from discarded components can be
left as gaps. On the way back, merge into B before reclaiming that level
of A. Restored ranks plus remaining logs never exceed n. Merge buffers,
level boundaries and the local end case live in M. No sort needs a third
bank. [Lean](Bound.lean) checks the arithmetic of complementary choices,
directed balance, independence and geometric total in `halfCut`,
`balance`, `quarter`, `independent` and `totalRows`. The bit bucket
argument, representation, joins and RAM/I/O accounting are paper proofs.

## 2. What general decoders must pay

### A pointwise read theorem

Let q be the least positive **linear period** of the n-letter answer T.
This is n minus the longest proper border. It need not divide n. The
primary orbit has at least q rows, since a repeated row before q gives a
smaller period by cancelling the invertible step back to the start.

**At least q distinct column positions must be inspected**, with any
adaptive ordering and unrestricted local computation. For each letter c,
replace *all* unseen positions by a letter different from c. The decoder
has the same observations, so this completion must also produce T. Every
occurrence of c in the first q output positions now has a distinct source
among the inspected positions. Those sources really contain c on the
original input. Take these injections from different completions together.
Sources for different letters are disjoint. This proves the claim without
requiring an unused letter. `collision`, `periodReads` and `cellReads`
in [Bound.lean](Bound.lean) use [trace replay](../decoder-floor/Floor.lean).
They need only an injective permutation walk producing the observation
for every completion. The instantiated step here is inverse stable rank.

Thus the raw model forces ceil(q/B) reads, ceil(n/B) delivered lines,
ceil(q/8) word loads and ceil(n/8) stores. These count distinct required
cells or deliveries. A scan suffices to acquire the column. On a string
starting with a unique minimum the period is n, so the input bound is
sharp. At the other extreme p = 0 and L[0] = 0 force a zero fixed point.
Testing that byte with fallback is sufficient for q = 1. A promise of
valid encodings only, a supplied histogram (SmallDec W9), or a variable
length bitstream invalidates the independent completion argument.

Two useful changes of interface follow.

* For fixed positive record widths with independent letters, allowing
  adjacent equal letters, unread records cover at most n−q rows. At
  least record_count − (n−q) records are touched. Apply this separately
  to 8-byte (letter,width) records and 2-byte capped records. Maximality
  as a promise is stronger than these interfaces.
* [SmallDec](https://github.com/lmmx/mibz2/pull/3832) conjecture
  **LB-C2.1-PRE** holds for the search's independent token model.
  At any non-EOB position try RUNA and RUNB. They leave the same next
  weight and differ in expanded length by the incoming positive weight.
  At least one violates the target length or rejects. `runChoice` and
  `noWildcard` prove this for every prefix and suffix, including a
  replaced literal. One symbol scan is tight. This uses the search's
  rule that changed length counts against a wildcard. It doesn't apply
  if such completions are excluded by promise, or charge a separate
  load for every code packed into one word.

### A worst-case time–space trade-off beyond the scan

Use p = 0 and texts consisting of a unique 1 followed by n−1 arbitrary
letters from 2…129. They give 2^(7(n−1)) distinct answers and genuine
single-cycle inputs. Their columns contain no zero. The first output
letter is min(L). Before delivering it, **all input cells must be read**
because inserting a zero anywhere unseen changes that minimum. An
alternative need only be a supported arbitrary column.

At this common output frontier let S count internal bits. If at most R
more reads of D bits each suffice on every family member, the internal
state and a padded sequence of responses determine the answer. Addresses,
scratch writes and control after the cut are reconstructed by deterministic
replay. Include cached dirty data in S and charge every subsequent external
read, from input or scratch. There is no timing channel. Hence

    S + D R ≥ 7(n−1).

`firstMinimum` and `cutBits` check the unseen-zero and counting arguments.
The family and transcript encoding are the instantiation. In a branching
program of width H use ceil(log₂ H) for S. At the I/O cut use 8M + 1,280
bits and D = 512. At the RAM cut use 1,280 bits and D = 64, charging
loads even from cache. Thus a small store forces nearly a second scan's
worth of **answers** on some input, with no requirement that they come
from rereading L. With no external scratch or rereads the same inequality
forces linear internal bits. Increasing the family to 254 choices replaces
7 by log₂ 254. At M large enough to hold the column and T-vector, a
single read scan and single write scan suffice. The two worst-case maxima
for words and lines need not occur on the same input. This proof depends
on ordered delivery. Arbitrary early writes to a random-access destination
would require a different cut.

## 3. Charging the middle

### One residence inequality, two uses

In a request sequence of length N with K slots, consider each pair of
successive requests to the same item. A hit obtained by keeping that item
occupies a slot across all g intervening cuts, where g is the difference
in request indices. There are N−1 cuts. Even with perfect foresight,

    sum of retained gaps ≤ K(N−1).
    t × hits ≤ K(N−1) + sum over all gaps of max(0,t−g).

[Lean](Bound.lean) proves the occupancy and threshold bounds in `area`,
`rent` and `spaceTime`. Label each retained gap separately and list
the active labels at each cut. Each retained gap's usage is its length.
To upper-bound hits, buy the shortest gaps first up to the area budget.
Take t at the first unaffordable gap and round the hit bound down.
If all fit, only first requests are forced. This relaxation discards local
congestion. It is sharp for a cyclic sequence of K distinct keys with
cold start, where every reuse fits. Prefetch can relocate a fill in time
but still pays for it.

**All scalar decoders at the raw interface.** Filter the output word stream
to full aligned words absent from all aligned initial input words (including
the padded tail), zero, n and p. Each distinct remaining value requires
a producer. A storage copy alone cannot create a new value (`producers`).
For subsequent uses either keep a register live across the gap or pay
another register result, including reload or rematerialisation. Filtered
indices shorten gaps and grant the decoder all 16 registers. With an
initially blank scratch store, charged producers and exact-value reloads
are disjoint from the compulsory input loads and output stores. The
argument also counts values computed ahead of demand. If absent between
demands, their reintroduction still costs an operation. Direct immediate
stores, partial-word assembly in memory, a wider ISA or a different
initial representation change the accounting.

**Direct T-vector walks only.** Apply the same argument to
floor(row/16) on p, Ψ(p), … for n lookups, charging aligned 32-bit
successors. Start cold at the walk boundary, or count any prefills from
construction as transfers. If construction keeps dirty lines live without
transferring them, subtract up to K initially resident distinct lines
before using the miss bound. The bound assumes demand for the actual
table lines. Shortcuts, recomputation and compression change the requests.

A sharp separation uses n = 16k+1 and L = B¹⁶ A^(n−16) with A < B,
p = 0. Ψ adds 16 modulo n and visits every row. No two requests fewer
than k steps apart share a line, since the cyclic difference then lies
between 16 and n−17. At most K(n−1)/k hits are possible. As K/k tends
to zero, n transfers is tight for the direct layout. At k = 56,249,
L2 needs at least 834,449 fills in 899,985 lookups. Yet a scan can
recognise this exact two-run form and emit A^k B (A^(k−1) B)^15 by
packed fills, with a general fallback. This takes scan I/O and linear
work or better. The same argument works with the number of row entries
per line in place of 16. **Run count alone cannot diagnose walk locality.**

## 4. Wikidata and the common SmallDec ledger

We use [the search checkpoint](https://github.com/lmmx/mibz2/tree/7271eb73d0847b17bae19adabd93345d6aa18ff1/research/explorations/decoder-counterexample-search)
and its `DecCost` semantics without changing the counters. [observe.rs](observe.rs)
adds read-only observations to that session's census immediately after
its W5 parse. Both its original block TSV and summary JSON must reproduce
byte for byte. Counts here are **one copy**. All 233 Open rows agree with
the whole-span census on block id, n and maximal r. The other 198 blocks
are outside this span. No decoder, timings or machine runs were added.

| Parameter | Min / median / max per block | Sum or interpretation |
|---|---|---|
| n | 899,809 / 900,000 / 900,000 | 209,697,662, all primary orbits full |
| Longest border | 0 / 0 / 192 | 575, 213 unbordered, sum q = 209,697,087 |
| Active alphabet | 79 / 87 / 102 | Small counting directory, seven bits for dense ranks |
| Maximal r | 47,936 / 56,032 / 179,972 | 15,141,602, r/n ranges 5.33–20.00% |
| W5 actions | 60,623 / 84,864 / 166,288 | 15,040,731 literals + 5,488,957 copies |
| W6 observed max return length | 129 / 692 / 8,693 | sum ceil(n/maxW) = 322,071 |
| Distinct new full words | 10,306 / 16,308 / 30,854 | 4,103,527 obligatory first productions |
| Register results for new words, K = 16 | 83,581 / 89,107 / 92,623 | ≥ 20,731,582, including first productions |

The border comes from the final prefix-function entry on exact pre-RLE1
bytes. W5 is the session's one-candidate 32 KiB hash parse (4…256 bytes
per match), covering 92.83% of bytes. It is neither optimal z nor a
free parse. The record and register bounds refer to different inputs.

| Cache M | Blocks fitting 4n / 8r / 4r + 8σ bytes | Direct cold line fills ≥ | Hot read tariff ×4 |
|---|---|---:|---:|
| 32 KiB | 0 / 0 / 0 | 134,784,323 | 207.03 ms |
| 256 KiB | 0 / 0 / 176 | 76,496,993 | 117.50 ms |
| 2 MiB | 0 / 233 / 233 | 14,185,097 | 21.79 ms |

The 4r case is a **budget test** for a packed representation, with a
start/count pair per letter. It does not buy a constant-time predecessor
directory. When 8r plus buffers fits, store sorted (F start, L start)
translations. For example scan L to count by letter then scan runs
and insert directly in F order with per-letter counters. Derive interval
ends from the next start. Binary search gives Ψ and direct L access at
the destination would cost again, so derive F's letter from its cumulative
counts in cache instead. This takes scan I/O, O(n log(r+1)) work and O(r+σ)
words. All 233 fit at the nominal LLC share, none at L2. A small alphabet
keeps the counts cheap but says little about the Ψ sequence.

### Candidate upper bounds, with their premises

* W4 period folding can discover d by returning to p, then repeat from
  history. It saves no steps here. W9's forced suffix has 7,974 rows
  with histogram knowledge. Neither contradicts the independent-cell
  theorem. Charge supplying that histogram.
* In the search's `dep_row_visits` model, if each visit emits at most W
  bytes in one word and there are no extra emitters, apply
  [delivery](../decoder-floor/Floor.lean) to get ceil(n/W), tight with
  evenly spaced cuts and a supplied word table. At the observed W caps
  this is 0.863 active ms ×4 at 0.67 ns/hop before construction. W6's
  8,778,688 candidate independent literal pairs instead require selection
  and rewriting. Its paid two-step pass lost even at the session's
  favourable scaling.
* W5 `copy_prev` gives a concrete upper schedule for emission from an
  acquired script. Keep a ring, expand overlaps in order, and charge
  the full store stream. The ring occupies L1 before any metadata. The
  [search prices](https://github.com/lmmx/mibz2/blob/7271eb73d0847b17bae19adabd93345d6aa18ff1/research/explorations/decoder-counterexample-search/results/price-witnesses-measured.txt)
  range from 116.5 CPU ms at optimistic memcpy scaling with free parse to
  763.5 with a hash proxy. Source discovery from L remains unpaid in a
  supplied-script model.
* W1 reverses elimination but increases steps here. W2 saves five steps.
  W3 cancels 708,628 moves before guard costs. W7 counts 24,696,172 dead
  tape bytes under its own put convention. W8's clean tiles still need
  CRC. These are alternatives for individual `DecCost` fields. They
  do not supply independent deductions from one time. In particular,
  the sorting construction can omit eager word bytes and tour codes
  but must charge its own edge records, sorts and recovery logs. The
  C2.1 symbol scan
  priced at 1.449 ns per non-EOB symbol costs 144.73 CPU ms ×4 outside
  the inverse span. That tariff includes today's lookup mechanism.

## 5. Price ladder

Use [i9 prices](../../cost-map/results/i9-prices.json) and
[clock](../../cost-map/results/i9-floors.json). All entries are Open ×4
active CPU ms. The central tariff is 0.006 ns per read byte and 0.017
per delivered or written byte. This hot copy proxy is the F0 convention,
even for the line traffic sensitivity above. It is not a measured L3
miss penalty. The scalar scenario grants four simple operations per cycle
at 4.881 GHz, i.e. 0.05122 ns/op. Four is an explicit favourable issue
assumption. It is not a measured generic RAM instruction price.

| Work charged | ms | Scope |
|---|---:|---|
| Historical F0 | 15.043 | 2-byte records plus n, no line rounding |
| Capped-record reads and delivery | 15.044 | 510,121 of 510,140 input lines forced |
| 8-byte run records and delivery | 17.167 | 1,892,731 of 1,892,802 input lines forced |
| Raw column and delivery | 19.293 | 3,276,638 read + 3,276,646 write lines at ×1 |
| Raw plus first word productions | 20.134 | Additional 4,103,527 results at ×1 |
| Raw plus all forced register results | **23.540** | Replaces the preceding producer charge |
| Fully additive RAM + block tariff | **34.281** | All forced word operations plus all line traffic |
| Historical F1 | 122.6 | Idealised scan, strips, hops and dispatch |

This is a comparison across interfaces. For the raw column the scalar
bill alone is 14.988 ms from 26,212,160 word loads, 26,212,225 stores
and 20,731,582 additional results at ×1. The 23.540 row bundles ordinary
memory instructions into transfer prices. The 34.281 row prices them
separately as the abstract two-resource model permits. These tariffs
overlap on real silicon. With perfect overlap the larger separate bill
is 19.293 ms. Do not stack this on the prior 14.541 ms whole-file I/O
floor, which already includes final delivery. The raw column need never
be materialised in a fused decoder.

**Scale checks.** Apply the cut bound to the same 233 lengths on the
hard family, with no claim that these strings occur in Wikidata. It adds
2,747,256 / 1,912,184 / 0 worst-case line reads at L1 / L2 / nominal LLC
respectively, bringing the transfer bill to 23.513 / 22.230 / 19.293
ms. The RAM version adds 22,931,133 worst-case word loads for a total
issue bill of 15.439 ms. These are per-block maxima with reset. The
two-run example has L2 read tariff 0.320 ms for one 899,985-row walk.

The direct-layout fills above give an illustrative **1,872.50 ms** chase
bill if every row pays 0.67 ns and misses pay successive differences to
1.33 and 4.45 ns (Open interleaved hop tariffs). This uses the two cold
capacity bounds on the same trace. A single conventional 8-byte record
sort alone moves about **308.68 ms** at L2, using half-M initial runs,
fan-in 512, two read/write passes and the same hot rates. At L1 it takes
three passes (463.01 ms). These examples explain why neither extreme is a
candidate F1 replacement. The sort estimate is a schedule, no sorting
necessity theorem or priced constant for every contraction level.

## 6. Remaining question and verification

For uniform word RAMs under this cap, does arbitrary fixed-alphabet
inversion admit scan I/O and near-linear work simultaneously when the
column greatly exceeds M? Can one prove a super-scan lower bound for
that regime, or a sharper joint workspace/time curve between the two
constructions? This investigation leaves that gap open. A general
permutation bound on indivisible records would assume away packed
routing and recomputation. Even the set of stable maps has at most
σ^n choices for a fixed alphabet. [Packed inversion](../../foundations/packed-inversion/README.md)
also cautions against transferring scalar operation counts to growing
words with tables. The shortest-period theorem handles arbitrary
completions. Tight bounds with histogram or valid-only promises, including
SmallDec's balanced binary W9 question, remain separate.

The research time box was 15 minutes from acquisition, limited to proofs,
accounting and an untimed census. No prototype or hardware benchmark.
Inputs at 53527a678 and SmallDec 7271eb73d. To reproduce from the root
with Lean 4.37.1, Rust 1.99.1 and Python, first rebuild the pinned
`wiki.bz2` as [before](../decoder-floor/README.md#replay). Fetch the
search commit via PR 3832 if needed. Then run

```sh
d=research/explorations/bounded-inversion
proof=$(mktemp -d)
(cd research/explorations/decoder-floor && lean -o "$proof/Floor.olean" Floor.lean)
LEAN_PATH="$proof" lean -DwarningAsError=true "$d/Bound.lean"
bash "$d/replay.sh" /path/to/wiki.bz2 > "$proof/blocks.tsv"
diff -u "$d/blocks.tsv" "$proof/blocks.tsv"
python3 "$d/price.py"
```

Lean checks general lemmas. The mapping to the memory machine, the
upper schedules, the counter observations, prefix-function measurements
and the i9 tariffs are explicit external arguments. No verification of
the Rust decoder or lower bound on measured elapsed time is implied.
