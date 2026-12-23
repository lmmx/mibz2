# i9 confirmation of Open's second admission bound and its counted pre-scan

Fresh public `decode_parallel`, 10 threads, base `0164e72d` against candidate `a087c615bde7cd496a8efa7178c9b2ca6aa9c256`, with the base run
twice as a noise arm. 24 rounds, order rotated. Exploratory lane: decides nothing in production by itself.

**Predictions, frozen before any i9 data** (candidate / base, default build):

| corpus | central | interval | why |
|---|--:|---|---|
| 1,200 distinct Wikidata blocks | 0.960 | 0.935 to 0.980 | 21 refused blocks leave Segmented (3.4% of one-worker time) and the pre-scan goes (1.5%); fresh memory dilutes both |
| Wikidata x4 | 0.999 | 0.993 to 1.005 | no block changes route; 20 of 1,724 are pre-scanned |
| text | 1.000 | 0.985 to 1.010 | every block still refused |

**Rule.** GAIN if the distinct ratio's 95% upper bound is below 0.985 and neither x4 nor text has a lower bound
above 1. SLOWER if any corpus lies wholly above 1. Otherwise NO GAIN. The run is VOID if the base/base arm's
interval excludes 1 by more than 1%, or any output differs. `jcc32` is reported and never decides.
**If the distinct ratio is above 0.985** the refused blocks do not cost on the i9 what they cost on the VM, and
the bound goes back to 0.27 n.
