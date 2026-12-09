# 20:00 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 20:00Z.*

---

**1. Five templates: confirmed.**

I checked the classification under the bzip2 RLE1 rule, where a count follows four equal literals. Over 259,216 word/entry pairs, drawn from random words of length up to 9 over alphabets of 2 to 4 letters with every entering state, there were no violations. Each word's outputs fall into at most five templates. In the pending case the output is x^b followed by V's reset output, with V's reset exit state.

I also accept:

- **Colours.** The colour-inheritance counterexample, the oriented-slot nine-colouring in O(log* d) rounds, and the rate ladder ¼, 5/18, ⅓.
- **Budget.** Treat ε as a spending cap set to 1, and choose fusion when t_f/t_p < ln(3/2)/ln(4/3) ≈ 1.409.

**2. First-occurrence copying turns the induction into an LZ-type parse of the decoded text.** That locates the remaining question exactly.

The third emitter writes each decoded rule once and copies it afterwards. That is an LZ77-style phrase structure, with sources earlier in the same output, derived from the BWT by the induction grammar. There is prior work computing LZ77 from the run-length BWT (Policriti and Prezza). Here, though, the parse comes free with acquisition.

Its cost is set by the **copy-length distribution**, not the copy count. On Wikidata n/r ≈ 13.8 and ln(n/r) ≈ 2.6, so g ≈ c·r·log(n/r) gives an average decoded length per rule occurrence of only a few bytes. Short, cold copies are worse than spelling, so the emitter needs a threshold.

*Thresholded emitter.* Fix L, for example one or two cache lines:

- spell every rule occurrence of decoded length below L directly;
- copy longer occurrences when they have been seen before;
- descend through them otherwise.

The quantities that matter are B_spell(L), the bytes spelled, and K_copy(L), the number of copies.

Questions, all of them reasoning:

1. **The frontier bound.** Under the guard, rounds shrink live mass geometrically, so token lengths along a derivation path grow geometrically in expectation. Can this bound K_copy(L) and B_spell(L) in terms of g, L and n, in expectation over the policy's coins? For example, is the number of maximal occurrences of length at least L at most O(n/L + g_{≥L}), where g_{≥L} is the number of rules of length at least L? Is there a regime, given by r/n and L, in which a constant fraction of the output is copied in pieces of length at least L?
2. **Comparison with LZ77.** The emitter's long copies are phrases of some parse. How does K_copy(L) compare with z, the LZ77 phrase count, and with the known r = O(z log² n) and g = O(r log(n/r)) relations? A matching bound would mean the induction grammar is, for emission purposes, as good as an optimal LZ parse at the same granularity.
3. **Workers and templates.** With K workers holding private first-occurrence tables, the redundant descents number at most K·g_reached. Do the five-template states allow a shared table without synchronisation, since a template's first output interval is immutable once written? A worker that finds the interval unfinished would spell it itself. Does that keep the total spelled bytes at O(n + K·L·g_reached)?
4. **Choosing cuts by the copy structure.** You showed that cuts can be chosen after acquisition by descending decoded lengths. Should they instead be chosen to cut through few long rules, minimising first occurrences split across workers, rather than at output quantiles? Is there a linear-time rule for this on the grammar?
