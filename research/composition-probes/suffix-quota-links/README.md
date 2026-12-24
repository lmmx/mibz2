# Which part of spelling vanishes with a visit?

**STOP at the constructor and its discriminating control.** The
selective dictionary removes **27.14%** of held visits and emissions.
Given its actual wiring cost, a removed command still needs to save
1.71 / 1.74 ns in spelling to reach a 3% fresh-call gain. The
matched writer contrast gives **0.43 / 0.55 ns**, even before
pricing the other changes. The old residual would have passed this
constructor. The observed conditional operation does not. No new
production path, hardware decision or claim of whole-call speedup.

[Pre-data rules and locks](REGISTER.md) · [Lean](Quota.lean) ·
[ledger](ledger.py) · [results](measured.txt) ·
[exhaustive cases](tiny.rs) · [live replay](replay.sh)

## A reusable short-command account

A fresh call must reconstruct bytes from the primary mark, expand
RLE1 and check the lengths, resources, block CRCs and combined
checksum with the same refusals and malformed outcomes. A graph
vertex, a dependent visit and a writer issue need not correspond
one to one. Here the graph stays full-sized. A cut removes a
visit and a short-command issue. The new commands are at most
eight bytes before edits. Byte count, LONG work and destination
pages have no general reason to shrink.

Start with the common [0.5.35 release profile](../../cost-map/plan.py)
on fresh 10T direct x4. 146.807118 ms model, 137.843 ms fresh-call
observation in the [reconciliation](../../../docs/journal/2026-12-23-cost-map-reconciliation.md).
The target is 83.8800784 ms at 838,800,784 bytes. No fitting to this
comparison or to another corpus.

The release profile allocates 445.796 core-ms to spelling. Its
m term, 2.032810 ns per command, is a **remainder** after removing
output pages and LONG. There is a direct physical control for the
part in question. [The i9 measurement](../../explorations/long-visit-residual/pmu-i9/readback/extras.txt)
takes 2.98, 3.02 and 3.01 cycles per command on filtered short
tapes. Use a single 3.00 cycles at 4.881 GHz (0.614628 ns) in every
forecast here. The 8.685 ns 1T LONG increment transfers at the same
clock convention to 9.430547 ns. Its calibration is **real minus
filtered short**, so the corresponding short pool excludes LONGs.
The old 14.1 ns regression slope plays no part. The shipped
`worker-kernel-stack` enables `spell-inline-long` transitively.
[The active loop](../../../src/open/out_tail_tour.rs) issues one
command at a time. A 16-literal fast path in an inactive branch
cannot be counted.

| Direct x4 account | core-ms | Follows |
|---|---:|---|
| Page installation and excess user cycles | 165.347 | Output pages on this fresh route |
| 4 × 24,859,530 short commands | 61.117 | Short-control work |
| 4 × 1,708,051 LONGs | 64.431 | Post-edit LONG count, constant here |
| Unallocated difference | 154.900 | Held fixed |
| Total | 445.796 | Original spelling charge |

This is a **conditional** allocation within the same total. The
planner's older hook has 1,707,792 LONGs per x1. The actual edited
count agrees with [the edit accounting](../ordered-phrase-column/README.md).
We do not assign the 154.900 to the kernel, queues, page system or a
particular instruction. The 1T control cannot identify all of those
in a fresh 10T call. We keep them paid and test a generous sensitivity
that scales the entire 280.449 core-ms left after pages by the warm
writer ratio. No first-touch or deallocation change is credited.

Write f = D/m for the fraction of cuts, r for the new/old wire
ratio, c = 1.605104 for chase, w = 0.383914 for wire excluding the
band term, s for writer saving per cut, a for all other new work in
ns per original command. The [executable transfer](ledger.py)
cross-checks the planner with unchanged storage, bands, original
counts and no smaller-graph latency gain. M = 106.270324 million
original commands on x4.

```text
net = f(c+s) − w(r−1) − a
wall = W − κ M [net − α max(0,net)]
need(T) = (W−T) / (κ M (1−α))
s_required = (need(T)+w(r−1)+a)/f − c
```

