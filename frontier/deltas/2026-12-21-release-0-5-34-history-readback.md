claim: release-0-5-34
by: claude
outcome: partial
verdict: history-recorded
evidence: [scaling](https://github.com/lmmx/mibz2/blob/452652826410cf791f948e104304aa27cc21d9c9/release-scaling/run-20261221T022428Z.tar.gz) (sha256 d0ab948ae752c11e4a0bd74f04845eacbbdebbac4bc1ca79fb7bdad9c2ff859d), [whole-output](https://github.com/lmmx/mibz2/blob/748aeac8d7d8f41da53f7c55f42a8d3d57adee4c/release-scaling/decode-parallel-20261221T023600Z.tar.gz) (sha256 ef35c7b241832f63bfb3cb5befe6ec569686fa0d61cf452274a11c87d69f1a60), [x4](https://github.com/lmmx/mibz2/blob/49ee3c0fb2a08b3458b64895d80950c2a1026d4d/release-scaling/decode-parallel-20261221T024302Z.tar.gz) (sha256 0c3638c33d3fed7ea7b15f9209213081f60dd565b26f54cf72981defea3bab26)

# 0.5.34 History runs read back: scaling, whole-output, x4

Three of the four RELEASING §5 runs ran on the i9-10900K at queue pin 61f81730, with v0.5.34 (49ca845b) against 0.5.33 (3271d52f). Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar, and every cell returned the same bytes. Ratios below are 0.5.34 over 0.5.33, as the geometric mean of paired ratios with a 95% t interval.

- **Release scaling** (streaming reader, `last_byte_s`, Wikidata x1, ten rounds): 1T 0.987 [0.981, 0.993]; 8T 0.975 [0.961, 0.988]; 10T 0.980 [0.972, 0.988] (41.8 to 41.0 ms). From 12T the intervals span 1. Recorded as `bench/release-scaling/2026-12-21-…-0.5.34/`.
- **Whole-output `decode_parallel`** (`api_s`, Wikidata x1, ten rounds): 1T to 8T, the intervals span 1; 10T 0.965 [0.934, 0.998]; 12T 0.961; 16T 0.954; 20T 0.956 [0.938, 0.974]. Recorded as `bench/release-decode-parallel/2026-12-21-…-0.5.34/`.
- **Released-tag Wikidata x4** (`api_s`, twelve rounds, unrestricted): x4 10T 0.974 [0.960, 0.989] (144.8 to 142.4 ms); x4 20T 0.981 [0.972, 0.990]; x1 10T 0.949 [0.929, 0.968] (42.4 to 40.6 ms). `record_release_x4.py --require v0.5.34` accepted it into `bench/release-decode-parallel-x4/20261221T024256Z-61f817308192/`.

The x4 timing here (each release's own `ab`, the decode_parallel call alone) differs from the per-API gate's `mibz2-whole` x4 figure (267.3 to 265.2 ms, 0.994, interval spanning 1). That run used a common harness and a different timed span, and its frozen verdict stands. This one is a separate released-tag record.

Open: the in-memory History run (validator added in #3845; signal after `ab-recipe-validation` at 679054e3), the live History page check, the §6a reader disposition, and the claim close.
