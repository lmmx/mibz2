# The Rauzy–Veech lineage, and holding evidence out

6 December 2026, 20:58. The owner relayed ChatGPT's view of [the fresh goal-specification prompt](goal-specification-prompt-fresh.md) and its account of Rauzy–Veech induction. The owner's message and Claude's response, which includes an addition to that prompt, are preserved verbatim.

## Owner prompt (20:58)

chatgpt says:

Ah, I was looking at the earlier version. This is a better use of a fresh Pro chat: it inherits the evidence, not the old chat’s idea of what the answer should be. The two-byte shortcut is now something a good model has to explain, not something the model has to save.

The strongest question is **what if traversal were free?** If the scanner still takes 140 ms, you can’t hit 83.9 ms by touching traversal alone. That doesn’t make the earlier mathematics wasted. It tells you what it would have to change beyond the walk to matter at that scale.

One thing I’d look for in the answer: does it hold a timing receipt back and predict it? If it uses every result to set its prices, explaining the old STOPs is a fit, not yet evidence it can tell you which experiment to run next.

—-
i then asked it
> am i right in my understanding that rauzy veech induction does away with traversal

it said:

Yes in one precise sense: it gets the next return map without following each orbit step by step.

The trick is that Rauzy–Veech doesn’t start with a list of points and ask where each one goes. It starts with a map already described by a few **bands that slide intact**. Compare the two rightmost bands, cut off the shorter length, and update the band lengths and order. Where a point would have taken two steps to get back, you compose the two slides **once for the whole band**. The result is another map of the same kind. [Viana’s notes, §1.2](https://w3.impa.br/~viana/out/ietf.pdf#page=16)

So it replaces **walking the points** with **updating the rules**. It doesn’t make the work of spelling out a whole orbit disappear. That’s the exact analogy for mibz2: can we build jumps for whole bands cheaply, and still emit the exact skipped bytes? Rauzy–Veech shows how the first part can work when the bands are already given. It doesn’t give us the second part for free.

## Claude response

ChatGPT's description of Rauzy–Veech is right. In mibz2, though, it isn't an analogy: it's the history of the decoder you ship.

**The lineage, from the repo:**
- **Cells, 10 November.** LF is an exchange of r intervals, the runs of L. Running Rauzy–Veech induction on it to the end gives a straight-line program for the block: 1.81 r rules, which turns out to be the block's Lyndon grammar. Cells was faster than production at the time (0.82× its time, one thread on a VM).
- **Open, 18 November.** This is the shipped decoder, and it splits the exchange by run width. Wide strips go through right-end Rauzy steps. Narrow runs (16 or shorter) never enter the induction; the stable sort wires them directly.
- **Then the STOPs.** The best induction order cuts Open's steps by 16.7%, worth at most 1.41% of one-worker wall time. Expanding the grammar while emitting was 1.08× slower than flat spelling, which is exactly the "second part" ChatGPT says Rauzy–Veech doesn't give for free.

**Two consequences:**
- **The residual is where induction wasn't run.** The once-used region, where Open spends 63% of its visits, is the narrow-run region the shipped decoder deliberately leaves out of the induction, because it didn't pay there.
- **The two-byte transfer is very likely one Rauzy–Veech step.** The November note describes one step as replacing a digram of run letters at all its occurrences at once, as one interval of rows. That is what assembly.md's two-byte transfer looks like, aimed at the narrow runs. So the assembly investigation rediscovered a November step. It didn't know the lineage, because nothing we gave it pointed there.

That makes ChatGPT's hold-out point sharper. The fresh goal-specification chat must see this lineage, or it will rediscover it a third time. A price list fitted to every receipt also proves nothing until it predicts one it hasn't seen.

If you haven't sent the goal-specification prompt yet, add this to the end of its evidence section. If you have, send it as the next message:

````text
Two additions to the evidence and the method:

- The Rauzy–Veech lineage. LF is an exchange of r intervals, the runs of L, and Rauzy–Veech induction renormalises it without following points. mibz2 did this in November, and the shipped decoder descends from it. Read:
  - docs/site/blog/2026-11-10-rauzy-veech-reconstruction.md and docs/journal/monodromy/2026-11-10-rauzy-veech.md. Cells: the induction run to the end gives a straight-line program of the block with 1.81 r rules, the Lyndon SLP.
  - the "How this relates to Cells" passage in docs/site/blog/2026-11-18-cutting-the-loop-open.md. Open splits the exchange by run width: wide strips go through the induction, and narrow runs are wired by the stable sort.
  - docs/journal/2026-11-24-algorithm-level/rauzy-census/results/README.md and results-2/README.md, and the rauzy rows of frontier/dead-ends.tsv. These record two outcomes. The best induction order cuts Open's steps by 16.7%, a 1.41% ceiling on one-worker wall time. Expanding the grammar during emission was 1.08× slower than flat spelling.

  Place this lineage in the anatomy and the price list. Say what it implies for the narrow-run region where most of Open's residual visits lie, and for the two-byte transfers in assembly.md: are they Rauzy–Veech steps applied where the induction was not run?
- Hold out evidence. Before calibrating the price list, choose at least one existing timing receipt, say which one and why, and exclude it. Predict it from the calibrated model. Report the prediction against the receipt before using it, and report the retrodiction separately. A model that uses every result to set its prices has fitted them; it has not yet shown that it can choose the next experiment.
````

I've committed this response and your message to the journal as `rauzy-veech-lineage-and-holdout.md`.