κ = 0.1040663 and α = 0.1641. The 3% threshold needs 0.476422
net ns/m. The 10 GB/s target needs 6.807078. Even the unrealistic
deletion of every dependent visit and every short issue, at zero
construction cost but with the other charges fixed, gives only
170.575 + 61.117 = 231.692 core-ms against 723.390 needed. A
larger design has to remove work outside that pair of terms too.

This resolves one earlier decision without another whole-call run.
[Complete layers C](../fenced-prefix-links/) required s of at least
1.353 / 1.420 on held. Its positive 0.182 / 0.165 ns/m of spare
budget at the residual price becomes a deficit of 0.198 / 0.216
under the prospective control. That study's full-call STOP stands.
The change here is **when to stop** a similar constructor.

## A dictionary smaller than the full suffix product

Let π be any command permutation. Label each literal source x
by a tier t(x), with zero for inactive letters and other commands.
Write P for the pins including the mark. Give each active literal
a flag deciding whether a compound headed by it can be extended.
Call a non-extensible head cold. Its singleton is still usable.
A path can now stop after a frequent singleton yet allow longer
phrases through another letter in the same tier. This relaxes
[complete layers](../fenced-prefix-links/) without
[issuing two commands](../implicit-first-link/) or using a fixed
[radix cap](../../permutation-constructor-probes/radix-inline-wire/).

For y = π(x), define

```text
A(x) = [y ∉ P and 0 < t(y) < t(x)]
d(x) = A(x) [1 − cold(y) d(y)]
D    = Σ d(x)
V    = m − D
Q    = count of all sources with tier > 1
```

There is exactly one solution by strict descent. Every target has
one predecessor, so each selected arrow hides its target exactly once.
Even a source that will be hidden must construct its outgoing
entry. Each solution is also ordinary first return with additional
proof pins at the cold selected sources. No physical table of these
pins is made. The original pins and at least one head on every
component survive. At a success prepend the literal to the child's
entire command and take its jump. Otherwise issue just the original
command with the original next address. Applying this equation at
each live head preserves every marked prefix, including repeated
laps on short components. Actual acceptance must still enforce the
same traversal checks and original fallback.

### Alternating count without constructing a graph

Let Pⱼ count all directed paths of j admissible arrows, with
**every interior letter cold**. Let Tⱼ count those whose last arrow
actually fires. Each candidate path either ends in a success or is
blocked by a cold success immediately after it. This partitions
the paths exactly.

```text
Pⱼ = Tⱼ + Tⱼ₊₁             D = T₁
P₁ − P₂ ≤ D ≤ P₁           D = P₁ − P₂ + P₃ − P₄ + …
```

The sum terminates at depth minus one. This works on a permutation
with any number of cycles. [Quota.lean](Quota.lean) proves the
bounded evaluator, reduction to first return, local spelling
implication, partition, finite alternating sum, dictionary charge
and packed comparison. It imports [Fence](../fenced-prefix-links/Fence.lean)
and hence `LeanBwt.Cost`. The proof treats the underlying arrows
and word equations as hypotheses. The program checks those
independently. It is not a proof of Rust refinement.

Example with cold letters a>b>c and opaque X. Pin the first a in
each cycle `abcXbX` and `abXbcX`. The labelled pair counts are
identical, including the seam. The first cycle cuts one arrow,
the second two. A pair matrix misses the obstruction. In a different
example with published b, storing abc
and bc also does not license charging 2+1 saved visits. Only two
arrows disappear.

[grammar.rs](grammar.rs) counts qualifying paths ending at each
position using a single running length and a histogram. It also
evaluates the local rule backwards. On the 116 held-out blocks the
positive-length counts were 3,819,617, 152,508, 3,045, 23, 2.
Thus 3,670,133 visits disappear. The two-term lower bound misses
by only 3,024, whereas adding all stored word extensions gives
4,266,790. The last number would overstate the gain by 596,657.

### One threshold per source letter

