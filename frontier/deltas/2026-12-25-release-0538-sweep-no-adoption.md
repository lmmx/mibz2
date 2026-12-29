claim: release-0-5-38
by: claude-code
outcome: partial
evidence: origin/evidence 3a39986b2fb844c69a4940f2d97796f18d5e305b recalibrate-0537-r3/run-20261225T151210Z.tar.gz, SHA-256 3adb407fac39a6279b4842f7347d33761e7e40984d5e297bf76f419632bb1352 (recomputed, equal to the receipt), attempt bench-recalibrate-0537-r3/20261225T151205Z-1167b7d6c46f, commit.txt 1167b7d6c46f031a12facd7c44b9ec3266155620; paired Benchmark run 51804438725

# 0.5.38's §5c sweep adopts nothing, and the paired Benchmark flags no loss

**Sweep.** `bench-recalibrate-0537-r3` (registration `docs/journal/2026-12-25-recalibration-0538-registration.md`) ran on the i9-10900K from 15:12Z to 16:27Z, exit 0, finished, no VOID. The reference stays at every count in the pinned, unpinned and dispatch families, so no trim changes.

- **Findings, not adopted.** At 6 pinned threads both neighbours of the shipped 5/20 gain on Wikidata x4 and lose on text: 4/16 at 0.9625 [0.9489, 0.9763] and 1.0179 [1.0019, 1.0341], 6/24 at 0.9783 [0.9667, 0.9901] and 1.0427 [1.0148, 1.0713].
- **In-memory against streaming.** On Wikidata x4 the streaming path over the same bytes takes 1.10 to 1.17 of the in-memory reader's time from 10 to 20 threads. At `24c75b11` it took 1.16 to 1.24. The gap closed by about 5% at each count, which fits #4025's gain over a file. The two sweeps are separate runs.

**Predictions.** Nothing adopted, as predicted. One idea behind them was wrong: a cheaper scanner did not favour another worker. At 10 pinned threads 7/28 went from 1.0035 to 1.0107 [1.0026, 1.0189] of 6/24 on Wikidata x4, away from adoption, and 8/32 at 12 unpinned read 1.0462 [1.0079, 1.0860], outside the 2% predicted. The text losses fell in the predicted 4% to 15%.

**Memory-controller diagnostic.** It failed to count, as in earlier sweeps, and decides nothing.

**Paired Benchmark** against v0.5.37, on a 4-core AMD EPYC 7763: no corpus slower beyond noise at 1, 2 or 4 threads.

- Wikidata at 2 threads −1.2% (−2.0%, −0.4%), with peak memory 10.5% lower there and 8.6% lower at 4.
- `pattern` at 4 threads +1.1% (−3.4%, +6.0%) and `random` +1.3% (−3.8%, +6.7%). Neither flag on #4025 shows here, and neither is cleared by it.

**Checks on the candidate.** Every check run at 1167b7d6 passed, Miri and the site included. Two earlier site runs were cancelled in the queue before any job started, displaced by site runs for the same commit.

**Next:** the release chain is armed (#4081), and signals the section 3.5 preflight.

incidents: none
