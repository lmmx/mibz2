claim: default-a5a6a-fast-build
by: claude-code
outcome: partial
evidence: origin/evidence 096ccb6b bench-a6a-v2-transfer-i9/20261207T024646Z-16bdcc0c3f87-batch-0002.tar.gz sha256 1b34e4d3…a7f34f; 288ecfad bench-a6a-v2-transfer-i9-text/20261207T025603Z-16bdcc0c3f87-batch-0002.tar.gz sha256 26a5a371…33e2d5; research/composition-probes/a6a-v2-transfer/data/i9_score_16bdcc0c.md

**Frozen verdict: GAIN** (research/composition-probes/a6a-v2-transfer/README.md, rule frozen before data). Both final bundles verified against their receipts' SHA-256, then `verify_bundle` and `verify_grid` passed (one output hash per panel; 24 paired rounds; no overrun; Wikidata 3 batches 02:46–03:13Z, text 02:56–03:16Z, i9-10900K, unpinned).

On the physical i9, the guarded A6a V2 cuts the shipped default decoder's Wikidata wall time at every multi-threaded count:

| Wikidata | wall cand/base | CPU | peak RSS |
|---|---|---|---|
| 4T | 0.9213 [0.8740, 0.9711] | 0.9339 | 0.9994 |
| 8T | 0.9216 [0.8555, 0.9928] | 0.9038 | 0.9812 |
| 10T | 0.9633 [0.9410, 0.9861] | 0.9507 | 0.9869 |
| 12T | 0.9417 [0.9265, 0.9572] | 0.9387 | 0.9859 |

Wikidata 1T is 1.0000 [0.9738, 1.0269] but inconclusive under the rule: its A/A (in-`ab` candidate against the separately built candidate) is 0.9365 [0.9150, 0.9586], a cross-executable offset at one thread only. Text is neutral at every count (0.993–1.004, every interval spanning 1). No cell harms; no peak RSS above 1.10.

This agrees with the void 3 December screen's ineligible contrasts (Wikidata 8T 0.924) and with the VM CPU signal. CI's paired bench at the same head (Xeon Platinum 8573C, 4 cores, 1/2/4 threads) shows no primary loss and no primary gain beyond noise (Wikidata 4T −1.8% (−3.9%, +0.4%); text 4T −2.5% (−7.2%, +2.3%)). Its secondaries are within ±5%: pattern, random and runs are faster at 1T; text 4T peak RSS is −3.6%.

**Decision:** #2663 is not merged on this evidence. The README registered this screen as comparative development, with CI's paired bench remaining the acceptance. RULES C3/C5 keep target-machine viability apart from adoption through CI, and CI at 1–4 threads does not show §2's primary gain beyond noise. Reading this screen as adoption after its data would move the measuring stick (C2). The adoption-bound route is a separately registered i9 **transfer confirmation** (cooperative purpose `transfer-confirmation`, which points to C6). Its adoption rule is the standing §2 rule applied to the i9, frozen and independently reviewed before data, with primary panels plus guards. This is a declared confirmation of a positive screen, not a retry of a failed gate.
**Adoption registration and dispatch (03:59Z):** `ADOPTION.md` and the four `bench-a6a-v2-adopt-i9{,-text,-runs,-pattern}` panels were frozen before data. They received one independent C6 review with one targeted correction (review 6215314412, no blocking issue at `e1987dc1`). The first round found three blockers, all fixed: the missing `ADOPTION.md`, a primary loss able to hide behind an unreadable cell, and a weak plan-identity check. Queue rows #2696. `ready/` was requested for all four at `e1987dc1`.

Jobs not waited for at `e1987dc1`, with their reasons:
- `rust` and `miri` were still running. Their inputs (`src/`, `Cargo.*`, `examples/`, tests) are byte-identical to `16bdcc0c`, where both passed (`git diff --name-only 16bdcc0c e1987dc1` lists only `bench/cooperative/*.json`, `frontier/*` and `research/*`).
- `build` (site) is red on `docs/scripts/test_check_prose.py`, which fails identically on master `5acd1c98`.

Every other job was green at `e1987dc1`.
**Utility:** 3 | the first valid physical wall evidence for A6a V2: a 4–8% Wikidata gain at shipped thread counts on the target machine, with text unharmed.
**Incidents:** none
