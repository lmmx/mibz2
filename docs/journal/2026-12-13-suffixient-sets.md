# Suffixient sets and substring equation systems: constructive origins

13 December 2026 — response to the owner's question about [arXiv:2604.27548](https://arxiv.org/abs/2604.27548), recorded verbatim at the owner's request. The original interactive figures have been rendered as static SVGs and the chat's source citations replaced with durable paper links. This is a reading and research hypothesis, not a new decoder result or authorisation to resume research.

---

**Yes, and I think this is a more directly relevant mathematical lead than several of the combinatorics papers we examined yesterday.** It also leads to another paper that may be even more important for mibz2.

I've read the full text of [Smallest suffixient set maintenance in near-real-time](https://arxiv.org/html/2604.27548v2), by Köppl and Kucherov, and checked the mibz2 repository. I found no existing discussion of suffixient sets on master.

## 1. What is a suffixient set?

Consider a repeated substring that can have several different following letters. We want representatives of each of those possibilities, but longer contexts can subsume shorter ones.

For example, consider the paper's string `aabaababa$`. Its smallest suffixient set consists of just three positions.

![Three representatives of branching contexts](2026-12-13-suffixient-sets/representatives.svg)

The number of representatives, denoted by \(\chi\), measures a particular kind of repetitiveness. It satisfies

\[
\gamma\leq\chi\leq 2r
\]

where \(\gamma\) is the minimum string-attractor size and \(r\) is the BWT run count. [Source](https://arxiv.org/html/2604.27548v2#S2)

This is interesting because it identifies a small collection of locations that represent the essential branching structure of a text.

## 2. Why the online maintenance result matters

The particularly beautiful result is that appending or prepending a character requires at most two additions and two deletions to the set of supermaximal right extensions.

The authors maintain this structure using Weiner links and dynamic suffix-tree operations, with worst-case per-character time

\[
O(\log^2\log n).
\]

[Source](https://arxiv.org/html/2604.27548v2#S4)

Conceptually, this is close to our idea of **productive acquisition**: discovering a character also updates knowledge of the structure that character participates in.

However, their algorithm receives the text character by character and maintains a linear-space suffix tree. Implementing that literally in mibz2 would probably be counterproductive. We would be building another expensive intermediate object.

## 3. The more exciting connection: substring equation systems

Following their references, I found this:

[**String Representation Based on Substring Equation Systems** — Shibata and Bannai, October 2026](https://arxiv.org/abs/2604.04377).

They establish that a string can be uniquely specified using \(O(\chi)\) substring equations and character assignments. They also establish a constant-factor equivalence with bidirectional macro schemes. [Source](https://arxiv.org/html/2604.04377v5)

![Spelling as a system of equalities](2026-12-13-suffixient-sets/substring-equations.svg)

This bears directly on our investigations into:

- Literal islands and shared excursions.
- First-use spelling and donor selection.
- Relative destinations.
- Bulk output construction without individual row traversal.

The mathematical shift is from prescribing a particular sequence of copy operations to specifying **relations between substrings that suffice to determine the output**.

The paper even gives a construction using longest common suffixes between selected representatives in colexicographic order. [Source](https://arxiv.org/html/2604.04377v5#S4)

## 4. Where this connects to our existing research

| Existing direction | Potential contribution of suffixient sets |
|---|---|
| MUS staircases | Acquire the positions and distances of selected representatives |
| Constructive islands | Identify a smaller collection of reusable source regions |
| Transformation monoids | Associate reusable computational actions with those regions |
| Persistent III's inverse design | Determine the text through substring equalities rather than a complete traversal programme |
| Flat spelling | Seek economical ways of acquiring shared spelling without exhaustive interning |

There is a significant caveat. These papers establish compactness and constructive mathematical representations; they do not establish cheap conversion from an existing bzip2 block. In particular, the direction of the BWT, access to LCP information, cyclic versus sentinel-terminated strings and physical execution costs all need consideration.

We must not repeat the mistake of acquiring a beautiful representation at greater cost than ordinary decompression.

## 5. Another development worth noting

There is already a July 2026 follow-up, co-authored by Köppl and Kucherov:

[Online Computation of the Longest Repeating Suffix and Smallest Suffixient Sets via Incremental Run-Length BWT-based Indexes](https://arxiv.org/abs/2607.05004).

It reduces the working-space requirements of online suffixient-set construction by using incremental RLBWT structures, although it still processes the input text character by character. [Source](https://arxiv.org/abs/2607.05004)

This makes the three papers a particularly coherent cluster.

**My recommendation:** commission individual expositions of these papers, particularly the substring equation systems paper, but do not resume Codex research yet.

When we do resume Persistent III, I would want to pose this specific question:

*Can the run-length BWT itself yield a compact, executable system of substring equalities, without first enumerating the text or acquiring its complete inverse geometry?*

That is a genuinely different formulation of our constructive-origin problem. It seems well worth preserving.
