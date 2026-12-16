claim: release-0-5-30
by: codex
outcome: partial
verdict: preflight-pass
evidence: [i9 preflight](https://github.com/lmmx/mibz2/blob/22cb584c4ef0ca30b3fbb04f76fd0b2b6dfea606/release-preflight/20261215T194207Z.tar.gz), [recalibration](2026-12-15-release-0-5-30-recalibration.md), [CI and scope](2026-12-15-release-0-5-30-ci.md)

# 0.5.30 physical release gate

- `preflight_candidate`: `932299414300129270dc412b9320aa1b31fc213a`
- `preflight_base`: `13b237d20a709695efcf6a3af989b752d162aa4a`
- `preflight_evidence_commit`: `22cb584c4ef0ca30b3fbb04f76fd0b2b6dfea606`
- `preflight_bundle`: `release-preflight/20261215T194207Z.tar.gz`
- `preflight_sha256`: `0d5c7e6caa0e5f31d536b1955013ed8e4e64f6b85bc272c95932c8ea2b2fb82b`
- `preflight_recalibration`: `completed`
- `preflight_recalibration_commit`: `18c723ab8106e3478d1587a441a515800dce45ee`
- `preflight_recalibration_evidence`: `ce2096fac7c039e97e294f0e78b10fe2bb24abb3 recalibrate-0530/run-20261215T182735Z.tar.gz (sha256 22b351ed66ca022545181886f1d9324e86e11d2d79d133702e596fe03f1071a2), all 43 decisions retain the shipped plan`

The i9-10900K ran the pinned candidate against py-0.5.29 from
19:42:02Z to 20:10:15Z. Both previous tags peel to the same base.
The paired-i9-v1 runner is the candidate. Rust and Cargo 1.99.1,
release profile, default features and empty RUSTFLAGS on both sides.
The 8,957,652-byte archive matches its sidecar and receipt. Replaying
the frozen judge returned VALID PASS with parity in all 31 cells.

Twelve paired rounds per cell. Both primary grids cover 1, 2, 4, 8,
10, 12, 16 and 20 threads. Every primary wall interval includes one.
Wikidata 4T gave 1.019 [0.989,1.050], 8T 0.999 [0.993,1.005] and
10T 0.994 [0.976,1.012]. No primary exceptions, secondary failures
or memory reports. The separate [five-thread screen](2026-12-15-release-0-5-30-pin.md)
measures the changed worker range. This regression grid omits 5T.
