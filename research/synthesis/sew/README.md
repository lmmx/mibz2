# A sweep that chooses its own reset sites

Independent synthesis · 12 December. Two exact developments, with different outcomes.

* Scanning a balanced family of ordered queues builds a marked grammar. When paths become singletons we can forget how their ends are paired, keeping two independent arms. The **encounters** of those arms recover order and also force a strict change of letter. The smaller arm graph has 4,749,165 edges on the 233 large Wikidata blocks. The scalar constructor costs too much.
* A guard on the negative part of each queue certifies **a whole family of reset sites before choosing the first word**. It applies even to cuts across equal letters. The pinned blocks pass. The next investigation is whether the same family can confer ordering and make the acquisition cheap.

[State before the probes](STATE.md) · [Full grammar](scan.hpp) · [Independent arms](loose.hpp) · [Family certificate](rise.cpp)

## From acquisition to evaluation

Let P be stable inverse LF, p the primary, L the input column and F its stable sorting. A row x emits F[x] before going to P(x). C increments the physical rank cyclically. The second order P C P⁻¹ joins consecutive occurrences of each letter and finally each letter to the next. Within a run it agrees with C. The [origami lift](../../../docs/journal/2026-11-20-origami-lift.md) already shows the sparsity and insufficiency of the singularity data alone. The [order code](../recency/README.md) gives the internal chains directly, including the first-touch input positions, before propagating any letter through the chain. The last-to-first connections still need the names of the tails. The raw widths, omitted by the singularity profile, matter.

Use F slots to pair the two orders, working in increasing L order. On a prefix of length i all targets less than i have been claimed by their unique sources, one initial segment of sources per letter. The unmatched paths begin at claimed s≥i, pass through earlier rows, then end at unclaimed t<i. Each path carries the word from s up to but excluding t. Completed cycles have neither end. Inactive higher rows have no letters attached yet.

On processing L[i]=b, the next source claimed is f=LF(i). Write a=F[i]. If f<i, consume the path X ending at f. Otherwise start at f. If i is already claimed consume the path Y starting at i. Otherwise finish at i. This produces X b Y, omitting missing factors. A coincidence of the two paths closes X b, and f=i closes b. This is just substitution in the partial permutation, so it recovers all orbits. Processing until the next of a run end, a bucket boundary, an operand boundary, a physical mark or a self-intersection handles k adjacent translates at once.

[Dense-head control](scan.cpp). A pair of endpoint entries suffices to represent the width, mate and word address of a band. The test reserves an entry at every rank. It sees every move twice, first for the histogram and then for the scan. It builds no successor table. A marked expression starts one byte after the claim into p. A separate dense oracle verifies the exact number of closed cycles even on nonprimitive inputs. The accepted domain is a single lap with a finished finite RLE1 parse.

