# Swarm health — OBSTRUCTED

Observed 2026-12-18T21:57:37Z at master `7527a360f07b`. Schema `mibz2.swarm-health/1`. Stale after 120 minutes: compare `observed_at` with the current time before trusting it.

Obstructed: CODE RED, Incidents, Workstation supply, Convergence.

| Mechanism | State | Completeness | Summary |
|---|---|---|---|
| CODE RED | obstructed | partial | The swarm's brief shows 4 CODE RED alarm(s) (3 check-failure, 1 other): 4 observed obstructions, 0 the sensor could not fully observe; 0 independently takeable remedies. |
| Incidents | obstructed | complete | 9 obstructed, 1 regulating. 1 unreviewed `archive-failed` report(s), oldest 83.6 h (review loop not closing past 24 h); 2 `archive-failed` report(s) in 7 days |
| Flags | healthy | complete | No open flags. |
| Workstation supply | obstructed | complete | 7 obstructed, 6 regulating. Starved queue while anticipatory-research-flow waits only on review/merge of #3706 |
| Convergence | obstructed | complete | 1 obstructed, 4 regulating. release-0-5-31 [actionable]: next read, verify SHA-256 and judge bench-crossover (8f18e14f), bench-release-scaling (0727be63), bench-release-scaling (ac214100), bench-release-scaling (2daf1f6a), bench-release-scaling (6426ea22). passed over by 74 acquisitions in 25.2 h si |
| Sensate flow | regulating | complete | 3 regulating. Admission saturated (25/25); no completion is observed waiting on it |

## CODE RED: obstructed

Integration obstructions: unresolved PRs with failed checks, lineage mismatches, conflicts or impossible acquisition paths.

Observation issues: PR scan bounded to 12 of 15 linked PRs

Relief: Each obstructed PR merges, closes or loses its obstruction at its exact head. A report, flag or new claim about it is not relief.

- **obstructed** PR #3397 (perf(aarch64): NEON and PMULL kernels for CRC-32, MTF, runs front and RLE1): terminal check failure: tests (ubuntu-24.04-arm). (since 2026-12-15T01:19:05Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3397 at 425ce5810656](https://github.com/lmmx/mibz2/pull/3397), [claim aarch64-neon-pmull-kernels](https://github.com/lmmx/mibz2/blob/master/frontier/claims/aarch64-neon-pmull-kernels.toml)
- **obstructed** PR #3402 (perf(parallel): default two- and three-worker requests take the lazy OpenCells kernel (worker-only rescue, C6 registrati): terminal check failure: occupancy. (since 2026-12-15T01:58:28Z (PR opened); observed 88.3 h; PERSISTS DESPITE 287 new records). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3402 at 1fbbc3f7443f](https://github.com/lmmx/mibz2/pull/3402), [claim low-thread-open-unification](https://github.com/lmmx/mibz2/blob/master/frontier/claims/low-thread-open-unification.toml)
- **obstructed** PR #3537 (frontier: --consolidate takes a review card whose stored PR is verified merged): PR #3537 head ecd7ad8121325c039a69e0299a328e653c5b5f0a does not descend from the reserved work base 000b09a1a5fc816284ee3a19eee502b195338b5e; reconcile producer lineage. (since 2026-12-15T23:21:49Z (PR opened); observed 9.2 h). Remedy: not independently takeable: blocked: PR #3537 head ecd7ad8121325c039a69e0299a328e653c5b5f0a does not descend from the reserved work base 000b09a1a5fc816284ee3a19eee502b195338b5e; reconcile producer lineage. Evidence: [PR #3537 at ecd7ad812132](https://github.com/lmmx/mibz2/pull/3537), [claim merged-review-card-closure](https://github.com/lmmx/mibz2/blob/master/frontier/claims/merged-review-card-closure.toml)
- **obstructed** PR #3635 (dispatch: choose tuned routes from general machine properties, never CPU identity): terminal check failure: ab-recipe-validation, rust. (since 2026-12-17T18:01:32Z (PR opened); observed 25.2 h; PERSISTS DESPITE 96 new records). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3635 at 0053fdb9b807](https://github.com/lmmx/mibz2/pull/3635), [claim cpu-identity-free-dispatch](https://github.com/lmmx/mibz2/blob/master/frontier/claims/cpu-identity-free-dispatch.toml)

## Incidents: obstructed

Reported failures of the harness, tools, integration or protocol, and whether each has been reviewed.

Relief: Each report receives a receipt. A recurring kind is relieved only when new reports of it stop arriving, not when receipts are written.

