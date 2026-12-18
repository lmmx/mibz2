claim: release-0-5-33
by: claude
outcome: partial
verdict: released-x4-recorded
evidence: [released x4 archive](https://github.com/lmmx/mibz2/blob/6426ea22b8078ed4b27a4e4d2f354190afa4ec7d/release-scaling/decode-parallel-20261217T195656Z.tar.gz) (sha256 050fa2cbc50662101dd7c2d5a8c6ff7a881e1b1e5680d39cc8e17b93108fa5d5, evidence 6426ea22), [recorded](../../bench/release-decode-parallel-x4/20261217T195650Z-1c8aa9ffdb35/), [production screen](2026-12-17-qbase-production-screen-readback.md)

# 0.5.33 released Wikidata x4, read back

`bench-release-decode-parallel-x4` ran on the i9-10900K at pin 1c8aa9ffdb35 (attempt 20261217T195650Z-1c8aa9ffdb35, 19:56:50Z to 20:01:28Z, exit 0), pinning v0.5.33 at 3271d52f66 against v0.5.32 at 5d90372e61. The archive's SHA-256, recomputed from the file read back from `origin/evidence`, equals the evidence receipt. `docs/scripts/record_release_x4.py --require v0.5.33` accepted it (tag pins, archive digest, affinity, complete paired samples, output hash) and saved it under `bench/release-decode-parallel-x4/`.

Whole-output `decode_parallel`, complete API call (`api_s`), v0.5.33 over v0.5.32, twelve paired rounds, unrestricted threads, geometric mean of the paired ratios with a t interval (95%); every cell took the direct route and returned the same bytes:

- Wikidata x4 (838,800,784 B): 10 threads 0.9066 [0.8892, 0.9244] (median 160.0 to 145.3 ms); 20 threads 0.9085 [0.8967, 0.9204] (159.9 to 145.6 ms).
- Wikidata x1: 10 threads 0.9001 [0.8710, 0.9302] (46.9 to 42.6 ms); 20 threads 0.9066 [0.8862, 0.9275] (46.6 to 42.4 ms).

This reproduces the pre-release screen on the published tags (0.9098 [0.8951, 0.9248] at ten threads, 0.9117 at twenty). The whole-process wall ratio in the same archive is smaller, 1.065 [1.049, 1.081] for 0.5.32 over 0.5.33 at x4 and ten threads (0.939), because its wall includes input reading and output verification outside the call.

Open: the scaling, whole-output and in-memory runs, the live History page check, the reader-relevance disposition and the claim close.
