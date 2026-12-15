claim: decoder-composition--prefix-budget-placement
by: codex
outcome: partial
evidence: [candidate 861ecf28](https://github.com/lmmx/mibz2/tree/861ecf28815cfec3767e0bccb8b76609f400e559/research/composition-probes/prefix-budget-placement), [paid VM results and failures](../../research/composition-probes/prefix-budget-placement/README.md), [transfer contract](../../research/composition-probes/prefix-budget-placement/TRANSFER.md)

A single fallible initialized vector gives disjoint final destinations
without serial growth or a final copier. Use candidate-local compressed
spans and levels to bound speculative space and schedule decode width.
The stage prices detection, planning, speculative refusal and any
public recovery. #3430's long-text and pressure losses still stand.

All three 680 MiB address-space counterexamples passed with four and
ten threads requested. All 18 placement tests, native allocation and
null-return tests, strict Miri and four mutation checks passed. The
full-count OpenCells default landed while testing. On the new tree
15b5aaa0, 16 shuffled Wikidata pairs on the forced four-worker VM
gave .8848 [.8143, .9613] API and .8966 [.8324, .9656] through every
byte. API was unresolved against #3430 and .6496 [.6030, .6999]
against the bounded linear variant. Small text and random peak RSS
grew 14% and 13%. No i9 or production verdict.

The registration adds only its own validation recipe to the shared
bench definitions, following #3437. Both measured children validate
in one isolated binary. No production, queue or gate implementation
changes. Next, obtain independent B5 and exact-pin queue review and CI.
Use the investigation's cooperative completion row after registration
under normal release priority. Read both batches at the verified receipt,
without rerunning unchanged for a different answer.
