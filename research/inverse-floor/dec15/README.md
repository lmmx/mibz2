# Persistent III · 15 December · the first useful transfer
**Latest result** · [Fresh whole output, full replay and transfer decision](#13061314--fresh-whole-output-takes-priority). See also [the executable replay](run-owned.sh) and [24 paired rounds](balance.txt).


Isolated notebook on `research/inverse-floor`. Owner resumed at 11:15:02 UTC with
[the brief](https://github.com/lmmx/mibz2/blob/6fc36e598d4880237ea034b8c90ccd219718fa9b/docs/journal/2026-12-15-persistent/iii-inverse-design.md).
Stop by 13:15:02 UTC. [Prior handoff](../README.md) pinned at
`9988f73aa6b4ff7220b451d379e6c2dc492a9440`. Paths here are relative to this file.
Current source anchor `6fc36e598d4880237ea034b8c90ccd219718fa9b` (src tree
`9747fed2cff1fe6110ac5ec6b416f1c0be1de68d`, default out-scratch-flat).
All local timings are exploratory Linux VM values.

## 11:15–11:24 · recovering the objection

First discovery survived independent reconstruction. It has 22,532,290
actions per Wikidata, yet its fine-grained issue machinery lost to existing
whole blocks on the VM. Even with strips supplied the threaded lanes alone
roughly tied Cells. See the
[reference](https://github.com/lmmx/mibz2/tree/6fc36e598/research/composition-probes/entrant-independent-reference)
and [threads](https://github.com/lmmx/mibz2/tree/6fc36e598/research/composition-probes/entrant-threads).
The useful unit has to pay for the route to its next address. The previous
**44.1778 ms** registered i9 island evaluation grants 301,331,820 B per ×4
of already ordered instructions and grants count positions. Even 26.2079 ms
at five workers is exploratory only. The different 5.16 (plumbing),
62.19 (incl. actual spelling, ordering supplied), 78.39 (MTF/RLE2 restored)
and 130.58 ms (paid research OSF before the short-cycle fix) experiments
cannot be subtracted to price a missing step. Target 838,800,784 B/83.88 ms.
Here compare directly to today's paid in-memory whole-block pool with ordered
loans and complete byte consumption.

Three directions. (1) Learn the next output address from the page we just
wrote. (2) Learn negative evidence about groups of commands during dictionary
construction. (3) Question whether a machine needs commands at all. A
page is an existing point of convergence. First test whether cheap evidence
there helps even when every order decision is paid. Prior per-word fusion
and the index of quartet positions both lost. Try changing addresses only
between batches, with no new action per word or per BWT row.

One seam lemma. Starting at a token boundary with r raw bytes, greedily
accept complete RLE1 tokens, a quartet and its mandatory fifth (count)
consumed together. The part before max(0,r−4,last accepted count end)
is settled. A start earlier than r−4 already has a real count, and a start
inside an accepted token is impossible. Bytes up to its end can always be
settled. Carry at most four original bytes in the same buffer, even when
the count looks like a letter or the next run continues it. Only a true
terminal quartet without a count is an error. Expanding a prefix can move
the next write offset. Never let it overwrite an unread tape page. Preserve
short-cycle repeat **before** RLE1, including off-cycle thick strips.

## 11:27 · a closed path from compressed bits to output

`build.py` overlays that pinned source in a fresh temporary directory. In
the ordinary owned Runs route only, apply the alternative at **successful
OSF phase one**. Otherwise keep shipped behaviour. Reuse all 96 anchors,
eight lanes, 32-step quanta and 256-command, 512-byte pages in the output
tail. Each page spells with the existing width test and overshoot store.
The new address is a single correction between pages. The maximum prefix
growth H over completed edits in this page is an escrow for unconsumed
source. Shift only from the first edit through this page by H, then consume
forward. Every write ends at or below the next source, by definition of H.
A positive H that would touch live tape postpones the entire correction.
On evacuation spell dead-edge chunks with the remaining nominal length
rebased in output coordinates. CRC follows committed prefix chunks (16 KiB
threshold) plus the tail. Keep the same check, loans and ordered reader.

On a non-covering raw lap, clamped word or unfinished terminal quartet,
rebuild from retained Runs, with the experiment disabled. Calling the old
walk directly could consume a clobbered graph. A retry has not yet handed
out a loan or certified a block. For a repeated short cycle which reaches a
clamp in an earlier word this also leaves the stock terminal logic intact.
A generic paid path needs no content hint. A separate **pinned input only**
oracle takes a BTreeMap by (CRC,n,primary) prepared outside timing by the
paid algorithm, duplicate keys checked against complete offsets. These
are *not* collision-proof identifiers of arbitrary streams. Each offset
describes a true quartet start. Both the count and its letter come from
the paid spelling. The oracle still pays lookup, traversal, emission,
local correction, CRC and consumption.

Rehearsal from here, with root corpus SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.

```sh
w=../../../corpora/wikidata.bz2
bzip2 -dc "$w" >/tmp/w
cat "$w" "$w" "$w" "$w" >/tmp/x4
python3 build.py /tmp/f-a --cfg audit
/tmp/f-a/test "$w" /tmp/w 4 ''
python3 build.py /tmp/f-t
/tmp/f-t/test /tmp/x4 /tmp/w 4 032230302023320203
```

VM, forced 3 workers, reader as fourth, 12 slots, no affinity. Reference
sha256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`.
All three arms byte-checked vs bzip2, x4 1,724 loans, 838,800,784 B,
2207528678264994632 (LE64 sum, add residual bytes individually at each
loan). First debug build used zero-padding on partial words, fixed before
these logs. Modes 0 shipped algorithm within overlay, 1 learn, 2 supplied,
3 paid. [Audit ×1](audit.log) counts **only blocks with edits** for block
accounting (233 OSF plus two others with three edits). 12,026 OSF offsets
take 48,104 B plus keys and containers shared across copies. 112,300
queries include true terminal checks, 5,808 positives, zero spills or
retries. 59,782,024 raw bytes settled after evacuation. Largest interval
18,344 B, peak forward drift 193 B. Stock moved 236,392,962 B in
copy_within against 8,194,655 B including unchanged short blocks.
53,784 B run fills each. These are logical transfer lengths, **not** DRAM
bytes. Scans now cover 210,145,680 B incl. seams. [First smoke ×4](vm0.log)
(columns arm, threads, ns, bytes, fold, loans) is exploratory, including
mixed noise and allocation history. A large logical change still has to
beat page overhead and compete with nine concurrent workers.

## 11:30–11:39 · the unit is elastic

[Sweep](sweep.log) with `python3 build.py /tmp/sw --cfg audit` followed
by `/tmp/sw/test "$w" /tmp/w 4 345678`. Modes 3–8 checkpoint on page ends
after 0/4/8/16/32/64 KiB available. This revision uses an 8 KiB CRC threshold.
Use b6d0cc8222e0d696ac0adbb08aab89043c6dad47 for the exact 16 KiB CRC
threshold used for the earlier logs. Compare **counts**, ignore timings in
this instrumented sweep. At 8 KiB the scan frontier makes 22,405 checks,
3,413 positive and maximum input extent 24,673. Relocation 19,461,925 B
(-91.8% vs 236,392,962). At 16 KiB it already moves 28,986,679 B, at
64 KiB 71,703,695 B. The maximum extent can exceed a threshold whenever
a long command or a whole page crosses it. The tail-after-evacuation
counter charges the whole first settlement across the cut, so is an upper
bound on evacuated raw bytes, not a literal code count.

Decision before physical timing. Use 8 KiB to recover most of the lost
movement and shed ~80% of the page queries. Give exact positions separately
to both ordinary and local placement to expose their interaction. The
shipped pool's paired-oracle renewal has a different question (including
granted final bytes). This comparison grants neither order nor output.
Hardware investigation `decoder-composition--osf-page-settlement`, frozen
source a5076863c64228c7716e3cdb619c1512d7751ac8 on
`research/osf-page-settlement`, under `research/composition-probes/osf-page-settlement/`.
That source uses the same seam invariant with a bounded 2n speculative
growth rule, exact stock training, single update per settlement and adds
an uninstrumented library control. Staged test exercise includes an actual
off-cycle replay, malformed input checks and binary words through length
13 at every seam. VM first broad library test on 5 allowed cores with a
4 CPU quota failed the upstream topology assertion. Use taskset -c 0-3
on this VM, rerun passed. Physical selection requires the unpinned i9.

Next mathematical objection. Is a sparse action table still too strong a
grant? Identify a **commuting change of alphabet** that folds corrections
into dictionary spelling without learning any chronological locations.
Can a cheap certificate learned on ordered last-column runs recognise
that circumstance? Prior rank search, run-constant weighted labels and
the small set of rank-interval tests constrain what is still new here.

## 11:43–11:52 · local shift plus sparse contradiction

The physical matrix is frozen separately as [#3446](https://github.com/lmmx/mibz2/pull/3446),
head `d896303846e3cad3d8af8f03af878770754d31c9`. Its continuation is
`decoder-composition--osf-page-settlement--review-and-run`. Do not
change that implementation on the strength of the following investigation.

Read the two complete [expositions by source](https://github.com/appendens/exp/tree/master/2026/12)
and [the exchange](https://github.com/lmmx/mibz2/blob/a38ed0f73/docs/journal/2026-12-13-exposition-relevance-exchange.md).
Amram, Rubin, Svoray and Weiss, de-bruijn-games.md blob 13729314fa23220a01e05b4c4471d46d9904e604.
Saarela and Vanhatalo, unbordered-partial-words-sparse-rulers.md blob
fc113c6f5bc0770ab74def9c897006f4e77f93b2. These are the expositions.
No independent audit of the underlying papers implied. The games rule
uses a local rotation predicate selecting one per necklace to replace
visited history in a special cycle. The ruler uses disagreements on
selected pairs to exclude every wrong offset. Neither asserts cheap
navigation on an arbitrary compressed column.

The exchange's de Bruijn obstruction is also a positive example. In the
binary cycle of order k, L[2i:2i+2] contains both letters. Before pair i
each has occurred i times, independent of every earlier orientation.
LF(2i+j) = i + (n/2)L[2i+j]. Ψ(a n/2+i) = 2i + (L[2i] xor a).
Global order can be difficult while the next step is local. With unequal
pair counts the formula fails immediately. The problem becomes one of
finding the property **other than equal counts** which lets most earlier
decisions be ignored.

### A sparse set of tests on the induced alphabet

For any marked single cycle choose retained ranks S, including the
primary. A vertex x in sorted S order emits W(x), from x inclusive to
its first return P(x) exclusive. Ranks compare by the infinite spelling
from them. For each a and k, the ranks starting with a^k form one
interval J(a,k). Two boundary searches certify all its members and all
its nonmembers. Looking ahead k touches at most k nonempty commands.
For a common word w=a₁…aₗ on a band of successive retained ranks, P is
strictly increasing (stable removal of the prefix). Even if the bands
have no useful order between them, all **endpoints** of words ending
in b form the sorted list Q(b) of retained L=b rows. This last fact
comes from the last emitted byte being the predecessor of the endpoint.
The decoder's wiring has exactly such lists already.

Find every cyclic candidate count by exhausting the following disjoint
cases for the associated quartet.

* If its fifth byte is in the same word as its first, inspect that word
  once per band. Every occurrence in that band qualifies at the same offset.
* Otherwise j of the first four bytes occur before the **first** return,
  1 ≤ j ≤ 4. For j=1 the entire answer is Q(b) ∩ J(b,3) for every b.
  No per-band decision is required. Walk three more bytes from each
  recovered endpoint to identify the count. For j=2,3,4 inspect only
  bands ending in b^j. Intersect their increasing P images with
  J(b,4−j), with J(b,0) the whole range. Advance 4−j bytes from each
  reported endpoint. Cross any number of short commands as necessary.

This is the ruler principle in rank coordinates. An excluded interval
requires only extremal disagreements. There is no chronological offset
and no seam stream. In particular, exempting singleton commands from the
band scan cannot hide the quartet spanning four or five commands. Every
candidate is found exactly once because the first return after its
start is unique. An arbitrary-length pattern works with the corresponding
suffix/prefix splits and its first letter's Q. Actual repeated candidate
starts that overlap must be reconciled by greedy semantics.

[Executable census](ruler.cpp) uses the trusted [pin parser](../payload.hpp)
and constructs a mathematical h16 return map from dense reference Ψ.
The census sees its spellings, bands, destination identifiers and the
ordered endpoints, never the chronological answer. The checker compares
to every raw position, recomputes block and combined CRCs and reconstructs
every entropy code. Its rank map and q vectors are reference costs, **not**
a proposal to build them afresh. Band coalescing here is by identical
word and monotone continuation rather than shipped band numbering.

```sh
g++ -std=c++20 -O3 -march=native ruler.cpp -o /tmp/ruler
/tmp/ruler ../../../corpora/wikidata.bz2 >ruler.tsv
python3 sum.py ruler.tsv
```

[Results](ruler.tsv) on 431 blocks, 209,706,557 raw bytes, 26,576,381
retained. 408,334 bands cover 10,007,885 representative bytes.
1,437,154 prefix word inspections, of which 414,645 continued a
preceding inspection. Only 11,600 bands end in a doublet or longer.
Hits by j=1,2,3,4 and interior are 3,781, 50, 15, 1,000, 7,184.
All 12,030 cyclic candidates matched. One wraps, 12,029 are accepted.
All 4,845 accepted counts at a word head are singleton words. A single
per-symbol homomorphism does not suffice. 111 accepted count bytes
share their value with a literal in their block. At least 427 positive
counts have differing repeated letters for that value. This last test
uses a 32-way projection, so is deliberately only a lower bound.

Next try changing the word **at the count alone**. Output the four
original letters normally. Replace the count by that many copies of
its predecessor (possibly the empty string), then let the unmodified
length adder derive every later address. The order actually toured is
unchanged. This removes even the page classifier if affordable.

## 11:52–11:58 · from bits to a post-RLE1 tour without a post-spell scan

[Paid Rust proof of concept](sparse.rs), [isolated builder](index.py),
[stock and grant driver](main.rs), [pass counters](ia.log). This is
a new experiment in the notebook, separate from #3446. From here

```sh
python3 index.py /tmp/sparse-a audit
/tmp/sparse-a/test "$w" /tmp/w 4 032
python3 index.py /tmp/sparse-t
/tmp/sparse-t/test /tmp/x4 /tmp/w 4 032230302023320203230032203320023302 >vm-index.log
python3 prices.py vm-index.log
g++ -std=c++20 -O3 finite.cpp -o /tmp/finite && /tmp/finite
```

The old J and Q reference vectors disappear. Use the actual kernel's
bands in image order. The wiring gives the monotone endpoints themselves
as the low bits of the already constructed edges. All bands ending in
one byte are consecutive there. To find Q(b) ∩ J(b,3) binary-search
the **last** endpoint of each band by three-byte prefix, then compare
inside just the surviving bands and stop on the first overrun. The
other crossings use the same boundary contradiction on just their own
bands. This needs no index construction, rank directory, or new per-row
work pass. Membership needs at most three live word probes (or four
including locating a count); a band endpoint does not need an affine
target progression.

Only change the occurrence holding the count. A hit is (source rank,
offset within command, predecessor byte). Replace its count by the
associated number of repetitions. A zero count disappears. The new
command may have width zero, still advancing the permutation. Append
temporary dictionary entries and change just the high code bits. Roll
back on refusal. Induction, stable ranks, image order and the tape tour
are all ordinary paid operations. The usual word-width addition now
places **decoded** bytes. CRC is a full separate contiguous scan, still
checked in the usual place and consumed as usual.

Sufficient guard. Search need only report nonoverlapping internal hits,
because a skipped overlapping start would also expose an unsafe one
that was reported. If two quartet starts differ by 1,2 or 3, the first
count equals the repeated letter. If separated by 4, the first count
starts a quartet, detectable with just three successors. Decline either
case. Decline hits in the first four positions including a possible
terminal error at the cyclic origin. The current replacement is then
exact by induction on raw tokens. First check total raw mass by summing
width × word length over bands. If the marked lap omits thick-only
cycles this detects it. The ordinary OSF tour must separately prove one
cycle on **all retained ranks**. If either fails, take the unchanged
stock path, including its handling of short and clamped laps. Code and
space limits also decline. This proof assumes the shipped rank, band
and dictionary invariants. It is research code, with unoptimised
allocation and no production memory or malformed-input qualification.
In particular the 2n output check follows the speculative dictionary
edits. Before production it must also bound *temporary* expansion.

The [small exhaustive test](finite.cpp) checks the reference geometry
on all single-cycle binary columns through n=10, every primary and
every choice of retained set containing it, 677,022 tuples. All candidate
sets agreed. The guard accepted 391,712, including 95,648 nonempty,
always giving exact substituted output. This finite check uses the dense
reference's all-hits variant. [Log](finite.log).

On the actual shipping band structure all 233 large blocks used the
new path with no declines. 827,858 bands, 11,226,735 dictionary bytes
submitted to internal run finding, 593,176 edge accesses instrumented
in the query (excludes editing and the tour). 7,184 interior + 4,842
crossing hits. 11,465 commands needed edits, 1,552,283 raw command bytes
became 1,545,925. All other commands are untouched. 209,697,662 raw
bytes became 209,691,304 B in these blocks. Stock handles the remaining
198 blocks totalling 8,892 decoded bytes. 431/431 and ×4 exact.

Modes 0 unchanged within overlay, 1 learn, 2 supply **certified**
unplaced hits (12,026 × 12 B native + keys and map, shared across
identical copies), 3 earn. Mode 2 omits both search and guards, still
edits the dictionary. [VM ×4](vm-index.log), exploratory only, twelve
paired triple rounds, three forced workers plus reader. The medians for
0/2/3 were 465.64/433.38/456.49 ms. Paired geometric 95% t intervals in
the same process, 2/0 0.930 [0.865,0.999], 3/0 0.987 [0.935,1.043],
3/2 1.062 [1.004,1.123]. Neither the same-process experiment nor this
VM settles the i9 question. The supplied list does not grant command
order. The real version acquires the same edits before order exists.

Open question. Can we use disagreement witnesses to **remove actual
traversal steps**? The paired-map STOP concerns affine images of
constant-label pieces (1.69 rows per piece). Increasing instead of
consecutive images make a strictly weaker requirement. Test whether
a local independence rule gives *large* increasing pieces that a wire
operation can contract without a separate pass.

## 12:02–12:12 · attacks on the cost of choosing the next command

[Pair census](pair.cpp), [table](pair.tsv), [verification](pair.log).
Recompute from the reference map with retention at 16 as above.
```sh
g++ -O3 -march=native -std=c++20 -Wall -Wextra pair.cpp -o /tmp/pairs
/tmp/pairs "$w" > /tmp/p.tsv
python3 show.py /tmp/p.tsv option
```
26,576,381 visits, 21,681,654 literals, 19,222,225 literal-to-literal
arcs. In option 1 a local odd-to-even shift selects 4,957,568 independent
arcs. On each source band the targets increase and for literal successors
sharing a byte the next targets increase too. Only 122,768 constant-pair
increasing pieces (40.38 per piece) but 3,346,116 affine-translation
pieces (1.48). Caveat for sparse certification. Testing two **letters**
at the endpoints is insufficient. A longer command starting with the
same letter can hide between them. Test membership in one target **band**
instead. Even requiring that, the census gives 301,903 pieces (16.42),
of which those of width ≥16 cover 3,863,771 rows. Columns rN and fN
count rows in increasing and certified pieces of at least N. Option 2
uses digits then nondigits, 6 uses 0–4 then everything else, 3 upper
ASCII from 56 then lower, 4 multiplicative binary hash, 0 and 5 allow
overlaps (all, unequal). This is opportunity, not a price on searching
these pieces. Compare the [affine obstruction](https://github.com/lmmx/mibz2/tree/6fc36e598/research/composition-probes/piecewise-pair-composition)
and the [prior residual selection](https://github.com/lmmx/mibz2/tree/6fc36e598/research/composition-probes/residual-visit-contraction).

### Actual links in one wiring pass

[Overlay](contract.py), [source](contract.rs) frozen at
`3b22a6a055cbaf6a066dc961bc1e543a025678be`. While wiring store *references*
to the existing u16 queue fragments for digit literals. All other edges
are written as usual. The delayed source hull [l,h) is known from the
band endpoints. Protect all 96 anchors outside by temporarily writing
an invalid tag. For any delayed x with y=P(x) outside the hull and an
ASCII literal at y, the complete answer for these two steps is
`edge[y] + ((base+128*(a-48)) << bits)`. An arithmetic address into a
1280-entry pair dictionary, no lookup or remapping at construction.
Otherwise write the ordinary edge. Outside the hull there is no unwritten
slot, no possible chain of delayed slots, and by permutation no second
incoming arc to y. Thus no conflicting edits. Restore the anchors, keep
the old row space and anchor indexing. Count the joined pairs for the
tour's coverage check. If the tour refuses, emit from the protected
primary through the new links with the existing clamp and repeat rule.
Only the decoded bytes leave the worker.

```sh
python3 contract.py /tmp/ca audit
/tmp/ca/test "$w" /tmp/w 4 ''
python3 contract.py /tmp/ct
/tmp/ct/test /tmp/x4 /tmp/w 4 "$(awk -F'\t' 'NF==6{printf "%s",$1}' vm-index.log)"
python3 prices.py vm-contract.log
```

[Audit](check-contract.log) 233 blocks, 26,567,581 retained, 11,910,092
delayed in 235,614 fragments (peak 1,534 × 32 B payload, plus allocation
slack), 3,549,091 visits bypassed, zero tour refusals. In addition to the
original map, allow 21,760 B dictionary payload per worker and 96 saved
edges. The delay costs 11.91M extra four-byte link reads in the earned
arm, replacing 3.55M dependent tour steps plus tape and spelling work.
The added reads are ordered within fragments. No claim on cache misses.
The paid selector tests each candidate, not just endpoints. All ordinary
Q construction, placement, RLE1, CRC, ordered loans and consumption stay.

[VM ×4](vm-contract.log) same 12 triple rounds. Control 468.55 ms,
supply 464.71 and earn 466.96 ms. Ratios versus control 0.9773
[0.9374,1.0190], 0.9759 [0.9475,1.0052]. Earn/supply 0.9985
[0.9711,1.0267]. Mode 2 grants every delayed link and skip count,
47,640,368 B plus counts, keys and storage per distinct ×1, roughly four
times the compressed input. Even this replaces access by substantial
delivery. There is no clear ×4 advantage of either in this exploratory
comparison. The independent rank certificate *did* eliminate the need
to complete a table first. It did not eliminate enough other work.

## 12:13–12:22 · no active-set computation is necessary

At any rank x install a link to P^j(x) spelling the exact concatenation
from x through P^(j−1)(x), j ≥ 1. Require **no anchor strictly inside**.
Keep the ordinary rank space. Old and new links can overlap arbitrarily.
Induct on the number of underlying steps to the next anchor. The link
consumes that many or fewer steps, preserves the emitted prefix and
reduces the remaining distance. Thus the ordinary follower permutation
of anchors is unchanged. There is no need to find out which other
links will be used, even at the end. At a successful OSF phase 1 the
anchor cycle through the primary is what matters. Retain the guard
against taking more than m steps. A different cycle disconnected from
all anchors can be ignored, with the shipped clamp/repeat applied to
the primary lap. If not all anchors form one cycle the overlay falls
back to the single-root walk over the new links. This argument relies
on ordinary Open first returns and exact positive advance. It extends
to different valid versions at successive reads. It grants neither
atomic memory semantics nor a cheap way to install a valid version.

[Implementation](overlap.rs) and [assembly](overlap.py) at
`1affda0f733da6eb2df265dafb4ad2df46cbc2d0` for the first run.
Exploratory alphabet [43,107) selected from [literal counts](labels.tsv)
on this corpus ([source](labels.cpp), same build as pair.cpp). After
the tour has installed its existing sentinel links, one forward pass
replaces each eligible literal x by the pair with its current target y,
provided y is still a literal. An anchor already has a nonliteral code.
Of 10,958,003 installed pairs, 7,614,770 are consumed. [Audit](check-overlap.log).
No per-row survivor bit or visit target is needed. [VM ×4](vm-overlap.log):
paid pass/control 1.0689 [1.0216,1.1185]. Replacing forward wiring with
a supply of 106,270,324 B of links per ×1 for each variant, modified
vs ordinary was 1.0116 [0.959,1.0671]. Tables are captured before the
clock for this latter *pair* of comparisons. These costs predate the
owner's first-wire proposal.

```sh
order=032442032304304223400432302442302430032432404203
python3 overlap.py /tmp/ot
/tmp/ot/test /tmp/x4 /tmp/w 4 "$order"
python3 overlap.py /tmp/oa audit
taskset -c 0,1 /tmp/oa/test "$w" /tmp/w 2 "$order" 2>&1
python3 stages.py stages-{phases,window,linear}.log
```

For stage prices use the later code at 31ac72dea, adding `window` and
`window linear` to `audit` for the two alternatives. One-worker
instrumented [phases](stages-phases.log), ×1. The supplied ordinary
tour and speller took 62.04 ms against 51.22 with pairs, including
dictionary extension. But the *instrumented* pass alone, counting
provisional shortcuts too, took 67.37 ms. See [window.rs](window.rs).
An alphabet of 64 needs only 4,097 bytes to contain each pair as a
consecutive window. Concatenate i, then all ij with j>i in order,
for i ascending, plus a final copy of the first byte. A compile-time
inverse map checks every pair exactly once. A common slot formula
min(16c, 15K+c) selects the ordinary or sliding region, K the first
pair code. [Window](stages-window.log) 55.51 ms supplied vs 68.30
ordinary using the same address arithmetic, [two-byte linear](stages-linear.log)
55.85 vs 70.10. Windows cost 8 KiB inverse table, 4,112 physical
spelling bytes and 4 KiB widths. No demonstrated advantage for this
change to addressing. No i9 inference.

## 12:25–12:39 · the information in the address

[Address prediction theorem and constructive counterpoint](switch.md).
For a sparse set of starts in valid de Bruijn columns, time measured
in dependent rounds and width measured in individual switch probes
have a nearly matching tradeoff. The last k *raw* output bits give
both next load addresses in a real, very restricted bzip2 decoder.
[39 generated streams](streams.log), [independent decode](direct.log).
The largest case writes 507,904 B from 132,419 B and 2,056 B of parity
index. No transfer to Wikidata assumed.

## 12:30–12:39 · physical handoff, distinct from later explorations

[Independent review 6350881423](https://github.com/lmmx/mibz2/pull/3446#pullrequestreview-6350881423)
FIT TO QUEUE at d896303846e3cad3d8af8f03af878770754d31c9. Real jobs
passed, including Rust and pre-commit. Two runnerless macOS cancellations
with no steps as recorded in the squash. Merged #3446 at
c6c003cdca27d5c3bc4455e8a8ed98716daed142. First completion row refused
by live release ownership. [#3448](https://github.com/lmmx/mibz2/pull/3448)
made independent appends possible. Reconciled after concurrent change.
11 local tests, [queue only #3453](https://github.com/lmmx/mibz2/pull/3453)
merged e77ea377f90472a92de1447b2a50730e94ea6bf0, [signal](https://github.com/lmmx/mibz2/actions/runs/49541057955).
Exact master row and ready tag confirmed by queue_rows.py at
da0a91b179c4d715858dc05971758da6fc539fc4 for
`bench-osf-page-settlement-i9`, pin d896303846e3cad3d8af8f03af878770754d31c9.
Released the hold and verified on origin. The independent review pin
has already merged. The active continuation is
`decoder-composition--osf-page-settlement--readback`.
**Never dispatch again.** Fetch master and evidence. Verify the start
at the exact ready SHA, candidate a5076863c64228c7716e3cdb619c1512d7751ac8,
baseline 86e362be6c03e2755550e0acd2a2b4d5ae0e87af, registration
e8dad21f76115b356d2b4dfa597b15a35ab6536f21d96bace3dd3a9d66e95ad5,
final two-batch bundle completeness and SHA-256, manifest incl. generated
binaries, i9 regime, wrapper, final and ended receipts. From reviewed
pin run `python3 -B research/composition-probes/osf-page-settlement/score.py BUNDLE READY_SHA`
on the extracted bundle. Record the adverse or positive decision, do
not infer a verdict from a batch. Latest at 12:39 queued behind release.

## 12:39–12:56 · the owner's first-wire challenge

[Replay of the attached Python check](user-check.log) on pair.tsv, option 0.
The 14,785,641 and 9,852,604 counts concern geometry. In an increasing
eight-tuple, y7 ≥ y0 + 7, hence q = 8 ceil(y0 / 8) lies between them.
A single sampled interval containing q and enclosing both endpoints
certifies **every** y. It need not contain consecutive y's. Compute
P(y) from the target slice at y minus its base plus its high epoch.
Both literal codes are known. Check each y for an anchor independently
and store the final two-letter tagged P²(x) or the original P(x) once.
There is no wait for completed destination links. An audit-only reference
materialises every ordinary edge and checks replacements. Sorted literal
pieces are also checked directly. The tour audit counts pair codes actually
read and checks steps + pairs = retained count. The timed mixed tour
keeps the upper bound and anchor cycle test, using the distance argument
above for the rest. Failed tours walk from the protected primary using
the mixed labels. This is experimental code, with pinned byte checks and
the original error/CRC path, without production validation of every
possible malformed input.

[C++ reconstruction](cuts.cpp) over 233 large blocks of ×1, [matrix](cuts.tsv).
Each new split restarts groups at the fragment beginning. Equal increasing
spelling alone gives 13,552,560 common-target rows. Requiring consecutive
ordinals in the same original queues on both sides leaves 10,797,560.
Also split by epoch and ordinal / 1008 chunk, leaving 9,562,816. The
encoding [43,107)² fits 8,535,136. Independent of this reconstruction,
[real Rust OutQ](first.rs) also splits at the implementation's band
boundaries. [Audit](first.log) of 26,567,581 retained rows gives

|After guard in mode 2|Rows|
|---|---:|
|Source literal|21,672,913|
|Complete eight|20,063,368|
|Common target literal band|8,973,144|
|Same target epoch|8,614,480|
|Same physical fragment|8,055,920|
|Fits pair code|7,139,568|
|Veto 5,947 anchors|7,133,621|
|Actually skips a visit|4,839,598|

3,488,082 overlapping starts. 1,175,560 rows in groups with consecutive
y's. About 1.39M within a single 64-byte target line (allocator alignment
varies), 1,137,192 skips under this restriction. Zero discrepancies and
no tour retries. Per ×1 the u32 directory is 13,285,132 logical bytes,
peak 115,804 per block, plus peak 256,224 B fragment storage, 28,952 B
anchor bits and 4096 × 17 B of pair spelling and length. These are
payloads and per-array peaks, not a simultaneous RSS or DRAM measure.

[One-worker ×1](first-meter.log) instrumented median wiring in ms,
ordinary mode 0 14.235, fragment-only 4 15.066, directory-only 1
22.895 including 7.742 directory, join 2 48.830, pitch-64 join 5 49.255.
Mode 6 moves through eligible targets in order without rank sampling,
64.142 ms. Literal sources arrive in increasing y within the same code.
[Whole ×4](first-vm.log) geometric elapsed vs 0, mode 2 1.1046
[1.0628,1.1482], mode 1 1.0315 [0.9862,1.0788]. These use generic
rustc optimised code and the overlay control. first-meter-no-report.log
is the original driver missing reports, superseded by first-meter.log.

[Tile](tile.rs) packs lo, length, byte offset, epoch, code in 20+10+20+4+6
bits. Decline overflow slices individually. At pitch 32, mode 2 gets
4,676,389 skips and mode 4 publishes opportunistically in the same pass
(2,654,176), [elapsed ratios](tile-vm.log) 1.0788 and 1.0789. Mode 3
tries contiguous y only. Mode 5 adds dictionary setup to directory
construction without pairs. [Coalescing](merge.log) neighbouring bands
with identical code, epoch and adjacent slices plus pitch 8 **matches
the independent model**. 8,535,136 before veto, 8,527,967 after, 4,502,255
overlapping starts, 5,631,149 realised. [Elapsed](merge-vm.log) 1.0766
[1.0385,1.116]. This is why maximising the count lost priority.

[Middle](middle.rs) removes the directory completely. For intermediate
rank y, its retained letter selects the next incoming cursor, which gives
x with P(x)=y and the source spelling. Meanwhile the literal outgoing
pieces can be streamed in increasing order of their domains, yielding
P(y) and its code from the original Q. Every x receives one final write.
[Audit](middle.log) 16,349,191 offered, 14,513,563 overlapping, 8,803,565
actual, [elapsed](middle-vm.log) 1.2628 [1.1974,1.3319]. The weak point
is this change of write order. See native isolation below.

```sh
g++ -std=c++20 -O3 -march=native cuts.cpp -o /tmp/cuts
/tmp/cuts "$w" >/tmp/cuts.tsv
python3 cuts.py /tmp/cuts.tsv
for variant in first middle tile; do
  python3 "$variant.py" "/tmp/$variant-a" audit
  "/tmp/$variant-a/test" "$w" /tmp/w 4 ''
done
python3 tile.py /tmp/merge-a audit merge fine
/tmp/merge-a/test "$w" /tmp/w 4 ''
bash first_run.sh /tmp/f first "$w" /tmp/x4 /tmp/w 6 first
bash first_run.sh /tmp/m middle "$w" /tmp/x4 /tmp/w 3 middle
bash first_run.sh /tmp/t tile "$w" /tmp/x4 /tmp/w 5 tile
bash first_run.sh /tmp/d tile "$w" /tmp/x4 /tmp/w 5 merge merge fine
python3 firstcost.py first.log first-meter.log middle.log tile.log merge.log
python3 prices.py first-vm.log middle-vm.log tile-vm.log merge-vm.log
```

## 12:49–13:06 · follow the native clock

All the following development results use rustc 1.90.0, opt level 3,
one codegen unit, target-cpu=native, default OSF on the Linux
VM (see host.log), 5 vCPUs visible, 4 CPU quota. The i9 and its toolchain
can behave differently. [Driver](shoot.py) runs separate children in
shuffled order with only one active, untimed byte checks then a discarded
round. [Prices](prices.py) uses within-round log elapsed ratios with
two-sided exploratory t intervals, no multiplicity correction. Keep all
observations. These are screening comparisons. Most clocks below request
four threads, force three workers plus reader, unpinned. Input resident,
create reader, consume every ordered loan with the LE64 sum, EOF, drop.
Stock is the actual independently compiled source without instrumentation.

[Replay control](native-middle.log), five repeats of ×1 on one worker.
Ordinary 14.306 ms wire, 20.748 chase, 40.501 spell. Dense retained
letter replay alone 27.140 ms plus 14.033 ordinary wire. Dense replay
26.580 then incoming cursor selection and scatter 94.723 **without
pairing**. This isolates the implementation's costly change of order,
not the cost of the store instruction alone. Streaming without the dense
array and without pairs cost 113.178. Paired fill 124.236, chase 14.295,
spell 33.212. The expensive part is before traversal.

[Partial](partial.rs) keeps slice references only for a few digit source
bands, wiring everything else while the ordinary queue cursor advances.
It reads only targets outside the deferred hull, vetoes intermediate
anchors and writes the final chosen links without a rank directory,
retained-letter replay or prefilled source table. [Whole-reader ×4](partial-short.log)
ratios vs stock 1.0104 overlay control, 1.0153 upper targets [48,53),
1.0092 [0.9624,1.0584] also requiring 64 rows, 1.0423 both sides
[48,58) with 64 rows. [Other paid arms](short.log) page modes 3/5/7
1.0551/1.0076/1.0421 and sparse 3 1.0769. Stop contraction.

[Small source changes](speed.py) tested independently. [Geometry](shape.log)
limit 8 1.0721, 12 0.9985, 12 lanes 1.0093, 160 anchors 0.9868.
[Spelling](spell.log) grouping literals in fours 1.1044 and eights
1.0015, grouping short words 1.0106, AVX2 adjacent mask 1.0153.
[Stream](stream.log) the apparent 0.9078 win of 16 KiB CRC tiles
[vanished on repeat](tile16-check.log), 0.9964 [0.9689,1.0246].
[Two-way gap movement](gaps.log) before filling saved moves without
a reader win. The magic finder can reject end markers and confirm in
descending d in one loop. [Forty rounds](confirm-retest.log) 0.9999
[0.9806,1.0196] vs unchanged four-worker pool. Drop it.

[Lending the reader's CPU](lend.py) uses one extra decoder scratch,
the existing window and at most one conditional CAS per loan. Accept
work when the ticket is below base + 3/4 window, execute via the same
worker path. [First screen](lend.log) 0.876 vs ordinary three workers,
[second](dispatch.log) 0.8736 [0.8318,0.9174]. Yet 1.1207 vs four
pool workers, 1.0675 vs public dispatch. The faster baseline matters.
Stock four-worker pool vs public reader at four requested 0.9399
[0.9102,0.9706] in confirm-retest. Public dispatch here runs the
stream pipeline, including separate feeder and scanner. The pool has
its own worker count and shares the quota with the borrower. This
measurement motivates testing the existing pool with full placement.

```sh
p=/tmp/native
for a in stock middle pages sparse partial; do python3 native.py "$a" "$p/$a"; done
taskset -c 0,1 "$p/middle/test" "$w" /tmp/w 2 042153315204523401153042420135 > /tmp/price.log 2>&1
python3 firstcost.py /tmp/price.log
python3 shoot.py "$p" /tmp/x4 /tmp/w 4 6 801 stock:0 partial:0 partial:1 partial:2 partial:3
python3 shoot.py "$p" /tmp/x4 /tmp/w 4 6 623 stock:0 pages:3 pages:5 pages:7 sparse:3
bash speed.sh "$p" /tmp/x4 /tmp/w 4 6 820 limit12 limit8 lanes12 anchors160
bash speed.sh "$p" /tmp/x4 /tmp/w 4 6 889 lit8 lit4 spell4 scan
bash speed.sh "$p" /tmp/x4 /tmp/w 4 6 921 confirm h11 win2 tile16
python3 shoot.py "$p" /tmp/x4 /tmp/w 4 24 2003 stock:0 tile16:0
python3 worker.py "$p" /tmp/x4 /tmp/w 4 8 909 stock:0 stock:3 stock:4 stock:5
bash speed.sh "$p" /tmp/x4 /tmp/w 4 6 2209 full head half room
python3 worker.py "$p" /tmp/x4 /tmp/w 4 12 14781 stock:0 stock:3 stock:4 room:3 half:3
bash speed.sh "$p" /tmp/x4 /tmp/w 5 8 773 confirm_only back aff confirm_only_back
python3 worker.py "$p" /tmp/x4 /tmp/w 4 40 5741 stock:0 stock:4 confirm_only:4
```

## 13:06–13:14 · fresh whole output takes priority

[Executable replay](run-owned.sh), [local conditions](host.log), [follow-up
design](check.md), [24 complete rounds](balance.log), [paired results](balance.txt).
Source 521af53c24c8712f5a3e1336b381a2a857e50c60. The clean stock library
is unmodified. The second library uses the existing bounded compact pool
from [whole-pool-parallel-copy](https://github.com/lmmx/mibz2/tree/da0a91b179c4d715858dc05971758da6fc539fc4/research/composition-probes/whole-pool-parallel-copy)
with its actual candidate finder, worker, ordered CRC chain and shipped
whole::assemble. [Overlay](owned.py) forces four workers locally in a
separate build because public dispatch cannot pick this path here.
A speculative refusal aborts the research measurement. Any deployment
must use the originating implementation's refusal and error fallback.
No frozen code or queue change. All decoders pay fresh allocation and
return a **contiguous owned Vec**. Resident compressed input, API wall
to return, then wall including one pass summing all bytes as LE64 words,
before dropping the result. [Harness](owned.rs), [order](own.py).
All arms validate every output byte against four copies of a bzip2
reference before measurement. Every measured x4 returns 838,800,784 B,
fold 8821857777123572288. The fold crosses block boundaries here.

Linux x86-64 KVM guest, glibc 2.41, THP madvise, 5 visible CPUs, 4 CPU
quota. +h sets GLIBC_TUNABLES=glibc.malloc.hugetlb=1 **on that child
only at exec**. It requests transparent huge pages process wide,
including allocation of scratch and input. This is a deployment experiment
with no allocator change in the repository. Minor and major faults plus
user and system ticks from /proc/self/stat bracket return and sum.
AnonHugePages KiB from smaps_rollup afterwards covers the process.
No PMU here ([attempt](counters.log)), hence no measured DRAM or cache
miss rates. A large drop in minor faults does not identify which pages
remain large after mremap. Do not assume the whole buffer stayed huge.

|24-round arm|Median API ms|With sum ms|Minor faults|Geometric API ratio vs stock [paired 95%]|
|---|---:|---:|---:|---|
|Public 4|474.060|501.715|211721|1|
|Public 4 +h|427.232|449.016|8356|0.8858 [0.8005,0.9802]|
|Pool 4, 2 copiers|423.884|449.872|212983|0.8824 [0.8122,0.9586]|
|Pool 4, 2 copiers +h|396.750|418.928|9878|0.8359 [0.7629,0.9159]|
|Pool 4, 1 copier|468.651|492.082|212214|1.0242 [0.8999,1.1657]|
|Pool 4, 1 copier +h|396.231|424.500|8966|0.8512 [0.7774,0.9321]|

Keep two copiers. The primary one-copier +h arm took 1.0183
[0.9131,1.1357] of the two-copier +h arm. With two, +h vs plain pool
was 0.9474 [0.8826,1.0169]. [New 40-pair sample](pool-recheck.log)
0.9837 [0.9294,1.0413], including sum 0.9793 [0.9268,1.0348].
Median system ticks dropped 24 to 12, minor faults 212581 to 9925.
All outliers retained. The payment for fewer faults is real but the
elapsed increment on the strongest path is unresolved. Earlier screens
[whole](owned.log), [stock repeat](whole-recheck.log) and [copier counts](copiers.log)
are exploratory. The [checks](safety.log) passed 8 twice with one
registered panel ignored each time. Includes wrong CRC, truncation,
false magic, shutdown, concatenation, long runs and new differential.
No claim of adoption, i9 gain or universal page policy.

[In situ profiles](meter.py) report **sums of overlapping thread
elapsed spans**, median per counter. They are not additive wall
percentages. [Public](phase-deep.log) uses eager Cells at 4 here
(LAZY_FROM_THREADS = 8), not Open. Worker decode 1430 ms, inverse
1173, copy 351, scanner items 182. With +h copy drops to 82 but
reader waiting in read_block rises from 246 to 308. [Fast pool](phase-pool.log)
uses Open. Without +h the inverse accounts for 1052 ms summed,
including first pass 433, induced dictionary 205, forward wiring
79, chase 109, spelling 192. Runs front 114, in-place RLE and CRC
91, final copying 297. With +h first pass still 430 and copy 77.
Pool counters for the separate stream scanner, stream decode wrapper
and read_block are inapplicable. No proof of cache or DRAM saturation.
**Next target is Open's first pass**, already four times the chase.
Try reducing per-run cursor load/store latency in process_chunk_slot8
and the output zero-fill separately. Only advance on paid whole output.

```sh
bash run-owned.sh /tmp/fresh ../../../corpora/wikidata.bz2
p=/tmp/fresh
bash check-owned.sh "$p/owned" "$p/check"
python3 owned.py "$p/deep" meter
python3 own.py "$p" "$p/x4" "$p/ref" 4 6 11809 deep:0 deep+h:0 2>/tmp/public
python3 own.py "$p" "$p/x4" "$p/ref" 4 5 3468 deep:42 deep+h:42 2>/tmp/pool
python3 phasesum.py /tmp/public /tmp/pool
```

Columns after arm in own.py logs are API ns, consumed ns, bytes, fold,
minor and major faults, user and system ticks, THP KiB. Meter array
order is scanner, Runs front, inverse, RLE/CRC, copy, worker total,
read_block, reserve, shrink, first, induction, wire, chase, spelling.
At 13:14 UTC exact ready and queue reconfirmed. No receipt yet for
bench-osf-page-settlement-i9. Use the physical handoff above on resume.
Separately read the already queued bench-whole-pool-parallel-copy-i9
at 1827a6b3ec8fcfe56688ed5833eac5fff81d7459 before considering a
transfer. That experiment has its own owner and regime. No duplicate.
