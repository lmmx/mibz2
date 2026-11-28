claim: release-0-5-19
by: claude-code
outcome: partial
evidence: origin/evidence 547671872822a50608fd9eebadbebf0de50992c5 (release-preflight/20261128T230830Z.tar.gz, sha256 2b13c92bf268baddfd097c170e04bcd853ac9ba16ada91a2d6c08b84da9f160d); origin/evidence 0305d8687023653cbce861d42d2ae954e435cc5f (recalibrate-0519/run-20261128T221506Z.tar.gz, sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951); recipe bench/recalibrate-0519 at 98cdd74e

**What was asked:** read back both returned i9 bundles for v0.5.19, judge them, record the §3.5 receipt and §5c disposition, and dequeue the two entries. Both sidecar digests match `sha256sum` of the archived tarballs.

**Pre-release i9 gate receipt (`RELEASING.md` §3.5 & §5c):**
- `preflight_candidate`: `00df0ba354785d6e98d492ccd14c95fe338588a6`
- `preflight_base`: `edf2ceafc292afba4312a8d38115b06cd676ba54`
- `preflight_evidence_commit`: `547671872822a50608fd9eebadbebf0de50992c5`
- `preflight_bundle`: `release-preflight/20261128T230830Z.tar.gz`
- `preflight_sha256`: `2b13c92bf268baddfd097c170e04bcd853ac9ba16ada91a2d6c08b84da9f160d`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `00df0ba354785d6e98d492ccd14c95fe338588a6`
- `preflight_recalibration_evidence`: `0305d868 recalibrate-0519/run-20261128T221506Z.tar.gz (sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951)`

**Independent judge (`release_preflight.py judge`, re-run here): PASS, valid, 12 paired rounds, byte parity on every cell, no problems, regressions, secondary or memory failures.** Wall ratios candidate/base [95% CI]:
- **Wikidata:** 1T 1.018 [0.978, 1.061], 2T 0.990, 4T 1.001, 8T 0.996 [0.988, 1.005], 10T 0.994 [0.980, 1.009], 12T 0.993, 16T 1.001, 20T 1.013 [0.976, 1.050]. No change at any count.
- **Text:** **1T 0.983 [0.974, 0.992]** (RSS −1.8 MB), 2T 0.958 [0.907, 1.011], 4T 0.986, 8T 1.006, 10T 1.021 [0.991, 1.052], 12T 0.988, 16T 0.980, 20T 0.993. No regression.
- **Secondary, 1T only:** `runs` **0.859** (RSS −18%), `onebyte` **0.900** (RSS −13%), `pattern` **0.942** (RSS −25%), `records` 0.991. Every 8T/10T secondary cell within [0.996, 1.006]. Max RSS ratio 1.018 (Wikidata 20T, +0.8 MB).
- **Scores the cold reading's prediction** (2026-11-28-release-0-5-19-cold-reading.md): no change at 2T+, gains only on sub-4 MiB 1T inputs. It held. The CI flag on Wikidata 1T (+1.8%) did not reproduce as a regression on the i9 (interval spans 1).

**§5c recalibration (audited from the bundle):** pinned 648/648 rows, unpinned 1152/1152 (every row on CPUs 0–19; `Cpus_allowed_list: 0-19`; `pin.txt` = 98cdd74e, `commit.txt`: src/Cargo.* of 00df0ba3). Neither family VOID (the multi-ref scorer ported in #1353 fixed 0.5.18's unpinned field mismatch). No `ADOPTS` cell in either family; `THE CHOICE` is "none; the reference stays" at every judged count (pinned 4/6/8/10, unpinned 4/6/8/10/12/16/20). **Shipped trims stay.** The registration's frozen prediction scores correct: pinned 10T `occ-8-32` recurs as `A FINDING, NOT ADOPTED` (Wikidata 0.919 [0.896, 0.942], text 1.095 [1.078, 1.111], RSS 1.07–1.09). The IMC DRAM diagnostic failed to count (paranoid setting); it decides nothing.

**§3.3 retention:** unchanged from the prep delta (Cargo.toml byte-identical to v0.5.18).

**What changed:** this receipt; `bench-recalibrate-0519` and `bench-release-preflight` removed from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK).

**What's next:** merge this, run `release_preflight.py verify` on master (`src/`, `Cargo.*`, `python/` must still equal 00df0ba3's), dispatch Deploy Release (`bump=patch`), verify crates.io/PyPI/docs.rs, queue `bench-release-scaling` and `bench-crossover` for v0.5.19, CHANGELOG PR. The stabilisation deferral of performance-input merges lifts only after the tag.
**Incidents:** none
**Utility:** 3 | the release's last evidence gate is read and passes; publication is unblocked.
**Calibration:** 2026-11-28-release-0-5-19-cold-reading.md | 3 | its pre-registered prediction matched the i9 exactly.
