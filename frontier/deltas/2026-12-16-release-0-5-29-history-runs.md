claim: release-0-5-29-history
by: claude-code
outcome: partial
evidence: receipts/bench-release-scaling/20261215T235953Z-9b915eb78cf8 (evidence 7774b5bc, sha256 34ba3d750316356a48ed60d9a884ca0fe0fa6b4477b7d58a1914209025f9eff8); receipts/bench-release-decode-parallel/20261216T020528Z-9b915eb78cf8 (evidence d6ac58d5, sha256 f777e5ea846af4e3fb3020102a7a7c661524e4755d98072d5bb20eb8b7c26444); #3525, #3532, #3538; in-memory evidence unchanged (release-scaling/in-memory-20261215T144324Z, evidence 1cff4a59, sha256 e21cf4d0f1fa…)

**The two missing 0.5.29 History runs are recovered.** Both ran on the i9-10900K at master `9b915eb7` (the pin carrying the validators), each from a fresh ready signal and a physical start receipt: scaling 23:59:53Z to 00:10:20Z, decode-parallel 02:05:28Z to 02:11:34Z (it waited behind another session's run). Each bundle's sha256 equals its receipt. Scaling: 240 rows (8 thread counts, 10 rounds, 0.5.29, 0.5.28 and lbzip2), all successful. Decode-parallel: 160 rows (0.5.29 and 0.5.28), all successful. The older release's own driver ran both builds, as planned by bench/legacy_ab.py.

**Why the first attempt at `2308cf6e` never ran.** After #3525 the workstation refused it before any run: `needs validate-bench-release-scaling for its compiled A/B plan`. The recipes had changed against the legacy definitions without declaring a validator, and admission also refuses queue arguments to a declared validator. #3538 adds parameterised validators (`bench/release_plan_validate.py`) run once per queue row, and admits only argument sets that a queue row at the ready pin carries. That attempt is observed and was not retagged; `9b915eb7` is a fresh pin. The i9 idled from 00:10Z to 01:02Z while I held the decode-parallel signal back, to avoid a second run on the machine lock.

**Results (0.5.28's wall over 0.5.29's).** Streaming, Wikidata: 1.009 [1.003, 1.014] at 1 thread, 1.017 [1.003, 1.032] at 4, 1.023 [1.004, 1.042] at 8, 1.035 [1.024, 1.046] at 10; 2, 12, 16 and 20 within noise. Whole-output: within noise except 16 threads 1.022 [1.002, 1.043] and 20 threads 1.025 [1.009, 1.041]. Recorded under bench/release-scaling/ and bench/release-decode-parallel/ (2026-12-16-...-0.5.29); CHANGELOG [0.5.29] has the sentence.

**In-memory.** The successful in-memory evidence (release-scaling/in-memory-20261215T144324Z, sha256 e21cf4d0..., commit 13b237d2) is recorded unchanged under bench/release-in-memory/2026-12-15-...-0.5.29.

**What's next.** After this merges, check the three History views for 0.5.29 on the live site (fresh and returning profiles), and the 0.5.30 views, and take the 0.5.29 downstream `wikidata-pq` bump.
**Incidents:** none filed.
