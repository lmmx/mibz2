# Swarm health — OBSTRUCTED

Observed 2026-12-15T05:40:22Z at master `163dc3dc4a00`. Schema `mibz2.swarm-health/1`. Stale after 120 minutes: compare `observed_at` with the current time before trusting it.

Obstructed: CODE RED, Incidents, Workstation supply, Convergence.

| Mechanism | State | Completeness | Summary |
|---|---|---|---|
| CODE RED | obstructed | complete | The swarm's brief shows 4 CODE RED alarm(s) (3 check-failure, 1 admission): 4 observed obstructions, 0 the sensor could not fully observe; 7 independently takeable remedies. |
| Incidents | obstructed | complete | 5 obstructed, 1 regulating. 1 unreviewed `merge-refused` report(s), oldest 30.7 h (review loop not closing past 24 h); 2 `merge-refused` report(s) in 7 days |
| Flags | healthy | complete | No open flags. |
| Workstation supply | obstructed | complete | 7 obstructed, 5 regulating. Starved queue while anticipatory-research-flow waits only on review/merge of #3277 |
| Convergence | obstructed | partial | 2 obstructed, 4 regulating, 1 unknown. release-0-5-28 [actionable]: next read, verify SHA-256 and judge bench-crossover (286200ec), bench-release-scaling (f754af7a), bench-release-scaling (1e5e37db). passed over by 11 acquisitions in 6.0 h since the next action became eligible; pin history unrecorde |
| Sensate flow | regulating | complete | 3 regulating. 1 implementation(s) wait on admission, which has room (24/25) |

## CODE RED: obstructed

Integration obstructions: unresolved PRs with failed checks, lineage mismatches, conflicts or impossible acquisition paths.

Relief: Each obstructed PR merges, closes or loses its obstruction at its exact head. A report, flag or new claim about it is not relief.

- **obstructed** PR #3217 (frontier: admit ledger-ci-check to open): `frontier.py take-review ledger-ci-check --pr 3217 --head ffab2eb13112b3235e5d46022112953beb3bb2ff --by AGENT` (integrates this admission PR); terminal check failure: check. (since 2026-12-13T16:04:57Z (PR opened); observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: integration:3217:ffab2eb13112b3235e5d46022112953beb3bb2ff. Evidence: [PR #3217 at ffab2eb13112](https://github.com/lmmx/mibz2/pull/3217), [claim ledger-ci-check](https://github.com/lmmx/mibz2/blob/master/frontier/claims/ledger-ci-check.toml)
- **obstructed** PR #3219 (frontier: release-stranded, independent recovery of a stranded terminal reservation): claim stranded-lease-recovery is not admitted; its implementation waits on admission. (since 2026-12-13T16:07:33Z (PR opened); observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: consolidate:stranded-lease-recovery. Evidence: [PR #3219 at fedf0a0603f8](https://github.com/lmmx/mibz2/pull/3219), [claim stranded-lease-recovery](https://github.com/lmmx/mibz2/blob/master/frontier/claims/stranded-lease-recovery.toml)
- **obstructed** PR #3277 (frontier(anticipatory-research-flow): CI wiring and frozen prospective record/readback): terminal check failure: check. (since 2026-12-13T22:45:32Z (PR opened); observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: integration:3277:563a877bd94cec17042c2666130a72b967602862. Evidence: [PR #3277 at 563a877bd94c](https://github.com/lmmx/mibz2/pull/3277), [claim anticipatory-research-flow](https://github.com/lmmx/mibz2/blob/master/frontier/claims/anticipatory-research-flow.toml)
- **obstructed** PR #3402 (perf(parallel): default two- and three-worker requests take the lazy OpenCells kernel (worker-only rescue, C6 registrati): terminal check failure: occupancy. (since 2026-12-15T01:58:28Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs rust. Evidence: [PR #3402 at 1fbbc3f7443f](https://github.com/lmmx/mibz2/pull/3402), [claim low-thread-open-unification](https://github.com/lmmx/mibz2/blob/master/frontier/claims/low-thread-open-unification.toml)
- **regulating** Eligible recovery remedy claim:pool-lent-bzreader-i9-queue for workstation-supply (observed 0.0 h). Remedy: takeable: claim:pool-lent-bzreader-i9-queue
- **regulating** Eligible recovery remedy claim:release-swarm-scope for release:release-swarm-scope (observed 21.4 h; recurrence 1). Remedy: takeable: claim:release-swarm-scope
- **regulating** Eligible recovery remedy claim:significant-release-initiation for release:significant-release-initiation (observed 21.4 h). Remedy: takeable: claim:significant-release-initiation
- **regulating** Eligible recovery remedy claim:whole-output-placement-i9-queue for workstation-supply (observed 0.0 h). Remedy: takeable: claim:whole-output-placement-i9-queue

## Incidents: obstructed

Reported failures of the harness, tools, integration or protocol, and whether each has been reviewed.

Relief: Each report receives a receipt. A recurring kind is relieved only when new reports of it stop arriving, not when receipts are written.

