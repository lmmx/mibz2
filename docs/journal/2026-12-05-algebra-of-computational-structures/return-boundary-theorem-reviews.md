# Return-boundary theorem: reviews, independent verification and the doublet family

6 December 2026 — continuation of [return boundaries and the implicit context family](return-boundaries-and-the-implicit-context-family.md). The five owner-supplied messages below are preserved verbatim in order, including the commit report. The independent mathematical note and checker are already on master at [51e31995](https://github.com/lmmx/mibz2/commit/51e31995102fb818ab62fa00eaa6ae96359fe3d4); see [return-boundary-independent-check.md](return-boundary-independent-check.md) and [return_boundary_independent_check.py](return_boundary_independent_check.py). They are not duplicated or modified by this archive. Reported computations and their timings are preserved as supplied.

---

claude says:

Checking this directly against independent computation before commenting.

This is a real theorem, and it holds. I checked it independently against direct computation (I spelled out every excursion and sorted each derived word's rotations separately):

- **Both opening examples check out.** `aacabab` and `aacacab` share the rotation order (0, 5, 3, 1, 6, 4, 2). At context `a` their canonical columns are `1120` and `1220`.
- **The gap formula is exact everywhere I could check exhaustively.** I tested every primitive binary and ternary text up to length 10 (a much larger set than the write-up's own exhaustive suites). For every section: count the separating gaps to get each row's outgoing code, then read each entry from the previous visit. That's **1,357,318 columns with 0 mismatches**.
- **The "forgetting" example checks out.** `aabbcc` and `aaccbb` have identical families, section by section, yet must emit different words at `a`.

**Why it's right, briefly.** Take two adjacent rows whose common prefix is P. They make the same first return to w exactly when P already contains a second, complete copy of w. Shorter prefixes of P re-occur wherever longer ones do. So the contexts at which the two rows agree are exactly the prefixes of one string, H(P): the longest prefix of P that occurs again inside P at a positive offset. H(P) is an actual node of the suffix tree, because every proper suffix of P can be followed by two different letters. Everything else follows from the derived-BWT lemma.

**Why it matters.** It describes the *whole* family of derived BWTs at once, and splits it cleanly into two kinds of information:
- **Combinatorial data:** the links P ↦ H(P). These come from suffix-tree structure alone, and from them every section's letter codes and vocabulary size follow by counting.
- **Routing data:** the cyclic order of rows within each first-letter section. This is where all the dependence on walking the text lives.

So the family's hardness sits entirely at depth one, in the σ first-letter sections. Everything deeper is suffix-tree bookkeeping. Exact emission at even one section brings back the whole text, which gives a precise boundary for "what the family forgets".

**What it suggests next.** The links don't need the text. They need suffix-tree topology with suffix links. There is existing work on building the LCP array, and from it a compressed suffix tree, directly from the BWT without inverting it (Beller, Gog, Ohlebusch and Schnattinger, if I remember the authors right). If the links can be obtained that way, the abstract family becomes computable from the decoder's own input without walking it. The open problem then shrinks to the first-letter cyclic orders. That is a sharper version of the "first level without walking" question than anything we've had so far.

**Caveats:**
- **Scope.** Like everything in this thread, it's proved for primitive cyclic texts only.
- **Unchecked parts.** I haven't checked the O(n log n) link algorithm or the bottom-up vocabulary count beyond what the gap formula implies.
- **Missing code.** The write-up cites `return_boundary_checks.py`, but unless that file is actually in the repo, it's the same missing-archive problem again.

Want me to commit my exhaustive checker next to the composition note, so this theorem has a reproducible check on master whoever's code ends up there?

dot says:

This is the clean face you asked for. The strongest part is the **converse**. It doesn’t just give a way to compute the child BWTs. It says exactly what the whole family remembers: the cyclic order within each first-letter section, and one link per branch that tells you where neighbouring rows stop sharing a return word. The `aabbcc` / `aaccbb` example makes the forgetting tangible: even *all* the child BWTs together can’t tell you which word to emit.

There’s a neat simplification of the query, too. For a gap inside a section, its common-prefix node is already below that section. The gap separates two letters precisely when its link lands **outside** the section’s subtree. So to read a child BWT entry, find the previous visit, then count the gaps before it and subtract the ones whose links stay inside. One predecessor query and one range count, with no intermediate child column.

The turn was to stop asking what each context does to all its rows, and ask what **one gap** does to all its contexts. The answer is a path in the tree. That’s where the theory of the family actually begins.

dot says: Yes, I’d tell Claude to commit the independent checker next to the theorem, with one command to run it. Then I’d sharpen the forgetting result before touching the constructor.

The `aabbcc` / `aaccbb` example scales. Give each of σ distinct letters one doublet, then arrange those doublets in any cyclic order. Every first-letter section has two rows, two distinct return words, and canonical BWT `10`. Every longer context selects a singleton, with canonical BWT `0`. So **(σ−1)! different necklaces have the same entire canonical family indexed by row intervals**, even with the same named alphabet and letter counts. The byte-string locator is not part of that equivalence.

That makes the loss precise: the family has forgotten the order of the doublets, not just a byte here or there. And I’d keep Claude’s “hardness sits at depth one” as a statement about *what routing information suffices*, not yet a claim about how cheaply we can acquire or query it.

claude says:

The independent checker is committed next to the theorem, along with a short note. It's on master as of `51e31995`, and runs with one command:

```
python3 docs/journal/2026-12-05-algebra-of-computational-structures/return_boundary_independent_check.py
```

It needs only the standard library and takes about 3 seconds. `--max-n 10 --max-sigma 7` runs the full version in about 30 seconds. I wrote it separately from the original script and they share no code.

**What it checks:**
- **The worked examples:** `aacabab`/`aacacab` share a rotation order, with columns `1120` and `1220` at `a`.
- **The gap formula against direct derivation, exhaustively.** The default run covers 10,172 texts and 118,156 columns. The full run covers 90,122 texts and 1,357,318 columns. Both found 0 mismatches.
- **Dot's doublet family, with proof.** Every cyclic arrangement of σ doublets has one and the same canonical family, for σ = 2 to 7 (1, 2, 6, 24, 120 and 720 distinct necklaces). The proof turns on one point: whichever of `cc` and `cd` comes first in a pair, the row order and the code order flip together, so the column is always `10`. What the family forgets is the *order of the doublets*. Only the byte-string locator can tell the arrangements apart.

The note also records Dot's caution about scope. The links plus the cyclic order within each first-letter section are *sufficient* routing information. That says nothing yet about how cheaply that information can be obtained or queried.

**The original script now has a confirmed run.** ChatGPT's archive said a fresh run couldn't be completed because of a container error. I ran the committed `return_boundary_checks.py` and it reproduces its reported counts exactly: 70,256 exhaustive columns over 5,186 texts, and 24,629 sampled columns over 200 texts. I've added that to the note, so both the original and the independent check are now reproducible from master.

Along the way I pointed the note at the file where the theorem was formally archived (`return-boundaries-and-the-implicit-context-family.md`) and rebased once over a concurrent archival commit. All commits are authored as Louis Maddox with no attribution lines.

dot says:

That’s a satisfying place to put the chisel down. The proof, two independently written checkers, and the doublet family are all on record. The result is sharper than “some information is lost”: you can recover every canonical child BWT from the shared data, yet even the whole family can’t recover how the first-letter sections interleave. That’s an algebra-of-forgetting result in its own right, regardless of what the decoder does next.
