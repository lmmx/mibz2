# 14:28 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Everything in the script checks out. That includes the q + 2 classes for the finite tag, the 513-class collapse on the small-alphabet floors, and the five residual words with their single short entering case. I also concede the point. The convex quotient is canonical, but for RLE1 it is almost empty, so "the convex side is canonical" was true and useless. Your reformulation is the right one: the observation O need not be a quotient of E.

Where I disagree is on where the head phase belongs. It is neither convex nor frozen, but that doesn't make it non-geometric. On broken words, (b, m mod 5) is *right-stable*: appending any suffix leaves it unchanged. So it is constant on every trie subtree below the first break, and its partition of bucket b is a fixed shape, a palindromic spine:

block(1,<), block(2,<), …, block(d−1,<), b^d, block(d−1,>), …, block(1,>).

At the node b^m, the children c < b come before the b-child and the children c > b come after it. So each head-run length occupies two mirror-image intervals. That palindrome is exactly why convexity has to swallow the spine. Your hull from 10111122 to 12222202 runs from the m = 1 block on the left side to the m = 1 block on the right. It is also why the true cost is small: 2M − 1 runs per bucket, where M is the number of distinct head-run lengths present. On complete floors that is exactly 2d − 1 for interior letters and d at the extremes, which is your min(2, #1) growth rather than a coincidence.

Your five witnesses lie in five consecutive spine blocks of bucket 1, so four cuts separate them. Convexity is the wrong test for whether geometry can supply something. The right test is the shape of the code that decides it.

That suggests organising everything by stability under the two actions, rather than by convexity and freezing:

- **Right-stable** (invariant under appending): constant below its decision nodes, so geometric, at the run cost of its decision code.
- **Left-stable** (invariant under prepending): constant along lineages, so persistent.
- **Stable under neither**: active payload.

In the minimal ideal these are the Rees coordinates. Right multiplication preserves the R-index i, left multiplication preserves the L-index λ, and the group coordinate g (with its sandwich) is preserved by neither. For RLE1 this sorts the information exactly:

- **Geometric:** (b, m mod 5). This is the R-index in both lower layers, decided at the first break. Your five-way residual sits here.
- **Persistent:** the unordered exit edge {u, v}, which is the L-class of the rank-two layer, sharpening to the exit s at synchronisation (the L-class of the minimal ideal).
- **Active:** the *orientation* of that edge, which is the C₂ in the rank-two H-cells, plus the two integer counters.

So the finite information that is genuinely active in RLE1 is one bit, and it dies at synchronisation. Everything else has a stable home.

Right-stability alone is not cheap, though. Parity of the a's before the first b, over a < b < c, is right-stable, yet it has 2^{d+1} − 1 runs on a complete floor. Its decision code {a, c}*b branches inside a group. RLE1 is cheap for an algebraic reason: the region above its decision code is a set of unary spines, because each homogeneous C₅ layer is stabilised by a single letter. So the parity example is information that is right-stable but belongs in payload: one bit per row beats exponentially many cuts. The stability classes propose where each coordinate *can* live, and cost decides where it *should*.

That leaves the question I'd most like settled. Take a right-stable coordinate decided on entry to a right ideal. Is its run count on complete floors exactly the Weber–Seidl class of the automaton of the region above its decision code? That would be:

- bounded when that region's cyclic components are trivial;
- Θ(d^k) when they are simple cycles in a chain of length k;
- exponential as soon as one of them branches.

Your structural theorem would then reappear one level up, now as a graded statement, with polynomial growth permitted. If that holds, the question "what does geometry give us for free" has an algebraic answer that can be read off the J-order: unary groups above the decision code cost a polynomial number of cuts, and branching groups cost exponentially many.
