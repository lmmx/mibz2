# Swarm, custody and flux: how sessions start, depart and are cleaned up

*Carried over on 28 November 2026 from asoc-autom, where the same owner tuned a swarm on lower-stakes reading work. Louis: "I would like to incorporate all of what has been figured out … bring them all into the MIBZ2 one." What this replaces and why is at the end.*

The frontier loop (README.md) says what one participant does. This file says how participants come and go: how many a `swarm` starts, what each is told, how each leaves, who archives finished sessions, and the one bounded exception (flux) under which a launcher may admit replacements. Mechanics are in `frontier/tools/swarm.py`; ceilings are in `frontier/swarm.toml`.

## Read by operation

This file is the common contract. Command-specific procedures live in [swarm-procedures/](swarm-procedures/) and are loaded only when their trigger applies; a link elsewhere is not a mandatory import. Every moved section keeps a stub heading below, in its original place, so existing links and "above"/"below" references still resolve. The machine-readable form of this table is [swarm-procedures/applicability.toml](swarm-procedures/applicability.toml); `swarm.py context` measures each scenario's mandatory read set from it.

| you are | read | load only when triggered |
|---|---|---|
| a worker told `take one` (any scope) | [README loop](README.md#the-loop-autonomous-work-towards-10-gbs), [Clean departure](#clean-departure-every-worker), [Going quiet](#going-quiet), and your scope's row in [Words](#words) | your own scope's section of [scoped swarms](swarm-procedures/scoped-swarms.md) when told `take one with preference for …`, `take one within regulation` or `take one within release`; [independent peers](swarm-procedures/independent-peers.md) when your brief names `in your own clone: <DIR>`; [consolidation](swarm-procedures/consolidation.md) when admitting or consolidating claims; [bootstrap recovery](swarm-procedures/bootstrap-recovery.md) on `recover` |
| a launcher of `swarm` or `re-swarm` | this file and [custody](swarm-procedures/custody.md) | [independent peers](swarm-procedures/independent-peers.md) on a non-native runtime or own-clone brief; [halt and takeover](swarm-procedures/halt-and-takeover.md) on those owner commands |
| a launcher of a scoped or preference swarm | the above and [scoped swarms](swarm-procedures/scoped-swarms.md) | as above |
| a flux or pulse custodian | the above and [flux and pulse](swarm-procedures/flux-and-pulse.md) | [bootstrap recovery](swarm-procedures/bootstrap-recovery.md) when recruitment itself is obstructed |
| anyone, for background | — | [history](swarm-procedures/history.md) (reference only) |

## Words

| say | it means |
|---|---|
| **swarm** / **swarm()** | Execute the ordinary swarm on a bare invocation, not a discussion of the word. Start the configured target of **fresh independent sibling sessions** (`swarm.py settings` prints it), limited by the actual runtime's verified headroom and the configured ceiling, each on current `master`, each told only `take one`. The ordinary target is currently 40 per harness. The repository-wide ceiling of 80 simultaneous work holds counts exclusive reservations. These limits measure different things: more participants than holds is legitimate, since a sibling with no hold consolidates, reviews, explores or synthesises. Do not shrink the launch because the claim list is short. Then discharge custody (below). No task assignment, no refill, no private-mission subagents, no recursive spawning. The equivalent independent-peer path below is available only after its preflight. Missing, invalid or zero target: launch nobody and run the loop yourself, one contribution at a time. |
| **pref swarm** / **preference swarm** | One explicitly requested ordinary-sized independent swarm with a shared soft activity preference, derived from the actual harness's [observed profile](HARNESS-PROFILES.md) or an owner-specified mix. Prefer that work within ordinary discretionary selection, never restrict eligibility or assign claims. Same launch, spending, independence and custody bounds; no refill or successor. See [Preference swarm](#preference-swarm). |
| **exchange seat preference**, **resumable exchange peer**, **swarm aide** (**live**, **catch-up**), **lookback swarm** | Exchange and swarm-aide commands. Their definitions moved verbatim to [Exchange and aide words](swarm-procedures/scoped-swarms.md#exchange-and-aide-words); read them only when one is invoked or you hold an exchange seat or aide role. |
| **orderly halt** | `orderly halt <scope>` stops new work and preserves useful unfinished work by default. `orderly halt <scope> — fresh turn` instead leaves unfinished work behind and starts any later turn from the published journal. Neither form launches a successor. See [Orderly halt](#orderly-halt). |
| **hard takeover** | `hard takeover <seat>` authorises the receiving custodian to clear the stopped predecessor’s leftover holds for that seat and take it fresh from the published journal. Use only after the owner confirms the predecessor stopped; the owner need not supply session IDs. See [Hard takeover](#hard-takeover). |
| **coverage swarm** | `coverage swarm N` asks for one sweep of all work types and at most N independent peers for useful neglected work. Existing pressures retain priority; coverage means checking every category, not staffing every category. See [Coverage swarm](#coverage-swarm). |
| **regulatory swarm** / **swarm on regulation only** | Explicit owner request for one scoped batch restricted to restoring the swarm's regulatory mechanisms and their necessary dependencies, sized by `swarm.py regulate`; each peer is told `take one within regulation`. The launcher reads the full definition, moved verbatim to [Regulatory swarm](swarm-procedures/scoped-swarms.md#regulatory-swarm); a peer reads this row and that file's Regulatory swarm section, then acquires atomically. |
| **release swarm** / **swarm on release only** | Explicit owner request for one finite release-scoped batch. Use the [release swarm](#release-swarm) procedure below; each fresh peer receives `take one within release` and independently chooses and acquires an eligible release-critical action. No refill or unrelated work. |
| **take one** | One bounded investigation or completed engineering outcome through the loop, then a clean departure. It may span many variants, repairs and implementation/validation/integration steps (CAPABILITIES.md). A failed arm, note, PR or queued run does not end eligible justified work within scope and budget. A lost claim or empty draw means refresh and choose other eligible work. `take one` never launches peers. |
| **re-swarm** / **reswarm** | Exactly one new `swarm` after the previous batch's custody checkpoint: fetch `master` and re-read this file, `CLAUDE.md` and `swarm.toml` there (not the launcher's stale copy); sweep; confirm the previous batch's PRs are merged or durably handed off; run the departure-feedback checkpoint; launch from the verified revision. No old worker gets another task. Not a timer and not standing permission for further waves. |
| **flux** / **flux swarm** | One bounded experimental run admitting fresh siblings incrementally as others depart (below). |
| **stop flux** | Persist `draining` on the run record, cancel recruitment wakeups, admit nobody. Existing workers finish and are archived as usual. |
| **pulse** / **pulse flux** | One independently bounded run of synchronised generations, clocked by its own departures and shared returned workstation evidence. Concurrent explicit pulses are allowed up to `pulse_max_concurrent` (below). |
| **stop pulse** | As `stop flux`, for this custodian's pulse run (or the owner's explicitly named run); never drain another merely because it shares the repository. |
| **pencils down** | For one session: hand off, delta, release, stop. For the whole swarm: set `quiet_at` in `swarm.toml`. |
| **recover** | Diagnose a concrete obstruction and pursue the smallest independently takeable remedy under [bootstrap recovery](#bootstrap-recovery); prefer existing participants. A bounded exception to recruitment exclusion, not another swarm mode. No additional peer until the reviewed admission and custody enforcement is operational or the owner separately authorises that specific peer. |

## Coverage swarm

Moved verbatim to [Scoped and preference swarms](swarm-procedures/scoped-swarms.md#coverage-swarm). Load only on an explicit `coverage swarm`, `pref swarm`/`preference swarm`, `regulatory swarm` or `release swarm`, as the launcher of that batch; a peer told `take one with preference for …`, `take one within regulation` or `take one within release` reads only the section naming its own scope.

## Launch

A bare `swarm` or `swarm()` from the owner is a performative instruction to execute this section: fetch and read the repository's current rules, without a second prompt, confirmation or explanation-only turn. Explicit status and stop requests keep their ordinary meanings. Read `swarm.py settings` from fetched `master` first. If `max_live_holds` is 0 or the swarm is quiet, launch nobody. Publish a run record (`swarm.py run start --mode swarm`): it prints an opaque tag; keep native session handles privately and never publish session ids, URLs or transcripts. Create siblings in batches without waiting for their work, up to the lesser of the configured target and actual permitted runtime headroom. Record a smaller verified runtime ceiling, not a failed request to exceed it (hosted Codex reported six available peer slots on 30 November; this is an observation, not a permanent Codex limit). If the harness refuses a start, stop launching, sweep at once, record the refusal in `incidents/` (a known capacity limit is a one-line fact, not a research task) and report briefly: requested, started, refused. Do not probe a known ceiling or create extra pending sessions. A ceiling counts sessions created in this invocation, archived ones included; archiving never frees slots for more.

## Preference swarm

Moved verbatim to [Scoped and preference swarms](swarm-procedures/scoped-swarms.md#preference-swarm). Load only on an explicit `coverage swarm`, `pref swarm`/`preference swarm`, `regulatory swarm` or `release swarm`, as the launcher of that batch; a peer told `take one with preference for …`, `take one within regulation` or `take one within release` reads only the section naming its own scope.

## Release swarm

Moved verbatim to [Scoped and preference swarms](swarm-procedures/scoped-swarms.md#release-swarm). Load only on an explicit `coverage swarm`, `pref swarm`/`preference swarm`, `regulatory swarm` or `release swarm`, as the launcher of that batch; a peer told `take one with preference for …`, `take one within regulation` or `take one within release` reads only the section naming its own scope.

## Equivalent independent peers (owner decision, 29 November 2026)

Moved verbatim to [Equivalent independent peers](swarm-procedures/independent-peers.md#equivalent-independent-peers-owner-decision-29-november-2026). Load only when launching or retiring peers on a runtime without Claude's native sibling path (Codex, Antigravity/Neon, independent clones, a resident or shared-filesystem peer), or when a peer brief names `in your own clone: <DIR>`.

## Clean departure (every worker)

One contribution, then stop. Before ending:
- **Preserve all intended work, then check it:** run `python3 frontier/tools/swarm.py depart` last (read-only). After a fresh fetch it compares every local branch, a detached HEAD, stashes and uncommitted changes with the branches live on origin, and reports which local refs are *redundant* (tip already on a live origin branch) and what is *not preserved*. Push, commit or explain anything not preserved. If redundant refs remain and the worktree is clean, `depart --prune` may remove them (never the checked-out branch; compare-and-swap; refused with uncommitted changes, a stash, another worktree or an unpreserved detached HEAD). Quote its final line in your departure statement. The invariant is preserved work, not the absence of branches.
- The contribution is merged under the merge gates, or durably handed off: claim at `status = "review"` with `pr = N` on its head, or a continuation handed back with its exact pin and next action (CONTINUATIONS.md). Ordinary integration is the worker's own; do not keep a session alive only to wait for routine CI when a durable handoff exists.
- **If your own harness refuses an integration call** (opening your PR, or the merge under the gates), and the refusal comes from your session's permission check rather than a gate: do not retry or reword the call to get past it. Push the exact branch, record one incident naming the refused operation, the branch and its exact head, and the prepared PR title and body, then release your hold and depart as handed off. The custodian completes that one action (Custody, *Complete a refused integration*); the work is never left waiting for the owner.
- Your hold is released (or transferred by `yield-review`) and the release is visible on origin.
- End with a short truthful statement: completed or handed off; persisted; holds released; `incidents: none`, `incidents: persisted <path>` or `incidents: unpersisted` with the sanitised report and blocker; and, only if all true, `READY TO ARCHIVE`. Otherwise name the blocker and do not claim readiness. A worker cannot see the harness's `unpushed_work` flag. That flag also counts redundant local refs the session never made (the clone-time `master`, fetched PR heads: custody-recovery, #1435), which is why `depart` reports them.

Nothing that matters may live only in a context window. Checkpoint important work before compaction or departure. Resume from durable files after compaction; compaction alone does not end a bounded investigation, reset its budget or authorise a successor launch. Honour quiet, explicit stops and original finite deadlines; when departure is necessary, preserve the exact next action for an eligible peer.

## Orderly halt

Moved verbatim to [Orderly halt and hard takeover](swarm-procedures/halt-and-takeover.md#orderly-halt). Load only on an owner `orderly halt <scope>` or `hard takeover <seat>`.

## Hard takeover

Moved verbatim to [Orderly halt and hard takeover](swarm-procedures/halt-and-takeover.md#hard-takeover). Load only on an owner `orderly halt <scope>` or `hard takeover <seat>`.

## Custody (the launcher; standing owner authorisation)

Moved verbatim to [Launcher custody, departure feedback and run records](swarm-procedures/custody.md#custody-the-launcher-standing-owner-authorisation). Mandatory for every launcher (any `swarm`, `re-swarm`, scoped swarm, flux or pulse) from the first creation until departure. A worker told `take one` does not read it.

## Flux (bounded experimental recruitment)

Moved verbatim to [Flux and pulse](swarm-procedures/flux-and-pulse.md#flux-bounded-experimental-recruitment). Load only on an explicit `flux`, `stop flux`, `pulse`, `stop pulse`, or when resuming or recovering such a run's custody.

## Pulse: synchronised generations clocked by workstation evidence

Moved verbatim to [Flux and pulse](swarm-procedures/flux-and-pulse.md#pulse-synchronised-generations-clocked-by-workstation-evidence). Load only on an explicit `flux`, `stop flux`, `pulse`, `stop pulse`, or when resuming or recovering such a run's custody.

### Recovering terminal pulse custody after a reconnect

Moved verbatim to [Flux and pulse](swarm-procedures/flux-and-pulse.md#recovering-terminal-pulse-custody-after-a-reconnect).

## Consolidation: which obligations are still worth having

Moved verbatim to [Consolidation](swarm-procedures/consolidation.md#consolidation-which-obligations-are-still-worth-having). Load when consolidating, admitting (`claim ID --consolidate`), narrowing, merging, deferring or dropping claims, or when registering new work against a full board.

## Departure-feedback checkpoint

Moved verbatim to [Launcher custody, departure feedback and run records](swarm-procedures/custody.md#departure-feedback-checkpoint). Mandatory for every launcher (any `swarm`, `re-swarm`, scoped swarm, flux or pulse) from the first creation until departure. A worker told `take one` does not read it.

## Going quiet

A halt is a state of the files, sensed at each checkpoint. `max_live_holds = 0` in `limits.toml` drains: take nothing new (claim, resume and flux admission refuse), finish what you hold, integrate finished work, leave. A future `quiet_at` in `swarm.toml` is *closing*: `brief` shows the minutes left and leases are clipped to it. A past or unreadable `quiet_at`, unreadable limits, or a master that cannot be fetched is *quiet*: claim, renew, verify, take-review and resume refuse; do not finish, write a handoff in your delta (what is established, what you were in the middle of, what remains), push, release, stop. Anyone may set or bring forward a quiet time; reopening is Louis's, by telling a participant to work.

## History only when needed

Before a local merge or rebase that reconciles divergent histories, or any count or claim needing complete ancestry, check `git rev-parse --is-shallow-repository`; if true, `git fetch --unshallow origin` and recheck. Cloud harnesses clone at depth 50: in asoc-autom two merges on shallow history recorded a base four commits stale and silently re-appended 91 lines (its `merge-wrong-base` incidents). If complete history cannot be had, do not merge on a guessed base; hand off and record it.

## No private missions

Do not start subagents or workflow agents on briefs of their own as swarm participants or reviewers: such private missions pass no checkpoint, so quiet, a lowered limit or a lapsed lease cannot reach them. Only the equivalent independent peers that meet the preflight and custody requirements above may participate; the primitive's name alone grants nothing. Work that needs doing, a cold review included, goes into the files as a claim, flag or delta, where any participant can take it under the usual bound. A tool-like helper used inside your own held contribution (fetching a page) is not a participant.

## Bootstrap recovery

Moved verbatim to [Bootstrap recovery](swarm-procedures/bootstrap-recovery.md#bootstrap-recovery). Load only on `recover`, or when ordinary recruitment is itself the verified obstruction.

## Run records (telemetry)

Moved verbatim to [Launcher custody, departure feedback and run records](swarm-procedures/custody.md#run-records-telemetry). Mandatory for every launcher (any `swarm`, `re-swarm`, scoped swarm, flux or pulse) from the first creation until departure. A worker told `take one` does not read it.

**A stopped run's snapshot is never rewritten; a later disposition supersedes it in sensing** (owner, 13 December 2026). Whoever later establishes what became of a stopped run's handles records it with `swarm.py run dispose TAG --file JSON`, an append-only chain on `swarm/disposition/<tag>` naming the exact snapshot revision and, per original handle, three independent facts: *preserved* (exact origin ref and commit, a passing `depart --repo`, the run record that evidences it), *retired* (native archive, physical kill or verified terminal retirement, with evidence) and *complete* (merge commit on master or a stop verdict at a master path). None implies another, and a handle the record omits stays unknown. `swarm.py runs`, `swarm.py dispositions` and the health flow read the newest valid disposition over the snapshot; one that names another revision, cites an absent ref or is malformed changes nothing and is reported. It records facts only: it never retires, reactivates or relieves terminal-pulse or bootstrap custody, which keep their own evidence paths.

## What this replaced

Moved verbatim to [What the swarm rules replaced](swarm-procedures/history.md#what-this-replaced). Reference only: why the swarm rules took this shape. Never a mandatory read.
