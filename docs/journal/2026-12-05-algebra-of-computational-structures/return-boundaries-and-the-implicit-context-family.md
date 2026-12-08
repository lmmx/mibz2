# Return boundaries and the implicit context family

Continuation of [collective derivation and access to the implicit context family](collective-derivation-and-implicit-family-discussion.md). The complete response below is preserved verbatim, including its original Library link. The original verification script is also preserved in the repository as [return_boundary_checks.py](return_boundary_checks.py), committed at [e5c6bda](https://github.com/lmmx/mibz2/commit/e5c6bda397667f6666be936f4d919ea17c5e05e5). Its blob matches the recovered original (65e8fabf306aa13657d1b5a361485dfc23cb0e7a; SHA-256 baf9a0d9edccf4547ab0861c883621e15c3d80da7251401630b2205a6424b2ff). The reported check counts are those of the original response; a fresh execution during archiving could not be completed because of a container transport error.

---

The cyclic texts `aacabab` and `aacacab` have the same rotations in the same order of starting positions, `(0, 5, 3, 1, 6, 4, 2)`. Take the context `a`. Its four rows have the same destinations, the same return lengths, and even the same ordered dictionary, `a`, `ab`, `ac`.

| Text | Forward return words in row order | Canonical child BWT |
|---|---|---|
| `aacabab` | `a`, `ab`, `ab`, `ac` | `1120` |
| `aacacab` | `a`, `ab`, `ac`, `ac` | `1220` |

Look at the middle two rows. In the first text their common prefix is `aba`. You can see the second `a` inside it, so you can already read their common return word `ab`. In the second text their common prefix ends at `a`. The rows diverge before they certify a second visit.

**A pair of rows shares a return word exactly when its common prefix contains the return.** Applied to one pair, this decides equality. Applied to every context containing that pair, it gives one link in a tree. Those links encode the ordered alphabets of the entire family.

## The theorem

Let \(T\) be a primitive cyclic text over an ordered alphabet. Take the compact trie of its rotations, with leaves in lexicographic order. Index the family by its distinct **nonempty context sections**. Contexts selecting the same row interval give one section. A query by byte string also needs a way to locate that interval.

For each nonempty branching context \(P\), let \(H(P)\) be the longest prefix of \(P\) that occurs again **wholly inside \(P\)** at a positive offset. Overlaps count. Use the root when this prefix is empty.

**On the ordered context tree, the following data determine one another:**

1. The canonical BWT column of every nonempty context section, with each child alphabet numbered from zero in complete-return-word order.
2. The links \(P\mapsto H(P)\), together with the cyclic order of the rows **within each first-letter section**.

In particular, the family can forget how occurrences of different first letters interleave around the original cycle. The links alone determine every child’s sorted first column, including the multiplicity of each letter.

### Proof

Take adjacent rows \(i,i+1\) and let \(P\) be their longest common prefix. A nonempty context \(w\) contains both rows exactly when \(w\) is a prefix of \(P\).

Suppose the two rows have the same forward return word \(r\) to \(w\). Both rotations begin with \(rw\). The copy of \(w\) at offset \(|r|\) therefore lies wholly inside \(P\). Conversely, suppose \(P\) contains a second occurrence of \(w\). Take its first positive start. Both rotations agree through the end of that occurrence, so both make their first return at the same offset and spell the same word on the way. This also covers \(|r|<|w|\).

The prefixes of \(P\) that occur again inside it form an initial segment of its prefixes. Hence

\[
\text{rows }i,i+1\text{ have equal outgoing letters at }w
\quad\Longleftrightarrow\quad
w\text{ is a prefix of }H(P).
\]

Moreover, \(H(P)\) is an actual vertex of the compact tree. To see this, take the proper suffixes of \(P\). Each is right-special because it inherits the two different letters that can follow \(P\). Each is therefore a branching vertex or the root. The longest prefix that \(P\) shares with any of these suffixes is precisely \(H(P)\). It is their deepest lowest common ancestor with \(P\), and hence an explicit vertex.

Now let \(W\) be the vertex for a section with interval \([\ell,r)\). For a gap \(g\) between consecutive rows in this interval, write \(P_g\) for their common-prefix vertex. The gap separates two outgoing letters exactly when

\[
W\in\bigl(H(P_g),P_g\bigr],
\]

where the right side is a downward path, excluding its top vertex. Complete return words are prefix-free, so their classes occur in canonical order along the rows. The zero-based outgoing code at row \(j\) is consequently

\[
F_W(j)=
\#\{g:\ell\le g<j,\ W\in(H(P_g),P_g]\}.
\]

Let \(\rho_W(j)\) be the **previous** visit to \(W\) in forward text order. The excursion arriving at \(j\) starts there. The committed derived-BWT lemma then gives the individual entry

\[
\boxed{L_W(j)=F_W\bigl(\rho_W(j)\bigr).}
\]

A singleton interval gives code zero by the same formula. [Derived-BWT lemma, §1.1](https://github.com/lmmx/mibz2/blob/19a2007059edc6b40785ebaea87ba7b127c46aee/docs/journal/2026-12-05-algebra-of-computational-structures/context-sections-derived-bwt-experiment.md)

Every \(W\) lies inside a first-letter section \(C\). To obtain \(\rho_W\), take the cyclic order on \(C\) and retain the rows of \(W\). This proves sufficiency. One child entry requires a predecessor within an interval and a count of separating gaps. No intermediate child column enters the formula.

For the converse, the LF permutation of the canonical column at \(C\) recovers its backward cyclic order by stable ranking. This recovers each of the cycles in item 2. To recover \(H(P)\), choose a gap whose common-prefix vertex is \(P\). Sort the child column at each nonempty ancestor section containing that gap. The deepest section at which its two rows have equal sorted codes is exactly \(H(P)\), with the root as default. Indeed, even the **ordered multiplicities** of those columns suffice for this last step. ∎

## A computation on the whole family

The links can be constructed after erasing the bytes and the text positions. Keep the ordered compact tree and its internal suffix links. The proper suffixes of \(P\) are exactly its strict ancestors in the suffix-link tree. During a depth-first traversal of that tree, maintain the active ancestors in an ordered set keyed by **prefix-tree preorder**. To find \(H(P)\), only the predecessor and successor of \(P\) in that set need examination. Every prefix subtree occupies one preorder interval, so if any active vertex shares a given ancestor with \(P\), one of those two neighbours does too. Take the deeper of their two lowest common ancestors with \(P\).

Given the trees, this costs \(O(n\log n)\) time and \(O(n)\) space for a text of length \(n\). Once the links are known, **all derived vocabulary sizes take one further tree traversal**.

A branching vertex \(P\) owns exactly \(\deg(P)-1\) adjacent gaps, one between each consecutive pair of child subtrees. All those gaps contribute a letter boundary to exactly the sections on \((H(P),P]\). Add \(\deg(P)-1\) at \(P\) and subtract it at \(H(P)\). After a bottom-up sum, the value at each nonempty section \(W\), plus one, is its vocabulary size. For \(T=a^{n-1}b\), the sections for \(a,a^2,\ldots,a^{n-1}\) alone contain quadratically many row entries in total. The traversal still takes linear time from the links.

For one context, counting the branches of its return-word trie is the classical formula of Balková, Pelantová and Steiner. The step here is to fix the **branch** and identify every context to which it contributes. They lie on one ancestor path. The positions of those branches also recover the individual canonical codes. ([irif.fr](https://www.irif.fr/~steiner/BPS.pdf?utm_source=chatgpt.com#page=3))

I checked the formulas against direct spelling of the excursions and independent rotation sorting of each derived word. All 70,256 columns in the exhaustive suites agreed, as did all 24,629 columns on 200 seeded larger texts. The checker also recovers the links from the columns and checks the vocabulary count at each branching context. [](https://chatgpt.com/library?file_id=libfile_fde3_f-67986b6dd8ac8191bac0c70eb55e765e_c3638e8e5fa08191b361de98fe4e4207&account_id=personal)

## What the family forgets

Take `aabbcc` and `aaccbb`. The first-letter sections in both texts are the same three pairs of ranks. Every smaller nonempty section is a singleton. Each pair has two distinct return words and swaps its two rows, so its canonical column is `10`. Every singleton has column `0`. **The entire families agree**, interval by interval, on every destination and every canonical BWT entry.

Ask for the longer word emitted at `a`. One family must emit `abbcc`. The other must emit `accbb`. Even the original alphabet names and frequencies agree.

There is an exact converse to that loss. Give any one nonempty section its cyclic routing and the exact spelling of the return at each row. Follow it for one lap and concatenate. The excursions partition the original cycle, so this recovers \(T\) up to rotation. Equivalently, the canonical column and its spelling dictionary at **one** section suffice to recover the bytes for **every** section.

That is the distinction at the level of the whole family. Destinations retain the cyclic orders inside the first-letter sections. Canonical columns additionally retain, at every branch, how far its prefix repeats inside itself. Exact emission at even one section retains the entire necklace.
