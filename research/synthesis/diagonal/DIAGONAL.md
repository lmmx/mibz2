# A sparse substitution before any choice of phrases

The RLE1 machine can disappear from the return-word algebra. The input here is a nonempty column of maximal runs with the histogram, stable offsets and valid primary p. The output is a function of **rows**, with values in the free monoid of final bytes. Its product along the forward path is the decoded block. Length and CRC can be evaluated in any parenthesization of that product. No residual RLE1 state is carried across a join.

This is a different use of the [quartet observation](../../../docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md). It changes the observation, acquisition and product. The [recipe programme](../../../docs/journal/2026-12-08-from-walking-the-bwt-to-building-an-output-recipe.md) no longer has to choose between five compiled entries or make the delimiter itself a synchronizer. No claim that a particular constructor is now cheap.

## Three joins

Write P for inverse LF. Row x emits F[x] then moves to P(x). A run with letter a, L start u, stable F start v and length w gives the wire [v,v+w) → [u,u+w) by translation. Clip its **arrival** interval to the first-column a bucket. The union D of the results is the partial map P restricted to F[x]=F[P(x)]. These pieces arrive in strictly increasing order at **both** ends. Within a letter use stability. Across letters both endpoints lie in that letter's bucket. This is stronger than having an interval of starting rows.

Merge D with itself, then D² with D, by intersection on the shared axis. Each overlap translates the earlier coordinates by the same offset. The outputs remain monotone in every coordinate. There is no branching search. D³ contains exactly the four consecutive equal-letter vertices of every cyclic quartet. Each maximal-run input produces at most one diagonal piece. If there are d pieces, the next two lists have at most 2d and 3d pieces by charging each overlap to an exhausted endpoint. They can be streamed with two delayed cursors. The reference keeps them for inspection.

The fourth vertex q is in the F bucket of a. To get the count row x=P(q), run a cursor over fourth vertices for each a while scanning the original runs in L order. Match q against [v,v+w), giving x=u+q−v. Queries can arrive in arbitrary *letter* order, but are monotone within a letter. A single increasing bucket cursor supplies F[x]. This join emits counts in **physical x order**, ready to decorate the original runs. The proof needs neither a full rank/select directory nor a gather at each of the four steps. The output can split when fourth vertices meet different runs. For aaaa followed by b, the fourth a starts ab. Testing it for membership in the interval aaa fails.

## Finite parse and safety conditions

Assume one marked lap of n rows for now. Discard quartets with p at vertices 2, 3 or 4. The case x=p indicates an unfinished terminal quartet *if selected*. Each remaining start has up to four later positions in its token including the count. Connect it to the earliest other start there, stopping before p. This is precisely adjacency at distance at most four in the linearly cut list of starts. The arcs form paths. Process each path independently in its own order, accepting the first start, then starts at distance at least five from the last accepted one. A gap of five or more allows no preceding token to suppress the next start. This proves equality to the greedy scalar parse. A chain of five zeroes followed by 255 illustrates why even a candidate terminal error must wait for acceptance when rotating the block. In code the small hit graph uses sorted start rows and at most four binary searches per candidate.

Keep F at every row except a selected count x, where the replacement is the previous letter a repeated F[x] times, including the empty word. The preceding four literals have already paid for themselves. Thus for any ordered path the label is the concatenation of these local substitutions. When indexing an edge by its arrival x use this label on the incoming edge and start at LF(p), or pay F[p] first and omit the last arrival. The exact decoded length is n plus the sum of F[x]−1 over selected counts. The arithmetic needs room for expansion. All joins must preserve zero-length **arrows** even if the corresponding word is the identity.

On an arbitrary last column the terminal result and the global length are provisional. Check that one lap has exactly n encoded steps, or decline and decode the repeated or truncated primary cycle by the reference method. Do this before exposing a byte or returning an error. Other cycles can contain closed conflict chains with no head. Their rows cannot lie on a full marked lap. The column-level verifier uses a dense period check, including its cost outside the proposed construction. A practical decoder needs to certify coverage while evaluating, bound all provisional writes and charge failed attempts. For n below four no replacement is needed.

## Evidence and its limits

From the repository root run `bash research/synthesis/diagonal/replay.sh /tmp/diag-replay` with a fresh scratch directory. It recovers the twelve windows, checks their SHA-256 and the concatenation, and verifies the six pinned L files. [Code](projection.hpp), [first checker](verify.cpp), [per block](projection.csv). The checker uses an independent dense permutation for period checking and evaluating the substitutions. It compares edits individually and checks libbzip2 bytes and block CRC. It does not time a decoder.

| One copy | All 431 | 233 large |
|---|---:|---:|
| Original L runs | 15,148,086 | 15,141,602 |
| Diagonal pieces | 663,938 | 663,795 |
| D² pieces | 40,402 | 40,388 |
| D³ pieces | 1,613 | 1,611 |
| Final translated pieces | 2,383 | 2,381 |
| Count edits | 12,029 | 12,026 |
| Extra cuts over L for F buckets and both sides of edits | 11,287 | 11,061 |

All 431 had a full orbit, no competing candidates and exact bytes and CRC. The earlier census counts an extra cyclic hit on a one-byte block, skipped here. The synthetic suite covers 48,110 column/mark cases, including binary through ten and ternary through seven. The first checker verifies the projected labels on 13,543 full laps (8,783 with conflicts and 1,736 terminal errors), and declines the others. The synthetic alphabet includes 0 and 255. The full-orbit and access assumptions matter.

With cumulative coordinates and histogram supplied the implementation reads all runs to extract the diagonal and again for the fourth join on nonempty cases. It stores three lists of 20-byte tracks and expands candidate hits. There is an additional histogram pass in the checker. The relevant savings would come from fusing these scans into the constructor and **never writing an encoded output slab**. A sparse edit set alone does not buy this. A hostile column can have linear candidate mass and must have a budget guard or a full fallback.
