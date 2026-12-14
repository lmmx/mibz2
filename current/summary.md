# Swarm health — OBSTRUCTED

Observed 2026-12-14T08:16:48Z at master `b9ba4587c998`. Schema `mibz2.swarm-health/1`. Stale after 120 minutes: compare `observed_at` with the current time before trusting it.

Obstructed: CODE RED, Incidents, Workstation supply. Also unknown: Convergence.

| Mechanism | State | Completeness | Summary |
|---|---|---|---|
| CODE RED | obstructed | partial | The swarm's brief shows 8 CODE RED alarm(s) (3 other, 2 check-failure, 2 ancestry-unknown-unobserved, 1 admission): 6 observed obstructions, 2 the sensor could not fully observe; 7 independently takeable remedies. |
| Incidents | obstructed | complete | 2 obstructed, 4 regulating. 1 unreviewed `push-refused` report(s), oldest 90.0 h (review loop not closing past 24 h); 11 `push-refused` report(s) in 7 days |
| Flags | healthy | complete | No open flags. |
| Workstation supply | obstructed | complete | 3 obstructed, 4 regulating. Starved queue while anticipatory-research-flow waits only on review/merge of #3277 |
| Convergence | unknown | partial | No pathology seen in a partial observation; that is not health: 2 chain(s) of unknown state |
| Sensate flow | regulating | complete | 4 regulating. 1 implementation(s) wait on admission, which has room (22/25) |

## CODE RED: obstructed

Integration obstructions: unresolved PRs with failed checks, lineage mismatches, conflicts or impossible acquisition paths.

Observation issues: PR scan bounded to 12 of 14 linked PRs

Relief: Each obstructed PR merges, closes or loses its obstruction at its exact head. A report, flag or new claim about it is not relief.

