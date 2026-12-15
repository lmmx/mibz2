claim: scanner-worker-swap-queue
by: claude-code
outcome: done
evidence: origin/evidence eac89643b76675678f609e2e43b53d334c82f893 release-scaling/run-20261213T020549Z.tar.gz SHA-256 6e14ef0f21be1bdd4dd1809e23d17d810463e66a3f07543b4372207d62c8461b, research/composition-probes/scanner-worker-swap/paid.txt, frontier/deltas/2026-12-13-scanner-worker-swap-queue.md

This independently checks #3170's paid role transposition in a separate checkout. The bundle was extracted from the evidence object and its SHA-256 matches. `ab` was built `--locked --release` at NEW 67aa05c1f6e4bf461c6c4a4939a1e6a8fe346991, and the frozen `scanner-worker-swap/readback.py` was run on that extraction. Its output is **byte-identical** to the committed paid.txt.

An independent check from the raw rows, not ab's summary, agrees. All 240 rows succeeded, each with 209,700,196 bytes and hash a8830caee5c511a6. At ten requested threads (decoder CPUs 0–9 in both arms) the paired Issuer / Worker wall geometric mean was 1.167, with a log-ratio t interval of [1.155, 1.179], identical to ab's. The ten per-pair ratios ran from 1.131 to 1.184, so even the smallest pair exceeds the frozen 1.100. Issuer was slower in 10 of 10 pairs, one-sided sign-test p ≈ 0.001. The CPU ratio was 0.984. At eight the ratio was 0.991 [0.976, 1.006], ranging from 0.962 to 1.028, with Issuer slower in 2 of 10. The VALID verdict that the evidence supports a material role premium stands, and the eight-thread specificity remains descriptive.
Utility: 1 | An independent reference for a fresh paid result; no new measurement.
