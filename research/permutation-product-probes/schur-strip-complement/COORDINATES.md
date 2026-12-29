# Terminal coordinates during elimination

24 December, extension of #3918. The Schur-T and Peel STOPs stand. This
tests the other representation of the same Schur terminal interfaces,
keeping every original step. No set difference, endpoint merge, strip
peeling or downstream row contraction. No production, i9 or queue work.

## Frozen before the experiment

Compare full-order Open with two exact projections. Replace the bottom
terminal list by ranks alone (B). Also replace the top terminal list
by ranks, scattering finished ids into a sparse source directory (AB).
The unchanged terminal addresses may save prefix construction, terminal
link updates and final rank assignment. At the reconciled 0.5.35
10t_direct prices, construction, elimination and seal are 39.28, 130.66
and 43.06 CPU ms on x4. An optimistic opportunity of half the setup,
a fifth of elimination and a quarter of seal would clear 3%. That is
a reason to test, not a predicted effect. The decision is whether **paid**
terminal handling saves at least 3% of the whole modeled fresh call.

Use the 233 Open benchmark blocks for the objective and the first 80
qualifying blocks of previously unused c06 as held-out constructor stress.
Keep the old raw-window subset predicate for the stress sample only.
No fitting, tuning or cross-corpus correction. All input pins come from
bench/wikidata*.json and bench-data 21f17ee6. Compare every ordered
terminal interval, destination, and byte of every word, including on
all binary columns to length 7 with every retained mark. Self cycles
must disappear and terminal cuts must keep their widths. All covered
blocks must agree, with no hash substitution. Refuse oversized layouts
before use, falling back to the control. Route changes, malformed-input
handling, dictionary, bucket splitting, wiring, output and CRC receive
zero credit and remain untouched. Prices follow research/cost-map/plan.py
with release 0.5.35, including the five guardrails.

One safe Rust 1.99.1 VM diagnostic, same packed arena, same flat byte
tape, same ordered result. Time from strip and image-order input through
ready-to-seal output, including all rank mapping and directory traffic.
Charge the extra high-water bytes even for reused scratch. Single pinned
core, warmed buffers, one warm-up then nine interleaved rounds rotating
order, default and JCC-32B. Retain raw times. Apply the median paired
ratio to construction and elimination only. Also show the optimistic
sensitivity if it applied to all of seal. Stop each projection if either
build misses 3% on x4, held-out constructor regresses or exactness
fails. A survivor requires a full staged integration trial under its
own applicable gates. No extrapolation to a measured decoder speedup.
Budget one hour for this extension, two projections, no more than two
complete timing panels after build and exactness checks.

## The operation and its exact cost

Write $A$ for the top list and $B$ for the bottom list. In the full
auxiliary permutation both start with a prefix of width $m$. The $A$
prefix is the ordered complement of $LF(T)$, the $B$ prefix that of
$T$. Their coordinates run from 0 to $m-1$. Only the two active
suffixes, each of width $n$ initially, are consumed. A terminal
occurrence carries its **left rank** in a prefix in place of the link
pair. Its partner may still be active and its word may be nonempty.
A word of length zero is therefore insufficient to recognize a terminal.

Suppose $x$ is last on $A$ and $y$ last on $B$, with widths $a,b$.
Take $a\le b$ and $x\ne y$. After popping $x$, its new occurrence on
$A$ replaces the last $a$ positions of $y$ there. If $y$ is terminal
on $A$ at rank $r$, these positions are

$$
[r+b-a,r+b).
$$

Write $r+b-a$ on $x$ and leave the first $b-a$ positions at the same
rank on $y$. Drop $y$ at equality. The new word is $W_x W_y$ even
when the destination has already become terminal. Otherwise apply the
ordinary active-list update. Exchange the list roles and use $r+a-b$
for $b<a$, retaining the word order. Equal ids have both occurrences
in the active suffixes and close directly. The prefix boundary is an
initial cut and cannot be crossed by a split. Therefore these cases
inductively preserve the two full ordered partitions and their words.
For example, splitting the rightmost three positions off a terminal
of width eight at rank 41 writes rank 46. A later split of the
remaining five still starts at 41.

Let $s$ be the strip count, $g_d$ the number of initial gaps in prefix
$d$, $f$ the number of final nodes before bucket cuts and $q_d$ the
number of **strict** splits at a terminal on side $d$. Every such split
adds exactly one part to that prefix. Equal replacement leaves its
count unchanged. Self-closure touches no prefix. Thus, for each block,

$$
I=s+g_A+g_B,\qquad f=g_A+q_A=g_B+q_B,\qquad
q_A+q_B=2f-I+s.
$$

These are identities on nodes. Using the post-bucket band count in place
of $f$ overcharges both sides. In B, $g_B$ initial rank assignments and
$q_B$ rank additions replace construction of the bottom prefix links,
their split updates, and the final $f$-node bottom walk. In AB a node
becomes terminal on both sides exactly once. Its top left rank keys a
single scatter of its id. The final walk reads exactly $f$ ids by
advancing the top rank by each width, so stale holes in that directory
are unreachable. This eliminates both prefix lists but pays for $2m$
bytes of logical directory, actual capacity growth and $f$ scattered
writes plus $f$ dependent reads. It still needs the ordered output walk.

Both forms preserve all steps and puts. Their saving must therefore
come from a lower price per step or less work outside the loop. They
also preserve terminal order, so every input to the byte-bucket cuts,
word dictionary, RLE metadata, queue wiring and marked chase survives
unchanged. No split or row reduction is credited. A retained row returns
by a strip excursion followed by the existing thin-queue step.
This holds independently on every cycle. The width bound checks and
mark are inherited from Open. The diagnostic declines oversized inputs
with `None` before exposing a partial result. A decoder would have to
use its unchanged constructor on that path and keep the original scan,
fallback, CRC and error policy.

