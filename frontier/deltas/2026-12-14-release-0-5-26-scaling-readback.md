claim: release-0-5-26-history
by: claude-code
outcome: partial
evidence: §5 release scaling: receipt bench-release-scaling/20261214T152308Z-1aa8480793b0, evidence commit 263b702b104c63b15714ef00d1ae1240f8d273a6, release-scaling/run-20261214T152314Z.tar.gz sha256 aff3c1ee86d4b56f0ec876ccbaca6e7c6de325bca4efa03415a5b7869bceb823 (receipt and .sha256 sidecar match); §5a crossover: receipt bench-crossover/20261214T153426Z-1aa8480793b0, evidence commit 282addba1fc1d73279fee8f7f6b9af7abefcd88f, crossover/run-20261214T153431Z.tar.gz sha256 7bb2ec4c0a1082765bb707daa40a3f3619ab2a49af72df0c76906818ceb9dab0 (receipt and sidecar match); both commit.txt 1aa8480793b086a26ffe10a29a7dc7b3378e2728 (v0.5.26 and py-0.5.26)
verdict: 0.5.26 recorded against 0.5.25 on History (Wikidata 4T faster beyond noise; every other count neutral); team threshold not moved

**§5 release scaling, 0.5.26 against 0.5.25.** The run is on the i9-10900K, Wikidata x1, with 10 paired rounds. `meta.json` names the arms `0.5.26`, `0.5.25` and `lbzip2 2.5`. There are 240 rows, one output hash per thread count, and no errors. The `recorded/` directory is imported unchanged as `bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.26/`. The run times the streaming reader (`BzReader::parallel`) only.

Ratios are 0.5.25 / 0.5.26 (paired geometric mean, 95% interval); above 1 means 0.5.26 is faster.

| threads | wall | CPU | 0.5.26 MB/s | 0.5.25 MB/s |
|--:|--:|--:|--:|--:|
| 1 | 1.014 [0.970, 1.059] | 1.014 [0.971, 1.059] | 612 | 602 |
| 2 | 0.998 [0.971, 1.027] | 0.994 [0.978, 1.009] | 979 | 982 |
| 4 | 1.494 [1.455, 1.533] | 1.463 [1.435, 1.491] | 2416 | 1616 |
| 8 | 1.000 [0.992, 1.009] | 1.000 [0.994, 1.006] | 4452 | 4443 |
| 10 | 0.999 [0.983, 1.016] | 0.999 [0.987, 1.012] | 4691 | 4670 |
| 12 | 1.053 [0.975, 1.138] | 1.023 [0.940, 1.114] | 4275 | 4166 |
| 16 | 0.993 [0.923, 1.068] | 0.990 [0.947, 1.035] | 4249 | 4271 |
| 20 | 1.006 [0.968, 1.046] | 1.005 [0.957, 1.054] | 4254 | 4228 |

The 4-thread step is the pinned-4 lazy 3/12 plan (#3312). Its peak RSS is 33 MB against 0.5.25's 66 MB. 0.5.26's peak is 4.69 GB/s at 10 threads (0.5.25: 4.67 GB/s). Whole-output first-touch (#3294) changes `decode_parallel`, not this arm, so it has no effect here; History now shows it in its own section (#3347).

**§5.4 within mode** (`bench/clock_modes.py analyze`): at 4 threads the wall-only classifier puts every 0.5.25 round in `slow` and every 0.5.26 round in `fast`, so no within-mode ratio can be estimated. This is the same situation as 0.5.25's 8 and 10 threads. Three things corroborate the step:
- the position-stratified ratios are consistent (1.47, 1.48, 1.55);
- the CPU ratio moves with it (1.463);
- the §3.5 pre-release gate, a different harness, measured Wikidata 4T 0.6702 [0.6546, 0.6861] new/old at the release candidate 87364978. Its inverse is 1.492.
No other cell moves.

**§5a crossover at 1aa84807** (arm / shipped wall): `team2` 1.490–5.523 and `team3` 2.294–3.594. Every team interval lies wholly above 1 at every count, so under the frozen §5a rule the threshold does **not** move. `workers-w` reads 1.492 at 4T: the forced-workers arm runs eager workers, so it shows #3312's step from the other side. It is 0.976 [0.941, 1.013] at 5T, 1.616 and 1.723 at 6–7T (the harness gap already recorded for 0.5.25), 1.014–1.067 at 8–10T, and 1.113–1.189 above 10, where SMT applies and the figures are reported only.

**Architecture panel: not run.** As at 0.5.25, the dense-anchor contrast failed to build: `cargo build --release --locked` in its driver refused to update a lock that is stale after the version bump. This is reported only, and the plan panel stands. That lock still needs the #3309-class repair before the next crossover.

**Utility:** 2 | the shipped release's measured scaling reaches History readers, with the streaming reader and decode_parallel shown apart.