- **obstructed** PR #3217 (frontier: admit ledger-ci-check to open): `frontier.py take-review ledger-ci-check --pr 3217 --head ffab2eb13112b3235e5d46022112953beb3bb2ff --by AGENT` (integrates this admission PR); terminal check failure: check. (since 2026-12-13T16:04:57Z (PR opened); observed 0.0 h). Remedy: takeable: integration:3217:ffab2eb13112b3235e5d46022112953beb3bb2ff. Evidence: [PR #3217 at ffab2eb13112](https://github.com/lmmx/mibz2/pull/3217), [claim ledger-ci-check](https://github.com/lmmx/mibz2/blob/master/frontier/claims/ledger-ci-check.toml)
- **obstructed** PR #3219 (frontier: release-stranded, independent recovery of a stranded terminal reservation): claim stranded-lease-recovery is not admitted; its implementation waits on admission. (since 2026-12-13T16:07:33Z (PR opened); observed 0.0 h). Remedy: takeable: consolidate:stranded-lease-recovery. Evidence: [PR #3219 at fedf0a0603f8](https://github.com/lmmx/mibz2/pull/3219), [claim stranded-lease-recovery](https://github.com/lmmx/mibz2/blob/master/frontier/claims/stranded-lease-recovery.toml)
- **obstructed** PR #3277 (frontier(anticipatory-research-flow): CI wiring and frozen prospective record/readback): terminal check failure: check. (since 2026-12-13T22:45:32Z (PR opened); observed 0.0 h). Remedy: takeable: integration:3277:563a877bd94cec17042c2666130a72b967602862. Evidence: [PR #3277 at 563a877bd94c](https://github.com/lmmx/mibz2/pull/3277), [claim anticipatory-research-flow](https://github.com/lmmx/mibz2/blob/master/frontier/claims/anticipatory-research-flow.toml)
- **obstructed** PR #3294 (perf(decode_parallel): whole-output first-touch to production, with its frozen §2c i9 screen): `frontier.py claim decoder-composition --investigation whole-output-first-touch-production --mechanism decode-parallel-output-assembly --question 'Production validation and C6 adoption of exact whole-output first-touch candidate 0a276e1a (owner #3257, §2b/§2d): rebase onto current master, B5 review of its unsafe, Miri, CI paired bench, frozen i9 adoption confirmation against the shipped decoder; merge after 0.5.25 publishes (no stale of its pinned evidence).' --checkpoint work --by AGENT` then integrate PR #3294 at d67a3c7b8685944d5436a052401f26b595bd06e5 under the ordinary gates (re-acquires the released investigation and carries its PR; frontier/CAPABILITIES.md). (since 2026-12-14T00:28:52Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs long-context, rust. Evidence: [PR #3294 at d67a3c7b8685](https://github.com/lmmx/mibz2/pull/3294), [claim decoder-composition--whole-output-first-touch-production](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition--whole-output-first-touch-production.toml)
- **obstructed** PR #3296 (research(pool-osf-vs-shipped): register the pool with OSF against the shipped decoder before data): `frontier.py claim decoder-composition --investigation pool-osf-vs-shipped --mechanism pool-osf-vs-shipped-matched --question 'Does the PSHL whole-block pool with OSF beat the shipped default decoder on the i9 under matched corpus sizes, timing boundaries, core budgets and output contracts (registration #3296, FIT TO QUEUE 6323378283 at aafed4f1)?' --checkpoint research/pool-osf-vs-shipped --by AGENT` then integrate PR #3296 at aafed4f1630275b3bb95f74940b649a65993d7e7 under the ordinary gates (re-acquires the released investigation and carries its PR; frontier/CAPABILITIES.md). (since 2026-12-14T00:34:54Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs long-context, rust. Evidence: [PR #3296 at aafed4f16302](https://github.com/lmmx/mibz2/pull/3296), [claim decoder-composition--pool-osf-vs-shipped](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition--pool-osf-vs-shipped.toml)
- **obstructed** PR #3297 (research(pool-vs-shipped-decode-parallel): register the pool against the shipped decode_parallel on one contract): `frontier.py claim decoder-composition --investigation pool-vs-shipped-decode-parallel --mechanism pool-dispatch-decode-parallel --question 'On current master (OSF default, #3253), does the whole-block pool (decode_pooled) beat the shipped decode_parallel under the identical contract (&[u8] -> whole Vec<u8>) on the i9 across Wikidata x1/x4 and guards at 4/10/20 threads? (resumed: #3297 is the one queued run, #3296 its conditional follow-up)' --checkpoint research/pool-vs-shipped-decode-parallel --by AGENT` then integrate PR #3297 at 58d23a6cf50f311dcbde1bb8abf95ff5ee7ca2ec under the ordinary gates (re-acquires the released investigation and carries its PR; frontier/CAPABILITIES.md). (since 2026-12-14T00:35:08Z (PR opened); observed 0.0 h). Remedy: not independently takeable: external: needs long-context, rust. Evidence: [PR #3297 at 58d23a6cf50f](https://github.com/lmmx/mibz2/pull/3297), [claim decoder-composition--pool-vs-shipped-decode-parallel](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition--pool-vs-shipped-decode-parallel.toml)
- **unknown** PR #3305 (frontier(result-to-release): join investigations, not programmes; done claims keep a declared production route; cite evi): PR #3305 head f14d91e113d2806e1dcd3a7f6b19831b4215a926: producer-base ancestry unknown for b9ba4587c9980267aeacaa77878115f63d4ea7d8; cannot advertise take-review. (since 2026-12-14T02:59:21Z (PR opened)). Remedy: not independently takeable: unknown: PR #3305 head f14d91e113d2806e1dcd3a7f6b19831b4215a926: producer-base ancestry unknown for b9ba4587c9980267aeacaa77878115f63d4ea7d8; cannot advertise take-review. Evidence: [PR #3305 at f14d91e113d2](https://github.com/lmmx/mibz2/pull/3305), [claim result-to-release](https://github.com/lmmx/mibz2/blob/master/frontier/claims/result-to-release.toml)
- **unknown** PR #3306 (frontier(release-0-5-24-a6a): combined 0.5.25 VALID PASS against py-0.5.24; receipt; pinned-4 ADOPT deferred to 0.5.26): PR #3306 head 7ae1a39b790142430757d8fef34baea9671d7e90: producer-base ancestry unknown for b29a26864d673576e2fb406e9ed7c48aa4d46307; cannot advertise take-review. (since 2026-12-14T08:16:38Z (PR opened)). Remedy: not independently takeable: unknown: PR #3306 head 7ae1a39b790142430757d8fef34baea9671d7e90: producer-base ancestry unknown for b29a26864d673576e2fb406e9ed7c48aa4d46307; cannot advertise take-review. Evidence: [PR #3306 at 7ae1a39b7901](https://github.com/lmmx/mibz2/pull/3306), [claim release-0-5-24-a6a](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-0-5-24-a6a.toml)
- **regulating** Eligible recovery remedy claim:release-0-5-24-a6a for release:release-0-5-24-a6a (observed 0.0 h). Remedy: takeable: claim:release-0-5-24-a6a
- **regulating** Eligible recovery remedy claim:release-swarm-scope for release:release-swarm-scope (observed 0.0 h; recurrence 1). Remedy: takeable: claim:release-swarm-scope
- **regulating** Eligible recovery remedy claim:result-to-release for release:result-to-release (observed 0.0 h). Remedy: takeable: claim:result-to-release
- **regulating** Eligible recovery remedy claim:significant-release-initiation for release:significant-release-initiation (observed 0.0 h). Remedy: takeable: claim:significant-release-initiation

