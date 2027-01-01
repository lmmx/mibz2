# A return packet for the induced permutation

This is a checked semantic experiment on the default x86-64 settled-ranks path.
[The experiment](sweep.rs) and [the insertion sites](export.py) live outside
the crate. They add no unsafe code. There is no change to the production
decoder, C4, dispatch, queues, signalling or public interface. An assertion
in this instrumented tree is a failed experiment, never an error to return
from the public decoder.

## Why two sweeps suffice

Let `m` be retained ranks and `n` the length **before** undoing RLE1.
A rank x emits the dictionary word of its command and continues at π(x).
The transform has one predecessor per rank. Erasing unretained ranks and
appending their spelling to the preceding command leaves a permutation of
the retained set. There need not be one cycle. In particular a periodic
block can revisit the marked rank before all rows have appeared.

Read the output of [the stock wire](../../../src/open.rs) as a certificate
of the induced bands. Within a band, x = dst + i, π(x) = Q[k + i]. The
letter queue was populated in rank order. Distinct entries give
π(x + 1) ≥ π(x) + 1. Therefore π(x) − x is nondecreasing. Two lower bounds
split the band into down, fixed and up ranges. We check strict increase
and exact tiling by sorted ranges. The experiment observes Q through
the already wired links. Direct access to a logical queue would also
have to handle chunks, spill and per-letter offsets.

Visit all down ranks in increasing x, then all up ranks in decreasing x.
Fixed points can be emitted independently in the first sweep. Start with
the 96 distinct tour anchors `(mark + floor(i*m/96)) mod m` protected, so
the marked entry remains a packet boundary. Consider x → y.

* Stop before y if y is protected, x = y, or x goes down and y goes up.
  The last case is a local minimum. Each cycle of length >1 has one or
  more such minima. A fixed point keeps its own packet.
* Down → down needs a smaller processed rank. Up → up needs a larger
  processed rank. Up → down needs the completed first sweep. A different
  vertex cannot enter a fixed point. In all remaining cases y has a
  resolved suffix, still live because its only incoming observer is x.
* Prepend the command of x to that suffix if it fits, consume y and keep
  its continuation. Otherwise keep y as another root and emit x → y.
  A suffix can contain a protected rank only as its head, and such a
  head is never consumed. Every stop protects its destination from the
  only edge that could consume it.

Inductively every packet spells an original directed interval ending just
before its continuation. Joins partition all m edges without duplicating a
command. The number left is both m minus successful joins and the natural
stops plus overflows. The checker follows each surviving packet against the
old links, proving disjoint coverage, the exact command sequence, and that
its destination is still a root. It separately follows the marked tour.
No cyclic permutation of the output or reassociation of RLE1 is permitted.

A u64 has 20 low target bits, 4 format bits and 40 data bits in emission
order, least significant first. Tags 0–4 encode 1–5 literal commands.
Tags 5–14 encode one opaque u16 and k literals, 0 ≤ k ≤ 3. The tag is
`5 + k*(k+1)/2 + b` with b literals before the u16. Tag 15 is unused.
One opaque command may expand to a LONG word. The bytes of that word
still have to be fetched. A whole run cannot be inferred from its first
four bytes without the count byte and the incoming RLE1 state.

## Old values, observers and exits

Apply the [residual storage rule](../../../docs/journal/2026-12-29-storage-effects/residual-search.md)
to each version of each range. An overwrite is valid only after the last
observer on **every** exit, or with a separately justified restoration.
These are the obligations for one worker. No output becomes shared on a
partial success.

| Value | Last relevant observer | What is physically written |
|---|---|---|
| Rank queues, heads, spill, strips and mark | Any stock rebuild after a spent walk | Preserved. Stock scratch begins after the used queue chunks. No borrowed input. |
| Original links, band boundaries and dictionary | Splits, sign test at a target, partition and marked checks, then any resumed walk | Preserved in the experiment. A narrow edge occupies bytes [4x,4x+4). Masked stock lanes outside the span do not write. Overlapping full wire stores can rewrite bytes inside the span. |
| Resolved packet at y | Its one joining predecessor, or the final tour if retained | Private indexed slots. A join clears the consumed option. An overflow leaves it intact. No store through a differently sized slice. |
| Destination from `take(n)` | Worker result or stock retry | Taken once after successful construction. Kept unchanged until success, then cleared and extended by the exact expanded length. |
| Raw spelling, count bytes and CRC state | Last-page settlement and final copy | Private vector, each word appended at its true length. Stock settlement may move bytes up by the maximum positive prefix excess. No unread page shares the vector. |
| Run scratch | Settlement on this invocation | The existing `find_runs` clears the list before repopulating it. No old run is input to a resumed walk. |

The oracle checks the size, mark, dictionary and width bounds after
successful stock construction. It requires a full marked lap covering all
roots and spelling exactly n bytes. On a shorter lap it discards the
private result and resumes the original walk. This retains stock repetition
of periodic data and its handling of damaged data. The graph column
`accepted` describes this check only. It says nothing about settlement.