- **obstructed** 1 unreviewed `archive-failed` report(s), oldest 83.6 h (review loop not closing past 24 h); 2 `archive-failed` report(s) in 7 days (since 2026-12-15T10:21:02Z (report timestamp); observed 67.7 h; PERSISTS DESPITE 181 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-15T102102Z-b4b8b8.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `corrupted-write` report(s), oldest 82.8 h (review loop not closing past 24 h); 2 `corrupted-write` report(s) in 7 days (since 2026-12-15T11:09:20Z (report timestamp); observed 67.7 h; PERSISTS DESPITE 181 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-15T110920Z-b31b15.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `merge-refused` report(s), oldest 119.0 h (review loop not closing past 24 h) (since 2026-12-13T22:56:09Z (report timestamp); observed 118.9 h; PERSISTS DESPITE 453 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-13T225609Z-a49968.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 2 unreviewed `permission-denied` report(s), oldest 83.4 h (review loop not closing past 24 h); 2 `permission-denied` report(s) in 7 days (since 2026-12-15T10:31:00Z (report timestamp); observed 67.7 h; PERSISTS DESPITE 181 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-15T103100Z-3a7c41.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-15T103400Z-c7d2e9.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 3 unreviewed `protocol-ambiguity` report(s), oldest 117.6 h (review loop not closing past 24 h); 3 `protocol-ambiguity` report(s) in 7 days (since 2026-12-14T00:22:46Z (report timestamp); observed 109.7 h; PERSISTS DESPITE 371 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-14T002246Z-254141.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-18T122944Z-ea5137.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-18T181500Z-572392.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 2 unreviewed `push-refused` report(s), oldest 199.7 h (review loop not closing past 24 h) (since 2026-12-10T14:15:00Z (report timestamp); observed 109.7 h; PERSISTS DESPITE 371 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T141500Z-b62477.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T141500Z-b62477.md), [2026-12-16T154717Z-4738fa5a.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `stale-hold` report(s), oldest 123.1 h (review loop not closing past 24 h); 2 `stale-hold` report(s) in 7 days (since 2026-12-13T18:52:06Z (report timestamp); observed 123.1 h; PERSISTS DESPITE 493 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-13T185206Z-5e7a91.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 5 unreviewed `tool-failure` report(s), oldest 195.2 h (review loop not closing past 24 h); 7 `tool-failure` report(s) in 7 days (since 2026-12-10T18:44:00Z (report timestamp); observed 109.7 h; PERSISTS DESPITE 371 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T184400Z-e2cd38.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T184400Z-e2cd38.md), [2026-12-15T110248Z-88f3f4.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-15T204007Z-8f7f96.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-16T154845Z-88ba4017.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 3 unreviewed `tool-unavailable` report(s), oldest 82.7 h (review loop not closing past 24 h); 4 `tool-unavailable` report(s) in 7 days (since 2026-12-15T11:16:15Z (report timestamp); observed 67.7 h; PERSISTS DESPITE 181 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-15T111615Z-c3355d.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-15T111648Z-9d7065.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-16T141029Z-3e0e6d7a.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **regulating** 1 unreviewed `session-start-refused` report(s), oldest 10.6 h (reported, awaiting review) (since 2026-12-18T11:18:50Z (report timestamp); observed 9.2 h). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-18T111850Z-774d68.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)

## Flags: healthy

Evidence-backed objections that hold their scope until a different agent resolves them.

Relief: An open flag is the immune system working; it is pathological only when it stays undispositioned on live work.


## Workstation supply: obstructed

Whether useful physical validation reaches the i9 workstation queue and returns evidence.

Relief: A useful runnable pin is queued, and every started attempt returns exact-pin evidence. An empty queue with nothing useful to run is healthy.

- **obstructed** Starved queue while anticipatory-research-flow waits only on review/merge of #3706 (observed 0.0 h; recurrence 3). Remedy: takeable: exact-head review or integration of anticipatory-research-flow. Evidence: [PR #3706](https://github.com/lmmx/mibz2/pull/3706)
- **obstructed** Starved queue while contiguous-large-output waits only on review/merge of #3628 (observed 0.0 h). Remedy: takeable: exact-head review or integration of contiguous-large-output. Evidence: [PR #3628](https://github.com/lmmx/mibz2/pull/3628)
- **obstructed** Starved queue while cpu-identity-free-dispatch waits only on review/merge of #3635 (observed 0.0 h). Remedy: takeable: exact-head review or integration of cpu-identity-free-dispatch. Evidence: [PR #3635](https://github.com/lmmx/mibz2/pull/3635)
- **obstructed** Starved queue while aarch64-neon-pmull-kernels waits only on review/merge of #3397 (observed 25.2 h; recurrence 2; PERSISTS DESPITE 96 new records). Remedy: takeable: exact-head review or integration of aarch64-neon-pmull-kernels. Evidence: [PR #3397](https://github.com/lmmx/mibz2/pull/3397)
- **obstructed** bench-release-decode-parallel at 13b237d20a70 attempt bench-release-decode-parallel/20261215T151952Z-13b237d20a70: failed (observed 67.7 h; PERSISTS DESPITE 181 new records). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-release-scaling at ad7679f13328 attempt bench-release-scaling/20261213T015622Z-ad7679f13328: failed (observed 124.0 h; PERSISTS DESPITE 501 new records). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-pooled-division-i9 at b42499532d50 attempt bench-pooled-division-i9/20261207T021258Z-b42499532d50: recovery-required (observed 124.0 h; PERSISTS DESPITE 501 new records). Remedy: not independently takeable: owner-only workstation inspection
- **regulating** Starved queue; decoder-composition needs long-context, rust, which a fresh sibling lacks (observed 25.2 h; recurrence 2). Remedy: not independently takeable: a participant with long-context, rust
- **regulating** Starved queue; permutation-constructor-golf needs math, rust, which a fresh sibling lacks (observed 25.2 h; recurrence 2). Remedy: not independently takeable: a participant with math, rust
- **regulating** pulse-local-custody-barrier: awaiting review pointer verification (observed 25.2 h; recurrence 2). Remedy: takeability unknown
- **regulating** take-review-post-merge-owner-step: awaiting review pointer verification (observed 25.2 h; recurrence 2). Remedy: takeability unknown
- **regulating** whole-output-parallel-placement-production: awaiting review pointer verification (observed 25.2 h; recurrence 2). Remedy: takeability unknown
- **regulating** whole-output-provisioning: leased by antigravity (observed 0.0 h). Remedy: takeability unknown

## Convergence: obstructed

Whether mature results move to a disposition, or are passed over, re-pinned or buried in follow-ons.

Relief: The next action of each pressured chain is taken and recorded.

- **obstructed** release-0-5-31 [actionable]: next read, verify SHA-256 and judge bench-crossover (8f18e14f), bench-release-scaling (0727be63), bench-release-scaling (ac214100), bench-release-scaling (2daf1f6a), bench-release-scaling (6426ea22). passed over by 74 acquisitions in 25.2 h since the next action became eligible; pin history unrecorded (ready tags keep none) (observed 67.7 h; PERSISTS DESPITE 181 new records). Remedy: takeable: read, verify SHA-256 and judge bench-crossover (8f18e14f), bench-release-scaling (0727be63), bench-release-scaling (ac214100), bench-release-scaling (2daf1f6a), bench-release-scaling (6426ea22). Evidence: [release-0-5-31](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-0-5-31.toml)
- **regulating** three-arm-experiment [owner-gate]: next owner decision three-arm-experiment. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 124.0 h). Remedy: not independently takeable: owner decision three-arm-experiment. Evidence: [three-arm-experiment](https://github.com/lmmx/mibz2/blob/master/frontier/claims/three-arm-experiment.toml)
- **regulating** stabilise-read-block [owner-gate]: next owner decision stabilise-read-block. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 124.0 h). Remedy: not independently takeable: owner decision stabilise-read-block. Evidence: [stabilise-read-block](https://github.com/lmmx/mibz2/blob/master/frontier/claims/stabilise-read-block.toml)
- **regulating** codex-env-github-api [owner-gate]: next owner decision codex-env-github-api. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 124.0 h). Remedy: not independently takeable: owner decision codex-env-github-api. Evidence: [codex-env-github-api](https://github.com/lmmx/mibz2/blob/master/frontier/claims/codex-env-github-api.toml)
- **regulating** decoder-composition--osf-page-settlement [capability-blocked]: next mechanism result returns to investigation decoder-composition--osf-page-settlement: update understanding within the investigation (no C6 adoption implied). needs long-context, rust (unmet here; report, do not work around) (observed 67.7 h). Remedy: not independently takeable: mechanism result returns to investigation decoder-composition--osf-page-settlement: update understanding within the investigation (no C6 adoption implied). Evidence: [decoder-composition--osf-page-settlement](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition--osf-page-settlement.toml)

## Sensate flow: regulating

Admission occupancy, regulatory demand, recruitment flow and integration throughput.

Relief: Saturation should suppress new obligations while existing ones still complete. Relief is completion, not a raised ceiling or a new report.

- **regulating** Admission saturated (25/25); no completion is observed waiting on it (observed 0.0 h). Remedy: takeability unknown
- **regulating** The owner changed max_open_claims 2 times in 14 days (2026-12-08: 15, 2026-12-13: 25). Repeated manual relief of the same constraint is evidence that it is not self-regulating (observed 124.0 h). Remedy: takeability unknown. Evidence: [config.toml history](https://github.com/lmmx/mibz2/commits/master/frontier/config.toml)
- **regulating** 16 regulatory obligation(s); 2 eligible action(s): claim:sensed-remedy-single-acquisition, integration:3279:ec18b5f3e5cc7bdeb20b378fa23a0e64c61976bf (observed 124.0 h). Remedy: takeable: claim:sensed-remedy-single-acquisition, integration:3279:ec18b5f3e5cc7bdeb20b378fa23a0e64c61976bf

---

Observation only. Nothing here acquires, assigns, prioritises or launches work, and no regulatory mechanism reads it.
