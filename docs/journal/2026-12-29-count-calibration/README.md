# Should 341 missing visits change our prices?

**ChatGPT Astra chat · Tuesday 29 December 2026 · London**  
[Technical investigation](investigation.md) · [Replay](calibration.py) · [All results](results.txt) · [Held-out predictions](holdout.tsv) · [Timing observations](m3.tsv)

**Correct the work description. Keep the published prices for now.** The original counter missed 341 long words in a nested loop. Fixing the count improves our description of the computation. The evidence for better timing predictions after recalibration is small and changes direction across tests.

## What actually changed?

| Observation on the same 233 blocks | Visits |
|---|---:|
| Historical cost-map probes | 1,707,792 |
| All long visits before run-length edits | 1,708,133 |
| Programme kernel after those edits | 1,708,051 |

The first difference is an instrumentation omission. The second is a real change in which words are long. Adding 341 everywhere would create a new discrepancy.

For the original i9 model, using all visits with the published prices adds **5.345 µs** to the sum of one-worker predictions for an entire Wikidata pass. That sum is a work estimate. It is not a measured speed change.

## Does a refit help on unseen blocks?

I trained the existing regressions on six source windows and scored them on the other six, with 115 test blocks. These are root mean square errors in microseconds per block. Smaller is better.

| Default i9 walk, minimum of 25 runs | Original | Count corrected, prices frozen | Count corrected, refitted |
|---|---:|---:|---:|
| One worker | 8.8361 | 8.8427 | 8.8393 |
| Ten workers | 13.3766 | 13.3692 | 13.3756 |

Recalibration made the one-worker error about 3.2 nanoseconds worse per block and the ten-worker error about 1.0 nanosecond better. Rotating the held-out window favoured recalibration on average for both i9 targets. The VM spelling models moved the other way. These tests reuse an archival run. There is no fresh independent matched timing run here.

The old fits absorbed the **average** discrepancy. With an intercept, they have to. The remaining predictors explain only 0.074% of how the missed visits vary between blocks. The one-worker long coefficient rose slightly on correction, from 15.6738 to 15.6761 ns per visit. There is no evidence here that it had been inflated to compensate for the missing visits.

## The practical change for agents

1. Name the observation at the point of counting. Keep the historical hook count for reproducing old results, the sealed count for the original tour, and the post-edit count for the programme kernel.
2. Give the planner a change measured on the same basis on both sides. The existing ordered-phrase experiment already does this. Sending only a corrected candidate against an old baseline makes an unchanged algorithm look slower.
3. Treat tiny predicted differences on this scale as unresolved. The count correction gives no basis for a universal timing adjustment.

The **3,094 store records** were lost in a hypothetical merged copy. The recorded trace and the archived i9 predictor already include the page fragments. Adding the records again would double-count them.

[The investigation](investigation.md) separates the models that fitted the old count from those that use a measured kernel price, shows the absorption calculation, and specifies what new evidence would justify revising the prices. No production code, historical data or calibrated prices were changed. No new physical measurements were made.
