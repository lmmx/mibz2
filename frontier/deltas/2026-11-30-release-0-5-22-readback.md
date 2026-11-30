claim: release-0-5-22
by: claude
outcome: partial
evidence: origin/evidence d8640ad3ce4b5cf89ef50e92156d6ec47d698590 (recalibrate-0522/run-20261130T030136Z.tar.gz, sha256 fef99d9a30b78cc433ddaa77cd6975031ae854cd2bf08eda4adbe82856d89e85); origin/evidence 99da5f8dd60c37ab123bb8dd59cb8c3f8e829c55 (release-preflight/20261130T035502Z.tar.gz, sha256 432233905f41420e029bde88a150f5c549a6cf6d13ecbeaea8706c962c1a4bb2); CI Benchmark 46341360671

**What was asked:** take one. `brief` put `release-0-5-22` first: the v0.5.22 preflight bundle had returned unread. Both archived tarballs' `sha256sum` agree with their sidecars.

**Pre-release i9 gate receipt (`RELEASING.md` §3.5):**
- `preflight_candidate`: `91b7d73f2986c9c6c276e658e5c742c79356a13d`
- `preflight_base`: `a9616449ed7a63d156fca2d3929b2ab876074d64`
- `preflight_evidence_commit`: `99da5f8dd60c37ab123bb8dd59cb8c3f8e829c55`
- `preflight_bundle`: `release-preflight/20261130T035502Z.tar.gz`
- `preflight_sha256`: `432233905f41420e029bde88a150f5c549a6cf6d13ecbeaea8706c962c1a4bb2`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `91b7d73f2986c9c6c276e658e5c742c79356a13d`
- `preflight_recalibration_evidence`: `d8640ad3 recalibrate-0522/run-20261130T030136Z.tar.gz (sha256 fef99d9a30b78cc433ddaa77cd6975031ae854cd2bf08eda4adbe82856d89e85)`

**§5c recalibration (registration `docs/journal/2026-11-30-recalibration-0522-registration.md` on `bench/recalibrate-0522`, frozen before data):** recipe d966f73c; its `src/`, `Cargo.toml`, `Cargo.lock` are identical to 91b7d73f (`git diff --stat` empty). Pinned 648 records, unpinned 1152, 12 rounds, i9-10900K. **THE CHOICE: none; the reference stays** at every judged count in both families (pinned 10/8/6/4; unpinned 4/6/8/10/12/16/20). Only Holm rejection: pinned 10 `8/32` on Wikidata ×4, 0.906 [0.900, 0.912], with text 1.109 [1.082, 1.137] slower, so `A FINDING, NOT ADOPTED`, exactly as the frozen prediction said it would recur (0.5.18–0.5.20's split). Every other prediction held; no VOID family. By the registration's rule the trims stay and `preflight_recalibration = completed` at 91b7d73f.

**§3.5 preflight:** `commits.txt` candidate 91b7d73f, base a9616449 (v0.5.21); `outcome.txt` VALID PASS; rustc 1.99.1 (58cf8f9c3) both arms. **Independent judge (`release_preflight.py judge … --candidate 91b7d73f… --base a9616449… --sha256 4322339…`, re-run here): PASS, valid, parity everywhere, no regressions, secondary, memory or recovery failures.** Wall ratios candidate/base [95% CI]; no primary interval lies wholly above 1:
- **Wikidata:** 1T 0.971 [0.934, 1.010], 2T 1.006 [0.995, 1.018], 4T 0.982 [0.965, 0.999] (faster), 8T 1.000 [0.993, 1.007], 10T 1.000 [0.976, 1.024], 12T 0.976, 16T 0.973, 20T 0.996 [0.952, 1.041].
- **Text:** 1T 0.932 [0.927, 0.937] (faster), 2T 1.022 [0.952, 1.097], 4T 1.009, 8T 1.011 [0.981, 1.042], 10T 0.972 [0.930, 1.016], 12T 1.019, 16T 1.055 [0.985, 1.129], 20T 0.999.
- **Secondary:** onebyte 10T 0.961, pattern 1T 0.960, runs 8T 0.976 faster; nothing wholly above 1. Max primary RSS ratio 1.013 (Wikidata 12T, +0.6 MB).

**§3.2 paired CI bench:** Benchmark 46341360671 on master 91b7d73f, `base=a9616449`, **AMD EPYC 7763**, 4 vCPUs: text 1T −7.4% (−8.5, −6.1), Wikidata 1T −2.6%, runs and onebyte −1.7..−3.5%; no cell slower beyond noise; same bytes. Its "needs more cores" resource note is answered by the i9 preflight's 8–20T cells above.
**§3.3 retention:** `Cargo.toml` byte-identical to v0.5.21; features stand as 0.5.21 reviewed them, none to go.

**What changed:** this receipt; `bench-recalibrate-0522` and `bench-release-preflight` removed from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK). Master moved 91b7d73f→HEAD only outside the performance inputs (`git diff --stat 91b7d73f origin/master -- src python Cargo.toml Cargo.lock pyproject.toml build.rs examples/ab.rs` empty).

**What's next:** `release_preflight.py verify` on master, Deploy Release `bump=patch`, crates.io/PyPI/docs.rs checks, CHANGELOG, then queue §5 `bench-release-scaling` and §5a `bench-crossover` for v0.5.22.
**Incidents:** none
**Utility:** 3 | both of 0.5.22's i9 gates are read and pass; publication can proceed.
