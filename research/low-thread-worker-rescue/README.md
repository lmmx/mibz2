# Worker-only OpenCells: exact prototype, nonqualifying local diagnostic

2 December 2026. Claim: `low-thread-open-unification`. This is branch research; no production default is qualified.

## Exact comparison

- Baseline: `4506ffb56623d8329729e1c764a0b01cf3031473`.
- Rejected full-route control: `d73352924abc07102f7e9c8e1198f26f991570d7`; its physical-i9 STOP remains unchanged.
- Worker-only measured source: `6ec25f3602074614a29b32860a769dfc2c769333` (production delta fixed at `49f1d00d`).
- Rust 1.99.1, default release features, one build job; distinct source-built ELF hashes are in `inputs.json.gz`.
- All seven existing corpora; 1/2/3 threads; six alternating paired rounds (378 rows). Pinned v0.5.22 text, scale 4: raw SHA-256 `d28ec6335b295c0d30ce119b3a12d5979c6f14f61e2ee1cdb8fedf399b20d21a`.
- Shared cloud VM: five allowed CPUs, four-CPU quota. No timed cgroup throttling; steal positive in 349/378 rows, median 7.7%, maximum 35.5%. Other-process occupancy reached 2.24 cores. These conditions limit timing conclusions.

## What changed

Only unforced default requests for two or three workers select OpenCells. `Seq`, `decode`, `decode_blocks`, one-worker requests, explicit/forced plans, `Plan::lazy`, both dispatch thresholds and every higher-thread trim are preserved. The research `new_lazy_as` helper mirrors the new defaults so its promised kernel-only substitution remains true. No new unsafe code.

## Frozen local result: criteria not met

The primary gain clause passes on Wikidata/3 CPU: 0.8369 [0.7184, 0.9749], paired RSS 0.4897. Wikidata/2 RSS is 0.5561. No primary timing interval is wholly above unity and no RSS ratio exceeds 1.10. The secondary clause fails on the listed points; the failed local rule remains failed despite the noisy host. This is neither an adoption PASS nor a proof that the worker-only mechanism loses on the i9.

| Corpus / workers | Wall ratio [95% CI] | CPU ratio [95% CI] | Median paired RSS |
|---|---:|---:|---:|
| wikidata / 1 | 1.1418 [0.7949, 1.6401] | 1.1500 [0.8044, 1.6442] | 1.0012 |
| wikidata / 2 | 0.8739 [0.7220, 1.0578] | 0.8804 [0.7320, 1.0590] | 0.5561 |
| wikidata / 3 | 0.8359 [0.6945, 1.0062] | 0.8369 [0.7184, 0.9749] | 0.4897 |
| text / 1 | 1.0786 [0.9454, 1.2305] | 1.1327 [0.9483, 1.3530] | 1.0000 |
| text / 2 | 0.9201 [0.7712, 1.0976] | 0.9870 [0.9220, 1.0566] | 1.0253 |
| text / 3 | 0.9824 [0.8056, 1.1980] | 0.9984 [0.8511, 1.1712] | 0.9782 |
| records / 1 | 1.0807 [0.8677, 1.3461] | 1.0844 [0.8887, 1.3234] | 0.9974 |
| records / 2 | 0.9761 [0.8582, 1.1103] | 0.9995 [0.8910, 1.1212] | 0.9971 |
| records / 3 | 0.9702 [0.9108, 1.0335] | 1.0926 [0.9692, 1.2318] | 0.9970 |
| random / 1 | 0.9492 [0.8270, 1.0893] | 0.9688 [0.8476, 1.1073] | 1.0004 |
| random / 2 | 1.0316 [0.7254, 1.4670] | 1.0630 [0.7888, 1.4325] | 0.9888 |
| random / 3 | 1.0268 [0.8711, 1.2103] | 1.0718 [0.9235, 1.2440] | 1.0241 |
| pattern / 1 | 1.0253 [0.9069, 1.1592] | 1.0226 [0.9005, 1.1612] | 0.9983 |
| pattern / 2 | 1.0217 [0.7707, 1.3545] | 1.0234 [0.8408, 1.2457] | 1.0176 |
| pattern / 3 | 1.0193 [0.8297, 1.2523] | 1.1053 [1.0034, 1.2177] | 0.9699 |
| onebyte / 1 | 0.9217 [0.6801, 1.2491] | 0.9454 [0.7151, 1.2499] | 1.0005 |
| onebyte / 2 | 0.7970 [0.3509, 1.8104] | 0.8500 [0.4161, 1.7363] | 1.0019 |
| onebyte / 3 | 1.2064 [0.6228, 2.3371] | 1.1806 [0.6788, 2.0536] | 1.0112 |
| runs / 1 | 0.9344 [0.6406, 1.3629] | 0.9323 [0.6930, 1.2541] | 1.0005 |
| runs / 2 | 0.8121 [0.4293, 1.5364] | 0.8417 [0.4395, 1.6119] | 0.9983 |
| runs / 3 | 0.9871 [0.6401, 1.5222] | 1.0034 [0.6867, 1.4661] | 1.0101 |

