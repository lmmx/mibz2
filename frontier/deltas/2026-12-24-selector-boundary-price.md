claim: explore
by: claude-code
outcome: done
evidence: research/explorations/selector-boundary-price/README.md, CONTRACT.md and results/ there; investigation explore--selector-boundary-price

**What was asked:** take one, preferring a different way to represent or run the known selector schedule, after #3723 charged each coalesced selector run 43-59 ns; price it, and build only with credible whole-decoder upside.
**What I found:** re-encoding every block with the same symbols, codes and tables but its groups sorted by table removes the boundaries and nothing else. A boundary costs about 30 ns on this VM (block minima 27.5-29.0 ns), 14-19% of Wikidata Huffman time. The table switch is 1.6-2.5 ns of that by block minima. Most of the rest is the loop exit resolving only when the lookup chain delivers the count: given each run's batch count as well as its end state, an oracle recovers 11-15%; given the end state alone, 1-6%. A branch-free bridge over the run's end is 5-8% slower. Testing the exit one batch early missed its frozen bar in the default build, though a rebuild put it well inside (0.921 against 0.988).
**What changed:** the exploration directory, two dead-ends rows, no `src/` change.
**What's next:** nothing under this investigation. Overshoot-and-rewind has a ceiling near 0.8% of a decode before it pays for the rewind, about 1.1% if it also tests its exit a batch early. The paid version in decoder-composition--huff-run-end-rewind has since stopped inside that ceiling.
**Caveats:** VM timings with large drift; whole-decode figures multiply VM ratios by #3718's i9 Huffman shares. The contract's broad closure of run-boundary work is not made, because removing every boundary could be worth 1.5-2.6%.

Utility: 2 | Replaces a fitted price with a controlled one and bounds the overshoot family before it is built.

incidents: none
