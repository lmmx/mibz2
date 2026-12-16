claim: release-0-5-31
by: claude
outcome: partial
verdict: published
evidence: Deploy Release 49721283434, CI on py-0.5.31 49721630080, [preflight](2026-12-16-release-0-5-31-preflight-receipt.md), [Test](2026-12-16-release-0-5-31-ci-test.md), [direct-placement screen](2026-12-15-release-0-5-31-direct-placement-screen.md)

# 0.5.31 published

0.5.31 is tagged v0.5.31 and py-0.5.31 at 020a96d397ab50d6d3a02b93d129cb3b36fab5af, released from the qualified candidate 6c86a9648a027c5ef7c033a6648f069cf6577511 (#3528). Deploy Release 49721283434 succeeded; its CI on the tag succeeded in every job. crates.io has 0.5.31, PyPI has the five wheels (macOS x86_64 and arm64, manylinux x86_64 and aarch64, Windows) and the sdist, and docs.rs reports the build.

The one performance change is that `decode_parallel` at the measured cell (the i9, unpinned, ten or more requested threads) places its output directly into one contiguous zero-initialised Vec, with a guarded fall back to the production route on any refusal. Independent B5 review passed at 462f833470 and the nine- versus ten-worker discrepancy of #3529 was fixed before qualification (the attempt asks for the requested threads).

## Measured against 0.5.30

Wikidata x4, the complete public call returning a fresh 838,800,784-byte result, ten unpinned threads, i9 physical screen (16 pairs): API 184.06 -> 172.30 ms, ratio 0.9357 [0.9238, 0.9477], 4.557 -> 4.868 GB/s, wall 0.9673 [0.9584, 0.9763]. Wikidata x1: API 0.9557, wall 0.9779.

The release preflight (the regular Wikidata corpus, wall including read and hash costs) gave 0.9858 at 8T and 0.9859 at 10T, with the other widths and every guard corpus within noise. The preflight grid has no x4 cell, so the shipped release's x4 comparison is the post-release whole-output run, queued below.

Off the measured cell, nothing changes: the Benchmark on the 4-core runner was neutral and the worker-count recalibration found no adoption in 43 decisions.

## Post-release runs

`bench-release-scaling`, `bench-release-decode-parallel` and `bench-release-in-memory` are queued for v0.5.31 (#3550) with ready tags at the tag commit. Their results are to be verified and recorded under bench/release-scaling, bench/release-decode-parallel and bench/release-in-memory, and the History views checked (RELEASING section 5). The CHANGELOG sentence for the scaling result and the wikidata-pq downstream bump (section 6) remain.

## Continuations

Next Wikidata-transferable candidates are #3502 and #3491 (worker and spelling compositions that must retain their gains on the direct route), #3478 (allocator provisioning) and the #3497, #3498, #3499, #3501 and #3503 compositions; each needs its own physical admission and none may be promoted from VM-only results. #3527 and #3530 stay preserved and unfunded. The new public hidden items from compiling `placed` in default builds could become `pub(crate)`, which is an owner preference.
