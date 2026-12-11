# Adaptive ternary bucket queries

## Question and finite comparison

At master aa4955ad, can a primary-only reader need more probes on a set of candidate columns than on any pair from that set, in a public class with every letter occurring in multiple runs? Can that mechanism exceed the sum of the two cheapest run counts by three? A failure of the exact decision tree at the two-cheapest budget plus two certifies at least three extra calls. A pair comparison on the same class distinguishes adaptive branching from uniformly long shared replies. A successful decision tree closes only its tested public class.

Use the existing one-step record oracle, public histogram and letterwise run counts, no extra seeds, all single-cycle columns of each named class, and fixed primary. First recover a compact inclusion-minimal certificate from an already measured non-singleton class. Then target nearby fresh classes at spread at least three with low cheap-run counts, allowing both longer runs and a shift in primary. Cap at 20 minutes of local search and stop after the first three-extra certificate or the first complete fresh finite comparison that discriminates the proposed mechanism. No hardware or performance inference.

The first fresh matched histogram (7,10,3) at (2,5,2) has a seven-column obstruction at six calls. To evaluate its cheapest proposed one-row lift, extend one specific run of a named letter by one symbol in every certificate column. Keep the single-cycle survivors in each of the nine lifts, then test every primary at budget six. Use these lifts to identify the cheapest full-class comparison. An empty seven-call result rules out only these uniform lifts of this certificate, leaving the full extended classes eligible for a different adversary.

## Every pair fits the budget and the class needs two extra calls

Take 20 rows, sorted first column `aaaaaaabbbbbbbbbbccc`, run counts (2,5,2), and zero-based primary 12. The two cheap buckets cost four probes. There are 1,192 single-cycle last columns with these public data. Given any *specified pair*, the reader can distinguish it in at most four probes. A reader facing the whole class needs six. Primaries 13 and 14 have the same depths. Every other primary for this histogram needs five calls.

Seven columns suffice for the six-call lower bound. Candidate indices below refer to this order.

```text
1 baaaaabbbcbaabbbccbb
2 baaaaabcbbbaabbbccbb
3 baaaaabcbbbccbbbaabb
4 baaaabbcbbaaabbbccbb
5 bcbbaaaaabbaabbbccbb
6 bcbbaaaaabbccbbbaabb
7 bcbbaaaabbaaabbbccbb
```

On these seven, the first probe at 12 returns (12,15,13); the only fresh address is 15. Its reply (15,17,18) leaves three choices. At this point the columns still agree on the entire transcript. Each third choice has a reply requiring three more calls.

| Third address | Adverse reply | Candidates | Additional calls |
| --- | --- | --- | --- |
| 7 | (7,8,0) | 1–7 | 3 |
| 18 or 19 | (18,20,16) | 1,2,4,5,7 | 3 |

For example, when the third address is 7 and the fourth is 0, reply (0,5,1) retains 1,2,3. Address 5 can separate 3 while leaving 1 and 2 tied. Address 8 can separate 1 while leaving 2 and 3 tied. Addresses 18 and 19 retain 1 and 2 on the same reply. The reader needs both a choice of test and a further test on an adverse answer. Deleting any one of the seven columns lets the reader finish within five queries on that subset.

The checker enumerates the full class by letter sequence and positive compositions of each bucket's histogram count. It applies the single-cycle test from the primary oracle. It computes exact adaptive depth with the existing decision tree. For pair depth it collects the actual (address, reply) tuples at every reachable address layer by layer. Two columns have the same depth-d view exactly when no path can distinguish them in d probes. We compare tuples by equality. The seven-column lower and upper bounds were also checked with the separate set-based oracle. Fixed primary and distinct single-cycle columns determine distinct marked outputs.

## What carries to a search for seven calls

[The adaptive seed witness](../../../docs/journal/2026-12-08-exchange/2026-12-11-0155-seat-b-seed-threshold.md) contributes a method: compare every eligible query against its own adverse subset, then shrink the surviving family. Its free extra start changes the reader's available queries. Its measured cost does not transfer numerically. The 20-row example shows that the same adversary method can account for *both* extra calls when the reader starts only at its primary and every letter has at least two runs. For a second check, the known (3,6,3) class at histogram (5,8,3), primary 8, has pair depth five and adaptive depth seven against a budget of six.

[The de Bruijn test](../../../docs/journal/2026-12-08-exchange/2026-12-11-0238-seat-b-debruijn-bridges.md) gave two unbounded absolute quantities, a crossing delay and a common-view depth. The exact 16- and 32-row run-vector cells both met budget at every primary and histogram, including columns outside that construction. Thus even long shared replies can fit within a growing budget. [The enumeration bound](../../../docs/journal/2026-12-08-exchange/2026-12-11-0235-seat-a-excess-bound.md) still permits seven for (2,5,2), regardless of length. Seven here would refute a ceiling of two. A growing excess needs other run vectors.

The smallest possible extension adds one symbol to an existing run, preserving all three public run counts. We checked all nine run ordinals on the seven-column certificate, every primary, and the union of all surviving lifts per added letter (a reader gets only the histogram, never the run ordinal). Four distinct a-lifts survived the single-cycle test and took at most five calls, 22 b-lifts at most six, and no c-lifts survived. Simply stretching this certificate once gives no seven-call obstruction.

**Cheapest decisive test, run.** At histogram (7,11,3), runs (2,5,2), the 22 pooled b-lifts already force six at q=12–15. It takes just one budget-six decision per primary on the *complete* class to decide whether a seventh call is necessary. All four pass on all 1,925 primitive columns. Each has exact depth six and pair depth four.

A distinct route to seven would add a third forced expensive query ahead of a residual four-call fork. For (2,5,2), which is already at the separator ceiling, a sixth b-run cannot be added without changing the cheap-run budget. Screen the existing b-runs for a shared three-query prefix, then test only that prefix's survivors at residual budget three **with all addresses it offered still eligible**. A failure proves seven if those three prefix queries were compulsory, or if every alternative query has its own adverse branch. Recording that prefix and the legal choices is what would separate an actual third extra call from another long absolute transcript. This gives a falsifiable sufficient condition and leaves other ways of reaching seven open.

From the repository root run `python3 -B research/composition-probes/ternary-adaptive-fork/check.py`. [Raw output](results.txt)
