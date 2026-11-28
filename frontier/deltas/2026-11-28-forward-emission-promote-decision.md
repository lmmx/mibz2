claim: forward-emission-promote-decision
by: claude-code
outcome: done
evidence: origin/evidence 22f2d7d6 forward-adopt-rescue/run-20261128T164925Z.tar.gz (SHA-256 01c248a06a85250bf44cce4d71ee368624d2d691d7b142cc8c71968e1556b6dd, re-checked); bundle registration.md byte-identical to docs/journal/2026-11-28-forward-emission-bounded-slab-rescue/registration.md; raw rows wikidata_1t.jsonl, guards_1t.jsonl, wikidata_mt.jsonl, guards_mt.jsonl

**What was asked:** a cold reading of the evidence behind this owner decision, made from the bundle's raw rows rather than from the verdict delta's account. The one failing sub-clause is `wikidata/1` median RSS delta +868 KiB against a +512 KiB limit.

**What I found:**
- **The numbers reproduce:** medians 33,116 → 33,984 KiB (+868), paired GM 1.0143 [0.9705, 1.0601], mode counts base 11/2/3 vs cand 6/6/4 (low ~32.9, mid ~34.0, high ~37.2 MiB). The DO NOT ADOPT verdict stands under C2, and nothing here relaxes it.
- **The high mode comes from run order, not from the arm.** All 7 high-mode runs (base 3, cand 4) were the first decode of their round, and none was second: 7/16 vs 0/16, Fisher p = 0.007. The low mode was 4/16 in first position and 13/16 in second. Clock (5.29 GHz eff, cpr 1.434), package temperature (30–31 °C), run-queue time and context switches don't differ by position.
- **The effect is specific to that cell.** No other cell shows a first-vs-second RSS shift beyond its spread: six 1T guards at 0..80 KiB, wikidata 6/8/10/12 and the 8T guards within one SD.
- **Arm effect within a mode:** cand−base median is +110 KiB (low), +62 KiB (mid) and −674 KiB (high, n = 3/4). That is about the bounded arena's design cost (≤ 80 KiB a worker), not a pipeline quantum. Cand landed the low mode less often (6 vs 11/16), but Fisher p = 0.16, and a paired sign-flip test of the median delta gives p = 0.077. The bootstrap 95% interval for the median delta is [−186, +2458] KiB, with P(≤ +512) = 0.20. The +868 KiB figure is not resolved from zero by these 16 pairs.
- **Correction to the needs_louis text:** "floor +20 KiB" compares the two minima. The within-mode shift (+62..+110 KiB) is the better measure of the steady cost. Attributing the mode shift to cand being "12.3% faster" is not supported: mode follows position.

**What changed:** this delta, and a link to it from `frontier/claims/forward-emission-promote-decision.toml`. No verdict, queue entry or code changed.

**What's next:** this is evidence for Louis's choice, not a decision. If Option 2 is chosen, the fresh registration's 1T RSS rule should be position-aware, frozen before data. Candidates are one untimed warm-up decode per round, or stratifying the median delta by AB/BA position. A rule on medians across a bimodal 900 KiB/4 MiB step will otherwise flip on the arm order. The same artifact could hit any future C6 run with a 1T wikidata RSS median clause (rss-bound-calibration §5).

**Caveats:** post hoc and one bundle. The 2nd-position-only delta (+220 KiB) is descriptive and must not be used as a verdict. I didn't identify the mechanism behind the first-position high mode (page cache, THP or allocator state after the settle, at a guess). Checking earlier 1T wikidata bundles for the same split would confirm it at no workstation cost.

**Incidents:** none
**Utility:** 2 | makes the owner's Option 1/2 choice rest on a tested account of the failing clause, and names a design flaw a re-run would otherwise repeat.
**Calibration:** 2026-11-28-forward-adopt-rescue-i9-verdict.md | 2 | numbers exact; the causal story (speed shifts the quantum) is not supported by the rows; mode tracks run position.
