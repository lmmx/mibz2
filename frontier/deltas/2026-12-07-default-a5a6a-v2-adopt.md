claim: default-a5a6a-fast-build
by: claude-code
outcome: done
evidence: origin/evidence fd7a87a0 (Wikidata), 3c7c00c1 (text), a2263eb8 (runs), dd1b4266 (pattern), bench-a6a-v2-adopt-i9{,-text,-runs,-pattern} at e1987dc1, all sha256-verified; research/composition-probes/a6a-v2-transfer/data/i9_adopt_e1987dc1.md

**Frozen C6 verdict: ADOPT** (`research/composition-probes/a6a-v2-transfer/ADOPTION.md`, frozen and independently reviewed before data, review 6215314412). All four final bundles were verified against their receipts' SHA-256, then `verify_bundle`, `verify_grid` and the committed-plan identity check passed. The panels ran unpinned on the i9-10900K from 04:01Z to about 04:25Z.

The guarded A6a V2 makes the shipped default decoder faster on Wikidata at every multi-threaded count it judged, and does not slow text:

| corpus | 4T | 8T | 10T | 12T |
|---|---|---|---|---|
| Wikidata wall | 0.8968 [0.8390, 0.9585] | 0.9468 [0.9246, 0.9696] | 0.9699 [0.9426, 0.9980] | 0.9459 [0.9303, 0.9618] |
| text wall | 0.9938 [0.9755, 1.0125] | 0.9960 [0.9785, 1.0139] | 1.0016 [0.9872, 1.0162] | 0.9804 [0.9640, 0.9972] |

- **1 thread:** text is 1.0098 [0.9959, 1.0240]. Wikidata 1T is unreadable (A/A 0.9456) and shows no loss, at 0.9957 [0.9738, 1.0181].
- **Guards:** runs and pattern are within 0.988–1.0001 at 1T and 8T, the only listed loss being runs 1T at 1.0001.
- **Memory:** peak RSS is at most 1.0065.
- **CPU (diagnostic):** guard CPU is +2–3%; Wikidata CPU is −5% to −9% at 4–12 threads.
- **Agreement:** this replicates the screen (Wikidata 0.921–0.963 at 4–12T).

**Integration.** #2663 is updated onto master. Its default-build inputs differ from the measured pins only by feature-gated research (#2668, #2669, both ledger `experimental`). It adds no `unsafe`. The ledger row is added. The merge waits for CI's paired bench at the exact integration head to pass PERFORMANCE-POLICY §2 rules 2–4, as ADOPTION.md requires. The frozen VM clause-3 STOP of 2 December stands as recorded; this adoption is through §2 on the target machine (§2b).
**Next:** read back the post-merge release need. This is default-path software, so a release becomes due and the RELEASING §3.5 i9 gate applies to the candidate.
**Incidents:** none
**Utility:** 3 | ships a 3–10% Wikidata wall-time cut at 4–12 threads in safe Rust, adopted on target-machine evidence with no primary or guard loss.
