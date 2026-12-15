claim: release-0-5-30
by: codex
outcome: partial
evidence: [Deploy 49638215241](https://github.com/lmmx/mibz2/actions/runs/49638215241), [publish 49638627212](https://github.com/lmmx/mibz2/actions/runs/49638627212), [CI](2026-12-15-release-0-5-30-ci.md), [recalibration](2026-12-15-release-0-5-30-recalibration.md), [preflight](2026-12-15-release-0-5-30-preflight-receipt.md)

# 0.5.30 published on crates.io and PyPI

Deploy Release ran on e6a35642833179b84f8765bcbb3f61e733af6670. Both v0.5.30 and py-0.5.30 peel to 93b115bb4d762c13f052dc874b8626c327c4bd72. The release commit's parent is the #3468 candidate 932299414300129270dc412b9320aa1b31fc213a. Master sync 8fd9949c318af2840f5ada590dfd69a7b9600050.
The i9 preflight against 13b237d20a709695efcf6a3af989b752d162aa4a passed at the candidate, receipt #3511, archive SHA-256 0d5c7e6caa0e5f31d536b1955013ed8e4e64f6b85bc272c95932c8ea2b2fb82b. All 43 worker decisions retained. #3430 stayed out after REDESIGN.

The registry checksum 33a55379f7e0ca4830b0e966f448e25a09a5fbcbb3842552cb6319b2a8d2831d matched the downloaded crate, its VCS pin and 60 Rust sources checked against the tag.
The macOS ARM wheel job 152879300588 got no runner. The failed-job retry succeeded. Verified all five abi3 wheels and the source archive against PyPI sizes and SHA-256.
The published Linux x86-64 wheel matched Python bz2 through decompress and open on Wikidata, text, records, random, concatenated and periodic inputs at 1, 4, 5, 7 and 10 threads. The one-shot API rejected CRC damage and truncation.
Local cargo doc --locked --no-deps on the published crate passed with two existing link warnings. HTTP 403 blocks this network's docs.rs check. Verify [the hosted build](https://docs.rs/crate/mibz2/0.5.30) before closing publication.

## What changed for readers?

At five pinned threads on the i9-10900K, Wikidata took 72.25 ms against 111.05 ms in 0.5.29, wall 0.649 [0.638, 0.660], CPU 0.611 and peak RSS 0.407 ([physical screen](2026-12-15-release-0-5-30-pin.md)). No API change.
Why five? Existing measured trims already reached the lazy kernel at the other middle counts on this machine. A default plan that keeps all four to seven requested workers now uses that kernel too. It can carry a long run as one piece through the inverse and reconstruct skipped bytes at the end. The worker count and window stay fixed.
[Open Returns §§1 and 4](../../docs/site/blog/2026-11-19-open-returns.md) explains why this saves work on some blocks. [Worker sizing](../../docs/site/blog/2026-11-17-modelling-the-cache-to-rightsize-workers.md) explains why pinning matters. The useful follow-up is a dated link to this result in Open Returns. Keep the original measurements. No separate milestone article.

## History handoff

Ready at the release commit, verified on origin after signals 49639598072, 49640095329, 49640605250 (#3512) and 49643558100 (#3514). Read the exact archives under release-0-5-30-history, including §5a after the plan change.
The first streaming archive c18ef67c91fb9891f0a7c279345d9c7d12207415 matched receipt and sidecar 988222826fa131c66b23e54fc5a410abdea5c6536b270d87e9b40bd2a93fd4e0. All eight wall intervals span 1. Five threads is absent. No §5b attribution row.
