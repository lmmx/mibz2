# R1 literal-streaks: exact mechanisms that remove literal visits

Status: IN PROGRESS, checkpoint 2 (worker "literal-streaks", R1, 2026-12-24). Build-free; Python+numpy on
the captures; sa/T/psi used only as oracle checks. Scripts and raw outputs: rounds/R1/literal-streaks/.

## Question

81.6% of Open's visits are 1-byte literals (21,672,913 of m = 26,567,581; streaks mean 8.81). Is there an
exact mechanism that removes literal visits specifically - by run-space chains, a different retained set for
low-multiplicity repeats, or Pass-1 words - whose fully charged cost beats the saving, against
ThinQ+Strips->Output (147.44 ms pf) / ThinQ+Bands->Output (99.60 ms pf), bar 8.05 ms?

## Constraint from structure (derived, then counted)

- A width-1 thin run is one row; removing its visit needs a per-row composition (pointer jump), the
  dead-end class DE:26 (doubling 4.9-5.8 ns/row/round) and the alphabet-DAG/bipartite post-wire STOP
  (1.87-2.32x its ceiling). Width-1 runs hold 42.54% of m (stops ledger J). Only rows of thin runs of width
  w >= 2 can be removed with per-RUN (amortised) work: in a run of width k the k rows are k occurrences of one
  context, so their predecessors are k consecutive F-rows and their successors k consecutive occurrences.

## Mechanisms examined so far

### A. Exact-width tower contraction (towers.py)
R ~ LF-exact link: LF(R) is exactly a maximal L-run of the same width (test: the run starting at row
f = C[c]+occ_c(s) has width w). Chains R_2 -> R_3 -> ... -> R_l (text order) are towers of k strands; keep
the entry R_2 and the top R_l, drop the middles, rewire entry[t] -> top[t] (a translation), word = L-bytes of
R_3..R_l (uniform over the k strands).
Counts, 233 blocks, W0 = 2 (towers_W2_all.jsonl): tested runs 3,534,847; exact links 1,354,886; towers
464,371 (219,192 with no middle); removed rows **4,558,523 = 17.16% of m**; entry rows to rewire 1,115,078;
long tower words 7,741. Oracle check S12 (towers_W2_S12_check.jsonl): 114,257/114,257 entry words exact,
230,109/230,109 removed rows are Open literal visits, p never removed. Code space fits on 233/233 blocks
(worst block 268: 6,117 of 8,192 codes).

### H. Uniform-run removal chains (hchains.py; generalises A)
Remove thin run R (2 <= w <= 16, not p's run) when (a) LF(R) lies in one thin run R- (its rows are a
contiguous retained D-interval), (b) R's rows share one Open code (R in one F-bucket, every psi(R) row
retained: all literal, same byte), (c) R- is not removed unless LF(R) = R- exactly (exact links compose).
The kept predecessor rows LF(R_first) of each chain get link' = code(word) | dest(top row),
word = [L(R_first) .. L(R_top), F(R_top)].
Counts, 233 blocks (hchains_W2_all.jsonl): candidates 3,534,845; removed runs 1,511,946; removed rows
**6,929,157 = 26.08% of m**; chains 554,752; rewired rows 2,264,425; exact links inside chains 1,212,630;
words > 16 B: 9,344 chains (56,357 rewired rows). Oracle check S12 (hchains_W2_S12_check.jsonl): every one of
124,113 rewired rows has the exact word and destination (first retained row of the new set), new m =
m - removed, p kept.

(pricing and further mechanisms in progress)
