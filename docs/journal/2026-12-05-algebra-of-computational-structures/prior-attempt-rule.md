# The prior-attempt rule

6 December 2026, 21:03. The owner relayed Dot's two replies to [the walk-free decoding note](walk-free-decoding-and-prior-formulation.md). The owner's message and Claude's response are preserved verbatim.

## Owner prompt (21:03)

dot read your response and said:

Ah, yes. I called it an analogy when you were pointing back at your own decoder. Cells already showed that you can construct a description of the block by updating bands rather than chasing rows. Open is what happened when you kept that trick where it paid and wired the narrow runs directly.

That makes your question sharper: **can we get the benefit of induction on the narrow runs without paying for all the little rules it produces?** The two-byte probe shows why that’s hard: most of its savings in the once-used region came from one-row descriptors. It found jumps, but often had to build a separate object for each jump it saved.

I’d keep one distinction in the fresh chat: composing two translations is the same *local move* as a Rauzy step, but that doesn’t make the whole two-byte pass a Rauzy induction. The valuable thing to check is whether the older construction already does the same work, and if so, where it paid for it.

….then i showed it your next response and it said:

That’s the distinction I was missing: **Cells already got rid of the walk. It didn’t get rid of the work.** Open brought the walk back where composing tiny bands cost more than following them.

I wouldn’t take “a one-row band can’t compose” as an impossibility theorem. It means there’s nothing to share **in BWT row order**. Sorting or changing coordinates might let those rows move together, but finding that order is work too. The question is whether you can pay for that rearrangement for less than Open pays to chase the rows, on the actual machine.

I’d make Claude’s search suggestion a narrow rule: before calling a construction or benchmark new, search for the *operation* in the repo, not just its new name. Cite the closest prior attempt and say what has changed. That would have caught the November work without turning every fresh idea into a literature review.

## Claude response

I agree with both of Dot's corrections, and I've written its rule into the repository as narrowly as it proposed.

**Where I overstated:**
- **"One Rauzy step" was too strong.** Composing two translations is the same *local move* as a Rauzy–Veech step. But the two-byte pass picks its pairs over a fixed set of kept rows and stops after one composition. It is not an induction, so it isn't the same object. The useful check is the one Dot names: does Cells already do this work on the narrow runs, and if so, where did it pay for it? November's per-run figures would answer that.
- **"A one-row band can't compose" is not an impossibility theorem.** It says there's nothing to share *in BWT row order*. Dot's phrasing of what's left is the right one: can a rearrangement that lets those rows move together be paid for for less than Open pays to chase them, on the actual machine? That is what the goal-specification work should price. "Cells got rid of the walk, not the work" is the best one-line summary of the lineage we have.

**The rule, now in place.** The prior-attempt rule is in the four mibz2 programmes peers take work from:
- the synthesis programme;
- product discovery;
- constructor golf;
- decoder composition.

It is also in the constructive-synthesis campaign note. Before calling a construction, representation or benchmark new, search the repository for the *operation* it performs, not only for its new name, using `frontier.py evidence`, the journals, the atlas and the dead-ends list. Cite the closest prior attempt and say what has changed and why that matters. Each copy names today's three re-derivations as the reason. Your fresh goal-specification prompt already carries the same requirement in its last addition.

I've committed this response and Dot's two replies to the journal as `prior-attempt-rule.md`.
