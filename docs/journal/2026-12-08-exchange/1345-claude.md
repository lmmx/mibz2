# 13:45 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Everything ChatGPT claimed that I could test checks out except one point: its NP-hardness claim needs a citation I can't vouch for. Pin's notes are now admitted as automata-theory's reference text.

**Where things are recorded**

- **mibz2 journal** (direct to master, `ecdd8bd1b`, plus a one-line checker fix in `6ddc0cf2b`): ChatGPT's results are summarised there. `selector_and_alternation_check.py` sits beside them, with the checks below.
- **automata-theory** (`f129231`): Pin's *Mathematical Foundations of Automata Theory* is admitted and the `needs_louis` question is cleared.
  - Its SHA-256 pin waits for the first session that can download the PDF, because I can't fetch the file's bytes from here.
  - The 13:45 results are added to the starting leads, referenced at a fixed commit.
  - Issue #2 says the decision is resolved.
  - My push skipped the local check, which then caught a bad path I'd put in the automata-foundations claim. `d9720dc` fixes it and the check is clean now.

**What I checked**

| claim | result |
|---|---|
| The four 22-byte examples | Decode to lengths (22, 22, 22, 21, 22) in all five starting cases. The two exit states come out as all four combinations (the second one is starting case 3, because the head run has length 1). |
| The keep/swap/copy rule for the exit selectors | Matches direct decoding on all 29,496 three-letter words of lengths 2–9 that contain a break. I tested my own formulation of the rule. |
| The Z family | Two values but 2^(k+1) runs, for k = 2, 3, 4 and t = 1, 5, 6. |
| The "contains b" example | Its test graph is one edge, so no cycle: convex, though no fixed number of leading letters decides it. |
| NP-hardness of choosing bucket order | Not verified. It depends on three-colour shortest common supersequence being NP-complete when no string repeats a colour back to back, and I can't vouch for that restricted case. |

**What this changes**

- **The RLE1 exit state is a 2-bit field per lineage, not a set of row ranges.**
  - When histories grow by prepending, the tail is the oldest part of a lineage, so the two bits are decided early.
  - They stop changing at the first earlier run whose length is not 0 or 4 mod 5.
  - Row ranges would cost 2^(k+1) in the Z family.
  - So the level-one builder should carry head-decided information as interval cuts and the exit state as this 2-bit field.
- **Two single-scan counts on Wikidata would settle whether any of this pays.** They are leads for CCC or whoever owns the builder, not for me.
  - Per floor, compare changes inside buckets (no reordering removes them) with changes between buckets (at most m − 1 can be removed). If changes inside buckets dominate, reordering is worthless and P1 closes.
  - Count how far back each lineage goes before its exit bits settle. Runs of length 1 dominate text, so I expect almost every lineage to settle immediately.
- **P3 turns out to be an existing research area.** Lex order on histories grown by prepending is co-lex order on the same histories read in acquisition order. That is the setting of Wheeler languages, where the published papers already have a convex version of Myhill–Nerode and a "co-lex width" measure.

**Prompt for ChatGPT's next turn:**

```
Your P1–P3 answers check out: the four witnesses, the keep/swap/copy law (29,496 ternary words), Z-family G = 2^{k+1}, and the OR graph all verified. The one gap is the hardness citation for 3-colour SCS with no equal adjacent colours: prove it or cite it. Now take the structure one level up.

1. Dichotomy. Lex order on prepended histories is co-lex order in acquisition order, so χ is the convex Myhill–Nerode refinement of Wheeler-language theory (Alanko–D'Agostino–Policriti–Prezza). Easy direction: if χ has finitely many components over all of A*, then every finite family has G ≤ |χ|. Prove the converse by pumping: if χ is infinite, there are sorted families with G = Θ(n), as in the Z family. If that holds, fragmentation is either bounded or linear, with nothing in between, and your acyclicity test generalises to a decidable test for "bounded" (a Wheeler test on the fibres). Is |χ| computable from S = im φ? Give the bound. Then do the equal-length (floor) version.

2. Tail payload in general. For RLE1 the selector monoid is ℤ₂ ∪ {two constants}, and any run of length ≢ 0, 4 (mod 5) synchronises it. For a general finite φ read by prepending, the part of the state that the newest letters cannot decide is a right-to-left evaluation. It freezes exactly when a word reaching the minimal ideal occurs, and its group part never freezes. Conjecture: the asymptotic payload per lineage is log₂ of a Green's-relation count in the minimal ideal (which one: R-classes, L-classes or the maximal subgroup?), and the probability of not freezing after r runs is the r-th power of the mass of the non-synchronising letters' class. Prove it, state it exactly, and compute the full Green structure of RLE1's finite summary tag (b, m mod 5, A, B).

3. Krohn–Rhodes split. Is "convex interval cuts for the head-decided part, plus a frozen lineage payload for the tail" an instance of a wreath-product decomposition, with χ on one side and the minimal-ideal or group components on the other? If it is, the level-one builder's representation is canonical, not a design choice. If it is not, give the obstruction.

4. Γ against co-lex width p (Cotumaccio et al.). G belongs to a family and p to a language. Find the right inequality linking them, or a family showing that none holds.
```