[Per-block records](scan.csv) · [Checks](scan.log). On the 233 large blocks 30,900,327 steps suffice, of which 24,981,782 consume just one row. The median of the per-block peaks is 180,561 individual unfinished paths but 17,861 live bands. There are 11,595,583 splits. The marked two-run example of 832,040 Fibonacci rows needs 55 steps with at most three bands. This avoids the growth of [Seat B's all-depth donor replay](https://github.com/lmmx/mibz2/blob/bc5cde4d11bc5ca1c0c96f478c6a59c38be27714/docs/journal/2026-12-08-exchange/2026-12-12-0320-seat-b-fibonacci-replay.md) because the overlap is never expressed as a set of whole-copy requests. A full emission, and the dense control's reservation, still scale with the output.

## What happens at width one?

For each byte keep a signed queue. The sign is that of the number of earlier L occurrences minus earlier F slots. Positive queues contain unconsumed starts in order, negative ones unconsumed ends. The next L claim pops a negative head or supplies a positive tail. The next F position pops a positive head or supplies a negative tail. If both letters coincide the head is taken before appending. At balance zero the coincident case is a fixed point. A queue entry is a width and word with a pointer to its partner. On a split only the opposite end needs an insertion after the old cell. Both lists are singly linked. No row coordinate is used for matching. The [code](loose.hpp) uses two move-to-front passes over supplied rank-width vectors. The first obtains the true histogram. Nothing assumes it available from the initial state.

A singleton will never again split. Put its word in a central record. At one open queue end keep a reference to a prefix to prepend to that word. At the other keep a suffix to append. The two handles can now move **without knowing the opposite location**.

1. With no free handle, form the usual combined expression. At width one create a fresh centre and put the two handles in the vacant ends.
2. With exactly one free handle attach the whole extra factor to that arm and move its handle to the remaining vacancy. The other arm need not be found.
3. When a suffix handle X meets a prefix handle Y, append b to X and record the edge X → Y. One suffix and one prefix are now sealed permanently.
4. At the physical primary force the same cut just after b, promoting any needed end to its own centre and beginning at Y. A coupled closure missing p would be an unseen cycle and is rejected. A singleton whole marked closure is handled directly.

Each centre now has exactly one successor and predecessor. The word on its outgoing edge is its prefix, body and suffix in order. The labels are the original ones in the order of the marked lap, since each step is a local factorization of the dense-head substitution. The residual graph can have multiple components. Check the exact number of visits, no early closure and return to the root. A central record is therefore an occurrence, even if its word happens to equal another. Neither its birth time nor its name determines its final position.

**Strict change lemma.** At every unforced join both f=LF(i)<i and P(i)<i. If F[f]=F[i], stability gives i=P(f)<P(i), impossible. Thus F[f]<F[i]. There is a strict rise into every such cut. The primary is the only exception. This property comes from the constructor, with no selection of a delimiter or lookup into a finished graph.

At a strict rise the incoming RLE1 state is either ready to read a new literal, or waiting for a count of the preceding, known letter. The [exchange's two-state law](../../../docs/journal/2026-12-08-exchange/1612-claude.md) applies. The two cases remain different across a word exactly when every maximal equal run has length 0 or 4 modulo 5. At a change of letter a multiple of five preserves the flag, a residue of four flips it and all other lengths reset it. The first byte after the physical primary always starts from the idle state. The reference tries the idle action on every word. Only incoming pending cases require a second action. Any final pending count invalidates a finite scalar parse.

[Results](loose.csv) for both valid policies. The second frees a singleton remainder immediately on splitting. The first waits for that remainder to meet the next operand.

| Across 233 large blocks | Wait | Free immediately |
|---|---:|---:|
| Coupled multirow operations | 5,918,545 | 5,918,545 |
| One-arm attachments | 15,483,787 | 14,996,195 |
| Natural meetings | 4,748,932 | 5,487,930 |
| Final words | 4,749,165 | 5,488,163 |
| Words with at most 16 input letters | 3,367,140 | 3,942,867 |
| Words ending pending from idle | 0 | 0 |

[Checks](loose.log). Both policies verified all 431 outputs byte by byte with CRC. On 106,220 synthetic trials including arbitrary BWT columns, explicit encoded texts, finite marks and multiple cycles, 28,880 succeed and 3,624 alternate applications occur. A simple witness for the need to distinguish an incoming pending count is the change after four zeroes before a byte of value 1. The words still have to be placed. They need not all be short, and storing new words at every attachment is an expensive way to obtain the final graph.

## Forget the particular graph

A **rising quartet** means four consecutive equal letters a followed by a larger one, anywhere on the cyclic column. It is enough to exclude these to certify *every* edge x → P(x) with x<P(x) as an independent cut. Indeed on a full nontrivial lap, a run of a's ending in a larger letter consists exclusively of increasing steps. Start at its last letter and propagate the comparison back by stability within F's a bucket. Similarly every step in a run ending in a smaller letter decreases. Therefore increasing steps lie in runs of length at most three if no rising quartet exists. Resetting at any subset of these steps preserves all output including counts. Inside a short run no fourth literal can be created or lost. An incoming count at its first letter from some larger preceding letter is still consumed, since that entrance is a *decreasing* step. At the strict rise leaving the short run there cannot be a pending count. The physical ends of a finite lap can only truncate such runs.

The [guard](rise.cpp) follows **one token per letter**. Within the F bucket of a the signed excess d never increases. It falls by one on every L mismatch. When it first becomes negative, a negative queue of one token has just been created. On a mismatch append fresh tokens. On an equality rotate the first token to the tail, which adds an a to that token's ascending run. The first token is always a maximizer of the completed rotations. For any later token and any number j, its jth removal cannot precede that of the first token, by FIFO order, including when it entered after several circuits. Three rotations of the first token are necessary and sufficient for four a's followed eventually by a larger letter. Every negative token left at the bucket end is claimed in a higher bucket. Fixed points at zero balance cannot provide a witness. Store only the position of the first token, d and its visit count. A homogeneous shift by k with u positions before it and size −d gives zero visits if k≤u, else 1+floor((k−1−u)/(−d)). Update u by adding the full traversals and subtracting k. The scan requires the histogram and visits every run. It never constructs these queues.

The [independent comparison](rise.log) covers 235,000 columns with 103,042 cyclic rising quartets, and checks 1,058,572 flag entries. The [large blocks](rise.csv) encounter 663,795 diagonal pieces and need 264,453 negative-queue tests. There are 101,955,149 strict rises and **zero rising quartets**. The smaller blocks also pass. The earlier [ordered value projection](../primitive/README.md) found all actual edits downward. Here it is possible to exclude the entire bad class without discovering any edits, knowing the grammar, or even deciding which of the eligible cuts will be used.

## Physical result and replay

[Callgrind screen](bill.txt) with [driver](bill.cpp), GNU C++ 14.2 on the development VM. From **supplied raw rank and width vectors** on 233 blocks the histogram costs 430,154,086 instructions. Constructing the signed queues, grammar and independent arms costs 8,078,993,714 more. Interpreting the grammar individually, forming raw and decoded words, and delivering in order costs 24,260,860,151. Collection excludes the CRC fold and result destruction. The profiler issued a brk warning but reached all blocks with the correct fold. This prototype is uncompetitive even with the whole emitter supplied. These counts do not predict i9 timings. Keep the reset property, seek cheaper construction.

With a fixture directory w prepared by [the diagonal script](../diagonal/replay.sh), run `bash research/synthesis/sew/replay.sh "$w"` from the root. To rerun the optional diagnostic in this directory, recreate rcost.raw by following [the rank-tape instructions](../recency/README.md), then

```sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -g -mavx2 -mbmi2 -DNDEBUG -I"$inc" bill.cpp -o "$w/sew-bill"
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file="$w/sbill.cg" "$w/sew-bill" "$w/rcost.raw"
callgrind_annotate --inclusive=yes --auto=no "$w/sbill.cg" | head -43
```
