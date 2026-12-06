# OpenLF rescue: physical i9 transfer (investigation record)

Investigation `decoder-composition--openlf-rescue-i9-transfer`. This is an append-only record. The frozen rule is not here: it lives at the ready pin.

## Ready pin

- Commit `0ff7b640c45fded97a080d470c2910e4b99b39c1`, the head of #2453 (branch `bench/openlf-rescue-transfer`), CI green at that exact head.
- Frozen registration: `docs/journal/2026-12-03-openlf-rescue-transfer/registration.md` at the pin. The driver, scorer and recipe at the pin are `bench/openlf-rescue-transfer/{run.sh,screen.py,src/main.rs,physical-source-pins.json}` and `.just/openlf-rescue-transfer.just`.
- Recipe `bench-openlf-rescue-transfer`. One attempt with a 2,400 s whole-run cap and no automatic retry.

## Why a not-for-merge pin

The PR's own claim card (`openlf-rescue-i9-transfer`) was never on master. As of 6 December, master already has 12 open claims, which is `max_open_claims`, so `frontier.py check` asks for any new card to be left at `idea`. An `idea` card's implementation waits on admission, and that would leave this prepared run stranded indefinitely. The run needs nothing from master except a queue row: the runner checks out the tagged commit. It therefore proceeds as a programme investigation with #2453's head as its ready pin, as #2506 does for U9/U10. Nothing about the recipe, the registration or the decision rule changed.

## Review at the pin (6 December)

The review is https://github.com/lmmx/mibz2/pull/2453#pullrequestreview-6211665048. It verified:
- All 15 source pins match.
- Thread accounting is correct. The shipped arm uses `budget-3` plus 3 reserved threads. Research arms use `budget-1` plus the caller. Budget 1 runs sequentially in every arm.
- The complete-grid, parity and VOID gates hold, and the A/A and contrast indices are right.
- The adapter contains no unsafe code.

One non-blocking note: warmups use a fixed 120 s child timeout outside the 1,200 s measurement deadline. They remain bounded by the 2,400 s whole-run cap.

## Readback

1. Verify the bundle's SHA-256 on `evidence`.
2. Check out `0ff7b640…`.
3. Run `python3 bench/openlf-rescue-transfer/screen.py <bundle-dir> --score`.
4. Record the TRANSFERS, REGRESSES or INCONCLUSIVE verdict, or VOID, with full costs. Then record the disposition: port assessment, scoped repair or defer.

#2422's REGRESSES verdict and #2442's VM findings stay immutable.

## Readback (6 December, 18:3xZ): VOID

**Bundle.** `origin/evidence` commit `b04dace5c13909d7de5146d0fb126c38fb410816`, `openlf-rescue-transfer/run-20261206T161254Z.tar.gz`, 66,503,029 bytes. SHA-256 `c3fc4c889588f49f9d574303cd3051f1c76df90f1d4a7ccc7cd3cc20bd9b317b`, recomputed and matching the sidecar and the evidence receipt (`10589b06`). Attempt `bench-openlf-rescue-transfer/20261206T161249Z-0ff7b640c45f`, one attempt, completed with an `ended` receipt (`01b5446a`).

**Scoring at the pin.** `python3 bench/openlf-rescue-transfer/screen.py <bundle> --score` from a clean worktree at `0ff7b640` refuses with `the attempt was VOID or incomplete; preserve its disposition`. The bundle's `outcome.txt`, written by the runner, reads `VOID: A/A median differs by more than 3%; preserve all rows`.

**Why VOID.** The grid itself is complete: 900 timed rows (20 cells × 5 arms × 9 rounds) and 100 parity receipts, each cell's five arms producing one SHA-256. The frozen validity rule requires every A/A paired median (`v4-b`/`v4-a`) inside [0.97, 1.03]. One of 20 cells falls outside it: the secondary guard `pattern/8`, median 0.9637 (95% CI 0.905–1.026), absolute medians 6.24 ms vs 5.86 ms per pass at a frozen repetition count of 20. The next-closest is `onebyte/8` at 0.9721, also a sub-4 ms guard. All 10 primary A/A cells lie in 0.991–1.012. The rule has no primary-only or microcell exception, so the attempt is **VOID**. The rule is not reinterpreted here.

