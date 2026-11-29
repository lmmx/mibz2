# The swarm substrate, from asoc-autom: lifecycle, quiet, consolidation, incidents

*28 Nov, PR #1400. Second adoption from qu-reeds/asoc-autom (first: `adopt-from-asoc-autom`, same day, at asoc ccc29ae).
Reference snapshots: asoc da2cd6e/b8c16e0, mibz2 7a590d7 → 1c83b8a.*

## Why a second round

The first round (delta `2026-11-28-adopt-from-asoc-autom.md`) took the state-first brief, the cold and
damaged proofs, correspondence kinds and presence, and opened `swarm-quiet-state`. Everything since in
asoc came from running it hard on cheap work: ~100 concurrent holds, two flux runs of 30 attempts each,
49-sibling batches. What it found, and what mibz2 now does about it:

| asoc finding (evidence) | mibz2 mechanism |
|---|---|
| A launcher that sizes and refills by its own reading of the work is a dispatcher without a checkpoint | `swarm` = fixed `swarm.toml` target, each sibling told only `take one`; no refill (SWARM.md) |
| Finished cloud sessions occupy capacity until archived (asoc `session-custody`) | standing custody: sweep, archive on Git + `unpushed_work` evidence, one-off ~5 min wakeups, 2 h bound |
| Sibling 50 refused "too many tasks at once" | `claude_swarm_size = 49`, separate from `swarm_size` and from `max_live_holds` |
| Refill wanted but must be bounded (flux runs `flux-5fbe09f6`, `flux-a262f4fa`) | `swarm.py run charge`: CAS-charged attempt before each create; deadline, live and spare-work gates. Runs on `swarm/run/<tag>`, not master (master is PR-only here) |
| Failures vanished with archived transcripts; two `merge-wrong-base` reports found stale merges | `frontier/incidents/` with immutable reports, amendable receipts, grouped `brief` pressure |
| Shallow clones (depth 50) mislead | history rule; **reproduced here**: `check` gave 3 false "no merge commit" errors on the depth-50 clone, 0 after `--unshallow` |
| Threads grew ~4× faster than resolved (asoc `practices-for-swarms`) | consolidation sensor + `claim --consolidate` (below) |
| Qualitative friction notes were more discriminating than scores (enjoyment ~4, strain ~2 everywhere) | optional delta fields; departure-feedback checkpoint with cursor on `swarm/feedback`; "reduce friction, never difficulty" |
| Siblings' tools arrive after start (asoc `a-siblings-tools-arrive-late`) | custody: do not infer capability from the initial tool list |

## Consolidation, measured here

At 1c83b8a: 43 active claims (open 8, idea 30, blocked 4, review 1) against `max_open_claims = 12`;
123 claims created and 97 resolved in two days. `max_open_claims` gates admission but cannot see
redundancy, follow-on sprawl or moved premises. First sensor output named 12 candidates: 8 with a
premise changed on master after the claim was written (e.g. `u8-syms-handover-build`,
`scanner-adaptive-seam-composed`), the rest the oldest ideas beyond the backlog target (24).

Design choices against asoc's version: obligations are claims (not threads); fingerprint = question,
stop test, done-when and live follow-ons; advisory Flags live in deltas, never in `flags/` (binding
invariant objections keep their semantics); `check` refuses deleting a claim and dropping a
release-critical one without `merged_into`; P1 release, result-to-release and workstation pressures
rank above consolidation; asoc's random draw is not ported. Thresholds (2× backlog, 2:1 growth, 3
follow-ons, 2 low reports) are provisional, chosen from these counts, not asoc's.

## Not demonstrated yet

Flux asynchrony (asoc's first run behaved as three groups of ten); the CAS refs through the cloud git
proxy; whether consolidation reduces the backlog or merely relabels it. The first mibz2 flux run should
answer the first two; the ratio of claims resolved to created over the next days, the third.
