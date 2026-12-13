claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: owner decision 2026-12-13 "0.5.25 scope — OutScratchFlat in production with the packaging repair" (docs/journal/decisions.md); master 628eb52d; workstation receipts at 21:49Z

**Owner scope:** 0.5.25 = packaging repair (#3252) + OSF default-on (#3253), subject to OSF's adoption passing. No gate waived; no running job interrupted.

**State at 21:49Z (fresh `frontier.py workstation`):**
- `bench-recalibrate-0525` @ cec88ab8 (decoder 628eb52d): evidenced, bundle recalibrate-0525/run-20261213T203939Z (sha256 39bac95c…). Its verdict is not yet read back.
- `bench-release-preflight` @ 628eb52d vs v0.5.23: running since 21:32Z, ETA 22:32Z. It is not to be interrupted.
- `bench-osf-adopt-i9{,-text,-runs,-pattern}` @ ready 2c853c44 (candidate a3b9f3e2 vs master b29a2686): the next outstanding rows, about 50 min in total. They are already the release-critical next step, with no reordering needed.

**Adoption evidence transfers to the current base.** Between b29a2686 (OSF panels' base) and 628eb52d, nothing changed in `src/`, `Cargo.lock`, `build.rs`, `python/` or `pyproject.toml`. `Cargo.toml` differs only in its packaging `exclude` list (#3252), and master has no performance-path change after 628eb52d. OSF's verdict therefore applies to #3253 rebased on current master, with no rerun (RELEASING §3.5: only verified non-performance metadata changes may reuse a result).

**Shortest valid route to the combined release:**
1. Let the 628eb52d preflight finish. Read back both the recalibration and the preflight at 628eb52d: they are the fallback release's gate evidence and the recalibration's ordinary C2 record.
2. Read back the OSF panels under ADOPTION.md as frozen, with the CI paired bench of #3253 at its exact head, and give an independent review of the readback where C6 requires it.
3. On ADOPT, merge #3253 onto current master (exact-head checks). The merged master is the new 0.5.25 candidate pin P.
4. At P: the §3.1/§3.2 CI checks (Test, Fingerprint, paired CI Benchmark vs v0.5.23's commit), then a §5c recalibration (the existing 0525 design re-pinned to P, its rule frozen before data), then the §3.5 preflight at P against v0.5.23. Queue both ahead of discretionary rows (RELEASING §2a). These two runs, about 75 + 60 min, are the only new physical spend.
5. Deploy Release (patch) at P on PASS; verify crates.io (package size and file list from #3252), PyPI and docs.rs. The post-tag §5/§5a runs follow as usual.

**Checks superseded once OSF is adopted (kept as evidence, not deleted):**
- the 0.5.25 candidate pin 628eb52d (#3256, #3261) and its ready tags `ready/bench-recalibrate-0525` (cec88ab8) and `ready/bench-release-preflight` (628eb52d);
- the §5c recalibration verdict at 628eb52d (OSF changes scratch layout and DRAM bytes per output byte, a §5c trigger), and any retune it adopts, which is to be re-decided by the sweep at P;
- the §3.5 preflight at 628eb52d vs v0.5.23 (performance inputs change);
- the §3.1/§3.2 CI and paired-bench results at 628eb52d;
- the `release_preflight.py verify` receipt bound to 628eb52d;
- #3253's own "do not merge before the 0.5.25 Deploy Release" condition.

**Not superseded:** #3252's packaging verification (Cargo.toml exclude unchanged by OSF; re-check the `.crate` list and size at P), and OSF's C6 adoption evidence (transfers as above).

**If OSF does not adopt:** 628eb52d remains the packaging-only 0.5.25 under its own recalibration and preflight, with no extra runs.

Recorded by the custodian of run 20261213T192207Z-393fc0, holding no work; the release holder owns execution.
