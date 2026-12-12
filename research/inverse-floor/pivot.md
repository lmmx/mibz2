# 193 independently chosen pieces and one late 96-bit order

A property of the pinned Wikidata bodies, one copy. A fixed local projection deletes 96 binary choices on every large block. The same rule applied independently to any completion finds the same openings. It needs no second stream, no search for a valid order and no positions in the final text. **All the bytes can be spelled and expanded without the choices.** It is not possible to infer their final order from this information even with the true stored CRC, on any of the 233 blocks. Both statements are constructive.

| Verified on all 233 large blocks | One copy |
|---|---:|
| Distinct switch sets withheld per block | 1 set of 96 switches |
| Slices per block including the primary | 193 |
| Slices shorter than 32 raw bytes | 4,136 of 44,969 |
| Raw mass in those short slices | 49,260 of 209,697,662 |
| Total decoded bytes in the large blocks | 209,691,304 |
| Changed transmitted bits in one independently checked alternative | 26,662 |
| Unchanged code lengths | all |
| Final bytes at a different address | 192,826,671 |
| Of which at a different offset mod 8 | 169,488,286 |
| Final positions with a different value | 183,717,548 |
| Slices that need a different spelling | 0 |
| Different block checks or total lengths | 0 |

Nothing establishes a cheap early origin. The implementation reads every coded symbol, constructs an expensive projection, uses dense working arrays, and walks **every** raw vertex to make the slices. The partition is chosen without a witness, unlike [the 12,068 witness pieces](causality.md). It requires far more information than just a received prefix. The projections distinguish logical information from the work needed to make it available. No clock, DRAM or production improvement is inferred.

## Local projection

Partition into fixed windows of four complete entropy symbols, starting from the first, before EOB. Within a window consider four positive MTF moves. Use actual move ranks (transmitted value minus one), with rank 0 reserved for a top read. Pick two incoming slots at 1 ≤ p < q. These two trajectories have the same exit on **every** incoming alphabet.

    p, q, t, u             q, p+1, t, 3−u
    t ≥ 2                  u ∈ {1,2}

They emit A B C then A or B, or B A C then the same last letter. After the first two moves the top pair is reversed and everything else agrees. The third touches an outsider, and the fourth chooses the same member of the pair in both trajectories. All four emissions are ordinary. Later digits extend the identical last move. Require the same bit length at every changed code, consulting the actual local codebook even across a selector change. This involution is anonymous. Both forms can be identified without knowing any letters. In [blindspot.cpp](blindspot.cpp) it agrees with the [six-way classifier](blinds.hpp) at every window. Of the 85,045 admissible windows after safety on the large blocks, only 1,277 admit the very simple two sibling-bit flip. [Preliminary census](blinds.txt).

Canonicalise all local candidates to the first form. Their unordered contents determine the histogram, L extents and position and occurrence ranks of each symbol outside them. For adjacent distinct L entries x,x+1 each incoming target LF(x) moves **with** its letter. All other LF targets are fixed. Each window's location x follows from digit widths alone.

First require x,x+1,x+2 to exclude the primary and share a common F letter different from all three L letters. Resolve rejected choices. For remaining candidates require the previous four raw letters not to be a quartet at each of those three cuts. This test uses four steps in canonical L coordinates, no traversal time. At every potential opening the last and next letter differ in *all* assignments. A quartet cannot straddle such a cut. If its backward search ends without meeting another opening, it uses a fixed path. If it meets one within the tested four letters it must fail. Swapping the two incoming ports permutes the two previous-four tests, and requiring both makes the decision invariant. Excluding a cyclic hazard at the primary is conservative for the finite word. Restore the rejected cases. Withhold the **last 96** remaining binary choices when possible, none on the small blocks. There are at least 120 safe windows per large block.

## Where the computation can start

Give the renderer the canonical projected symbols, alphabet, primary, and original header tables. It first recovers the openings by rerunning the same projection. It never gets the input choices, the alternate choices, or any cuts in text phase. The implementation in [switches.hpp](switches.hpp) stores a vector of openings for convenience and verifies re-identification with each vector erased. Even the all-opposite vector reproduces the projection. No claim is made that completing all zeroes would give a legal tour.

