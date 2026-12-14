claim: release-0-5-25-history
by: claude-code
outcome: partial
evidence: release-scaling evidence f77858454f4f97af2d4c33af7e90cb17b6915617 run-20261214T090301Z.tar.gz sha256 268eae2ef202b76179a618f4fd6a9c4b661476e3c498deda501c4dba66282197 (sidecar matches); crossover evidence 091baad6bb84849ede8d5fbf797f92bcae7394cc run-20261214T091414Z.tar.gz sha256 8cfab52c68a66c16c6bcf71cdb62cdae41f0f41f4ffb197f147341285532d5db (sidecar matches); open claims 22 -> 23 of 25

**Admission:** `release-0-5-25-history` opens as a bounded reporting claim on the 0.5.24 precedent (`release-0-5-24-history`, #2972/#2975/#2981), on the owner's direction of 14 December to integrate the returned 0.5.25 scaling into `bench/release-scaling/` and verify the live History charts, kept separate from the changelog.

**Why separate:** the release holder's lease on `release-0-5-24-a6a` owns `CHANGELOG.md`, `Cargo.toml`, `pyproject.toml`, `src/parallel.rs` and `tests/service_default.rs`, not `bench/release-scaling/` or `docs/site/benchmarks/history.md`. The holder was told before this admission and keeps the changelog, #3309 and the GitHub Release.

**Next:** acquire it, import `recorded/` as `bench/release-scaling/2026-12-14-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.25/`, update History prose, record the §5 and §5a readbacks, regenerate and test, integrate, verify the deployed page.

**Utility:** 2 | the shipped release's measured scaling reaches readers.
