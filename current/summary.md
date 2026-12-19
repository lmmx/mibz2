# Swarm health — OBSTRUCTED

Observed 2026-12-19T17:55:21Z at master `ad79d0f522ee`. Schema `mibz2.swarm-health/1`. Stale after 120 minutes: compare `observed_at` with the current time before trusting it.

Obstructed: CODE RED, Incidents, Workstation supply, Convergence.

| Mechanism | State | Completeness | Summary |
|---|---|---|---|
| CODE RED | obstructed | complete | The swarm's brief shows 5 CODE RED alarm(s) (4 check-failure, 1 other): 5 observed obstructions, 0 the sensor could not fully observe; 0 independently takeable remedies. |
| Incidents | obstructed | complete | 4 obstructed, 1 regulating. 1 unreviewed `archive-failed` report(s), oldest 103.6 h (review loop not closing past 24 h); 2 `archive-failed` report(s) in 7 days |
| Flags | healthy | complete | No open flags. |
| Workstation supply | obstructed | complete | 7 obstructed, 6 regulating. Starved queue while contiguous-large-output waits only on review/merge of #3628 |
| Convergence | obstructed | partial | 1 obstructed, 4 regulating, 1 unknown. release-0-5-31 [actionable]: next read, verify SHA-256 and judge bench-crossover (8f18e14f), bench-release-scaling (0727be63), bench-release-scaling (ac214100), bench-release-scaling (2daf1f6a), bench-release-scaling (6426ea22). passed over by 111 acquisitions  |
| Sensate flow | regulating | complete | 2 regulating. The owner changed max_open_claims 2 times in 14 days (2026-12-08: 15, 2026-12-13: 25). Repeated manual relief of the same constraint is evidence that it is not self-regulating |

## CODE RED: obstructed

Integration obstructions: unresolved PRs with failed checks, lineage mismatches, conflicts or impossible acquisition paths.

Relief: Each obstructed PR merges, closes or loses its obstruction at its exact head. A report, flag or new claim about it is not relief.

- **obstructed** PR #3402 (perf(parallel): default two- and three-worker requests take the lazy OpenCells kernel (worker-only rescue, C6 registrati): terminal check failure: occupancy. (since 2026-12-15T01:58:28Z (PR opened); observed 108.2 h; PERSISTS DESPITE 352 new records). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3402 at 1fbbc3f7443f](https://github.com/lmmx/mibz2/pull/3402), [claim low-thread-open-unification](https://github.com/lmmx/mibz2/blob/master/frontier/claims/low-thread-open-unification.toml)
- **obstructed** PR #3537 (frontier: --consolidate takes a review card whose stored PR is verified merged): PR #3537 head ecd7ad8121325c039a69e0299a328e653c5b5f0a does not descend from the reserved work base 000b09a1a5fc816284ee3a19eee502b195338b5e; reconcile producer lineage. (since 2026-12-15T23:21:49Z (PR opened); observed 29.1 h; PERSISTS DESPITE 112 new records). Remedy: not independently takeable: blocked: PR #3537 head ecd7ad8121325c039a69e0299a328e653c5b5f0a does not descend from the reserved work base 000b09a1a5fc816284ee3a19eee502b195338b5e; reconcile producer lineage. Evidence: [PR #3537 at ecd7ad812132](https://github.com/lmmx/mibz2/pull/3537), [claim merged-review-card-closure](https://github.com/lmmx/mibz2/blob/master/frontier/claims/merged-review-card-closure.toml)
- **obstructed** PR #3628 (fix(contiguous): decode outputs past 1 GiB once on the direct route): `frontier.py take-review contiguous-large-output --pr 3628 --head 3d0e5f53f370d681e958e0f64f44535ac5397354 --recover --by AGENT` (recovers orphaned undeclared PR; exact-head card is open with pr = None; provenance unattested, gates unchanged); terminal check failure: preview, rust. (since 2026-12-17T17:11:33Z (PR opened); observed 45.1 h; PERSISTS DESPITE 161 new records). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3628 at 3d0e5f53f370](https://github.com/lmmx/mibz2/pull/3628), [claim contiguous-large-output](https://github.com/lmmx/mibz2/blob/master/frontier/claims/contiguous-large-output.toml)
- **obstructed** PR #3714 (dispatch: choose tuned routes from general machine properties, never CPU identity): terminal check failure: check. (since 2026-12-19T09:36:09Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3714 at 30136eaccde7](https://github.com/lmmx/mibz2/pull/3714), [claim cpu-identity-free-dispatch](https://github.com/lmmx/mibz2/blob/master/frontier/claims/cpu-identity-free-dispatch.toml)
- **obstructed** PR #3750 (docs(blog): the Anneal trial's results in 'Proving what unsafe Rust takes on trust'): claim formal-proof-unsafe-kernels is done; reconcile terminal disposition; terminal check failure: check. (since 2026-12-19T17:36:15Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs long-context. Evidence: [PR #3750 at a1eb7ddfbfa0](https://github.com/lmmx/mibz2/pull/3750), [claim formal-proof-unsafe-kernels](https://github.com/lmmx/mibz2/blob/master/frontier/claims/formal-proof-unsafe-kernels.toml)

