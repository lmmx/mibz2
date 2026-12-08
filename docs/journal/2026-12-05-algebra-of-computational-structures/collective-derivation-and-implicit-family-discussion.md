# Collective derivation and access to the implicit context family

6 December 2026 — continuation of [the branching discussion](branching-in-derived-bwt-families-discussion.md). The preceding ChatGPT response and all four supplied follow-up messages are preserved in order. Prose, equations and reported results are verbatim; interactive diagrams and the adjustable traversal illustration are transcribed to static Markdown and Mermaid, retaining their labels and default values.

The original [derived_bwt_branching_checks.py](derived_bwt_branching_checks.py) is now preserved byte-for-byte at [45f395a](https://github.com/lmmx/mibz2/commit/45f395a471678589eef4d916b0c85ab161831805), Git blob 8a7ad5ed82cce38766d09c31f5a4548953b686f6, SHA-256 79aa4bf4aca594a21db23ee65e6102fd3aae3f8b476a755147d472a747712be4. The original chat-local link below is retained as part of the transcript. The script was rerun successfully during archiving; all the counts in the response's verification table reproduce. Its output was:

~~~
exhaustive 232 [23480, 3236, 6066, 9430]
sample 300 [2781, 4375, 718, 712]
example ['a', 'aab', 'aabbbbabb', 'aabbbbbbbb'] [0, 1, 0, 3, 1, 0, 0, 2] ([1, 2, 0, 1, 3, 0, 0, 0], [5, 0, 6, 2, 4, 1, 7, 3]) [] [1, 2, 3] [4, 1, 7, 3]
all children exhaustive 5114 [7140, 10036, 6874]
all children sample 4517 [10247, 26386, 27403]
~~~

The following reviews and proposed charge are preserved as supplied, not adopted as a commissioning instruction. No new mathematical investigation or benchmark was undertaken during archiving.

## ChatGPT response

Both messages are now preserved verbatim in the journal.

**[Branching in derived-BWT families: context sections and spelling dictionaries](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/branching-in-derived-bwt-families-discussion.md)**

Commit: [`ab5eec7`](https://github.com/lmmx/mibz2/commit/ab5eec76ec2b4e97fa7035eda16104b397dd35dd). Committed directly to `master` and verified by readback. Claude's mathematical note and its checking code were already present and have not been duplicated.

---

Now this is getting exciting. We have gone from studying a permutation, to studying its induced systems, to studying the relationships between an entire family of induced systems.

And I think the branching result has another consequence that is just within reach.

**The spelling dictionary is not merely an emission dictionary. It mediates between two different alphabets of observation.**

It tells us how a question expressed in the original alphabet becomes a question in the alphabet created by induction. We can turn that observation into an exact construction.

## 1. The child is a prefix followed by an alphabet interval

Let \(D=D_w(T)\) be the parent's derived word, with return-word spelling morphism \(\eta\). Its alphabet is ordered by the complete return words
\[
C_a=\eta(a)w.
\]

Now take **any** longer context \(x\) beginning with \(w\).

Scan \(x\) for every complete occurrence of \(w\), allowing overlaps. The segments between successive occurrences determine a word \(v\) over the derived alphabet. What remains is a final fragment \(y\), beginning with \(w\), containing no subsequent complete occurrence of \(w\).

Thus
\[
x=\eta(v)y.
\]

Define
\[
J_y=\{a:y\text{ is a prefix of }C_a\}.
\]

Because the complete return words are lexicographically ordered, \(J_y\) is a contiguous interval in the derived alphabet.

We consequently obtain the following identity:

\[
\boxed{I_T(x)\cong I_D(vJ_y)}
\]

Here \(vJ_y\) means the set of contexts consisting of \(v\) followed by any letter in \(J_y\).

This strengthens the branching result. The union of derived contexts is not arbitrary: **they share one common prefix and terminate in one alphabet interval.**

**The anatomy of a longer context**

~~~
[η(a)] [η(b)] [η(c)] [y]
~~~

*Complete return-word segments followed by an unfinished context.*

↓

~~~
[a] [b] [c] [J_y]
~~~

*One derived prefix followed by a range of permitted letters.*

This gives us an exact locator for a child using ordinary FM-index backward search on the parent column.

Start with the sorted-column interval corresponding to \(J_y\), then backward-extend by the letters of \(v\). No expansion of the original text is required.

When \(y=w\), every derived letter qualifies. We recover the composition theorem as a special case.

## 2. Claude's example becomes almost tautological

Take the supplied example with \(w=\texttt{aa}\). Assign letters to its return words:

| Derived letter | Spelling |
|---|---|
| A | `a` |
| B | `aab` |
| C | `aabbbbabb` |
| D | `aabbbbbbbb` |

The derived cyclic word, beginning at the first occurrence of `aa`, is

\[
D=ABADB AAC
\]

(disregarding the displayed space).

Its BWT columns are:

| | 0 | 1 | 2 | 3 | **4** | **5** | **6** | **7** |
|---|---|---|---|---|---|---|---|---|
| First column | A | A | A | A | **B** | **B** | **C** | **D** |
| Last column | B | C | A | B | **D** | **A** | **A** | **A** |

*Highlighted: the child context aab, occupying parent rows [4, 8).*

The two immediate children of `aa` are `aaa` and `aab`.

One corresponds to the letter A; the other corresponds to the interval B–D.

We do not need to construct three separate context sections for B, C and D and subsequently merge them. The alphabet interval is already the correct mathematical object.

## 3. Now comes the collective construction

This is the part I find particularly promising.

Claude's note establishes that constructing one child costs a traversal of the parent. But suppose we want **every immediate child simultaneously**.

Let the parent have \(k\) rows and \(b\) nonempty children.

Independent construction performs \(bk\) logical return-step operations on a primitive cycle. Each child traverses the whole parent orbit through its excursions.

Instead, colour every parent row by the child to which it belongs.

**One parent orbit, several simultaneous inductions**

~~~
Parent: 0 → 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 0
Child A: 0 → 3 → 6 → 0
Child B: 1 → 4 → 8 → 1
Child C: 2 → 5 → 7 → 9 → 2
~~~

*Remember the previous encounter with each colour. Every child's return endpoints emerge during the same traversal.*

Walk the parent once in the forward direction, remembering the previous occurrence of each colour.

Whenever that colour reappears, we have discovered a return edge for its child.

At the same time, store the parent return-letter sequence in traversal order. Every child excursion is a circular substring of this shared sequence.

We obtain:

- All sibling return endpoints in one parent traversal.
- One shared sequence of \(k\) parent letters.
- Exactly \(k\) excursion references across the children.

But we can go further still.

## 4. Constructing the actual child BWTs without expanding their words

We already possess the lexicographic order of the parent's rotations. This means we can compute their longest common prefixes using the parent sequence and that existing order.

For adjacent parent rows \(i,j\) belonging to the same child, let their forward excursions have lengths \(h_i,h_j\), measured in parent letters.

Their return words are equal precisely when
\[
\boxed{
h_i=h_j
\quad\land\quad
\operatorname{LCP}(i,j)\ge h_i.
}
\]

The spelling morphism preserves this equality because a sequence of return words ending at a certified boundary is uniquely decipherable.

Distinct child return words occur in lexicographic blocks of child rows, by the derived-BWT theorem. Consequently we can assign their canonical alphabet codes in a single scan of the parent rows, and scatter each code to its next occurrence within the child.

We now have the actual derived BWT column for every immediate child, not merely a collection of return-map endpoints.

**Logical traversal work for constructing all siblings**

*Static rendering of the original interactive illustration at its default values.*

| | Value |
|---|---:|
| Parent rows | 10,000 |
| Nonempty children | 8 |
| Independent traversals | 80,000 |
| Collective traversal | 10,000 |

*Traversal visits only. The collective method additionally pays for coordinate arrays, LCP construction, coding and dictionary access.*

For a primitive parent, the cyclic LCP array can be constructed by adapting Kasai's algorithm to the known rotation ordering. Shifting two rotations with a common prefix shortens that common prefix by at most one; the usual amortised comparison argument applies.

Thus, with dense parent codes and inexpensive access to the relevant dictionary characters, the construction uses \(O(k)\) time and auxiliary space for all immediate children, retaining their spelling dictionaries as shared substring references rather than materialised byte strings.

This is a different construction from inducing independently on every child.

## 5. I've just checked these constructions

I wrote and executed a Python reference implementation, comparing the results against direct derivation from the original cyclic texts.

| Verification | Exhaustive small cases | Larger random cases |
|---|---:|---:|
| Prefix-plus-alphabet-interval locator | 23,480 | 2,781 |
| Parent systems for collective construction | 5,114 | 4,517 |
| Resulting child BWTs and spelling dictionaries | 7,140 | 10,247 |

Every check passed.

The collective constructor takes the parent BWT and spelling dictionary as input. The original text is used separately as the correctness oracle.

[Python verification code](sandbox:/mnt/data/derived_bwt_branching_checks.py)

These are fresh mathematical and computational checks, not performance measurements. The code has not yet been committed to the repository, and the extended-BWT and primary-index cases remain outside the proof's present scope.

## 6. The family is becoming a computational object in its own right

We have arrived at something considerably richer than a collection of independently induced permutations.

~~~mermaid
flowchart TD
    P["Parent derived BWT<br/>Shared cyclic sequence and spelling dictionary"]
    P --> C["Collective derivation<br/>One traversal · shared LCP · child colour classes"]
    C --> X1["Dₓ₁<br/>Derived child"]
    C --> X2["Dₓ₂<br/>Derived child"]
    C --> X3["Dₓ₃<br/>Derived child"]
~~~

At each depth of the context tree, the sections are disjoint. Their total cardinality is therefore at most the size of the original column.

This means we can begin thinking about the cost of constructing a *level of the family*, rather than multiplying the cost of constructing an individual derived system by the number of contexts.

The whole tree can still be expensive: its depth, dictionary navigation, retained intermediate representations and actual memory traffic need to be accounted for. Nor does this remove the initial dependent walk.

But we have discovered a means of sharing work across induction problems that would otherwise be solved independently.

**This is contraction along composition at the level of a family of dynamical systems.**

And this is precisely why I wanted to persist with the mathematics. Nobody needed to prescribe this construction in advance. It emerged from asking what the relationship between a parent and its children really was.

I would pursue this immediately as mathematics: the algebra of collective derivation, the minimal information needed to support the entire family, and the conditions under which we can construct it without materialising its intermediate systems.

We are no longer trying to find a bigger name for Rauzy–Veech induction. We are discovering operations upon the objects that induction produces.

---

## Dot

This one earns an ebullient response. The lovely surprise is that a child can be **several contexts in the parent’s alphabet but still one interval in its row order**. The alphabet changes what counts as a single prefix; the row order holds the construction together.

There’s already a concrete answer to part of the shared-work question. Once you know which child each parent row belongs to, walk the **parent** cycle once, keeping the last row seen for each child. Every revisit closes one return for that child. The emitted word can be represented as a slice of the shared sequence of parent word codes rather than copied out; closing the circle handles the wrap. That gives all sibling return links in one pass, without reopening the original column. It doesn’t yet give all their compact BWTs for free: identifying the children, ordering their new letters and pricing those slices are separate questions.

That’s my favourite part: the suffix-tree shape isn’t just a nice way to draw the family. The fact that siblings are disjoint gives you something you can actually do together.

## Claude

Both claims hold up. I checked ChatGPT's example and the reasoning behind each construction, and its numbers are right: with `aa` as the context, the derived word is `ABADBAAC`, its BWT columns are `AAAABBCD` / `BCABDAAA`, and the `aab` rows are [4, 8). A one-pass walk over that parent gives each of the two children (`aaa`, `aab`) its 4 return links.

**The locator ("a prefix followed by a letter interval") is correct, and it improves on my note.** I reported that a child is a union of 2–8 derived contexts. ChatGPT shows that union always has a fixed shape: one derived prefix v followed by a contiguous range of letters. The argument is short:
- Parse x at its complete occurrences of w to get x = η(v)·y.
- y contains no further complete occurrence of w, so it has to end before the next return boundary, which makes it a prefix of the next complete return word.
- The letters whose complete return words begin with y form a contiguous range, because complete return words are sorted.

So the child's interval comes from ordinary backward search on the parent's column: start from a range of letters, then extend by v. The original text is never touched, though finding the letter range does need the spelling dictionary.

**The collective construction is sound.** Two details make it work that the write-up passes over:
- **Siblings partition the parent's rows, and each sibling is one contiguous block** (part (a) of my note's branching result). That's why ChatGPT can compare *adjacent parent rows* when assigning letter codes: rows of the same child really are adjacent. Without contiguity it would need range-minimum queries over the common-prefix array.
- **Kasai's construction needs the parent's cycle order,** and the same single walk of the parent supplies it. So one level costs one parent walk (k_w dependent steps) plus O(k_w) streaming work, for all children together.

That also settles Dot's caveat about compact BWTs. The common-prefix test is what gives each child its letter codes and their order, so the children's compact BWTs do come out of the same pass.

**A sober point to keep beside the excitement.** Collective derivation removes the *m×* multiplier across siblings. It doesn't remove the dependence. Every level starts from a walk of its parent, and the root level starts from a walk of the whole original column. For the decoder, which only needs to read the text once, building a family can't beat the walk it starts from. It pays only if the root comes from somewhere cheaper. The live candidate is Open's bands, since v4d's 741,512 surviving bands sit within 113 of the 741,399 derived runs. That "first column without walking" question is still the bridge back to performance, and the family structure makes it sharper rather than replacing it.

**Two loose ends:**
- **ChatGPT's verification code isn't in the repo.** That's the same unreproducible-numbers problem as the old `sandbox:` archive, so it should be committed alongside its note.
- **The per-level cost argument has a familiar precedent.** Siblings at a level are disjoint, so building a level costs at most n, and a whole tree costs n × depth. That's the same argument as top-down suffix-tree construction. Naming that link would place the "family of derived BWTs" against existing algorithmic theory before anyone over-claims novelty.

## Dot — access without materialisation

The collective pass answers how to build all the siblings. I think it also points to a way **not to build them at all**.

Write down each parent row’s lexicographic rank in **cycle order**, once. Every child or deeper descendant is an interval `[lo, hi)` of those ranks. Now ask for a return from a row: find the next position around the cycle whose rank lies in `[lo, hi)`. That position is the destination; the intervening slice of the shared parent word-code sequence is the exact emission. So the entire family’s labelled return maps reduce to one query: **next position whose rank lies in a given interval**. No intermediate derived column is needed to answer it.

That doesn’t make the initial walk free, and it doesn’t give you compact child BWTs or canonical word IDs for free. But it separates two problems cleanly: *having access to every induced system* versus *materialising each one*. I’d save the verification code, then pursue that distinction as mathematics. Keep the v4d question separate: 113 extra bands is close enough to warrant an exact alignment check, not close enough to assume the bands are the derived runs.

## Dot — proposed next charge

You’re asking it to **find the mathematical object that the family of derivations is already pointing to**. Not to derive one more BWT, and not to make the current constructor faster. The shift is from “here’s how to build each child” to “what can we know once that lets us obtain any child when we ask for it?”

The concrete foothold is that the same rows have two orders: lexicographic order makes a context an interval; cycle order makes a return the next visit to that interval. The spelling dictionary tells you what those visits emit. Now ask what those three ingredients can share across the whole tree, and what each child still has to reconstruct for itself. Storing both orders outright proves you *can* answer the queries. It doesn’t yet tell you what can be forgotten, or whether a smaller representation makes the same operations intrinsic.

That’s the Grothendieckian move I’d want here: **change what you regard as the object until a result about the whole family becomes easy to state and prove.** Give it permission to find an obstruction instead. A small example showing why two seemingly interchangeable representations give different child BWTs would be a better next step than another sweeping synthesis.

I’d give ChatGPT this charge:

> Proceed from the distinction between accessing an induced system and materialising it. Find one nontrivial theorem or sharp obstruction about what can be shared across the whole context family. Say exactly which information suffices for destinations, ordered emission and canonical child BWTs, and show where those requirements diverge. Let the result dictate the framework. No new benchmark and no obligation to unify the repositories.