**Descriptive rows (not evidence, no verdict).** These are the pinned `analyse(..., enforce_aa=False)` paired median wall ratios (candidate `M2_lf_w8inl_dual2inl` ÷ base) with 95% CIs. They are recorded so the disposition below is auditable, not as a result:

| primary cell | vs V4-a (matched) | vs dense `C2_v2_dual2inl` | vs shipped `BzReader` |
|---|---|---|---|
| wikidata/1 | 0.933 (0.926–0.940) | 1.036 (1.026–1.045) | 0.868 (0.847–0.890) |
| wikidata/4 | 0.953 (0.933–0.973) | 1.055 (1.036–1.074) | 0.579 (0.563–0.596) |
| wikidata/8 | 0.988 (0.976–1.001) | 1.042 (1.031–1.053) | 1.843 (1.820–1.868) |
| wikidata/10 | 1.002 (0.985–1.019) | 1.037 (1.026–1.049) | 1.637 (1.608–1.666) |
| wikidata/12 | 1.000 (0.985–1.015) | 1.025 (1.013–1.037) | 1.440 (1.394–1.487) |
| text/1 | 0.967 (0.947–0.987) | 0.912 (0.880–0.945) | 1.307 (1.279–1.335) |
| text/4 | 0.987 (0.980–0.993) | 0.896 (0.890–0.903) | 0.644 (0.630–0.657) |
| text/8 | 1.008 (1.003–1.013) | 0.941 (0.930–0.953) | 1.246 (1.223–1.270) |
| text/10 | 0.991 (0.978–1.005) | 0.943 (0.934–0.952) | 1.160 (1.139–1.182) |
| text/12 | 0.988 (0.969–1.007) | 0.931 (0.893–0.970) | 1.129 (1.086–1.175) |

RSS ratios on primary cells: vs V4-a 0.99–1.03; vs dense, wikidata 1.01–1.08 (growth at 10/12 threads 6.7–8.0%), text 0.84–0.98; vs shipped 0.91–1.46 (text/4 +46%, wikidata/10–12 +13–16%).

If the frozen classification were applied to these rows counterfactually, the rescue would REGRESS against dense (every wikidata lower CI > 1) and against shipped (wikidata/8–12, text/1 and text/8–12 lower CIs > 1). Its paid wall benefit over V4-a would appear only at 1–4 threads (wikidata/1 −6.7%, wikidata/4 −4.7%, text/1 −3.3%, records/random 1T −10–11%) and vanish from 8 threads. That counterfactual is not a verdict. It does show that the question's second half, a high-concurrency advantage, has no support in these rows. At 8–12 threads, shipped is 1.13–1.84× faster on both primary corpora, and dense is faster on wikidata at every budget.

**Disposition: defer, no rerun.** The frozen recipe allows one attempt and no rerun. A valid re-measurement of the same arms would at best convert these descriptive rows into a REGRESSES verdict; it could not produce TRANSFERS, because the dense and shipped contrasts sit far outside any A/A-sized noise band. So no port assessment follows. A scoped repair is not justified on this evidence either: the 1–4 thread gain over V4-a is real in direction, but dense `C2_v2_dual2inl` already beats the rescue on wikidata at every budget. Any future OpenLF work needs a distinct mechanism that addresses the wikidata high-concurrency deficit, not an unchanged retry of `M2_lf_w8inl_dual2inl`. #2422's REGRESSES and #2442's VM findings stand unchanged.

**Method note for future recipes.** The A/A gate applies the same ±3% band to 3–6 ms guard cells (`pattern/8`, `onebyte/8`) as to 0.4–1.4 s primary cells. The frozen repetition formula `min(64, max(1, ceil(0.2 / fastest_wall)))` targets about 0.2 s per sample. At a 6 ms pass that is 20 repetitions, and its A/A CI was still ±6%. A recipe that wants guards should either raise the per-sample target for sub-10 ms cells or scope the A/A validity gate to primary cells, and freeze that choice before the run. This is a recommendation for the next registration, not a change to this one.