Secondary failures: records/1 wall and CPU; records/3 CPU; random/2 and /3 CPU; pattern/3 CPU; onebyte/3 wall and CPU. Pattern/3 CPU alone has an interval wholly above unity (1.1053 [1.0034, 1.2177]); the full-route control at the same cell is 1.0172 [0.8572, 1.2070]. Unchanged sequential routes also vary widely (Wikidata/1 CPU 1.1500 [0.8044, 1.6442]). No unchanged rerun was performed, and no second candidate was invented from these noisy contrasts.

## Validation and repairs

- 63/63 untimed output length and SHA-256 checks against Python's libbzip2 decoder pass. Every timed row has the same output identity as its matched baseline.
- All 55 parallel unit tests pass, including default-versus-forced dispatch and CRC/truncation/error equivalence at 2/3 workers with scalar/detected kernels. The 14 decode, 7 read-API and 4 default-service integration tests pass.
- The first plan-test run passed 22/23 but the unchanged host-topology assertion saw five cores against a four-CPU quota. With test affinity restricted to CPUs 0–3 the assertion passes. A subsequent broader test caught the `new_lazy_as` inconsistency; that was repaired before measurements, and all 55 pass on the final source.
- The first shared-target build reused the baseline binary for the exported full-route tree. Hash checking caught this before any measurement. The full candidate was rebuilt in an independent target directory; the reusable build script now gives each arm its own target, and `measure.py` rejects identical arm hashes. An edit to the still-running build script caused a shell EOF after compilation; the binaries were copied explicitly and all final identities retained. Both failed build/test logs are preserved.
- `frontier.py check`, `git diff --check`, Rust formatting and Ruff pass. No new unsafe implementation requires a separate B5 argument.

## Exact handoff

Draft PR #2274 preserves the candidate and this evidence. Keep it unmerged: the local continuation rule was not met and no fresh C6 registration or target-machine run is authorized by this diagnostic. A cold review can examine the already-triggered CI paired benchmark, unchanged-route controls and retained raw rows, and decide whether a distinct diagnostic with meaningful timing/instruction controls is justified. Any such continuation retains the original two-variant/two-active-hour budget (one variant used; 30 minutes conservatively charged against the 120-minute active budget) and frozen local failure. Do not rerun the same noisy comparison to obtain PASS, relax a guard, drop a corpus, or reuse the original failed adoption registration.

The prior text-route evidence at `docs/notebook/2026-11-30-text-never-reaches-the-lane-walk.md` is scoped to a different fallback text corpus and a lane-promotion comparison: it does not locate costs for this pinned text and Cells-versus-OpenCells comparison. The present timing data do not establish persistent text extra work, so they justify neither a property selector nor an admission/fallback rewrite.

## Reproduction

With Rust 1.99.1 and lbzip2 available, run `bash research/low-thread-worker-rescue/build.sh`. Generate scale-4 corpora once with its candidate `ab gen`, and rebuild `wikidata.bz2` from `bench/wikidata.json` using its `windows` executable and the pinned `bench-data` windows. Run `measure.py` with a new output directory, then `summarize.py` on it. Reproduction is not authorization for an unchanged performance retry. Gzip files are lossless raw records; `summary.json` is derived.

CI observation before handoff: source-head pre-commit, check-commit, frontier check, moonshot, typing, walk-stats and several packaging jobs passed; the paired benchmark and remaining checks were in flight. An earlier superseded mirror job is API-confirmed cancelled with no steps, not a project test failure. CLI log storage redirects are forbidden in this runtime (the existing `codex-env-github-api` limitation); no raw signed redirect is archived. These observations are not an exact-head merge gate.