Let nᵢ be the number of letters in tier i, hᵢ the number publishing
their compounds and qᵢ the number of already published codes.

```text
q₁ = 0     qᵢ₊₁ = qᵢ + nᵢ + hᵢ qᵢ
slots = Σ nᵢ (1 + qᵢ)
```

Place identity codes at 0..255, published words from 256 in
strict layer order and terminal products after the published
part. A nonliteral code moves up by slots. Each active head has
a singleton and qᵢ consecutive products starting at first. For
R = 2^bits, a child packed as u = code R + next, and original
successor v, compute

```text
edge = if u < (256 + qᵢ) R then u + (first − 256) R
       else single R + v
```

Issue inactive literals **last**. Before then, no child is an
identity code. Unwritten rows and pins have the maximum u32 value.
Pins are saved and masked between active layers, then restored
using the minimum over the saved and final values. The same
layer cannot observe a qualifying new write. Each product lies
above its singleton, which allows counting all cuts in the store
loop. [paid.rs](paid.rs) includes initialization, original outq
fragments and full or rebased partial rank epochs, all 96 anchors,
visit certification and AA band metadata in byte order. It does not
read an old graph. [book.rs](book.rs) independently interprets
every original arrow, including unused rows.

The packed guard is `16 ≤ bits ≤ 18` and dictionary length
including the extension at most `2^(32−bits)−1`, preserving STOP.
A complete decoder would have to reserve edit growth too, otherwise
use stock without gain. Scratch retains all m edges. The extra
11,575 slots alone would take 196,775 bytes at 16 bytes of data
and one width per slot. A global immutable prefix could share
part of this. Here the maximum edited dictionary had 15,199 slots,
or 4,938 after an oracle remap. These are counts, not peak RSS.
Treat dictionary setup, allocation, edit transport, new refusals,
any added cache cost outside the two kernels and all fallback
overhead as free for the rejection test.

## Choosing a single book

[fit.rs](fit.rs) uses the first 117 Open blocks. Insert separators
before the anchors, collapse opaque commands to 256 and train on
110 literals, 5,075 directed unequal pair types and 43,897 distinct
letter triple types. Search 24 profiles, four starts apiece by
exchanges on 8(P₁−P₂)−2Q. Score four finalists on 8D−2Q. This
search yields a feasible point. The inequalities apply to any
such book.

Registration 85d43a716, [training hash](training.sha256) and
[table 17](tables.txt) locked at f7ab0d894. For n = (12,8,8,8,10,11)
and h = (0,4,2,1,0,0) the lower score is 16,465,734 against
16,487,726 exact. No held adjustment. The remaining 116 blocks
test transfer within this file. Earlier studies used this same file.

| Open split | m | D | m−D | Q |
|---|---:|---:|---:|---:|
| Train | 13,042,101 | 3,614,050 | 9,428,051 | 6,212,337 |
| Held | 13,525,480 | 3,670,133 | 9,855,347 | 6,337,372 |
| x1 | 26,567,581 | 7,284,183 | 19,283,398 | 12,549,709 |
| x4 | 106,270,324 | 29,136,732 | 77,133,592 | 50,198,836 |

No extrapolation to other code paths. [tiny.rs](tiny.rs) checks
938,854 labelled permutations and pin subsets through four rows
over seven labels. Of these 702,660 have multiple cycles, 8,040
contain a hidden compound and 339,028 contract.

## What the two kernels buy

Use a disposable export of the pinned source in [REGISTER.md](REGISTER.md).
On the Xeon Platinum 8573C VM, CPU 2, Rust 1.99.1 release, Skylake,
default and JCC32, validate both binaries before each measurement.
One warm pair then twelve alternating observations per block against
the stock `wire_fwd_edges_aa`. The [assembly](kernel.txt) contains
the gather, add, unsigned comparison and select. The constructor is
b3afd8356. Ratios below divide sums of block medians. Intervals use
10,000 paired whole-block bootstrap draws, holding machine prices
fixed. These do not quantify CPU transfer or layout uncertainty.

