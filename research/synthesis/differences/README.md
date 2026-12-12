# What can be computed before choosing a donor?

Independent synthesis, 12 December 2026. This directory contains two constructions. One is an exact system of equations for a marked inverse, including invalid input, output positions, byte strings and checksums. The other is a sparse factorization from run records that really produces all the bytes. **The cost of acquiring the factorization remains too high.** The evidence here concerns a change in the available operations. There is no i9 speed result.

The [diagonal](../diagonal/DIAGONAL.md) acquires a conditional substitution on rows without first parsing in output order. The [seam proof](../diagonal/SEAMS.md) acquires the same substitution on a section after the original column has gone away. These suggest a more general procedure. Choose an observable on transitions. Replace equations that have the same observable by an equality of differences. Compose those equalities before assigning positions or committing to a particular spelling. A useful observable can even be a certificate that some as yet unchosen occurrence has the required word and a computable address.

The exchange already contains a [gap contraction with marks](../../../docs/journal/2026-12-08-exchange/2026-12-10-selective-phi-chatgpt.md), [the bidirectional copying obstruction](../../../docs/journal/2026-12-08-exchange/2026-12-10-long-copies-claude.md) and a [prefix minimum using supplied displacements](../../../docs/journal/2026-12-08-exchange/2026-12-10-selective-phi-chatgpt.md#2-the-missing-information-in-the-two-automata-constructions). The geometric control here uses the same gap contraction. We change the comparison tree, derive a minimum on the *input strips* with a terminal witnessing its own address, and execute the resulting cyclic copy plans by narrowing only active requests.

## The common equations

Write P for stable inverse LF. A maximal L run of byte a starting at l has a corresponding F interval beginning at f. It gives the translation P(f+u)=l+u on its width. The ordinary emitted symbol on this step is F[f+u]=a. Refine the step labels by the diagonal edits, retaining zero-length words as live transitions. Call the resulting labels w. The starting row is p, and the omitted transition has source z with P(z)=p. Its label will be appended at the end. Work with n≥1. Up to a final coverage test these are provisional data.

For a group-valued interpretation of the words set

    g_p = 1
    g_{P(i)} = g_i w_i                    for every i except z.

A full lap determines the prefixes. Take a rooted tree on physical ranks and let a(j) be the parent of every nonroot j. Root it at 0 for now. Form *right differences* d_j = g_j g_{a(j)}^{-1}. Choose any subset of comparisons j satisfying

    j and a(j) are active (neither is z)
    w_j = w_{a(j)}
    P(j) is a nonroot and a(P(j)) = P(a(j)).

For each chosen j, the equation at j can be replaced by d_{P(j)} = d_j. This follows by cancelling the common right multiplier. Conversely, given the parent equation the difference equality implies the child equation. Induct in tree depth. The construction permits crossing comparisons and even a different tree root. The choice of a rank-decreasing tree below makes the vertical dependence very easy to certify.

The chosen arrows j → P(j) form a partial permutation on comparison indices. A cycle is a whole P component disjoint from the omitted step. Decline it. Otherwise there are k = n−1−#chosen paths of comparisons, including isolated ones. These are the k remaining unknown differences, and the k active unchosen rows are the representatives. The omitted source z may be a parent in the tree, but it cannot be the parent of a chosen step. The original active equations can all be recovered.

### Coverage and position

Interpret the words by their lengths ℓ_i, let h_p=0, and use integer differences δ_j=h_j−h_{a(j)}. For each representative i count occurrences of each path class on the tree path from i to P(i), signed positively down the tree and negatively up. The resulting k by k matrix B has

    B δ = (ℓ_i)_representatives.

**Coverage theorem.** Provided the comparison arrows have no cycle, det B is ±1 on a full lap and zero otherwise. To see this, start with the incidence matrix of P with the omitted edge and p column removed. On a single lap this is the reduced incidence matrix of a tree. On multiple cycles it has a kernel from any untouched component. Changing variables from heights to tree differences is unimodular by the same incidence argument. Subtract the parent's original row from each chosen row, a unit triangular operation in tree order. The new rows are δ_{P(j)}−δ_j=0. Eliminate along their disjoint paths with unit pivots. The remaining matrix is B. This also proves the criterion for arbitrary integer lengths even if two heights coincide. Physical row order can be obtained using unit lengths, and final byte placement by the edited lengths, with the same tree provided the comparisons were sound for both.

### Word, checksum and transposed observation

Consider the semidirect product of integer heights and finite Laurent polynomials with law

    (d,U)(e,V) = (d+e, U + X^d V).

Use W_i with successive coefficients byte+1 for w_i. Write g_i=(h_i,S_i). Each difference payload is t_j=S_j−X^(h_j−h_{a(j)}) S_{a(j)}. The equalities hold exactly. For each vertex i, define a row M_i by adding ±X^(−h_j) to column class(j) for each tree edge j on the path from p to i, with the signs above. Telescoping gives

    S_i = X^h_i M_i t
    B(X)_i = X^ℓ_i M_{P(i)} − M_i        for representative i
    B(X) t = W
    output = X^h_z (M_z t + W_z).

On a full lap there is a useful identity,

    det B(X) = det B(1) X^( h_0 − Σ_{i representative} h_i ).

Indeed the full rows X^(−h_i)(S_{P(i)}−S_i) have determinant a sign times the product of their normalizers. In the variables S with S_p=0, the map to all t has determinant a sign times X^(−h_0). Factor X^h_j from the edge rows and X^(−h_i) from the columns other than p to leave just a reduced tree incidence determinant. The chosen normalized row minus its normalized parent is X^(−h_j)(t_{P(j)}−t_j). Cancel those normalizers and eliminate along the comparison paths as above. Evaluation at X=1 fixes the sign. Thus the inverse exists over the Laurent polynomial ring itself.

The resulting linear functional has an especially simple **adjoint**. Keep lengths fixed. Give one representative (or z) a unit impulse and all others zero payload. Every chosen child inherits the payload of its parent. If C_i is the set of all sites whose repeated parental inheritance ends at i, the answer is Σ_{j in C_i} X^h_j. This includes multiplicities when several heights coincide. A word can be placed by this same functional. For the CRC use raw byte coefficients in GF(2)[x] modulo x^32+0x04c11db7 and evaluate at X=x^(−8), a unit since the modulus has constant term one. For N output bytes with raw polynomial A the state before complementation is

    x^(8N) 0xffffffff XOR x^(32+8(N−1)) A(x^(−8)).

This follows by unrolling the forward bit update. Subtract the byte encoding offset before this evaluation. There is no assumption of an irreducible modulus. A decoder must still check the CRC of what it delivers.

[Exact solver](marked.py) and [ledger](marked.txt) check 9,837 presentations, of which 2,079 have an equality cycle, 5,727 are singular and 2,031 are unimodular. There are 183 edited presentations, 90 zero labels and 5,936 independent impulse checks. Tiny raw P and labels are supplied in this test only. The exponential determinant computation is a proof instrument. Even a dense 4-byte matrix at the 56,073 median refined chain count would be about 12.6 GB **per block**, before payload polynomials. The next sections give the factorization actually used.

## How much freedom is there?

With raw singleton labels, consider trees with a(j)<j. Let d(v) be the longest active common prefix with an earlier rank. The prefix stops before either source is z. For a full lap, delete rank 0 from the line of n rows in marked text order, leaving up to two pieces. A horizontal path from v can cover at most 1+d(v) vertices, counting its terminal comparison. Conversely any such length is possible. Start with a maximizing earlier rank u and set the successive parents to P^t(u). Stability preserves strict inequality on every common step. This excludes rank 0 from the child segment and imposes no conditions on the parents' own choices. Different segments choose their witnesses independently.

The optimal number k of comparison paths in this class is obtained by always taking the longest allowed segment. Indeed a suffix of a feasible segment remains feasible with the transported witness. Extending the first segment of any cover therefore loses no later opportunity. Continue inductively. Extra equalities can only improve the count, so a greedy optimum cannot accidentally contain a strict improvement. This is related to a lexicographic parse, but here there is a deleted transition, a comparison at the end of each match and a root outside the count.

The oracle in [tree.hpp](tree.hpp) uses full positions and the cyclic adjacent LCP array. On a full lap a positive carried LCP at v can be reduced by one at P(v) by stability. Decrementing that lower bound after each comparison gives the cyclic Kasai scan, restarting at rank 0. Put R(v)=n−1−position(v). In increasing physical order take

    m(v) = min(LCP[v], max(R(v−1),m(v−1)))
    d(v) = min(m(v),R(v)).

The first line maximizes the matched length clipped on the *donor* side. To extend the candidates from v−1 to v, intersect their LCPs with the new adjacent LCP, and include donor v−1. The final clip handles the child. Importantly, a donor clipped at the previous child may cease to be clipped at this one. The oracle checks brute force for small sizes, an independent dynamic program and 1,760,257 parent trees through size seven.

There is also a simple run-only rule. In the line tree let u be a wire start in F and x=P(u) the L head. If x itself is a wire start in F, its own comparison was already broken in the ordinary run partition. When u−1 has the same letter and both steps are active, set a(x)=P(u−1), available from the previous occurrence strip. This earlier parent enables the comparison at u. Avoid touching an endpoint twice. The eligible arrows on a full marked lap form disjoint paths, so alternating along each path gives a maximum matching. A salted orientation and an L-order greedy matching are cheaper approximations. Refining at edits requires testing labels and heights and excluding the omitted step. The executable version conservatively leaves other comparisons broken.

[Raw geometry](geometry.csv) on 233 large blocks with 209,697,662 positions and 15,141,602 runs gives the following totals. No edits in this comparison.

| Choice | k | What had to be supplied or tested |
|---|---:|---|
| Adjacent line | 15,141,385 | Run interiors, omitted edge and root |
| Salted switches | 12,192,872 | Eligible endpoints and orientation |
| Greedy switches | 9,434,352 | Endpoint membership and matching in L order |
| Maximum matching | 8,709,739 | Paths of eligible sites |
| Best decreasing tree | 4,383,347 | Full order, 419,376,465 letter comparisons, choice of donor |

There were 15,120,642 start membership tests and 11,793,876 eligible switches. The oracle is a ceiling on what changing the tree could save in this measure. It is not an input to the decoder.

## A sparse solver from run records

Read the two sides of every chosen comparison as a commuting square. Its horizontal direction describes successive output sites. Its vertical direction moves to an earlier physical rank with the same label. Every horizontal chain including the root now ends in one unsuppressed transition. There are k+1 chains on a full lap. In the implementation all chosen steps are single ordinary bytes. A chain h with c such steps and terminal e has

* a copy of length c from the start of its parent path,
* one known terminal word w_e, possibly empty,
* next chain P(e), encoded duration c+1 and final length c+ℓ_e.

The parent need only supply a matching *substring*. It can lie inside another chain or cross many of them. The predecessor equation at each copied site reduces its physical rank. Consequently the per-site dependence graph has no cycle even if the whole-copy graph has a giant strongly connected component.

[Construction](recipe.hpp) starts with the runs, cumulative coordinates, primary and edited labels acquired by [project](../diagonal/projection.hpp). Isolate z and every edit as singleton wires. The omitted edge has a terminal label and participates in the cyclic chain ordering only. With no switches, suppress all wire steps except the first. The horizontal arrows remaining are

    [f+1,f+w) → [l+1,l+w)

for each nonsingleton wire. There is a unit external entrance at every l and a unit exit at every f. The selected switch variant suppresses the first step too on selected wires and removes those ports. Order the two lists by stable counting and input order. Settle coincident entrance and exit positions by a merge. While both lists remain, compose the common suffix of their last arrows, splicing the loser onto the winner's opposite list in a strict cut and retiring an arrow at equality. This is the partial interval exchange of the cited gap work. An unattached horizontal cycle is refused. The carried duration counts the entry and all good steps, so a completed chain has c=duration−1. The exit names the exact successor chain.

The adjacent control carries lists of marks for h−1, always a rightmost lane. Even with a switch, every changed-parent vertex is internal to a chain, so the first site's parent is still h−1 for nonzero h. A right suffix takes every such mark of an operand and leaves none in the remainder. Concatenating the two lists updates one difference of offsets. At a finished chain, the marks give each requested donor's owner and offset. Singletons edited immediately after any copied letters are terminal, so offsets in copied sites also count final bytes.

Follow the induced next map once from p, checking for a premature return, closing at p after all chains, verifying Σ(c+1)=n and the exact final length. This covers visible and invisible components. A partial horizontal cycle can also be rejected during contraction. The check is independent of RLE1 output length and a zero-height terminal advances the encoded clock. For the untrusted case use this construction provisionally, and fall back to ordinary decoding on its refusals. The experimental C++ harness reports refusal and tests against an independent scalar control. It is not a hardened bzip2 parser.

## Recover an address without an owner query

Keep the line's horizontal intervals. Consider the c good steps of one path h. At step t<c let i_t be its rank, f_t the wire's F start and l_t the L start. Define

    b = min_{0≤t<c} (i_t − f_t).

All these slacks are positive. For **every** 1≤d≤b each step from i_t−d is still on the same wire. It emits the same byte, has the same unit height and arrives d ranks earlier. No prior step can encounter the cut or an edited count because they have their own singleton wires. This proves the entire copy from h−d. The comparison tree can be chosen *after* this calculation by assigning each child i_t and the terminal to its parallel parent at distance d. The constant transport also holds on the last arrival. A path with no good edges needs no such assignment and retains the ordinary tree parent where applicable.

Choose d=b. At any minimizing t the shifted site is f_t, a **terminal**, and the next site is the already ranked head l_t. Thus the absolute address of the source is

    offset[l_t] − (1+t).

There is no wrap or hidden predecessor lookup in this expression. In fact these minimizers are precisely the terminal sites encountered inside the copy. This is a string-attractor property with an explicit witness produced by the same contraction. It does not require the earliest occurrence in text.

The signal can be accumulated without seeing the individual i_t. A strip of parallel paths has a common minimizer because increasing a lane index increases *every* slack by one. Store the minimum on the rightmost lane with its minimizing head and depth. At a right-aligned join take the lesser minimum, translating a right witness by the left duration. Subtract the removed width on the remaining prefix. For an empty segment use infinity. In the code the external entrance counts as one, so the final stored depth is already 1+t. This is an associative observation with a restriction law, as are lengths and words. It replaces the mark lists, including any selection of which marks to propagate. The selected b is maximal inside this family of parallel translations. No claim about all possible matches is required.

[Independent audit](closure.cpp) checks these assertions against dense data after constructing the trace. Across the 233 large blocks the 3,343,794 positive copies contain 15,637,253 minimizing sites, with 1,201,910 nonunique minima. Sum of b is 505,211,891 and maximum b is 29,661. The donor choice is a real change in the dependency graph with no change to the segmentation.

## Cyclic words, acyclic sites

The [literal-seeded scan](emit.hpp) is a deliberately simple control. Write every terminal and copy each visible source interval. Rescan the pieces still missing. One rank decrease per unfilled site is enough for eventual completion. This alone has a very poor cost.

| All 233 large | Chains | Horizontal contractions | Median passes | Source tests | Copied fragments |
|---|---:|---:|---:|---:|---:|
| [Adjacent](verification.csv) | 15,149,733 | 21,418,511 | 4,806 | 27,452,724,647 | 108,680,719 |
| [Greedy switches](verification.csv) | 9,443,776 | 31,207,655 | 4,806 | 30,473,183,870 | 185,435,863 |
| [Extremal](extreme.csv) | 15,149,733 | 21,418,511 | 45 | 132,501,635 | 69,068,885 |

The apparent improvement in k from switches does not survive the cost of the factorization. Marked and edited inputs differ from the raw geometry. The unswitched 15,149,733 chains include 11,805,939 immediate singletons. There are 4,289,124 internal strips, 3,343,794 noncoincident entrances and 7,632,918 ties. The remaining joins are strict cuts.

Could a little extra spelling yield whole copies? [Closure](closure.csv) computes the greatest unresolved set when a request can be filled only if *all* overlapping source requests are complete. Given all the short words up to 16 bytes for free, 92,775,264 bytes are still blocked. Given both ends of every word, the following masses remain. These are diagnostic supplied observations. The payload and every concatenation would have to be paid.

| Known at each end | Bytes requested | Blocked | Blocks affected |
|---:|---:|---:|---:|
| 0 | 194,547,929 | 173,433,300 | 233 |
| 4 | 178,288,603 | 90,819,644 | 203 |
| 8 | 167,339,158 | 69,397,756 | 180 |
| 16 | 150,346,827 | 46,667,720 | 145 |
| 32 | 125,795,038 | 795,614 | 25 |
| 64 | 94,658,331 | 232,344 | 9 |

Yet there are only 5,992,159 incidences of a whole source with another command. Exploit this directly. [Demand evaluator](demand.hpp) ranks heads once, writes literals during ranking, then substitutes witness positions in the nonempty commands. A directory with one entry per 64 output bytes points into those commands in increasing destination order. No SA, full permutation or copy graph is supplied.

1. Demand a command the first time it is touched. Expand this request to the whole command and mark it active. A completed command never needs further work.
2. Visit all overlapping source commands in order. For an active command request **only the intersection**. Leave its status active. Permit a later identical overwrite of that range.
3. Once the source has been satisfied, move all the requested bytes. A whole request now closes its command.

There are finitely many first activations. An infinite branch after the last first activation would have only exact subrequests. Each descends along an actual shifted substring. Equivalently, the maximum physical rank in each next nonempty subrequest strictly decreases, so the branch is finite. All requests have finite fanout, so the recursion terminates. At a return all source bytes have been supplied either as terminal bytes or by earlier completed requests. Induction proves every write valid. Memmove handles overlap. The implementation uses an explicit stack.

| Fixed demand rule | Main copies | Nested requests | Extra bytes written | Maximum stack |
|---|---:|---:|---:|---:|
| [Adjacent donor](adjacent.csv) | 3,343,794 | 46,425,296 | 426,495,613 | 168,837 |
| [Extremal donor](demand.csv) | 3,343,794 | 141,676 | 3,932,687 | 2,228 |

The extremal result still pays 3,276,558 directory entries, 8,086,810 in-bucket advances plus termination checks and 6,193,234 overlapping-command visits. It copies 194,547,929 main bytes. All 431 blocks match every byte and the independently computed CRC in both cases. The tiny target is a complete marked orbit with a finished parse. Each mode accepts 11,807 of 48,110 columns and marks, with exact equality on those accepted. The other cases require ordinary handling.

**Counterexample and repair.** For (bc)^m d, b<c<d, the cyclic order is all b rotations in increasing text position, then c rotations in increasing position and finally the d rotation. L=d c^(m−1) b^m c with primary zero. One copy of 2m−3 bytes repeats at distance two. The unguarded evaluator [recopies](stress.csv) (m−2)^2 bytes. If a request overlaps its own source, demand only the exterior seed of length equal to the absolute displacement. The rest is uniquely determined by periodicity. Double the initialized prefix or suffix toward the other end, truncating the last copy. This [repair](periodic-stress.csv) solves the example in one request and [passes all blocks](periodic.csv), with 141,617 nested requests and 3,932,442 extra bytes on the large set. This is no general linear bound. I asked [Seat A](https://github.com/lmmx/mibz2/commit/b0b83eb58) about multi-command periodic replay. Use aggregate size and work guards before any production use.

## What it costs

[Bill](bill.cpp) is a C++ instruction screen on the 233 blocks. It starts with the run column including both coordinates. It charges counts, projection, refinements, both orders, all allocations inside the kernel, contraction, ranking, terminal writes, directory, commands and the repaired evaluator. It excludes acquiring the runs from the compressed stream, the harness, output buffer provisioning, CRC and verification. Bytes and CRC are checked outside collection. This makes it an optimistic comparison even before optimizing the controls. No clock conversion.

| Inclusive wrapper | Callgrind Ir |
|---|---:|
| Substitution and histogram | 780,329,389 |
| Wire refinement and ordering | 1,819,022,295 |
| Contraction | 4,325,592,929 |
| Placement and emission | 2,012,633,555 |
| Whole kernel including cleanup | 8,937,800,036 |

[Function receipts](bill.ir) use GCC 14, AVX2, Valgrind 3.24.0. A Valgrind brk growth warning occurred. The native and profiled runs both verified all outputs and produced [identical totals](bill.txt). The [relay's Rust Open kernel receipt](../../composition-probes/exchange-seat-a/open-stages/stages.csv) is 2,172,827,420 Ir after subtracting driver zeroing. Different builds and implementations, no ratio of elapsed times. Even the contraction alone is far too expensive in this implementation. This rejects chasing emitter constants on this route. What survives is the ability to *acquire an address as a consequence of the same computation that selects a match*, and to execute those matches even when the coarse dependency graph is cyclic.

## Replay

Run from the repository root in a clean scratch directory, with the two data commits reachable from origin.

```bash
bash research/synthesis/diagonal/replay.sh /tmp/synthesis-replay
bash research/synthesis/differences/replay.sh /tmp/synthesis-replay
```

The last control spends many minutes rescanning the visible set. An optional second argument `quick` skips only that control. To reproduce the separate instruction screen with Callgrind installed, from this directory run

```bash
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -g -O3 -mavx2 -DNDEBUG -std=c++17 -I"$inc" bill.cpp -o /tmp/bill
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file=/tmp/gap.cg /tmp/bill /tmp/synthesis-replay/blocks
callgrind_annotate --inclusive=yes --auto=no /tmp/gap.cg
```

Compare function-level inclusive costs, ignoring unrelated inlined source rows. Absolute instruction counts can change with the compiler, allocator or libc. The same build ran natively before collection.
