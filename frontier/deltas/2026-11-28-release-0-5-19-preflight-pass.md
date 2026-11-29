claim: release-0-5-19
by: claude-code
outcome: progress
evidence: origin/evidence 547671872822a50608fd9eebadbebf0de50992c5 (release-preflight/20261128T230830Z.tar.gz, sha256 2b13c92bf268baddfd097c170e04bcd853ac9ba16ada91a2d6c08b84da9f160d); origin/evidence 0305d86 (recalibrate-0519/run-20261128T221506Z.tar.gz, sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951); both digests recomputed and matching their sidecars

**What was asked:** read back and judge the returned §3.5 i9 preflight and §5c recalibration bundles for the 0.5.19 candidate, record the receipt, and dequeue both entries.

**Pre-release i9 gate receipt (RELEASING §3.5, §5c):**
- `preflight_candidate`: `00df0ba354785d6e98d492ccd14c95fe338588a6`
- `preflight_base`: `edf2ceafc292afba4312a8d38115b06cd676ba54`
- `preflight_evidence_commit`: `547671872822a50608fd9eebadbebf0de50992c5`
- `preflight_bundle`: `release-preflight/20261128T230830Z.tar.gz`
- `preflight_sha256`: `2b13c92bf268baddfd097c170e04bcd853ac9ba16ada91a2d6c08b84da9f160d`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `00df0ba354785d6e98d492ccd14c95fe338588a6`
- `preflight_recalibration_evidence`: `0305d86 recalibrate-0519/run-20261128T221506Z.tar.gz (sha256 adaff8014e20237d11bb7fbeac9c6a25f699236fa9306bbeb9c359e57bb30951)`

**Judge (`release_preflight.py judge --candidate 00df0ba3 --base edf2ceaf`): VALID PASS.** 12 paired rounds, byte parity on every cell; no regression, secondary, memory or problem entries.
- Wikidata vs v0.5.18, every interval straddles 1: 1T 1.0183 [0.978, 1.061], 2T 0.9895, 4T 1.0011, 8T 0.9961 [0.988, 1.005], 10T 0.9943, 12T 0.9931, 16T 1.0007, 20T 1.0125 [0.976, 1.050].
- Text: 1T 0.9830 [0.974, 0.992] (−1.7%, RSS −1.8 MB); 2T..20T all straddle 1 (10T 1.0213 [0.991, 1.052] the widest).
- Secondary: `onebyte` 1T 0.8998 [0.880, 0.920] (−10%, RSS −4.2 MB), `pattern` 1T 0.9420 (−5.8%, RSS −25%), `records` 1T 0.9911; max secondary wall 1.0061, max RSS ratio 1.018.
- This is the cold reading's pre-registered prediction (2026-11-28-release-0-5-19-cold-reading.md): no change at ≥2T, Wikidata 1T within noise, gains only on sub-4 MiB 1T inputs. The CI flag at Wikidata 1T (+1.8%) does not appear as a disjoint slowdown on the i9.

**§5c recalibration (registration docs/journal/2026-11-28-recalibration-0519-registration.md on bench/recalibrate-0519, rule frozen before data):** `commit.txt` 98cdd74e, `pin.txt` src/Cargo at 00df0ba3, `Cpus_allowed_list 0-19`. Pinned 648/648 rows and unpinned 1,152/1,152, no VOID in either family (0.5.18's unpinned field-format VOID is gone).
- Pinned: no ADOPTS at 10/8/6/4T. The one finding is pinned 10T `occ-8-32`: Wikidata-x4 0.9187 [0.896, 0.942] (Holm p 6.4e-06) but text 1.0945 SLOWER, memory 1.07: A FINDING, NOT ADOPTED, as predicted in §2 of the registration (0.5.18: −8.9% / +6.4%).
- Unpinned: no ADOPTS at 4/6/8/10/12/16/20T; "the reference stays" at every count.
- Rule outcome: trims stay; `src/parallel.rs` unchanged; no C6 trim PR, no preflight re-run.

**Candidate freshness:** `git diff --name-only 00df0ba3 origin/master` lists 103 paths, none performance-relevant under `is_non_performance_path`.

**What changed:** this receipt; `bench-recalibrate-0519` and `bench-release-preflight` (00df0ba3) removed from `bench/workstation-queue.txt` (`test_workstation_queue.py` OK).

**What's next:** after merge, `release_preflight.py verify` on master, then Deploy Release (`bump=patch`), registry checks, post-tag `bench-release-scaling` and `bench-crossover`, CHANGELOG 0.5.19 with the numbers above.
**Incidents:** none
**Utility:** 3 | unblocks publication of the P1 release.
**Calibration:** 2026-11-28-release-0-5-19-cold-reading.md | 3 | its pre-registered i9 prediction (no change at ≥2T, Wikidata 1T within noise, gains only on sub-4 MiB 1T inputs) held cell for cell.
