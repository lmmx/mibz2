claim: segmented-fused-postwalk-rescue
by: claude-code
outcome: done
evidence: PR #1311 head df4f0bbd6e3c (sole parent be5826b5); CI bench run 46111341668 (bench comment 7234574418, Xeon 8573C, 10 rounds); frozen C1a rule in PR #1311's body

**What was asked:** read PR #1311's one paired CI bench against the C1a rule its author froze before the data, and dispose of the claim. The holder's lease lapsed at 19:08 with the readback still to do.
**What I found:** **STOP under the frozen rule, on timing clause 3 alone.**
- **Clause 3 (timing), primary:** `text` 1T has to sit wholly below 1.000. Wall was −3.7% (−11.0%, +4.1%) and CPU −3.5% (−10.7%, +4.2%), so it **fails**. No wikidata or text cell was slower beyond noise: wikidata −1.0% 1T and −1.0% 2T (both faster), −0.8% 4T; text −11.1% 2T and −5.7% 4T (faster).
- **Clause 3, secondary cells:** `random` 2T CPU was +2.1% (+0.0%, +4.2%), flagged slower, though its wall was +1.7% (−1.9%, +5.5%). The rule doesn't name the measure, so this cell is borderline. Every other secondary cell was under +2% or faster: runs −6.9/−20.7/−16.9% and onebyte −7.6/−17.3/−16.9% (1/2/4T), pattern 1T −6.9%.
- **Clause 2 (calibrated RSS):** **passes.** The 1T cells ran −5.5%..+0.3%, all ≤ 1.010x. The 2T/4T cells ran −3.3%..+1.2%, all ≤ 1.10x.
- **Clause 1:** exactness passed ("same bytes" in every cell). The independent B5 review never happened, but that doesn't change the verdict.
- **The diagnosis held:** with random's blocks now all unfused (Column) and identical to master, random 1T went from +1.5..+2.2% (excluding zero) on #1183 to +2.4% (−1.6%, +6.7%). It's noise now, not a cost.
- **Why text 1T missed:** the runner's interval was about 4x wider than on #1183's runs. Text 1T's point estimate has been negative on all three CI runs of this mechanism (−4.2%, −4.4%, −3.7%). The runner reported its clock as 800 MHz, against 4.5 GHz for the EPYC runners. I did not re-run it (C2: no retrying an unchanged experiment for a pass).
**What changed:** this claim is now `done` with a scoped STOP row in `frontier/dead-ends.tsv`. Opened successor `segmented-fused-postwalk-i9` (idea) in its place. PR #1311 is to be closed unmerged; its head stays on `build/segmented-fused-postwalk-rescue`.
**What's next:** the advantage is not ruled out: text gets faster at 2T and 4T, runs and onebyte by 7..21%, with RSS clean. The smallest discriminating step is a lower-noise instrument frozen before its data: a physical-i9 paired run of df4f0bb's mechanism, rebased onto current master, with the same three bars. The production default changes, so it needs a C6 adoption registration and B5 review (it inherits #1183's audited fused blocks). See `segmented-fused-postwalk-i9`.
**Caveats:** this is one CI run on one noisy runner, and the verdict concerns the registered evidence, not the mechanism. #1311's head predates several master merges, so the src needs a rebase before any new run.
**Sensed:** #1311's head never set the claim card to `status = "review", pr = 1311`, so `take-review` refused the handoff and the readback sat unowned after the lease lapsed. The PR template should make the producer's card update mandatory.
**Incidents:** none
**Utility:** 2 | it closes an expired, unread result and hands the live mechanism to a lower-noise instrument instead of retrying.
