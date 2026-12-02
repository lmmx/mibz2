claim: admission-read-window
by: codex
outcome: done
evidence: PR #2031; source head 4315812652a6a3d3de70cc42f9903f0a469862fc; master e52cb3e7

**What changed:** Independently acquired the parked consolidation after #2202, checked its source findings against current master, and retained the P1 read-window obligation at idea instead of admitting beyond the current 12-open-claim ceiling. The historical 1 December reassessment stays dated; the new question paragraph records why its proposed admission is now deferred. Frozen stop_test, done_when, owned_paths, mechanisms and priority are unchanged.
**Evidence:** holds still calls _read_lease once per fetched ref; reconcile_integrations still requests a second holds scan for any live integration/parked lease; editorial_pressure.acquire still reads its snapshot after observing the epoch. These support the bounded existing investigation, not a measured throughput claim. Current source has 12 open claims after #2203, so the old 10-of-12 observation cannot authorize admission today.
**Validation:** frontier check and git diff --check pass; parsed TOML comparison identifies only question changes against current master, with status remaining idea. Applicable exact-head CI and merge checks apply to the final revised PR; no decoder or tooling implementation is changed.
**Next:** At available claim capacity, consolidate admission-read-window for admission, then independently acquire implementation and freeze its existing hermetic fixture. This integration finishes the old admission PR's disposition; it does not complete the performance repair.
**Incidents:** Initial suffixless Git push authentication failed; the exact .git origin URL succeeded. Competing admission epochs correctly rejected two acquisition attempts; no ownership was assumed until the successful CAS.
**Utility:** 2 — clears an old integration obstruction while preserving the useful repair and current admission bound.
