# Can bzip2 locate independent output segments from runs?

**Yes for exact positions. No material saving in the fresh whole-output
call with the builders tested here.** On primary Wikidata the one-pass
16-step construction and sampling use **0.351 map probes per input
row**. They need no preliminary traversal from the primary row. An
independent page writer also lands bytes at their final addresses
across RLE1 edits. The remaining work per probe is too expensive.
Even supplying the complete 32-step table and charging only the
sample lookups and the rest of the decoder lost all ten pairs against
the existing direct route.

This is a research result under `decoder-composition--lf-text-anchors`.
No decoder, admission, workflow or queue changes. The 0.5.36 version
bump through facca4332 left the pinned decoder sources unchanged.
Start with the
[derivations](THEORY.md), [checked laws](Anchors.lean), [append-only
registrations and results](LOG.md) or [replay commands](REPLAY.md).

## What changes from the stopped proposals

[#3872](https://github.com/lmmx/mibz2/blob/ecaa416b42f140911c8e5e1849ad7215b77502ec/docs/journal/2026-12-22-reimagined-decoder.md)
showed the costs of finding an offset for each retained visit, finding
all text ranks before phrase copying, and combining per-piece checksums.
Here the required information is a list indexed by **time**. Entry j
names the piece at byte jt of the marked pre-RLE1 sequence. The same
row or word can appear at several times.

[Kempa §5.1](https://arxiv.org/pdf/1712.04886) computes LF powers on
run intervals, starts at a sentinel and sorts samples for SA and ISA.
bzip2 has a primary row p and a length n. Use P, the inverse of stable
LF, and take n steps forward, emitting L[P(x)] from row x. Construct
the labelled translations for t steps, query from p and keep the
answers in time order. Clip the last word. There is no sentinel,
divisibility requirement, assumed return after n steps, or sort.
This changes the acquisition problem itself. No BM8 representation
is required.

For maximal last-column runs let D contain their starts mapped by LF.
Two adjacent rows share both the length-t word and the translation
exactly when the **right** row avoids D at times 0 through t−1.
The full set of left endpoints is

    D_t = D ∪ LF(D) ∪ … ∪ LF^(t−1)(D).

**Direct construction.** From every d in D follow LF to the previous
D or t steps, whichever comes first. This discovers K = |D_t| cuts
in exactly K probes. Keep the chain links and initialise a forward
window at each chain tail, with one seed on each closed cut component.
Sliding back along the links gives every word and displacement. The
overlapping bytes can share a tape. With s seeds and q = ceil(n/t)
the one-pass count is K + st + q, including the real serial queries.
The simpler reference recomputes the links, adding K probes. Even
the one-pass 16-step code needs **another K rank operations** to
post the records. Thus its 0.35136n map probes use 0.54704n rank
operations including postings on the primary file. Bitmap scans,
base construction, memory and output remain on top. K can equal n. No general sublinear running-time claim follows.

## Fresh whole-output comparison

![All paired ratios by trial order. The charged constructions are far to the right of one.](data/pairs.png)

[Control](https://github.com/lmmx/mibz2/blob/b48edda38aa1e0ad51d221862831153ac2708dcf/src/placed/contiguous.rs)
is the fresh contiguous attempt underlying `decode_parallel`, with
ordinary fallback. Force this route on both sides because a four-CPU
quota can change dispatch. Same locked Rust 1.90.0 release binary in
each pair, four workers, shared Xeon Platinum 8573C VM, Wikidata ×4.
Every timed call takes a compressed slice to **838,800,784 returned
bytes**. It includes scanning, routing, front end, allocation, first
touch, all requested construction and queries, RLE1, actual stores,
block CRC and combined stream checks. Byte comparison against the
independent reference and destruction are outside. All direct calls
succeeded. Each trial replaced the path on 932 large run blocks.
No extrapolation of these VM walls to the i9.

| Mode |  What happens on those blocks | Control ms | Trial ms | Paired ratio [2nd, 9th] | Wins |
|---|---|---:|---:|---:|---:|
| [1](data/direct-1.tsv) | **Paid** 8-step table, samples, write then settle | 1,483 | 9,513 | **5.798** [5.046, 7.524] | 0/10 |
| [2](data/direct-2.tsv) | **Paid** 32-step table, samples, write then settle | 2,261 | 22,875 | **10.737** [9.650, 13.881] | 0/10 |
| [3](data/direct-3.tsv) | Supply 32-step table, pay queries, write then settle | 2,001 | 3,907 | 1.937 [1.760, 2.402] | 0/10 |
| [4](data/direct-4.tsv) | Supply table and IDs, write then settle | 1,280 | 1,108 | 0.880 [0.670, 1.315] | 8/10 |
| [5](data/direct-5.tsv) | Build Open, supply row and post-edit starts every 256 visits | 1,783 | 2,061 | 1.164 [1.058, 1.310] | 1/10 |
| [13](data/direct-13.tsv) | Supply base and 32-step table, pay queries and **final pages** | 1,679 | 2,839 | **1.769** [1.234, 2.075] | 0/10 |
| [10](data/direct-10.tsv) | Supply base, table and IDs, pay edit plan and final pages | 1,562 | 1,304 | 0.775 [0.665, 1.001] | 8/10 |
| [11](data/direct-11.tsv) | Supply those and edit plan, pay final pages and CRC | 1,481 | 1,005 | 0.672 [0.609, 0.823] | 10/10 |

One warm-up, then ten alternating pairs, five in each order. The
ratio is the median of within-pair ratios. The other columns report
separate medians. The brackets describe dispersion on a shared VM.
[Mode 12](data/direct-12.tsv) restores **all** work to final pages.
Its one validation pair took 21,877 ms vs 1,437 ms. This is an
execution check only. The much slower paid 32-step builder had
already failed its registered grid.

Supplying data changes memory and cache conditions. These rows
diagnose which information could be valuable. Subtracting their
times would give a misleading stage price. For example, mode 10's
order-stratified medians were 0.950 and 0.723. The process high-water
marks, including the compressed copies, expected output and control,
were 1,143,200 and 1,238,792 KiB in 1 and 2, 1,267,544 KiB in 12 and
about 3,487,000 KiB with the 233 supplied snapshots in 10, 11 and 13.
The paid calls carry no cross-call index. [budget.py](budget.py)
recomputes these diagnostics.

**Exploratory CI.** The existing [hosted route comparison](https://github.com/lmmx/mibz2/actions/runs/51564541264)
ran six rounds each on Intel and AMD. Whole ×1 general/older ratios
were 1.189 and 1.181 with identical hashes. This checks the choice of
control on small runners. The workflow compares dispatch rules only.
Candidate grids above ran locally. The similarly named workstation
exploratory check requires admitted queue rows. No paid result
earned such a request.

## How much was actually acquired?

The first two columns are the first 117 and remaining 116 Open blocks
of the primary corpus. The latter were reserved for per-block prediction.
Both occur in the aggregate fresh calls, so there is no independent
primary speed holdout. The third column is 256 original blocks at
indices 3276–3531 of a distinct Wikidata dump, outside #3872's c00.
The policies are frozen from training. The independent references run
on all 256 blocks including eight small ones. The direct integration
takes its large-block branch on 248 and leaves the others to stock.
[Decoded SHA-256 digests](data/blocks.tsv) are distinct across all
431 primary blocks and these 256 blocks. This checks whole-block
identity. Shared fragments and repeated substrings are expected.

| Observation | Training | Primary holdback | Distinct tail |
|---|---:|---:|---:|
| Rows before RLE1 | 105,298,817 | 104,398,845 | 223,180,560 |
| Final bytes | 105,295,270 | 104,396,034 | 223,200,000 |
| Runs r / n | 0.07249 | 0.07192 | 0.13572 |
| Open retained rows m / n | 0.12386 | 0.12956 | 0.22976 |
| 16-step intervals K / n | 0.19538 | 0.19598 | 0.40571 |
| 32-step intervals K / n | 0.27643 | 0.27885 | 0.55178 |
| 32-step translations ignoring labels / n | 0.2689 | 0.2719 | 0.5453 |
| Distinct 32-step IDs actually sampled / n | 0.01688 | 0.01762 | 0.02485 |
| 16-step one-pass probes incl. queries / n | 0.35020 | 0.35254 | 0.65187 |
| 32-step one-pass probes incl. queries / n | 0.45421 | 0.45920 | 0.81452 |
| 32-step possible quartet rows / actual edits | 6,448 / 6,448 | 5,578 / 5,578 | 20,157 / 20,156 |
| Sampled words examined for edits | 0.193% | 0.166% | 0.257% |

On the primary file, a 32-step index constructs 58,219,528 records.
Only 3,616,590 different records are used by its 6,553,071 samples.
Losing the word labels saves few boundaries. Constructing just the
used records would require knowing their positions first. The
aligned subproblem oracle and adaptive alternatives below explicitly
charge for discovering them.

## Final contiguous pages

[landing.rs](landing.rs) finds the F interval for each possible
four-equal-byte start using three backward extensions in that byte's
bucket. Pull each such row back through 0 to 31 LF steps. Mark the
possible token IDs, check starts only in flagged words with four bytes
of lookahead and skip consumed counts. If 32 times the candidate count
exceeds n/4, parse all token starts. A missing count declines the
attempt. A cyclic quartet at the one-byte block 3385 produces no
physical edit.

Keep an edit at each **count byte** u. If it says h more copies of c,
write h copies in place of that one byte. The four earlier bytes
remain literals. This yields the exact final destination for a pre-RLE
boundary i, even if i is inside a quartet or next to a zero count.

    final(i) = i + sum over counts u < i of (h − 1)

The plan gives disjoint slices for 256-token pages (8,192 input bytes).
The experiment fills them in reverse order into the returned allocation
and checks CRC over the result in output order. It demonstrates page
independence without claiming a parallel speedup inside a block. Only
11,747 of the 6,553,071 sampled words required inspection in the
primary file. The maximum retained edit/page plan occupied 34,544
allocation bytes. The separate candidate bitmap, run index, table,
IDs, and output still have to be funded.

## What it would have to cost

The [0.5.35 cost map](../../cost-map/README.md) gives 146.807 ms
wall for `10t_direct`. The registered 5% goal requires 84.383 core-ms
saved at κ = 0.104066 and overlap correction 0.1641. Removing pass 1,
construction, elimination, sealing, wiring and chase frees 404.391 +
170.575 core-ms on ×4. After reserving the goal, **0.5849 ns per
Open input row** remain for acquisition if spelling is retained.
Replacing spelling too, while reserving first touch, leaves **0.9192
ns per row including the new writer's stores**. Keep the front,
ordinary fallback, RLE1 and CRC in the account. The actual calls time
all of them afresh. [price.py](price.py) derives both allowances.

As a sensitivity, charge 0.294 ns per run and per posting, 4.45 ns
per serial query and 0.10 ns per row for stores. The maximum price
a of each base probe for a single-pass fixed jump becomes

    a = ((0.919218 − 0.10)n − 0.294(r + K) − 4.45q) / (K + st).

| Stride | Training | Primary holdback | Distinct at the same allowance |
|---:|---:|---:|---:|
| 8 | 1.000 | 0.998 | 0.323 |
| 16 | 1.607 | 1.594 | 0.648 |
| 32 | 1.366 | 1.348 | 0.610 |

These are conditional break-even prices, with every remaining
unpriced task free. The last column asks how workload shape changes
the required price. The planner allowance is calibrated on the
primary only. No target speed, guardrail verdict or architectural
lower bound can be inferred from a VM instruction count.

## Constructions, alternatives and stopping tests

The [log](LOG.md) freezes each test before its measurements. Component
times below are standalone training diagnostics in ns per pre-RLE1
row. The reference walk and expected bytes are isolated from the
constructors. Only the fresh call grid above measures a paired decoder
wall. The operation counts used for screening include all entries,
even unreachable ones, unless an explicitly stronger oracle is named.

| Test | Result and limitation |
|---|---|
| [A · ordered interval powers](powers.rs) | Two linear merges square the partition in source and image order. Exact at powers 1–256. Setup through t=32 cost 44.70. |
| [B · final cuts only](frontier.rs) | Discover and fill K intervals, retain whole words. Setup at 32 cost 28.56. The lowest training sum was 14.52 at 8. The paired paid tests D1–2 failed. |
| [C · lazy subqueries](sparse.rs) | Perfect reuse of balanced 32-step trees still needs 0.35311 probes per row. Allowing every binary split within clipped segments needs at least 0.22618 by fractional charging, already 1.0065 ns at 4.45 per dependent probe. This does not exclude batched independent work. |
| [D · existing Open consumer](pages.rs) | Even prior knowledge of starts **after** edits, with the existing constructor still charged, lost 9 of 10 fresh pairs. |
| [E · adaptive jumps](adaptive.rs) | Train on both directions. Extending to the first width below 8 with cap 32 needs 0.11676 queries and 0.50456 examined children per row forward. Its optimistic bill was 0.8303, 0.8447 on holdback and 1.2921 on the distinct tail. |
| [F · arbitrary tilings](cover.rs) | Grant free phase, any partition with tile lengths ≤128 and omit unused prefix extensions. A fractional forward bound at 4.45 gives 0.56585, 0.56764 and 0.97749 on the three sets. It only charges explicit prefix tries with separate terminal records. |
| [G · overlap tape](overlap.rs) | A 32-step chain shares payload, 0.41838n bytes vs 8.8458n for full words. Posting to a dense array for rank-free queries lost even with hardware POPCNT. |
| [H · prune on discovery](pruned.rs) | Build E's selected forward rule directly from the runs in 0.22973n base probes. Construction beyond the base table alone took 18.09 and the full component sum 26.79. |
| [I · shrinking images](pruned/collapse.rs) | After eight 32-capped jumps, only 31.34% of the eight-jump keys remain. Accounting for finding those rows and squaring made the cheapest plan at 1.33 use no restriction and no powers. It still cost 0.98746 before the omitted overheads. |
| [J · reverse an entire schedule](pruned/schedule.rs) | Four width-4, cap-8 jumps composed without intermediate tables. 0.26748n records, 0.11720n seed probes and 0.04628n queries. Its 0.89623 optimistic screen passed. The paid component sum was 57.73. |
| [K · independent final pages](landing.rs) | Sparse edit detection and page starts work. Full restoration failed. Even free construction with the serial queries charged lost 10 of 10 in mode 13. |
| [L · weighted stopping](weights.rs) | Of 85 clocks, fixed 16 wins at 1.33 per base probe. [Single-rank construction](fast16.rs) recognises the next cut from the same lookup, batches seeds and shares payload. The base, builder, queries, writing and RLE1+CRC took 1.416, 9.578, 2.403, 0.385 and 0.734 respectively. No additional paired call earned. |

In L the 16-step tape used 0.28193n bytes on training, while all its
builder vectors reached 9,743,828 bytes for the largest training block
and 13,370,991 for the largest distinct one. B32 needs 36K bytes of
word and shift entries before the rank directories, base, samples,
working buffers and destination. [The memory account](THEORY.md#b-only-the-final-cut-set)
and the peak RSS observations above describe different quantities.

### Why reversing an adaptive schedule works

Unroll **time**, including past the end of the marked text. Let G(i)
be the next time after a forward jump. Let B(z) be the start reached
by applying the same stopping test in reverse from z. For a shared
subinterval-closed continuation test, including the step which first
fails it,

    G(i) > z    iff    i > B(z).
    G^j(i) > z  iff    i > B^j(z).

Thus a base cut at time z is reached by exactly the starts in
(B^j(z), z]. Walking **back from cuts** with the dual rule finds
the necessary cuts for a whole schedule. No intermediate power
needs a lookup. This explains the constructive J result and why it
remains exact on short cycles. The proof is about preimages, without
giving the constructor a time array.

### What the lower charges do and do not exclude

For a primitive lap, the one-pass builder makes one probe per final
cut and pays for the first forward window of each chain. Let K(A) be
the size of the fixed A-step partition. A clock guaranteed to advance
between A and H rows before clipping needs at least K(A) postings,
K(2A−1) base probes including seed work, and ceil(n/H) queries. For a
more flexible clock, [forced.rs](forced.rs) also charges the splits
and gap coverage that a decision forces on every row sharing the
same run sequence. It grants an arbitrary tiling and rounds prices
down. The independent [checks](forced.py) verify these charges against
all the tested clocks, including those frozen on training.

At H=32 with base and query prices both 4.45, the conditional
minimum for regular spacing [16,32] is **1.527** on training and
**1.538** on holdback. With no lower spacing guarantee, the stronger
prefix calculation gives only **0.806** and **0.811**. Both leave
a gap to the 0.9192 allowance. On the separate tail the respective
regular and flexible charges rise to 2.821 and 1.365. The best measured count
combination among the 85 tested clocks under the same tariff was
1.593 on training, at cap 16 with fractional width charges.
This limits the tested construction and its prices. It leaves other
representations, different primitives and other schedules open.

### Could free per-block selection save it?

Give an oracle **any integer H per block**, any stopping rule with
steps in [ceil(H/2), H] before clipping, one free initial lookup and
free refusal on any block. Use a lower bound on the number of probes
and postings, including for untested horizons. This gives an upper
bound on saving **within that model**, including stock work on blocks
the oracle declines. The [calculation](envelope.py) uses the same
0.294, 4.45 and 0.10 prices for posting/run, serial query and stores.
Only the price of a base probe changes.

| Base probe | Best possible saving, first touch reserved | If first touch also free | Fixed 16 actual counts, touch reserved |
|---:|---:|---:|---:|
| 4.45 ns | ≤0.065% (5 blocks) | ≤1.152% (73 blocks) | 0% |
| 1.33 ns | ≤17.790% (231 blocks) | ≤27.575% (233 blocks) | 9.021% |

The first two columns count blocks with a positive allowance. These
are ceilings under the planner's wall conversion. Even the fixed-16
column prices operations hypothetically and omits unpriced overhead.
At 4.45, allowing the oracle to choose among all six frozen clocks
(including the irregular weighted rule) also selects **zero** blocks.
At 1.33, it prices at 9.026%, barely above fixed 16. This pinpoints why
the direct 16-step implementation was worth testing. Its measured
base construction alone exceeded the total budget on the VM.
See the [derivation](THEORY.md#l-free-selection-of-regular-spacing),
[raw totals](data/envelope.txt) and [break-even bills](data/budget.txt).

Can the constructor itself supply many anchors for free? Its backward
chains and seed windows already expose stretches of consecutive rows.
Give away **all** queries within H steps of a base cut in either
direction, including alignment to the right text positions. Gaps still
force queries. With 4.45 ns base probes, the selectable wall saving
then rises to **at most 0.942%**, or 4.899% with free first touch.
The latter is close to the 5% target and sensitive to prices. At
1.33 ns the corresponding ceilings are 21.983% and 31.780%. The
[gap argument](THEORY.md#l-giving-away-every-exposed-sample) covers
these particular stretches. It leaves jumping across unseen gaps or
answering several queries from one record open.

## Exactness and scope

* The interval tests cover every mark of every binary last column
  through length 10 and ternary through length 7, including columns
  that no single cyclic text could produce. They compare against
  explicit stable sorting. Separate checks cover short cycles, many
  ties, tails, counts of zero and 255, adjacent edits and seams inside
  words and pages. The bounds that require a primitive marked orbit
  check that condition. The paid algorithm has no such premise.
* The three paid paths matched the independent output on the whole
  primary, the entire distinct suffix and concatenated adversarial
  streams. [Constructed compressed columns](data/marked-inputs.tsv)
  test 65,537 rows whose mark 1 finishes at 2, a nonclosing
  899,999-row case, and nonclosing RLE1 counts. Five successes also
  match libbzip2. Bad pointers, missing counts, block and stream CRC
  errors preserve the public decoder's error kind, block and bit
  [in all three modes](data/marked-results.tsv). Fourteen more
  mutations per mode matched. No claim of exhaustive malformed-stream
  equivalence or Rust verification.
* [The first power census](data/distinct.tsv) retains one interrupted
  diagnostic timer. [Its repeat](data/a-tail-check.tsv) agrees on all
  2,304 structural records. The reports use the repeat for that
  timing. [Binary checks](data/late-code.txt) confirm the sample,
  landing, CRC and POPCNT paths at the built pins. They make no PMU
  attribution.

**Next useful discriminator.** A different source of time positions
would need to return several ordered IDs or a whole usable range in
one operation as part of construction. First price the number of
such operations *and their discovery* against the allowance above,
with final pages and validation unchanged. Mode 13 removes the entire
builder and still loses. Improving only the stored words or the
interval builder leaves that serial path in place. No paid design
passed the frozen ≤0.95 median, 8/10 wins and unseen-block criteria.
No physical claim or production recommendation.