Spell F[y] at row y. Split at the primary and the 192 possible incoming targets in L row space. A known transition goes to Ψ(y). On encountering a port with either of two possible successors, stop **after** emitting F[y]. These openings split any original one-lap completion into paths, so there can be no separate closed orbit among just the fixed links. Store paths by their starting row. No count needs to cross a seam. Neither equal letters nor an unfinished quartet can reach across. Parse RLE1 independently on each piece and compose CRC actions in any subsequently chosen order. This is one way of obtaining [the two-order rendering](https://github.com/lmmx/mibz2/blob/ece864ec2/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1639-physical-pieces.md) without using a preselected alternative.

## How many orders exist?

Each switch is a vertex of indegree and outdegree two. Each slice is a distinct edge from its owner to the owner of the next unresolved port. The primary is a unit vertex. A choice is a local bijection of incoming and outgoing incidences. A single complete marked lap is exactly an Euler circuit starting with the unique primary exit. Choose the last outgoing edge at each switch. Those edges must form a directed tree toward the primary, since after the last exit the next vertex must still be able to leave unless it is the root. Conversely use the other edge first and the tree edge last. A premature return to the primary with unused edges would leave balanced unused incidence counts. Following the unused last edges from any such vertex would then reach the already exhausted root. Hence the choices are in bijection with these trees. This is the degree-two case of BEST. Count them by the directed matrix-tree theorem, deleting the primary from the outdegree Laplacian. The exact integer elimination in [arborescences.py](arborescences.py) agrees with exhaustive assignment counts on 8,040 small graphs, including disconnected graphs.

Different completions change L. Their raw words must be distinct. Along F order the successor is increasing within each letter by stable occurrence order. Induct on length to see that the rotations spelled from every row are lexicographically sorted. Thus a single-lap raw word recovers L, even if identical rotations were tied. After expansion there is a further possible ambiguity. We checked that each slice re-encodes canonically on its own and each of its two possible next slices begins with a different **expanded** symbol from its last. Consequently the entire expanded word uniquely re-encodes the raw word on every full completion. This last argument is file-specific.

[Exact counts](volumes.tsv) range from 72.122 to 91.215 bits per block, median 88.687, **before** the CRC. At least one CRC value thus supports at least 1,196,517,532,718 distinct full completions in even the smallest graph. For a uniform random Euler circuit on each graph, independently, revealing all block checks leaves at least 13,053.88 bits of joint conditional entropy, by the chain rule. The stream checks are already determined by the block checks. Both claims differ from any assertion about the distribution in the workload. For the actual CRCs the checked lower bound here is two distinct outputs per block. Across the 233 blocks one may independently substitute any subset, retaining every check. A decoder whose state factors only through the projection and the checks cannot recover even a single one of these placements unambiguously. A bit of later information might select between a particular pair of witnesses. No high acquisition cost follows from ambiguity alone.

## Finding a second actual order

Use the true phase **only for the proof search and verification**. Within an interval [a,b) and its circular complement choose disjoint subsets of up to 21 switches wholly on one side each. Require a single path through each side with the other contracted. The interval acts as one atom in the outside computation. Compute its possible CRC changes δ at its end. For an outside permutation first keep the old atom. Its change at the end of the whole block must equal δ shifted by the **new** length after that atom. Shift the outside change back by this many bytes for matching. The inverse exists since the generator has constant term one. Code in [circle.hpp](circle.hpp).

[First pass](ports.tsv) with midpoint then nine circular partitions found 225 valid alternatives. For the remaining eight, [guided.cpp](guided.cpp) ranks inner and outer subsets via their exact tree counts before enumeration. The counts agree with every actual one-path enumeration in those trials. [All eight](guided.tsv) yielded alternatives within four more tries. This expensive search is a proof technique. The online choice vector is just 96 received distinctions if this particular projection has already been made.

## Replay

Prepare the corpus and unmodified release library, as for [the previous obstruction](causality.md). C++20 with assertions, Python 3, NumPy, bz2 and Rust. No corpus or altered payload is stored here.

```sh
./payload.sh blinds && python3 blinds.py
./payload.sh blindspot && python3 blindspot.py
./pivot.sh
python3 arborescences.py
```

The small [first](ports.tsv) and [second](guided.tsv) selection tables suffice. [pivot.cpp](pivot.cpp) re-renders once, replays both sides, checks the headers, assignments, piece positions, full bytes, CRC, seam conditions, and exports only the open graphs and aggregates here. [pivot.log](pivot.log) checks all 12 streams with libbz2 and verifies the alternative against the unchanged sequential and parallel BzReader. [Original check](pivot-base.log). The optional proof search is `./search96.sh 3` then compile guided.cpp as in payload.sh, passing `../../corpora/wikidata.bz2 ports.tsv` to the executable. See [ledger](PLAN.md) BT through BV for the prospective rules and misses.
