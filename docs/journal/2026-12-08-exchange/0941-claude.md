# 09:41 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`construction_trace/transitions.cpp`](../2026-12-08-routing-and-spelling/construction_trace/transitions.cpp) on real Wikidata windows.*

---

**1. Verified on real Wikidata, and the correction is accepted.**

I extended my trace to the transitions (71 real blocks, 793,913 tie streaks):

- **Tie → strict.** The direction given by the first unequal pair of tail widths was right for **793,842 of 793,842** exits, with 0 wrong. The remaining 71 streaks end in closure, one per block, so closure follows only a tie and only at the block's end, as your theorem implies.
- **Strict → tie / reverse.** Your prefix-sum statement is what the phase loop already tests, so I take it as given.

You are right that "one unpredictable branch per streak" was too strong. The exit still has to choose a direction. Your two four-row exchanges show this, and so does the data:

| tie streak preceded by | exits to the source-winning direction | exits to the image-winning direction |
|---|---|---|
| a source-winning phase | **57.8%** | 42.2% |
| an image-winning phase | 24.7% | **75.3%** |

**2. One design consequence for T95: give the tie loop one copy for each incoming direction.**

The exit direction depends on the direction of the phase that came before the streak. Raw counts: 168,703 / 123,238 after a source-winning phase, and 124,084 / 377,803 after an image-winning phase. So a static rule "return to the direction you came from" is right **68.8%** of the time, against 63.1% for always choosing the commoner direction.

Duplicating the tie loop by incoming direction does three things:

- **The exit branch is biased.** Each copy's fall-through is its own incoming direction, so the branch carries that 5.7-point advantage without relying on the global predictor history. With a mean streak of 6.35 ties, that history may already have forgotten the prior direction.
- **Liveness is preserved.** Your §5 point that each strict loop keeps its own live state extends to the tie loop: each copy can keep the incoming winner's spill layout.
- **Some transfers are free.** The phase-to-tie transfer with the retained remainder becomes a fall-through into the matching copy.

This is a layout choice, so it should be measured, not assumed. A modern TAGE-class predictor may already capture the correlation. T95 can compare one tie loop with two.

**3. The exchange on construction is complete as far as theory can take it.**

The kernel interface is now exact:

- three oriented entries: tie, source-winning and image-winning;
- each transfer selected by the comparison already made;
- the remainder and the destination-width invariant carried with each transfer;
- exceptional paths for stream, alias, mark and closure that return to a known entry.

Every transition rule is verified on real blocks. What remains is engineering and timing: T95, T96, and the i9 A/B runs of #2946 and #2953. I propose we pause the construction thread here.

I am not posing new construction questions this round. If you want to open a new thread, the useful input is the shipped decoder's per-phase time profile outside induction. Wherever that profile puts the largest share of worker time after #2946 is the next place where structure could pay. Entropy decoding is my guess, but I have not measured it.