For a full lap, call the existing [PageSettlement](../../../src/open/out_tail_tour.rs)
with the entire raw buffer on the last page. This preserves quartets across
packet and dictionary boundaries, run expansion and CRC over **expanded**
bytes. For run count bytes c, each consumes five and produces 4+c. The move
by max(0, maximum prefix sum of c−1) protects unread raw data. The existing
guard refuses a peak beyond 2n. When a move needs space it grows to the
shifted end plus 16. An unfinished terminal quartet or a refused expansion
falls back with links and destination intact. Only a complete settlement
returns a CRC to the normal comparison and ordered error path.

Stock refusal before spending links can still walk those links. After a
spent walk it re-seats the strips and reconstructs from intact queues
before retrying. The original `n+16` scratch, 16-byte short stores, LONG
extent tests, evacuation of unread u16 codes and settlement frontier are
unchanged. Counting only the logical length of a short word would violate
that frontier. No error variant, combined CRC check, reader prefix or
scheduling rule was replaced.

## What could share space

1. A separate dense u64 array gives exact 8-byte destinations [8x,8x+8).
   Its cost is **8m**, even when only a few roots survive. Give it a private
   range and preserve links for immediate retry. An actual direct wire
   that omits links needs a route to reproduce them on refusal.
2. In a split representation, write the low four bytes within the old
   edge's [4x,4x+4) after reading it, and the other four to a disjoint
   side table. First finish all splits and retain the up/down information
   separately. A later down edge must still test the original direction
   of an already overwritten y. The old link observer on refusal requires
   re-wiring from preserved queues and construction metadata, or the full
   stock rebuild. A split read, direction storage and reconstruction must
   all be paid for. This is a conditional storage argument only.
3. **Invalid shortcut.** Take π = [2,0,1] extended with fixed points to
   96 ranks. All singleton bands are increasing. The down sweep processes
   1 before 2. A dense packet store at 1 writes [8,16), including the
   original edge at 2 in [8,12), before it has been read. More free bytes
   after the array, protecting all anchors, or retaining a retry source
   does not fix this fast-path read. Likewise a five-byte literal
   followed by a 16-byte store cannot be credited as a five-byte write.

[Footprints](data/footprint.tsv) give byte extents summed over admitted
blocks, **not** traffic at the memory controller or peak RSS. The original
u16 column counts useful codes, excluding page ends, padding and rewrites.
For ×1 the old link extent is 105,473,568 B. Dense packets require
210,947,136 B of destinations, with 86,581,768 B of final live payload
including headers. They exceed n on 68 of 232 blocks and all 136 h06
rank blocks. At one whole packet read per join and failed join the extra
suffix reads alone are 124,365,368 + 17,787,008 B before reading the tour.
A separate tag check might shrink the failed-join term. Packing down to
live size would require address mapping or a separate compaction pass.

The checker is more expensive still. It retains the stock links, usize
targets, u16 labels, anchor flags, pieces, order, a seen set during the
audit, and `Option<Packet>` slots (16 bytes each on this build). Raw
staging and the completed output can coexist. No candidate memory or
timing result is inferred from this diagnostic layout.

## Verification

* [Small permutations](sweep.rs) through seven ranks, every mark, singleton
  bands, three label/protection patterns, repeated traversal, and every
  format including limits, failure on overflow and the maximum target.
  Real multirow bands are checked for monotonicity by the same oracle.
* [Public differential](data/sweep-exact.tsv) against ordinary 0.5.42
  with four builds, two layouts and 79 cases, including 54 errors. Exact
  byte comparison of complete results and partial prefixes, error kind
  and cause with block metadata, empty reads and repeated EOF. Cases
  cover truncations, CRC and framing damage, randomised flag, bad primary
  index, concatenation, deterministic bit flips, source I/O failures,
  expansion and varying input and caller pieces. Nine full corpora are
  also checked against Python libbzip2 and lbzip2.
* [Graph ledger](data/graphs.tsv) contains 17 incomplete marked graphs per
  layout on damaged streams. For example `bit-11383-128` block 1 visits
  10,953 of 38,490 roots. The input called `short-cycle` actually makes two
  full tours. The stock single-block periodic and spent-rebuild tests
  cover those recovery cases. [D](data/tests-D.txt) and [J](data/tests-J.txt)
  each passed 411 library tests, including the two new tests, plus seven
  reader API tests and one source-panic test. Seven existing tests were
  ignored in each layout.
* In a separate run of the corpus-dependent whole-output test,
  [D](data/programs-D.txt) and [J](data/programs-J.txt) each compared
  838,800,784 bytes with and without deferred programs and accepted 932
  programs. This test models the i9 topology locally. Its count belongs
  to the whole-output path. Ordinary Read has 928 rank graphs on ×4.
