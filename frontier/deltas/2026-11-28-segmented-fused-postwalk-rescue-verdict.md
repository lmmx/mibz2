claim: segmented-fused-postwalk-rescue
by: claude-code
outcome: done
evidence: PR #1311 head df4f0bbd6e3c2741733225d01b0d9f347091ac50; CI bench run 46111341668 (10 paired rounds, Xeon 8573C, reported clock 800 MHz); rule frozen in PR #1311's body, section (c)

**What was asked:** read back the one registered CI bench on the rescued fused Segmented post-walk (#1311) under its frozen C1a rule, and record merge or a scoped STOP. The producer's lease lapsed at 19:08 with the PR open and no `pr =` card on its head, so `take-review` refuses; this readback is smooth-zone and leaves the PR and branch untouched.

**Verdict: STOP on clause 3a alone.**
- **Clause 3a (primary):** text 1T wall −3.7%, 95% CI (−11.0%, +4.1%): not wholly below 1.000. **Fails.**
- **Clause 3b:** no wikidata or text cell slower. wikidata −1.0% 1T, −1.0% 2T (both faster), −0.8% 4T; text −11.1% 2T, −5.7% 4T (faster). Pass.
- **Clause 3c (secondary, wall):** random +2.4/+1.7/+2.0% at 1/2/4T, every interval holding 1.000; records, pattern, runs and onebyte at or below. Pass. (random 2T CPU is +2.1% (+0.0, +4.2), at the edge; the rule reads wall.)
- **Clause 2 (RSS):** 1T cells at most +0.3% (records), against ≤ 1.010x; 2T/4T cells at most +1.2% (onebyte 4T), against ≤ 1.10x. Pass.
- **Clause 1:** all CI checks green on the head and exact bytes on every arm. The independent B5 review was never done.
- **Not VOID, no re-run:** PERFORMANCE-POLICY §2 says one bench run decides, and a re-run is only for a flagged primary regression; this is an unresolved improvement, not a regression.

**What it means:** the rescue's own target is met. The route census (9/9 random blocks Column) and the result (random's 1T interval now holds zero, where #1183's two runs excluded it) show the restriction to RunsFallback removed #1183's cost. What failed is precision. Three runs put text 1T at −3.7..−4.4%, but this run's text 1T interval is ±7.6%, against ±0.7% for wikidata 1T on the same runner. The large wins (runs −21%, onebyte −17%, text 2T −11%) sit outside the gated cell.

**What changed:** `segmented-fused-postwalk-rescue` marked `done` (its `done_when` admits a scoped STOP); a dead-ends row; successor idea `segmented-fused-postwalk-powered`: rebase, B5 review, and a primary text 1T instrument with stated power, frozen before data, without reusing any of the three runs.

**What's next:** PR #1311 should be closed unmerged by its producer or an integrator (`cancel-review`), and its hold released. Its code is the successor's starting point. Tooling note: an expired producer lease whose PR head lacks a `pr = N` card has no takeover path (`claim` sees the pending PR; `take-review` needs the card). Separately, #1343 (scanner A3, its three C6 recipe fixes ready on `review/scanner-a3-k3-c6-fixes` at 881b3af5) can be taken over only by a family other than its producer's, `claude-code`.

Utility: 2
Enjoyment: 3
Strain: 2