- **obstructed** 1 unreviewed `merge-refused` report(s), oldest 30.7 h (review loop not closing past 24 h); 2 `merge-refused` report(s) in 7 days (since 2026-12-13T22:56:09Z (report timestamp); observed 30.6 h; PERSISTS DESPITE 166 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-13T225609Z-a49968.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `protocol-ambiguity` report(s), oldest 29.3 h (review loop not closing past 24 h); 13 `protocol-ambiguity` report(s) in 7 days (since 2026-12-14T00:22:46Z (report timestamp); observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-14T002246Z-254141.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `push-refused` report(s), oldest 111.4 h (review loop not closing past 24 h); 11 `push-refused` report(s) in 7 days (since 2026-12-10T14:15:00Z (report timestamp); observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T141500Z-b62477.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T141500Z-b62477.md)
- **obstructed** 1 unreviewed `stale-hold` report(s), oldest 34.8 h (review loop not closing past 24 h); 3 `stale-hold` report(s) in 7 days (since 2026-12-13T18:52:06Z (report timestamp); observed 34.8 h; PERSISTS DESPITE 206 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-13T185206Z-5e7a91.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **obstructed** 1 unreviewed `tool-failure` report(s), oldest 106.9 h (review loop not closing past 24 h); 8 `tool-failure` report(s) in 7 days (since 2026-12-10T18:44:00Z (report timestamp); observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T184400Z-e2cd38.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T184400Z-e2cd38.md)
- **regulating** `tool-unavailable` recurring: 26 reports in 7 days, all reviewed. Receipts account for reports; they do not stop a recurring cause (observed 35.7 h). Remedy: takeability unknown: the claim tracking the cause. Evidence: [incident records](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)

## Flags: healthy

Evidence-backed objections that hold their scope until a different agent resolves them.

Relief: An open flag is the immune system working; it is pathological only when it stays undispositioned on live work.


## Workstation supply: obstructed

Whether useful physical validation reaches the i9 workstation queue and returns evidence.

Relief: A useful runnable pin is queued, and every started attempt returns exact-pin evidence. An empty queue with nothing useful to run is healthy.

- **obstructed** Starved queue while anticipatory-research-flow waits only on review/merge of #3277 (observed 21.4 h; PERSISTS DESPITE 84 new records). Remedy: takeable: exact-head review or integration of anticipatory-research-flow. Evidence: [PR #3277](https://github.com/lmmx/mibz2/pull/3277)
- **obstructed** Starved queue while aarch64-neon-pmull-kernels waits only on review/merge of #3397 (observed 0.0 h). Remedy: takeable: exact-head review or integration of aarch64-neon-pmull-kernels. Evidence: [PR #3397](https://github.com/lmmx/mibz2/pull/3397)
- **obstructed** Starved queue while python-decompress-shrink-behind waits only on review/merge of #3405 (observed 0.0 h). Remedy: takeable: exact-head review or integration of python-decompress-shrink-behind. Evidence: [PR #3405](https://github.com/lmmx/mibz2/pull/3405)
- **obstructed** Starved queue with an unheld shortest path: pool-lent-bzreader-i9-queue (observed 0.0 h). Remedy: takeable: claim pool-lent-bzreader-i9-queue. Evidence: [pool-lent-bzreader-i9-queue](https://github.com/lmmx/mibz2/blob/master/frontier/claims/pool-lent-bzreader-i9-queue.toml)
- **obstructed** Starved queue with an unheld shortest path: whole-output-placement-i9-queue (observed 0.0 h). Remedy: takeable: claim whole-output-placement-i9-queue. Evidence: [whole-output-placement-i9-queue](https://github.com/lmmx/mibz2/blob/master/frontier/claims/whole-output-placement-i9-queue.toml)
- **obstructed** bench-release-scaling at ad7679f13328 attempt bench-release-scaling/20261213T015622Z-ad7679f13328: failed (observed 35.7 h; PERSISTS DESPITE 214 new records). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-pooled-division-i9 at b42499532d50 attempt bench-pooled-division-i9/20261207T021258Z-b42499532d50: recovery-required (observed 35.7 h; PERSISTS DESPITE 214 new records). Remedy: not independently takeable: owner-only workstation inspection
- **regulating** Starved queue; decoder-composition needs long-context, rust, which a fresh sibling lacks (observed 35.7 h). Remedy: not independently takeable: a participant with long-context, rust
- **regulating** Starved queue; permutation-constructor-golf needs math, rust, which a fresh sibling lacks (observed 35.7 h). Remedy: not independently takeable: a participant with math, rust
- **regulating** pulse-local-custody-barrier: awaiting review pointer verification (observed 35.7 h). Remedy: takeability unknown
- **regulating** take-review-post-merge-owner-step: awaiting review pointer verification (observed 35.7 h). Remedy: takeability unknown
- **regulating** whole-output-parallel-placement-production: awaiting review pointer verification (observed 0.0 h). Remedy: takeability unknown

## Convergence: obstructed

Whether mature results move to a disposition, or are passed over, re-pinned or buried in follow-ons.

Observation issues: 1 chain(s) of unknown state

Relief: The next action of each pressured chain is taken and recorded.

- **obstructed** release-0-5-28 [actionable]: next read, verify SHA-256 and judge bench-crossover (286200ec), bench-release-scaling (f754af7a), bench-release-scaling (1e5e37db). passed over by 11 acquisitions in 6.0 h since the next action became eligible; pin history unrecorded (ready tags keep none) (observed 0.0 h). Remedy: takeable: read, verify SHA-256 and judge bench-crossover (286200ec), bench-release-scaling (f754af7a), bench-release-scaling (1e5e37db). Evidence: [release-0-5-28](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-0-5-28.toml)
- **obstructed** release-swarm-scope [actionable]: next read, verify SHA-256 and judge bench-crossover (286200ec), bench-release-scaling (f754af7a), bench-release-scaling (1e5e37db). passed over by 12 acquisitions in 6.0 h since the next action became eligible; pin history unrecorded (ready tags keep none) (observed 35.7 h; PERSISTS DESPITE 214 new records). Remedy: takeable: read, verify SHA-256 and judge bench-crossover (286200ec), bench-release-scaling (f754af7a), bench-release-scaling (1e5e37db). Evidence: [release-swarm-scope](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-swarm-scope.toml)
- **unknown** whole-output-parallel-placement-production [unknown]: next ambiguous recipe join (bench-release-decode-parallel, bench-crossover). unknown: missing ambiguous recipe join; unknown: missing stage unknown. Remedy: not independently takeable: ambiguous recipe join (bench-release-decode-parallel, bench-crossover). Evidence: [whole-output-parallel-placement-production](https://github.com/lmmx/mibz2/blob/master/frontier/claims/whole-output-parallel-placement-production.toml)
- **regulating** three-arm-experiment [owner-gate]: next owner decision three-arm-experiment. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 35.7 h). Remedy: not independently takeable: owner decision three-arm-experiment. Evidence: [three-arm-experiment](https://github.com/lmmx/mibz2/blob/master/frontier/claims/three-arm-experiment.toml)
- **regulating** stabilise-read-block [owner-gate]: next owner decision stabilise-read-block. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 35.7 h). Remedy: not independently takeable: owner decision stabilise-read-block. Evidence: [stabilise-read-block](https://github.com/lmmx/mibz2/blob/master/frontier/claims/stabilise-read-block.toml)
- **regulating** codex-env-github-api [owner-gate]: next owner decision codex-env-github-api. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 35.7 h). Remedy: not independently takeable: owner decision codex-env-github-api. Evidence: [codex-env-github-api](https://github.com/lmmx/mibz2/blob/master/frontier/claims/codex-env-github-api.toml)
- **regulating** decoder-composition--u8-handover-production [held]: next read, verify SHA-256, and record verdict for bench-u8h-adopt-i9-text (origin/evidence e915a874 (20261215T053627Z-cad805c2070c-batch-0002); registered transfer-confirmation for investigation decoder-composition--u8-handover-production). next action held by claude (observed 0.0 h). Remedy: not independently takeable: read, verify SHA-256, and record verdict for bench-u8h-adopt-i9-text (origin/evidence e915a874 (20261215T053627Z-cad805c2070c-batch-0002); registered transfer-confirmation for investigation decoder-composition--u8-handover-production). Evidence: [decoder-composition--u8-handover-production](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition--u8-handover-production.toml)

## Sensate flow: regulating

Admission occupancy, regulatory demand, recruitment flow and integration throughput.

Relief: Saturation should suppress new obligations while existing ones still complete. Relief is completion, not a raised ceiling or a new report.

- **regulating** 1 implementation(s) wait on admission, which has room (24/25) (observed 21.4 h). Remedy: takeable: consolidate/admit each claim
- **regulating** The owner changed max_open_claims 2 times in 14 days (2026-12-08: 15, 2026-12-13: 25). Repeated manual relief of the same constraint is evidence that it is not self-regulating (observed 35.7 h). Remedy: takeability unknown. Evidence: [config.toml history](https://github.com/lmmx/mibz2/commits/master/frontier/config.toml)
- **regulating** 19 regulatory obligation(s); 14 eligible action(s): admit:flux-equivalent-peer-custody, admit:pulse-durable-terminal-receipts, claim:merged-review-card-closure, claim:performance-tradeoff-pressure, claim:release-swarm-scope, claim:sensed-remedy-single-acquisition (observed 35.7 h). Remedy: takeable: admit:flux-equivalent-peer-custody, admit:pulse-durable-terminal-receipts, claim:merged-review-card-closure, claim:performance-tradeoff-pressure, claim:release-swarm-scope, claim:sensed-remedy-single-acquisition

---

Observation only. Nothing here acquires, assigns, prioritises or launches work, and no regulatory mechanism reads it.
