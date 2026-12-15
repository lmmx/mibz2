claim: release-0-5-28-history
by: claude-code
outcome: done
evidence: live https://lmmx.github.io/mibz2/benchmarks/history/ after the production deploy (live asset showed the 0.5.28 records at 11:21Z); Playwright check in a fresh profile and in a returning profile seeded with 0.5.27's remembered runs (`mibz2-bench` localStorage); readbacks in 2026-12-15-release-0-5-28-in-memory-readback.md (#3427) and 2026-12-15-release-0-5-28-scaling-readback.md (#3428)

**Verified live** (the owner's direction #3425: "verify all three History results"):
- **Release scaling** opens on "0.5.28 against 0.5.27 · 2026-12-15 · i9-10900K".
- **Whole-output decode_parallel** opens on "0.5.28 against 0.5.27".
- **In-memory reader** opens on "0.5.28 · release run".
- All three hold in both the fresh and the returning profile. Switching ws → dp → im → dp → ws keeps each view's own run, and the console shows no errors.

**All three §5 results** are verified (SHA-256 against receipt and sidecar), recorded and shown: `bench/release-scaling/…-0.5.28/`, `bench/release-decode-parallel/…-0.5.28/` and `bench/release-in-memory/…-0.5.28-in-memory/`. The CHANGELOG [0.5.28] section carries the release-scaling sentence, with the 2T streaming (0.969) and 10T `decode_parallel` (0.974) cells disclosed, both reported and not dispositioned.

**Downstream bump (§6.2), handed off:** lmmx/wikidata-pq#239 (mibz2 0.5.7 → 0.5.28; `cargo check --locked` passes). It merges under that repository's PR-tier bench rule, which is its CI's decision, not this claim's. It supersedes that repository's unmerged #238 (0.5.14), which is left for the owner. A harness-appended footer in its PR body is re-added on every edit, against that repository's CLAUDE.md; it is left for the owner.

**Observation for whoever next releases:** the production site deploy was starved for about 45 minutes (10:35–11:21Z). Swarm merges arrived about once a minute, and each master push cancelled the previous deploy. Records on master are not live until merges pause.

**Utility:** 2 | 0.5.28's release record is complete and visible on History.
**Incidents:** none
