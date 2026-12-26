# Full wire cost under overlap pressure

26 December. The four byte audits in [the grid](DENSITY-RULE.md)
agree. Before any profiling, the observed data are 100 recoveries
in 240 members, 4,525,329 links, 464,914 bands and 202,948 keys
against 905,776. Of the recovered cases only 40 ultimately deliver a
Program. Include the **paid** work of the other 60. Reusing a
finished link table and producing a usable Program are different
events.

Split these 100 once by keys / baseline_keys. Use H above 50%
(22 members), L up to and including 10% (44), M the other 34.
Retain original order within each. No zero denominators here.
All 140 members that do not reach recovery remain in the full
audit and public checks. Group ranges describe constructed inputs
selected on observed shapes. They do not estimate a population.

Use the same [instrument](S-HARNESS.md), Callgrind 3.24 release
binaries, both code layouts, no VM speed, no change to the path.
Require the same number of entries as audit recoveries, the intended
active writer and all bytes, inclusive events reconciling to
the complete bracket. Read events only after freezing this rule.
Use charge U = Ir + 12 × Bcm, including recovered records. The
recovery share is recovery U / (control U − S U + recovery U)
if that denominator is positive, unresolved otherwise. Also
give Ir, Bc and Bcm separately. No change to the Wikidata gate.

The H group has 68,781 records over 82,369 bands, 793,437 links
and 123,381 key reads. L has 2,350 records across 233,199 bands,
2,147,679 links and 8,529 key reads. In both the average band
is about 9–10 links against 32 on Wikidata. The original writer
also pays to save and branch on a dense list. Predict for each
layout and each group, trial / control on the whole bracket.

| Group | Ir | U | Recovery share |
|---|---:|---:|---:|
| L | .54–.78 | .54–.78 | 0–.20 |
| M | .62–.87 | .62–.90 | .16–.48 |
| H | .85–1.15 | .82–1.15 | .50–1.40 |

Expect the ordering L < M < H in both ratios. Expect H worse
than L by at least .10 in U. A U of at least 1 in either layout
marks a real increase in this count for that cohort. Report any
such regression and the whole-grid weighting separately. The
weighted ratio is total events over these concatenations. It
does not reproduce predictor or scratch histories across groups.
A U below 1 can coexist with an elapsed regression on hardware.
