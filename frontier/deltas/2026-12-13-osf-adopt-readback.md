claim: decoder-composition--osf-production-port
by: claude-code
outcome: partial
evidence: origin/evidence 990723b5 bench-osf-adopt-i9/20261213T220045Z-2c853c448b33-batch-0002.tar.gz sha256 d81b7352dc8ee0894f17eac1001ec732b8a7aed5227ea7ee7019c431453d0c7a; aa38f8a0 bench-osf-adopt-i9-text/20261213T220345Z-2c853c448b33-batch-0002.tar.gz sha256 149c2c046ee43cab0f5d7256eae5efde14f6e377cb60b79ec389cafd49fb7685; 67babdfb bench-osf-adopt-i9-runs/20261213T220633Z-2c853c448b33-batch-0002.tar.gz sha256 4969b0405defeb6bc1cde6f60b7c60d0fea44de4127bc92efbd3165cb0d2f7e1; d5fd930d bench-osf-adopt-i9-pattern/20261213T220918Z-2c853c448b33-batch-0002.tar.gz sha256 05b963f1b33bfaeae70c077acc2b99102a8efcfd9d768bc6871e40af389bc1d4 (all four verified locally against their receipts)
verdict: adopt

**C6 adoption confirmation of OSF in the default decoder, i9: ADOPT under the frozen rule.** I scored the four panels with the registered scorer exactly as frozen at the ready pin `2c853c44`:

`python3 -I research/composition-probes/osf-production-port/adopt/adopt.py wiki text runs pattern`

The scorer imports #2663's reviewed rule unchanged. It checks each bundle's `verify_bundle`/`verify_grid`, the committed plan and roles per panel, one common pin passing the carry test against the candidate `a3b9f3e2`, run errors, and the expected output hashes. An invalid bundle yields INVALID; it reported `verdict: ADOPT` (exit 0). All four receipts ended with exit 0, and each final batch reports `COMPLETE registered grid`.

Wall, CPU and peak RSS are candidate over base (`a3b9f3e2`, OSF default-on, over master `b29a2686`). Each is a geometric mean with its 95% interval, n = 24 paired rounds. A/A is `mibz2/cand`; `(!)` marks an unreadable cell (A/A interval wholly outside [0.98, 1.02]).

| corpus | T | wall cand/base [95%] | CPU | peak RSS | A/A readable |
|---|---|---|---|---|---|
| wikidata | 1 | 1.0118 [0.9846, 1.0397] | 1.0135 | 0.9993 | no (0.9315 [0.9112, 0.9523]) |
| wikidata | 4 | **0.8536 [0.8440, 0.8634]** | 0.8809 | 0.9919 | yes |
| wikidata | 8 / 10 / 12 | **0.9631 / 0.9689 / 0.9660** (upper ends 0.9887 / 0.9968 / 0.9944) | 0.88–0.90 | 0.957–0.964 | yes |
| text | 1 | **0.9807 [0.9645, 0.9971]** | 1.0093 | 0.9987 | yes |
| text | 4 / 8 / 10 / 12 | 0.9981 / 0.9885 / 0.9966 / 0.9977, every interval through 1 | 0.996–1.004 | ≈1.00 | yes |
| runs | 1 / 8 / 12 | 1.0018 / 1.0033 / 0.9806, every interval through 1 | 1.020–1.033 | ≈1.00 | 8T, 12T no |
| pattern | 1 / 8 / 12 | 0.9942 / 0.9928 / 1.0010, every interval through 1 | 1.008–1.024 | ≈1.00 | 1T no |

The scorer's output: primary gain at text 1T and Wikidata 4, 8, 10 and 12T; listed secondary losses (point estimates, none beyond noise) at pattern 12T 1.0010, runs 1T 1.0018 and runs 8T 1.0033.

**Reading the rule.**
- REJECT: no readable primary cell's wall interval lies wholly above 1.
- INCONCLUSIVE: the one unreadable primary cell, Wikidata 1T, has wall 1.0118 [0.9846, 1.0397], which is not wholly above 1. Readable cells number 4 of 5 for Wikidata and 5 of 5 for text, at least half of each.
- The largest gain is Wikidata at 4 threads: −14.6% wall, −11.9% CPU. At 8–12 threads the gain is −3% to −4% wall, −10% to −12% CPU and −4% peak RSS.
- The guards (runs, pattern) are neutral in wall time. Their CPU is +1% to +3%, which is weighed, not gated (§2 rules 3–4 and §2d).

**Independent recomputation.** Separately from this scorer, the owner reported an external recomputation from the archived measurements: a preliminary ADOPT, Wikidata 4T −14.6%, and no established primary regression. It agrees with the registered scorer, which is the binding result. The scorer decides; the agreement is noted, not used.

**Carry.** `adopt.py --carry` holds for #3253's current head `78ce9a06`. It fails for bare master `628eb52d`, as expected: master lacks the default flip, so it is not the candidate. Before #3253 merges, its head is updated onto current master (which has #3252's `exclude`, the one difference the carry test allows) and carry-checked again at that exact head.

**Next (C6):**
1. This readback gets one independent review by a different agent.
2. #3253 is updated onto master, carry-checked, and its CI paired bench must pass §2 rules 2–4 at the exact head.
3. Then it merges under the head-sha gates. Under the owner's 13 December scope decision, that is before the 0.5.25 Deploy Release, and the merged master becomes the new 0.5.25 candidate.
