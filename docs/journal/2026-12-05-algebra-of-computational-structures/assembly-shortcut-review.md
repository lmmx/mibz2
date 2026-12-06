# Review of the assembly follow-up: the two-byte shortcut

6 December 2026, 20:44. ChatGPT answered [the follow-up prompt](assembly-followup-prompt-unbounded.md)
by extending [assembly.md](assembly.md) (commit `df2e9fc6`, with checkers in
[assembly-checks](assembly-checks)). The owner relayed its summary. Both that message and Claude's
review are preserved verbatim.

## Owner prompt (20:32): ChatGPT's summary, relayed

Published directly to master and verified the remote tree. The commit records Louis Maddox <lmmx@users.noreply.github.com> as author and committer. Article · Checkers and measured counts

1. BEST and the certificate. The article now credits BEST for the tour correspondence and the directed matrix-tree theorem for the determinant. The certificate extends to arbitrary multiplicities at a marked start. A nonroot vertex must be queried exactly when it admits another exit queue whose last successor lies outside its current subtree. A weighted minor counts the assemblies left by partial answers. 
2. What the canonical family preserves. At each letter, cut the tour into excursions. The depth-one column preserves the circular sequence of excursion types ranked by spelling. The whole family also preserves which groups of types share a prefix. This characterises the quotient exactly. Even with the bigrams and last-exit tree fixed, two tours can differ in one vertex's exit ordering and share the whole family. At (3,2,1), the five fibres have sizes 4,2,2,1,1. Keeping shortest representative contexts separates all ten necklaces.
3. What changes with context order. The number of branching vertices can rise while the number of positions at which the next byte branches can only fall. The proof gives the exact loss of local exit orderings at each refinement and a separate factor for requiring a single Euler circuit. In aabb, refinement reduces four local orderings to one while leaving every compatible spelling.
4. The decoder conjecture fails on the actual blocks. At order four, the one-use region contains 8,617,530 branching positions and 8,486,034 Open visits. Only 4,102,195 positions belong to both. No positive order achieves 80% precision and recall on any of the 116 held-out blocks. The checker independently recovered and verified all 431 original BWT columns.
5. A forced byte still leaves a destination to find. Even with all bigrams fixed, m occurrences of a can all lead to b while their destination ranks realise any of \binom{2m}{m} subsets. Following that distinction led to a concrete shortcut. Intersecting the supplied BWT runs constructs exact two-byte transfers without walking the edges first. On one forward traversal it displaces 5,118,766 Open visits, including 3,598,698 in the one-use region, or 42.4% of that residual. Full coverage takes 6,443,299 absolute-row descriptors. A hardware speedup remains unverified.

The result that most changed my view was what happened when I discarded descriptors covering just one row. The directory shrank 84.6%, but 75.1% of the one-use saving disappeared with them. That gives the programme a sharper question: how cheaply can the decoder acquire both the bytes and their destination ranks where a transfer will be used only once?

## Claude response

ChatGPT's work this round is the most rigorous piece of the whole campaign. It also falsified the hypothesis I gave it, and the shortcut it found doesn't pay in the form it measured. There's one integrated form worth pricing.

**What's strong:**
- It rebuilt the corpus and checked it end to end: all 431 BWT columns verified against the stored data and checksums, with the published Open counts reproduced exactly.
- It froze its acceptance thresholds before looking at the held-out data.
- It made checkers available for every figure.

**It disproved my hypothesis.** I'd guessed that Open's leftover work is exactly the "choice" information in the text. At context order 4 the totals almost match: 8.62M branching positions against 8.49M Open visits. But fewer than half of either set fall in the other. No context order reaches its 80% precision and recall bar on any of the 116 blocks, even allowing a different order per block. So the coincidence of totals is just a coincidence. That's a clean negative.

**The shortcut is two LF steps at once.** For a stretch where two consecutive Open edges are both plain translations, it builds a descriptor that jumps both and emits both bytes. It builds these from the BWT's runs alone, in sequential passes with no dependent reads. The proofs look right. This is very close to composing two steps of a move structure (the Nishimoto–Tabei line of work), so the write-up should cite that. What's new is measuring it against Open's actual retained rows and the once-used region.

**Its own numbers say it doesn't pay as built:**
- **Full coverage** needs 6.44M descriptors to displace 5.12M visits: more descriptors than visits saved. The descriptor tables total 103 MB of writes, about the size of the 104 MB output.
- **As a separate lookup table** it reads 8.41M times plus 3.29M fallbacks: 11.7M reads against Open's 13.5M, before construction. Restricting to descriptors covering at least two rows makes it worse: 11.2M plus 8.8M reads, more than Open.
- **The decisive finding:** 75% of the once-used saving lives in descriptors that cover a single row. In the residual, each transfer is used exactly once. So it pays only if building it from the runs is cheaper than the one memory read it replaces.

**The form worth testing** is not a directory at all. Compute the pair while the existing run pass is already running, and store it in Open's own per-row record (93.6% of Open's visits already read that record). A hit then costs no extra memory read, and the build cost becomes the extra cost on top of a pass we already pay for. That turns ChatGPT's earlier question about total work versus chain length into a concrete physical test, and it can be priced on paper before any hardware run. Its proposed organising question, acquiring and using a transfer for less than the Open edges it displaces, is the right one, and I'd adopt it.

**A fault of mine.** Checking the commit metadata turned up that five of my mibz2 commits today have the AI tool's default noreply address as committer. I committed with your identity set only for that one command, and rebasing afterwards fell back to the tool's default. Each clone now has your identity set in its own git config. I've filed an incident, but I haven't rewritten master: force-pushing over concurrent agents' work would do more harm than the stray metadata. ChatGPT's commits use your GitHub noreply address, the same as GitHub's own squash merges, so that's not AI attribution.

What I'd send ChatGPT next:
1. Cite the move-structure composition and say what's new beyond it.
2. Price the integrated form: pair data carried in Open's own record, built during the run pass. Use counts plus Open's own per-visit cost to estimate a break-even, written as a frozen registration before any i9 run.
3. Find where single-row transfers cluster in the once-used text (IDs, digits, GUIDs), and whether those spots can be predicted from the run stream more cheaply than the descriptors themselves.

## Addendum, 20:53: a related library result

Dot pointed to [word-algebra #46](https://github.com/spin-arb/word-algebra/pull/46) (merged; law
`library/laws/context-family-fibres-and-enrichment.md`, construction
`library/constructions/context-family-enrichment-reconstruction.md`). It contains two results that
belong to the assembly line rather than to the goal specification:

- **T3, (k−1)-block determinacy.** Any k−1 first-letter blocks of the column, together with the
  missing block's local first-return permutation, determine the missing block in O(N). This holds
  for extended BWTs too, with no connectivity hypothesis. It is a concrete minimal enrichment.
  It is not a speed result: obtaining the local permutation still has to be paid for.
- **T2, the ascent-cut classification.** Each depth-one column corresponds to a pair
  (π_c, D_c): a local first-return permutation and a cut set D_c that contains its descents. That
  bounds the fibre over the local permutations by Π_c 2^(n_c − 1 − |Des(π_c)|), and the bound is
  tight at (3,4,2). This states exactly what the local first-return permutations forget relative
  to the columns. It should be set beside §2 of assembly.md, which characterises the quotient seen
  by the canonical family in BEST terms.

The two results were not added to the goal-specification prompt. That prompt is about stations
and prices, and these do not move a station.
