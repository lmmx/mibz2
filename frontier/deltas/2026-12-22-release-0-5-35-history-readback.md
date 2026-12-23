claim: release-0-5-35
by: release-0-5-35
outcome: partial
verdict: history-recorded
evidence: scaling `release-scaling/run-20261222T125636Z.tar.gz` at efe3d77d (sha256 531970f2…13b49), whole-output `release-scaling/decode-parallel-20261222T130814Z.tar.gz` at 50124b6a (sha256 9ad06f6a…3ea633), in-memory `release-scaling/in-memory-20261222T131521Z.tar.gz` at e78179a0 (sha256 8075db4a…73de93), x4 `release-scaling/decode-parallel-20261222T134056Z.tar.gz` at c9c4e64f (sha256 811b740b…37609d)

# 0.5.35 History runs read back: scaling, whole-output, in-memory, x4

All four RELEASING §5 runs ran on the i9-10900K at queue pin 6fc11bc3, with v0.5.35 (de62367f) against 0.5.34 (49ca845b). Each archive's SHA-256, recomputed from `origin/evidence`, equals its receipt and its `.sha256` sidecar. Every cell returned the same bytes. Ratios are 0.5.35 over 0.5.34, as the geometric mean of paired ratios with a 95% t interval.

- **Release scaling** (streaming reader, `last_byte_s`, Wikidata x1, ten rounds, recorded as `bench/release-scaling/2026-12-22-…-0.5.35/`):
  - 1T 0.913 [0.898, 0.928];
  - 4T 0.906 [0.884, 0.928];
  - 8T 0.967 [0.954, 0.979];
  - 10T 0.989 [0.984, 0.993];
  - 2T level, and from 12T the intervals span 1.
- **Whole-output `decode_parallel`** (`api_s`, Wikidata x1, ten rounds, recorded as `bench/release-decode-parallel/2026-12-22-…-0.5.35/`):
  - 4T 0.929 [0.914, 0.944];
  - 10T 0.952 [0.925, 0.979] (56.4 to 53.4 ms);
  - 20T 0.953 [0.933, 0.972];
  - 1T and 2T span 1.
- **Released-tag Wikidata x4** (`api_s`, twelve rounds, unrestricted):
  - x4 10T 0.962 [0.950, 0.974], 143.7 to 137.8 ms, 5.84 to **6.09 GB/s**;
  - x4 20T 0.965 [0.956, 0.974], 6.08 GB/s;
  - x1 10T 0.957 [0.932, 0.983].

  `record_release_x4.py --require v0.5.35` accepted it into `bench/release-decode-parallel-x4/20261222T134050Z-6fc11bc3e203/`. The x4 view on History plots it under Whole-output decode_parallel.
- **In-memory reader** (`bench/release-in-memory/2026-12-22-…-0.5.35/`, ten rounds): Wikidata x4 at 10 threads, lent 7.74 GB/s (0.5.34's record 7.10) and read 7.24 GB/s (6.85). Lent takes 26.4% less time than the streaming reader in the same run.

As in 0.5.34, this x4 timing (each release's own `ab`, the call alone) differs from gate (b)'s common-harness `mibz2-whole` figure (0.994), and that frozen verdict stands.

Open: the live History page check after the site rebuild; the claim close.