### Executable link to the cost map

`harness/src/coordinates.rs` stores a 16-byte piece per node, two
15-bit ids plus a tag bit in each link word, and a flat tape with a
four-byte length per concatenation. Logical arena size is $16(I+1)$
bytes. The tape uses $4+5\cdot256+4P+V$ bytes for $P$ nonempty joins
and $V$ joined bytes. All arms pay for a common $12f$-byte ordered
result. The shared diagnostic layout differs from the shipped inline
tape and its two-ended rank walk. Reported capacities include vector
slack and exclude common inputs, the separate validation oracle and
production buffers. No memory saving is inferred from this simulation.

The small test enumerates all 1,538 marked binary columns through length
seven, with singleton strips at every unmarked position. On each small
and real block an independent inverse-translation oracle starts at
every retained row, checks each byte against the unique strip whose
image contains the current coordinate, and checks the endpoint in the
complement of the images. This covers every terminal and every word,
including empty words, without hashing. It validates the constructor
boundary only. The older `RollWord` comparison is a polynomial
fingerprint, and the earlier timing proxy carried lengths. Neither
constitutes an independent byte comparison or CRC verification.

Run `bash research/permutation-product-probes/schur-strip-complement/coordinates.sh`
from the repository root with the pinned bench-data revision fetched.
`CPU` selects the core. For replay without a corpus run
`python3 research/permutation-product-probes/schur-strip-complement/replay_coordinates.py`.
The replay checks the identities and joins every main row to the
existing `block-costs.tsv`, then calls the shared planner. Row fields
are panel, ordinal, n, m, strips, initial nodes, steps, puts, two gap
counts, two split counts, final nodes, joined bytes. Timing fields are
panel, round (zero is warm-up), arm (0 full, 1 B, 2 AB), elapsed ns.

## Evidence, 24 December

Protocol 7d2d24c8b, measured Rust tree 514d059a6, rustc 1.99.1
(58cf8f9c3), shared Xeon Platinum 8573C VM, pinned CPU 3.
The previous P5 screen used a different denominator. The reconciled
fresh-call baseline is 146.807 ms modeled (137.84 ms measured in the
release comparison). At 1,410.707 CPU ms, the 3% target requires
42.321 CPU ms out of 169.941 for construction and elimination.
Both stages are part of induction, so there is no cross-stage overlap
credit. If $R$ is the median paired constructor time ratio, the screen
changes the two prices by $R$, leaves their counts fixed and uses
the shared default i9 profile for both builds. JCC-32B is a code layout
control. There is no 0.5.35 JCC price profile.

| panel | initial nodes | final nodes | top gaps | bottom gaps | top splits | bottom splits |
|---|---:|---:|---:|---:|---:|---:|
| benchmark x1, 233 | 1,802,974 | 816,102 | 503,341 | 544,612 | 312,761 | 271,490 |
| c06, 80 | 689,538 | 422,669 | 200,570 | 228,609 | 222,099 | 194,060 |

The 816,102 final nodes on x1 differ from the 827,858 bucket-cut
bands. Plugging the latter into the identity would add 23,512 spurious
split updates. The reconciled counts give 584,251 splits before
bucket cuts. The held-out subset has 416,159 splits despite having
only 80 blocks. This is a measure of terminal work, independent of
the count of empty words in the original Schur experiment.

**STOP for both projections.** The real held-out and benchmark panels
matched every interval and byte in both builds. All 233 benchmark rows
matched the cost map on n, m, strips, initial and final nodes, steps,
puts and put bytes. This includes all 2,668,970 steps and 32,908,218
joined bytes. No layout refused a tested block.

| build | projection | c06 constructor | main constructor | fresh x4 wall change, modeled | if seal moved too |
|---|---|---:|---:|---:|---:|
| default | B | 0.9997 | 1.0338 | +0.407% | +0.510% |
| default | AB | 0.9962 | 1.0387 | +0.467% | +0.585% |
| JCC-32B | B | 0.8921 | 0.9605 | −0.476% | −0.596% |
| JCC-32B | AB | 1.1060 | 0.9811 | −0.228% | −0.286% |

The best main constructor ratio is 0.9605 against the required 0.7510.
A sign change across builds and large round-to-round variations on the
shared VM prevent inferring even the direction on i9. Induction prices
predate the deployed kernels. The experiment supplies no hardware
counter result and makes no cache or branch prediction claim.

Peak vector capacities in bytes, identical for both builds, were
884,736 for full and B versus 1,603,728 for AB on the objective.
On c06 they were 622,592 versus 1,459,288. AB's extra 718,992
bytes per worker on the benchmark would be 7,189,920 for ten such
workers. B needs no new array. The common model places all 21 blocks
of text, runs, pattern, records and random outside Open. Their projected
change is zero by routing. This leaves empirical guardrail behavior
unmeasured. Nothing here changes the production decoder or its failure
paths.

Earlier work [paired the mutable gaps](../../composition-probes/paired-gap-endpoint/README.md)
and [precomputed gap overlaps](../../composition-probes/open-prebuild-node-skip/README.md).
Here a terminal holds a coordinate throughout the same sweep. Replacing
the bottom assignment walk alone still keeps every joined word and
every active meeting. A larger cut requires changing that part of the
work. These results provide no reason to transfer either layout or spend
an i9 run. Raw logs are in `results/coordinates-{default,jcc32}.txt`.