With D/m = 0.271350 and Q/m = 0.468551 on held, the 3% screen
permits a wire ratio of 1.327941 at the physical short price,
2.330309 at the whole residual. The actual result lies between
the two. Hence the [discriminator lock](REGISTER.md) at a8522201a
before measuring the writer.

[solve.rs](solve.rs) retains the 96 ordered segments, page prefixes
and bounds of the actual post-edit Program. It derives cuts from
the pre-edit graph, builds exact matching commands and checks the
expanded bytes and stock `Program::finish` CRC before timing.
B is the stock tape, Q the quota book, M an oracle dense renaming
of Q by use frequency, S the original filtered short control.
Here Q denotes a tape where the context is a writer comparison.
Three emits per bracket through the [same production writer](writer-assembly.txt)
on a warm destination, one warm group then twelve rotations. CRC
is outside these brackets and has no saving. For X = Q or M use

```text
s(X) = ((B − X) / S) (original short commands / D) (3.00 / 4.881)
```

| Held statistic | Default | JCC32 |
|---|---:|---:|
| Wire ratio | 2.100 [2.063, 2.140] | 2.125 [2.090, 2.164] |
| Incremental wire ns/m | 0.4224 | 0.4319 |
| Minimum s at 3%, ns/cut | 1.707 | 1.742 |
| Minimum s at 10 GB/s | 25.038 | 25.072 |
| Q/B | 0.905 [0.883, 0.928] | 0.868 [0.855, 0.881] |
| s(Q), ns/cut | 0.429 [0.321, 0.536] | 0.550 [0.491, 0.608] |
| s(M), ns/cut | 0.551 | 0.771 |
| Total additional cost allowed at s(Q), ns/m | 0.0754 | 0.1084 |
| Conditional gain with actual wire | 0.815% | 0.963% |
| Deficit to 3%, core-ms | 36.871 | 34.380 |

Even crediting Q its measured fraction of **all** warm spelling
gives only 0.923 / 1.285 ns per cut. Dense M gets 1.187 / 1.800
under that assumption, enough only in the second layout and only
with a free remap. No choice of layout or oracle is part of Q.
The 2.98–3.02 cycle and 0.294–0.453 ns wire sensitivities are in
[the ledger output](measured.txt). No claim that a VM ratio equals
a physical ratio. The reusable condition is that **all** extra
construction and consumption fit inside f(c+s)−need(T). A new
route must change this bound or avoid most of the gathering work.

### Edit and bypass witnesses

Across 209,691,304 Open bytes on x1, the writer saw 11,465
changed commands and none inside a merged word. This absence
does not generalize. [challenge.py](challenge.py) embeds legal
quartets in a real slice. Of 81 changes over 845,000 bytes,
47 land in merged words. Three affect offset zero and 44 affect
offset one, 11 each for lengths two through five. Both layouts
replayed the exact bytes and CRC. [The guard record](guards.txt)
also checks text, patterns, random, runs and records through the
public path. Their 21 blocks and the 198 non-Open Wikidata blocks
get zero gain.

The edit witness uses an oracle for locating edits. This study
does not implement new edit discovery, a modified chase, or a full
decoder. The constructor plus conditional writer already misses
with those changes free. Production errors, safety and resource
checks stay untouched. No recommendation for hardware time.

## Reproduction

`bash replay.sh` checks the immutable records, tiny exhaustive
cases, formatting and ledger. `bash replay.sh --live` additionally
rebuilds the training and held checks, both exports, edit and guard
witnesses and Lean proof. It needs the pinned Git revision, corpus,
CPU 2 and the indicated toolchains. For independent new clocks
`bash time.sh --measure` and `bash writer.sh --measure` write
to new directories under target. Leave [default](default.tsv)
and [JCC32](jcc32.tsv) constructor data, [default](default.emit)
and [JCC32](jcc32.emit) writer data and checksums unchanged.
The measured emitter is bddba2747. The later proof and witness
commit 754194233 adds diagnostics and replay checks.
