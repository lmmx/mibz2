claim: release-0-5-23
by: claude
outcome: blocked
evidence: origin/evidence d82e1a34 (release-preflight/20261130T141350Z.tar.gz, sha256 1b074865def0b0ce4d41b94aa81688df314cc75af77888d6b3955dc65becb029); origin/evidence 25310d9a (recalibrate-0523/run-20261130T132030Z.tar.gz, sha256 45b22a479b001e955a512818a72f0a9ea6e47e6e024558ec9191d6f91fe088c9)

**What was asked:** take one. Both v0.5.23 i9 bundles had returned unread; each tarball's `sha256sum` agrees with its sidecar.

**§3.5 pre-release i9 gate: VALID FAIL. Publication is blocked.**
- `preflight_candidate` d025effb6ea7f07034d99a8152d927a91426ffae; `preflight_base` 88178376434fea67bcdb08db1eecc4f73f2ed1f6 (v0.5.22); `commits.txt` agrees.
- Independent re-run: `release_preflight.py judge … --sha256 1b074865…` gives `FAIL: primary wall regression on text @ 10T: 1.0390 [1.0010, 1.0785] (lo95 > 1.0)`. The bundle's own `outcome.txt` also reads VALID FAIL.
- Wall ratios, candidate/base [95% CI]:
  - **Text:** 1T 1.002, 2T 1.021 [0.968, 1.077], 4T 0.994, 8T 1.019 [0.994, 1.045], **10T 1.039 [1.001, 1.079]**, 12T 0.991, 16T 0.994, 20T 1.005. 8T and 10T both lean slower, with CPU 1.021 at each.
  - **Wikidata:** 1–4T neutral; 8T 0.892 [0.883, 0.902], 10T 0.888, 12T 0.931, 16T 0.933, 20T 0.926. This is #1775's gain, reproduced.
  - **Secondary:** onebyte 10T 1.018 [1.002, 1.033] and pattern 10T 1.024 [1.001, 1.048] are wholly above 1 too, but the judge doesn't fail on them (small absolute times, under 15 ms). Records 8T is 0.993. RSS is within ±1 MB on primary cells, except Wikidata 4T at −3.2 MB.
- **It is consistent with the §3.2 CI diagnostic** in the handoff: open route 1T text 1.024 [1.018, 1.031] slower. #1775's C6 judged text only at 1T and 8T, so 10T was never gated before.
- **No repeat run of d025effb** (§3.5: a repeat must not chase a pass).

**§5c recalibration** (registration `docs/journal/2026-11-30-recalibration-0523-registration.md` on `bench/recalibrate-0523`, frozen before data; recipe d491f020, 648 pinned and 1152 unpinned records, 12 rounds):
- **THE CHOICE is none: the reference stays** at every judged count in both families. No ADOPTS and no VOID family.
- **Holm rejections:**
  - pinned 10T `8/32`, Wikidata 0.923 [0.921, 0.926] with text 1.114 slower: `A FINDING, NOT ADOPTED`. As predicted, it shrank from 0.5.22's 0.906.
  - pinned 4T `3/12`, Wikidata 0.857 with text 1.015 slower: also `A FINDING, NOT ADOPTED`. This one wasn't predicted.
- **The result is recorded but not usable:** `preflight_recalibration = completed` at d025effb holds only for that pin. A repaired candidate changes worker cost, so §5c re-runs on it.

**What changed:**
- **This receipt.**
- **The queue:** `bench-recalibrate-0523` and the d025effb `bench-release-preflight` entries are gone from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK).
- **`release-0-5-23` → `blocked`,** with `depends_on = ["lane-walk-text-regression-repair"]`.
- **New claim `lane-walk-text-regression-repair` (P1, open).** It repairs or reverts the walk, then puts a new candidate through recalibration and preflight. Its leading hypothesis: `lanes::fits` takes all narrow blocks with at least 256 rows, so it also replaced the single-chain forward walk below 65 536 rows. Text blocks may live there.

**What's next:** take `lane-walk-text-regression-repair`. Start with the VM open-route diagnostic at 1T, then a row-threshold arm. Until a candidate passes, don't publish 0.5.23.
**Incidents:** none
**Utility:** 3 | the release gate caught a real text regression at 10T before publication. The repair has a precise target.