## Incidents: obstructed

Reported failures of the harness, tools, integration or protocol, and whether each has been reviewed.

Relief: Each report receives a receipt. A recurring kind is relieved only when new reports of it stop arriving, not when receipts are written.

- **obstructed** 1 unreviewed `push-refused` report(s), oldest 90.0 h (review loop not closing past 24 h); 11 `push-refused` report(s) in 7 days (since 2026-12-10T14:15:00Z (report timestamp); observed 0.0 h). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T141500Z-b62477.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T141500Z-b62477.md)
- **obstructed** 1 unreviewed `tool-failure` report(s), oldest 85.5 h (review loop not closing past 24 h); 8 `tool-failure` report(s) in 7 days (since 2026-12-10T18:44:00Z (report timestamp); observed 0.0 h). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-10T184400Z-e2cd38.md](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-12-10T184400Z-e2cd38.md)
- **regulating** 1 unreviewed `merge-refused` report(s), oldest 9.3 h (reported, awaiting review); 2 `merge-refused` report(s) in 7 days (since 2026-12-13T22:56:09Z (report timestamp); observed 9.2 h). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-13T225609Z-a49968.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **regulating** 1 unreviewed `protocol-ambiguity` report(s), oldest 7.9 h (reported, awaiting review); 16 `protocol-ambiguity` report(s) in 7 days (since 2026-12-14T00:22:46Z (report timestamp); observed 0.0 h). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-14T002246Z-254141.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **regulating** 1 unreviewed `stale-hold` report(s), oldest 13.4 h (reported, awaiting review); 3 `stale-hold` report(s) in 7 days (since 2026-12-13T18:52:06Z (report timestamp); observed 13.4 h). Remedy: takeable: write a review receipt under the relevant claim. Evidence: [2026-12-13T185206Z-5e7a91.md](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)
- **regulating** `tool-unavailable` recurring: 26 reports in 7 days, all reviewed. Receipts account for reports; they do not stop a recurring cause (observed 14.3 h). Remedy: takeability unknown: the claim tracking the cause. Evidence: [incident records](https://github.com/lmmx/mibz2/blob/swarm/incidents/incidents.json)

## Flags: healthy

Evidence-backed objections that hold their scope until a different agent resolves them.

Relief: An open flag is the immune system working; it is pathological only when it stays undispositioned on live work.


## Workstation supply: obstructed

Whether useful physical validation reaches the i9 workstation queue and returns evidence.

Relief: A useful runnable pin is queued, and every started attempt returns exact-pin evidence. An empty queue with nothing useful to run is healthy.

- **obstructed** Starved queue while anticipatory-research-flow waits only on review/merge of #3277 (observed 0.0 h). Remedy: takeable: exact-head review or integration of anticipatory-research-flow. Evidence: [PR #3277](https://github.com/lmmx/mibz2/pull/3277)
- **obstructed** bench-release-scaling at ad7679f13328 attempt bench-release-scaling/20261213T015622Z-ad7679f13328: failed (observed 14.3 h; PERSISTS DESPITE 130 new records). Remedy: not independently takeable: owner-only workstation inspection
- **obstructed** bench-pooled-division-i9 at b42499532d50 attempt bench-pooled-division-i9/20261207T021258Z-b42499532d50: recovery-required (observed 14.3 h; PERSISTS DESPITE 130 new records). Remedy: not independently takeable: owner-only workstation inspection
- **regulating** Starved queue; decoder-composition needs long-context, rust, which a fresh sibling lacks (observed 14.3 h). Remedy: not independently takeable: a participant with long-context, rust
- **regulating** Starved queue; permutation-constructor-golf needs math, rust, which a fresh sibling lacks (observed 14.3 h). Remedy: not independently takeable: a participant with math, rust
- **regulating** pulse-local-custody-barrier: awaiting review pointer verification (observed 14.3 h). Remedy: takeability unknown
- **regulating** take-review-post-merge-owner-step: awaiting review pointer verification (observed 14.3 h). Remedy: takeability unknown

## Convergence: unknown

Whether mature results move to a disposition, or are passed over, re-pinned or buried in follow-ons.

Observation issues: 2 chain(s) of unknown state

Relief: The next action of each pressured chain is taken and recorded.

- **unknown** decoder-composition [unknown]: next ambiguous recipe join (bench-oracle-crossing-nocopy, bench-oracle-crossing-mreal, bench-oracle-crossing-lend, bench-oracle-crossing-faithful, bench-oracle-crossing-realscan, bench-oracle-crossing-pool, bench-pool-thread-counters, bench-pool-delivery-delay, bench-pool-contention-competitor, bench-osf-adopt-i9, bench-pool-osf-vs-shipped). unknown: missing ambiguous recipe join; unknown: missing stage unknown. Remedy: not independently takeable: ambiguous recipe join (bench-oracle-crossing-nocopy, bench-oracle-crossing-mreal, bench-oracle-crossing-lend, bench-oracle-crossing-faithful, bench-oracle-crossing-realscan, bench-oracle-crossing-pool, bench-pool-thread-counters, bench-pool-delivery-delay, bench-pool-contention-competitor, bench-osf-adopt-i9, bench-pool-osf-vs-shipped). Evidence: [decoder-composition](https://github.com/lmmx/mibz2/blob/master/frontier/claims/decoder-composition.toml)
- **unknown** explore [unknown]: next ambiguous recipe join (bench-coop-policy-paired, bench-coop-workers-knee, bench-coop-policy-smt). unknown: missing ambiguous recipe join; unknown: missing stage unknown. Remedy: not independently takeable: ambiguous recipe join (bench-coop-policy-paired, bench-coop-workers-knee, bench-coop-policy-smt). Evidence: [explore](https://github.com/lmmx/mibz2/blob/master/frontier/claims/explore.toml)
- **regulating** three-arm-experiment [owner-gate]: next owner decision three-arm-experiment. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 14.3 h). Remedy: not independently takeable: owner decision three-arm-experiment. Evidence: [three-arm-experiment](https://github.com/lmmx/mibz2/blob/master/frontier/claims/three-arm-experiment.toml)
- **regulating** stabilise-read-block [owner-gate]: next owner decision stabilise-read-block. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 14.3 h). Remedy: not independently takeable: owner decision stabilise-read-block. Evidence: [stabilise-read-block](https://github.com/lmmx/mibz2/blob/master/frontier/claims/stabilise-read-block.toml)
- **regulating** codex-env-github-api [owner-gate]: next owner decision codex-env-github-api. owner-only gate (decision listed once below; no agent pressure, no polling) (observed 14.3 h). Remedy: not independently takeable: owner decision codex-env-github-api. Evidence: [codex-env-github-api](https://github.com/lmmx/mibz2/blob/master/frontier/claims/codex-env-github-api.toml)
- **regulating** release-0-5-24-a6a [actionable]: next release-in-progress: v0.5.24.a6a preflight bundle returned unread (origin/evidence bde03884 (20261213T232912Z)); read, verify SHA-256, and record explicit verdict for bench-release-preflight (never infer pass from arrival). pickup history unknown (not zero); pin history unrecorded (ready tags keep none) (observed 0.0 h). Remedy: takeable: release-in-progress: v0.5.24.a6a preflight bundle returned unread (origin/evidence bde03884 (20261213T232912Z)); read, verify SHA-256, and record explicit verdict for bench-release-preflight (never infer pass from arrival). Evidence: [release-0-5-24-a6a](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-0-5-24-a6a.toml)
- **regulating** release-swarm-scope [actionable]: next release-in-progress: vswarm.scope preflight bundle returned unread (origin/evidence bde03884 (20261213T232912Z)); read, verify SHA-256, and record explicit verdict for bench-release-preflight (never infer pass from arrival). pickup history unknown (not zero); pin history unrecorded (ready tags keep none) (observed 14.3 h). Remedy: takeable: release-in-progress: vswarm.scope preflight bundle returned unread (origin/evidence bde03884 (20261213T232912Z)); read, verify SHA-256, and record explicit verdict for bench-release-preflight (never infer pass from arrival). Evidence: [release-swarm-scope](https://github.com/lmmx/mibz2/blob/master/frontier/claims/release-swarm-scope.toml)

## Sensate flow: regulating

Admission occupancy, regulatory demand, recruitment flow and integration throughput.

Relief: Saturation should suppress new obligations while existing ones still complete. Relief is completion, not a raised ceiling or a new report.

- **regulating** 1 implementation(s) wait on admission, which has room (22/25) (observed 0.0 h). Remedy: takeable: consolidate/admit each claim
- **regulating** The owner changed max_open_claims 2 times in 14 days (2026-12-08: 15, 2026-12-13: 25). Repeated manual relief of the same constraint is evidence that it is not self-regulating (observed 14.3 h). Remedy: takeability unknown. Evidence: [config.toml history](https://github.com/lmmx/mibz2/commits/master/frontier/config.toml)
- **regulating** 19 regulatory obligation(s); 15 eligible action(s): admit:flux-equivalent-peer-custody, admit:performance-tradeoff-pressure, admit:pulse-durable-terminal-receipts, claim:merged-review-card-closure, claim:pressure-convergence-refinement, claim:release-swarm-scope (observed 14.3 h). Remedy: takeable: admit:flux-equivalent-peer-custody, admit:performance-tradeoff-pressure, admit:pulse-durable-terminal-receipts, claim:merged-review-card-closure, claim:pressure-convergence-refinement, claim:release-swarm-scope
- **regulating** Integration congestion: 14 PR(s) awaiting review or merge against 0 merged in 6 h (flux pauses recruitment on this) (observed 14.3 h). Remedy: takeability unknown

---

Observation only. Nothing here acquires, assigns, prioritises or launches work, and no regulatory mechanism reads it.