## Incidents: obstructed

Reported failures of the harness, tools, integration or protocol, and whether each has been reviewed.

Relief: Each report receives a receipt. A recurring kind is relieved only when new reports of it stop arriving, not when receipts are written.

- **obstructed** 1 unreviewed `archive-failed` report(s), oldest 103.6 h (review loop not closing past 24 h); 2 `archive-failed` report(s) in 7 days (since 2026-12-15T10:21:02Z (report timestamp); observed 87.7 h; PERSISTS DESPITE 246 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-15T102102Z-b4b8b8.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 4 unreviewed `protocol-ambiguity` report(s), oldest 137.5 h (review loop not closing past 24 h); 4 `protocol-ambiguity` report(s) in 7 days (since 2026-12-14T00:22:46Z (report timestamp); observed 129.6 h; PERSISTS DESPITE 436 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-14T002246Z-254141.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-18T122944Z-ea5137.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-18T181500Z-572392.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-19T114409Z-e7069c.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `session-start-refused` report(s), oldest 30.6 h (review loop not closing past 24 h) (since 2026-12-18T11:18:50Z (report timestamp); observed 29.1 h; PERSISTS DESPITE 112 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-18T111850Z-774d68.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 6 unreviewed `tool-failure` report(s), oldest 215.2 h (review loop not closing past 24 h); 7 `tool-failure` report(s) in 7 days (since 2026-12-10T18:44:00Z (report timestamp); observed 129.6 h; PERSISTS DESPITE 436 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T184400Z-e2cd38.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T184400Z-e2cd38.md), [2026-12-15T110248Z-88f3f4.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-15T204007Z-8f7f96.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json), [2026-12-16T154845Z-88ba4017.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **regulating** 1 unreviewed `merge-refused` report(s), oldest 4.0 h (reported, awaiting review); 2 `merge-refused` report(s) in 7 days (since 2026-12-19T13:56:53Z (report timestamp); observed 0.0 h; recurrence 1). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-19T135653Z-2f8d84.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)

## Flags: healthy

Evidence-backed objections that hold their scope until a different agent resolves them.

Relief: An open flag is the immune system working; it is pathological only when it stays undispositioned on live work.


## Workstation supply: obstructed

Whether useful physical validation reaches the i9 workstation queue and returns evidence.

Relief: A useful runnable pin is queued, and every started attempt returns exact-pin evidence. An empty queue with nothing useful to run is healthy.

- **obstructed** Starved queue while contiguous-large-output waits only on review/merge of #3628 (observed 20.0 h; PERSISTS DESPITE 65 new records). Remedy: takeable: exact-head review or integration of contiguous-large-output. Evidence: [PR #3628](https://github.com/lmmx/mibz2/pull/3628)
- **obstructed** Starved queue while cpu-identity-free-dispatch waits only on review/merge of #3714 (observed 20.0 h; PERSISTS DESPITE 65 new records). Remedy: takeable: exact-head review or integration of cpu-identity-free-dispatch. Evidence: [PR #3714](https://github.com/lmmx/mibz2/pull/3714)
- **obstructed** Starved queue while whole-output-provisioning waits only on review/merge of #3709 (observed 16.6 h; PERSISTS DESPITE 54 new records). Remedy: takeable: exact-head review or integration of whole-output-provisioning. Evidence: [PR #3709](https://github.com/lmmx/mibz2/pull/3709)
- **obstructed** bench-i9-kernel-bench at 60ae9f308a83 attempt bench-i9-kernel-bench/20261219T122228Z-60ae9f308a83: recovery-required (observed 4.7 h). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-release-decode-parallel at 13b237d20a70 attempt bench-release-decode-parallel/20261215T151952Z-13b237d20a70: failed (observed 87.7 h; PERSISTS DESPITE 246 new records). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-release-scaling at ad7679f13328 attempt bench-release-scaling/20261213T015622Z-ad7679f13328: failed (observed 144.0 h; PERSISTS DESPITE 566 new records). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-pooled-division-i9 at b42499532d50 attempt bench-pooled-division-i9/20261207T021258Z-b42499532d50: recovery-required (observed 144.0 h; PERSISTS DESPITE 566 new records). Remedy: not independently takeable: owner-only workstation inspection
- **regulating** Starved queue; decoder-composition needs long-context, rust, which a fresh sibling lacks (observed 45.1 h; recurrence 2). Remedy: not independently takeable: a participant with long-context, rust
- **regulating** Starved queue; hot-loop-chain-spelling-production needs i9, rust, which a fresh sibling lacks (observed 4.7 h). Remedy: not independently takeable: a participant with i9, rust
- **regulating** Starved queue; permutation-constructor-golf needs math, rust, which a fresh sibling lacks (observed 45.1 h; recurrence 2). Remedy: not independently takeable: a participant with math, rust
- **regulating** single-thread-fused-settle: blocked by live hold cpu-identity-free-dispatch (claude-code) on src/lib.rs (observed 4.7 h). Remedy: takeability unknown
- **regulating** whole-output-parallel-placement-production: awaiting review pointer verification (observed 45.1 h; recurrence 2). Remedy: takeability unknown
- **regulating** Cooperative attempts pending between batches; at most one short experiment is attracted (observed 0.0 h). Remedy: takeability unknown

## Convergence: obstructed

Whether mature results move to a disposition, or are passed over, re-pinned or buried in follow-ons.

Observation issues: 1 chain(s) of unknown state

Relief: The next action of each pressured chain is taken and recorded.

- **obstructed** release-0-5-31 [actionable]: next read, verify SHA-256 and judge bench-crossover (8f18e14f), bench-release-scaling (0727be63), bench-release-scaling (ac214100), bench-release-scaling (2daf1f6a), bench-release-scaling (6426ea22). passed over by 111 acquisitions in 45.2 h since the next action became eligible; pin history unrecorded (ready tags keep none) (observed 87.7 h; PERSISTS DESPITE 246 new records). Remedy: takeable: read, verify SHA-256 and judge bench-crossover (8f18e14f), bench-release-scaling (0727be63), bench-release-scaling (ac214100), bench-release-scaling (2daf1f6a), bench-release-scaling (6426ea22). Evidence: [release-0-5-31](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-0-5-31.toml)
- **unknown** cpu-identity-free-dispatch [unknown]: next ambiguous recipe join (bench-general-dispatch-i9, bench-general-dispatch-x4-i9). unknown: missing ambiguous recipe join; unknown: missing stage unknown. Remedy: not independently takeable: ambiguous recipe join (bench-general-dispatch-i9, bench-general-dispatch-x4-i9). Evidence: [cpu-identity-free-dispatch](https://github.com/lmmx/mibz2/blob/master/frontier/claims/cpu-identity-free-dispatch.toml)
- **regulating** three-arm-experiment [owner-gate]: next owner decision three-arm-experiment. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 144.0 h). Remedy: not independently takeable: owner decision three-arm-experiment. Evidence: [three-arm-experiment](https://github.com/lmmx/mibz2/blob/master/frontier/claims/three-arm-experiment.toml)
- **regulating** codex-env-github-api [owner-gate]: next owner decision codex-env-github-api. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 144.0 h). Remedy: not independently takeable: owner decision codex-env-github-api. Evidence: [codex-env-github-api](https://github.com/lmmx/mibz2/blob/master/frontier/claims/codex-env-github-api.toml)
- **regulating** decoder-composition--osf-page-settlement [capability-blocked]: next mechanism result returns to investigation decoder-composition--osf-page-settlement: update understanding within the investigation (no C6 adoption implied). needs long-context, rust (unmet here; report, do not work around) (observed 87.7 h). Remedy: not independently takeable: mechanism result returns to investigation decoder-composition--osf-page-settlement: update understanding within the investigation (no C6 adoption implied). Evidence: [decoder-composition--osf-page-settlement](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition--osf-page-settlement.toml)
- **regulating** branch-misprediction [held]: next read, verify SHA-256, and record verdict for bench-branch-misprediction-i9 (origin/evidence f4caecfe (20261219T132301Z-b9ab5926c2bc-batch-0000); registered mechanism for investigation branch-misprediction). next action held by antigravity (observed 0.0 h). Remedy: not independently takeable: read, verify SHA-256, and record verdict for bench-branch-misprediction-i9 (origin/evidence f4caecfe (20261219T132301Z-b9ab5926c2bc-batch-0000); registered mechanism for investigation branch-misprediction). Evidence: [branch-misprediction](https://github.com/lmmx/mibz2/blob/master/frontier/claims/branch-misprediction.toml)

## Sensate flow: regulating

Admission occupancy, regulatory demand, recruitment flow and integration throughput.

Relief: Saturation should suppress new obligations while existing ones still complete. Relief is completion, not a raised ceiling or a new report.

- **regulating** The owner changed max_open_claims 2 times in 14 days (2026-12-08: 15, 2026-12-13: 25). Repeated manual relief of the same constraint is evidence that it is not self-regulating (observed 144.0 h). Remedy: takeability unknown. Evidence: [config.toml history](https://github.com/lmmx/mibz2/commits/master/frontier/config.toml)
- **regulating** 12 regulatory obligation(s); 6 eligible action(s): admit:flux-equivalent-peer-custody, admit:pulse-durable-terminal-receipts, claim:anticipatory-research-flow, claim:sensed-remedy-single-acquisition, integration:3219:fedf0a0603f8043b946ee5e547d56eba9cee5a57, integration:3220:91781407e3f106c7a314d85163c373371f730d91 (observed 144.0 h). Remedy: takeable: admit:flux-equivalent-peer-custody, admit:pulse-durable-terminal-receipts, claim:anticipatory-research-flow, claim:sensed-remedy-single-acquisition, integration:3219:fedf0a0603f8043b946ee5e547d56eba9cee5a57, integration:3220:91781407e3f106c7a314d85163c373371f730d91

---

Observation only. Nothing here acquires, assigns, prioritises or launches work, and no regulatory mechanism reads it.
