claim: release-0-5-24-a6a
by: claude-code
outcome: partial
evidence: Test 47761255198 (fad4dc5a, green); Benchmark 47754852808 (bcd2c2ee against 76f3a3ae); ready/bench-recalibrate-0524-a6a f48b0fad; ready/bench-release-preflight fad4dc5a; receipts/bench-recalibrate-0524-a6a/20261207T054108Z-f48b0fad9e9b/started.json

**§3.1 master green.** Push Test runs on master are cancelled by later pushes, because Test's concurrency group is per ref. Instead, `release/0-5-24-candidate` was pushed at the exact candidate `fad4dc5a`. Test was dispatched there as run 47761255198 and passed. Fingerprint and Miri passed on the push at #2663's merge `3b9b43ef`, whose decoder inputs equal `fad4dc5a`'s. The site build's `docs/scripts/test_check_prose.py` failure predates this release and fails identically on master (CI-INCIDENTS).

**§3.2 paired bench.** Run 47754852808 compared v0.5.23 (`76f3a3ae`) against master `bcd2c2ee`, whose decoder is identical to `fad4dc5a`. CPU: AMD EPYC 9V74, 4 cores. No wall cell is slower beyond noise. The only flagged change is Wikidata 2T CPU at +0.7% (+0.1%, +1.4%). Text 2T reads +5.8% with a wide interval (−6.4%, +19.6%). Peak RSS is within −2.0%…+1.5%.

**§3.3.** Since v0.5.23, `Cargo.toml` adds only the `pooled-division` research feature (#2668), whose retention note names its removal condition. Nothing is marked to go.

**§5c and §3.5 queued.**
- `ready/bench-recalibrate-0524-a6a` is at `f48b0fad`. It started at 05:41Z.
- `ready/bench-release-preflight` is at `fad4dc5a` (args `fad4dc5a…,v0.5.23`), set at 06:31Z.

**Next:**
1. Read the recalibration's pinned and unpinned family verdicts against `docs/journal/2026-12-07-recalibration-0524-a6a-registration.md`.
2. If there is no adoption, read the preflight bundle with `bench/release_preflight.py judge`, then `verify`.
3. Dispatch `Deploy Release` (`bump = patch`) only on a VALID PASS.

**Incidents:** none
**Utility:** 2 | both mandatory physical release gates are queued on the exact candidate, and the CI gates are recorded.
