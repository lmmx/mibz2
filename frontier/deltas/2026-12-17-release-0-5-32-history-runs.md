claim: release-0-5-32
by: claude
outcome: partial
verdict: runs-recorded
evidence: release-scaling/run-20261217T035903Z (sha256 7b515465999bda6d323466653a923d52c3f26eb2d0dd4874fd4da45831f086f7, evidence 608eec57), release-scaling/decode-parallel-20261217T041031Z (sha256 974d69279c047c116105412ac456900213c4ab4841a768b7cf0970cb7af28f9d, evidence f89d5967), release-scaling/in-memory-20261217T041657Z (sha256 2d1efad2efc6b50ba3919b56b5f3157f92296d6aec524756693b0a7bc13633c4, evidence d0408638)

# 0.5.32 post-release History runs recorded

The three standard post-release recipes were signalled once, at the queue-row merge a4422515 (validated, on master, carrying the rows), with `refs=` pinning v0.5.32 at 5d90372e and py-0.5.31 and v0.5.31 at 020a96d3. Attempts: scaling 20261217T035856Z (ended 04:10:02Z), decode-parallel 20261217T041024Z (ended 04:16:29Z), in-memory 20261217T041650Z (ended 04:42:05Z), all exit 0. Each archive's SHA-256, recomputed from the file read back from origin/evidence, equals its sidecar and receipt. Their `recorded/` directories are `bench/release-scaling/`, `bench/release-decode-parallel/` and `bench/release-in-memory/` `2026-12-17-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.32`. The released x4 comparison (2026-12-17-release-0-5-32-x4-released.md) is not recorded there, so History's whole-output view stays the single-corpus series and the two are not combined.

**Results, 0.5.32 over 0.5.31, i9-10900K, ten paired rounds, Wikidata (regular corpus, 210 MB output), wall, mean of the paired log ratios with a t interval (95%):**
- Release scaling (streaming reader): 1T 0.964 [0.955, 0.973], 2T 1.001, 4T 0.937 [0.908, 0.966], 8T 0.945 [0.932, 0.958], 10T 0.980 [0.961, 0.999], 12T 0.964 [0.941, 0.988], 16T 0.949 [0.882, 1.022], 20T 1.024 [0.924, 1.135]. The streaming reader shares the worker's output stage, so it gains too.
- Whole-output `decode_parallel`: 1T 1.018, 2T 1.002, 4T 0.963 [0.947, 0.980], 8T 0.987, 10T 0.968 [0.930, 1.008], 12T 0.964 [0.945, 0.983], 16T 0.956 [0.941, 0.972], 20T 0.958 [0.941, 0.975]. At ten threads the interval just includes one on this smaller corpus; the x4 cell is the release's primary evidence (API 0.9486 at ten, 0.9540 at twenty).
- In-memory (the release's own read and lent paths against its streaming reader, not across releases): no change at ten threads on x4 (0.34%, -0.09 to 0.77), a 17% gain over the streaming reader at twenty threads that predates this release.

The CHANGELOG gets one sentence of the scaling result. Open: the live History page check, the reader-relevance disposition and the claim close.
