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

## Prospective ×4 addition

Re-acquired #3486 on the [owner request](https://github.com/lmmx/mibz2/blob/b079b4e116291f9eca92121df3129a31e49c0134/docs/journal/2026-12-08-exchange/interventions/2026-12-15-1600-dot-direct-placement-x4.md).
No duplicate, ready tag or prior attempt. Supersede 67301659 before dispatch.
[Candidate f3cc20d6](https://github.com/lmmx/mibz2/tree/f3cc20d6cb1311042ba91d96b515f04ceb52c423/research/composition-probes/prefix-budget-placement)
uses the same decoder and 2,400 s cumulative ceiling. Exact at 838,800,784
bytes. All 18 release pressure cases passed. Independently score both
10T Wikidata sizes with the same guards. Report paired ms, both absolute
rates and peak RSS. Fresh exact B5 and queue review required. No i9 result.
