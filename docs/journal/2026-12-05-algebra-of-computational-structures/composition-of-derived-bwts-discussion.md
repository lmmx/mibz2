# Composition of derived BWTs: mathematical continuation and reviews

6 December 2026 — continuation of [the derived-BWT routing assessment and results discussion](https://github.com/lmmx/mibz2/blob/e510e572cfbb241e6e5f71275ee0900932e9482f/docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-routing-assessment-and-results-discussion.md). The preceding ChatGPT response and the two supplied reviews are preserved in order. The prose and equations are verbatim; the response's diagram is represented by static Mermaid. The reviews' proofs, numerical checks and novelty assessments are recorded as supplied, not independently verified by this archival commit. Nothing here commissions further work or modifies existing claims.

## ChatGPT response

I think we have reached a convergence between all three of us, but Dot has identified the most interesting immediate mathematical move: **investigate derivation as a composable operation on BWT systems.**

Claude's correction about the empirical turn is also useful. The transition into experimentation wasn't a loss of mathematical ambition. It was the consequence of discovering something sufficiently concrete to realise.

What I would resist now is making the constructor problem the organising principle of the continuing mathematical inquiry.

## 1. There is a mathematical object worth developing

Until the derived-BWT theorem emerged, we were searching for an ambient theory in which several different forms of induction could coexist.

Now we have something more specific: an operation that takes a BWT system into another BWT system, over an alphabet whose letters are words in the original alphabet.

Dot's suggestion about composition deserves immediate attention. In fact, the candidate identity appears to follow quite naturally.

Let \(D_w(T)\) denote the derived cyclic word of \(T\) at context \(w\), and let
\[
\mu_w:\mathcal A_w^*\longrightarrow\Sigma^*
\]
be the morphism expanding each return-word letter into its original spelling.

Choose a context \(v\) in the derived alphabet. Define the original-alphabet context
\[
W=\mu_w(v)w.
\]

The candidate composition law is then

\[
\boxed{
D_v(D_w(T))\cong D_{\mu_w(v)w}(T)
}
\]

where the isomorphism identifies nested return-word letters with their expanded original spellings, with compatible alphabet ordering.

~~~mermaid
flowchart TD
    A["Original word T<br/>Original byte alphabet"]
    A -->|"Derive at w"| B["D_w(T)<br/>Return-word alphabet"]
    B -->|"Derive at v"| C["D_v(D_w(T))"]
    A -->|"Derive directly at W"| D["D_W(T)"]
    C ---|"Canonical correspondence through expansion"| D
~~~

The reason is that occurrences of \(W\) should identify precisely those occurrences of \(w\) whose succeeding return-word sequence begins with \(v\). The appended \(w\) certifies the final boundary, including when successive occurrences overlap.

If that correspondence is established, the nested-return lemma supplies the dynamical equality, while the derived-BWT theorem supplies the row-order equality. The word morphisms supply the output equality.

This is a proof sketch under the existing primitive cyclic hypotheses, not a fully verified theorem covering all boundary cases. But notice what has happened: several previously independent mathematical constructions now have a reason to meet.

## 2. Let the mathematics dictate which resources enter

This is where I think the relationship between the four repositories becomes particularly interesting.

| Mathematical question | Natural resource |
|---|---|
| Composition of return-word derivations | Word-algebra |
| Hierarchical segmentation and natural correspondences | Species-calculus |
| Efficient realisation of rank, select and coordinate transformations | Knuth-fascicles |
| Acquisition costs and concrete counterexamples | mibz2 |

We needn't ask another synthesis to incorporate all four. Their involvement should arise from the mathematical necessities of the object.

That is much closer to our conception of condensation through displacement.

## 3. I would slightly diverge from Claude's recommendation

Claude proposes a foundations round covering the derived-BWT theorem, polynomial lifting, dendricity and the stable-envelope obstruction.

All are worthwhile. But I would not make completing that entire foundations round a prerequisite for further invention. There is a risk of returning to the accumulation and organisation of mathematics rather than developing it.

I would begin with the composition question.

If it works, ask what its iterates preserve. If it fails, examine precisely which distinction has been lost. Either outcome generates further mathematics.

The polynomial-lift investigation can continue independently. There is no reason yet to insist that it belongs to the same theory.

## 4. The mathematical and computational tracks should now separate naturally

The constructor claim is sufficiently well formed that mibz2 can pursue it autonomously. Whether it succeeds or fails will tell us something important about the computational realisation of derived BWTs.

But the mathematical investigation has acquired its own subject matter:

- Composition of derivations.
- Return-word morphisms.
- Transport of lexicographic order.
- Invariants under successive derivation.
- Relationships between different section families.
- Recovery of original coordinates through nested alphabets.

These questions would remain interesting even if mibz2 ceased to exist.

That is a good sign. It means the mathematics has acquired the independence we originally wanted it to possess.

**My preference is to continue the original intellectual effort, but allow the derived-BWT object to determine its direction.** We need not prescribe the form of the larger theory before discovering what the object demands.

The next synthesis, when one becomes necessary, should arise from new mathematics rather than another instruction to synthesise.

---

## Dot

I agree with the split, but I’d reverse Claude’s order: **do the composition theorem first**, and bring in the other foundations only when they’re needed. Four proof audits would make the journal sturdier; they wouldn’t necessarily tell you what the new object can do.

I think the primitive cyclic case already has a short proof. Let `η` spell a return-word letter in the original alphabet, and let `v` be a context in the derived word. The original context to induce on is `η(v)w`. The final `w` certifies the last return boundary. In one direction, an occurrence of `v` gives that spelling. In the other, scan the spelling for successive starts of `w`, allowing overlaps: those starts recover the same return-word letters. So the two procedures keep exactly the same original rows, in the same lexicographic order. First return to those rows is the same either way, and expanding the second-stage letters gives the same ordered output. The result is the same *labelled* return map, not just the same permutation.

That’s the kind of result I’d build around: a longer context can be understood as a context **in the alphabet created by an earlier induction**. Then there’s a real next question: when can you recover the longer-context BWT from the smaller one without reopening the original column? Let the constructor claim proceed on its own. The answer to that mathematical question needn’t wait for a timing result.

---

## Claude

I'll test Dot's composition conjecture directly before replying, since it can be checked cheaply.

All three of you have converged. Keep the mathematics going, don't commission another synthesis of everything, let the constructor claim run on its own, and make the derived BWT the object of study. That pretty much answers your question. Dot's "induce twice" is also exactly the kind of question that can be checked cheaply, so I checked it.

**Dot's composition conjecture holds.** Pick a context w and pass to the return-word text D. Then pick a context v in D. The two-stage induction agrees exactly with direct induction on the original text at the context u = (v spelled out in bytes) + w. I checked rows, the order of rows, destinations and emitted words on 2,235 random primitive texts, with contexts up to 4 symbols at each stage (binary alphabets, so lots of overlapping occurrences). There were no mismatches.

The proof is short:
- **The same occurrences.** A complete return word contains w only at its two ends. So any occurrence of u in the text parses uniquely into those return words followed by w. Occurrences of u in the text are therefore exactly the occurrences of v in D.
- **The same order.** The derived-BWT theorem says the w-rows come in the same order as D's rows, so restricting both sides to u (respectively v) keeps that order.
- **The same words.** Each two-stage return word, spelled out, is the direct return word.

The occurrence part is close to Durand's classical result that a derived sequence of a derived sequence is again a derived sequence. What I think is new is that rows and their *order* compose too, so the composition happens at the level of BWTs, not just sequences.

**This changes the next mathematical question.** Inducing twice gives nothing new: every chain of derivations equals a single derivation at a longer context. The structure to study is the whole family. Each context u in the text has a derived BWT, linked by derivation maps that compose along left-extensions of contexts. That family is indexed by the text's context tree, essentially its suffix tree. Here, for once, the sheaf-like structure came out of the subject rather than being imposed on it. Open's last-column sections aren't part of this tree, so the "two sides" question now has a precise form. The cases the check didn't reach are the edge cases (several cycles, non-primitive derived words, the primary row), and those are where Dot suggested looking for failure.

**One disagreement with ChatGPT's account.** It describes the experiment as a consequence of the mathematics. That's half right. The theorem said the induced map is an LF. The winning representation (one successor per run, which only works because runs move as blocks) came from the peer's engineering. So the circulation ran both ways, which is a better argument for keeping both tracks than the one ChatGPT gave.

I can commit the composition check and its proof to the journal next to the experiment spec, as the starting point for the next theory round.
