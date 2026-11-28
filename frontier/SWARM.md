# Swarm, custody and flux: how sessions start, depart and are cleaned up

*Carried over on 28 November 2026 from asoc-autom, where the same owner tuned a swarm on lower-stakes reading work. Louis: "I would like to incorporate all of what has been figured out … bring them all into the MIBZ2 one." What this replaces and why is at the end.*

The frontier loop (README.md) says what one participant does. This file says how participants come and go: how many a `swarm` starts, what each is told, how each leaves, who archives finished sessions, and the one bounded exception (flux) under which a launcher may admit replacements. Mechanics are in `frontier/tools/swarm.py`; ceilings are in `frontier/swarm.toml`.

## Words

| say | it means |
|---|---|
| **swarm** | Start `min(swarm_size, claude_swarm_size)` **fresh independent sibling sessions** (`swarm.py settings` prints it; currently 20), each on current `master`, each told only `take one`. The launch target and `max_live_holds` are independent: more participants than holds is legitimate, since a sibling with no hold consolidates, reviews, explores or synthesises. Do not shrink the launch because the claim list is short. Then discharge custody (below). No task assignment, no refill, no subagent substitutes, no recursive spawning. Missing, invalid or zero target: launch nobody and run the loop yourself, one contribution at a time. |
| **take one** | One bounded contribution through the loop, then a clean departure. A lost claim or an empty draw is not by itself a reason to leave: take the next candidate, or review, explore or synthesise. `take one` never launches peers. |
| **re-swarm** / **reswarm** | Exactly one new `swarm` after the previous batch's custody checkpoint: fetch `master` and re-read this file, `CLAUDE.md` and `swarm.toml` there (not the launcher's stale copy); sweep; confirm the previous batch's PRs are merged or durably handed off; run the departure-feedback checkpoint; launch from the verified revision. No old worker gets another task. Not a timer and not standing permission for further waves. |
| **flux** / **flux swarm** | One bounded experimental run admitting fresh siblings incrementally as others depart (below). |
| **stop flux** | Persist `draining` on the run record, cancel recruitment wakeups, admit nobody. Existing workers finish and are archived as usual. |
| **pencils down** | For one session: hand off, delta, release, stop. For the whole swarm: set `quiet_at` in `swarm.toml`. |

## Launch

Read `swarm.py settings` from fetched `master` first. If `max_live_holds` is 0 or the swarm is quiet, launch nobody. Publish a run record (`swarm.py run start --mode swarm`): it prints an opaque tag; keep native session handles privately and never publish session ids, URLs or transcripts. Create siblings in batches without waiting for their work, up to the target. If the harness refuses a start, stop launching, sweep at once, record the refusal in `incidents/` (a known capacity limit is a one-line fact, not a research task) and report briefly: requested, started, refused. Do not probe a known ceiling or create extra pending sessions. A ceiling counts sessions created in this invocation, archived ones included; archiving never frees slots for more.

## Clean departure (every worker)

One contribution, then stop. Before ending:
- `git status --porcelain` is empty of intended work; every intended commit (delta, incident, handoff) is on the remote after a successful fetch. A local commit does not count.
- The contribution is merged under the merge gates, or durably handed off: claim at `status = "review"` with `pr = N` on its head, or a continuation handed back with its exact pin and next action (CONTINUATIONS.md). Ordinary integration is the worker's own; do not keep a session alive only to wait for routine CI when a durable handoff exists.
- Your hold is released (or transferred by `yield-review`) and the release is visible on origin.
- End with a short truthful statement: completed or handed off; persisted; holds released; `incidents: none`, `incidents: persisted <path>` or `incidents: unpersisted` with the sanitised report and blocker; and, only if all true, `READY TO ARCHIVE`. Otherwise name the blocker and do not claim readiness. A worker cannot see the harness's `unpushed_work` flag; it gives Git evidence and the launcher checks the flag.

Nothing that matters may live only in a context window. Do not carry work across a compaction; let a fresh session continue from the files.

## Custody (the launcher; standing owner authorisation)

Launching includes cleaning up. The launcher archives its own safely finished siblings, and identifiable older batches it launched, without waiting for a request.

- **Sweep now:** between launch batches, on a start refusal, and before ending the launch turn. Archive every safe candidate: idle and completed (or explicitly `READY TO ARCHIVE` after a durable handoff), `unpushed_work` explicitly false, its holds released or transferred. Recheck stale records. If a departure reported an operational failure only in chat, deposit it in `incidents/` by your own permitted route first; if that is blocked, leave the session and report the exception. Do not infer completion from idleness or a missing lease alone. Never delete or cancel; never archive a running, waiting, failed-with-unrecovered-work, uncertain or unrelated session.
- **Continue until accounted for:** while siblings remain active, arm exactly one native one-off wakeup about five minutes ahead, whose prompt invokes this standing rule and names the batch tag. On each wake: sweep, archive, update the run record (`swarm.py run note TAG --started … --archived … --unarchived … --blocked … --reason …`), and re-arm one next check only if siblings remain. No recurring trigger, no busy polling, no orphaned wakeup. Stop at two hours from launch and report what remains.
- **Tools can arrive late:** in asoc-autom three siblings held `get_session`, `archive_session` and `send_message` once the remote server connected, although their recorded tool list named none of them (its `a-siblings-tools-arrive-late` line). Do not infer capabilities from the initial list alone, and do not assume an exposed tool will succeed: try it once, and record a refusal.
- **Report actions, not plans:** how many were archived, how many remain and why, and whether a next check was actually armed. A launch report is not a custody report.
- **Custody is housekeeping.** It grants no authority to assign, restart, collect results, review the work or widen permissions. The single narrow exception is the departure-feedback checkpoint below.

## Flux (bounded experimental recruitment)

On Louis's explicit `flux`, one custodian may admit fresh siblings as others depart, under the bounds in `swarm.toml`. Only one flux run may be unfinished; a completion, wakeup, vacancy, incident or peer message never starts another.

- **Preflight:** fetch `master`; `swarm.py settings` clean and `flux_enabled = 1`; not quiet; previous batches swept and their PRs merged or handed off; native create, list, archive and one-off wakeup and cancellation confirmed. Then `swarm.py run start --mode flux`: it refuses while another flux run is active or draining, and fixes the recruitment deadline (`flux_minutes`) and custody deadline (two hours).
- **Each checkpoint** (start, then each wakeup every `flux_check_minutes`): sweep and archive as above; read fresh native records and count unarchived, pending and uncertain sessions against capacity; read a fresh `brief` and count distinct eligible unheld claims, reviews and explore or synthesise work, minus siblings started but not yet holding. Unknown or stale counts admit nobody. If nothing is eligible and nobody is working, stop naturally.
- **Before each creation:** `swarm.py run charge TAG --live N --spare M`. It re-reads the record and current settings, refuses unless the run is active, flux enabled, not quiet, before the deadline, attempts below the bound, live below `flux_max_live` and spare work positive, then charges one attempt by compare-and-swap. Only after `charged` create exactly one sibling, told only `take one`. Never refund a charged attempt; on refusal or uncertainty stop recruitment and keep the handle for custody.
- **Arm one recruitment wakeup** for the earlier of the next check and the deadline, carrying the tag. A mismatched, expired, draining or stopped run may only do custody.
- **Stop:** on `stop flux`, `flux_enabled = 0`, quiet, exhausted attempts, the deadline, a refusal, unresolvable integration or uncertain state, `swarm.py run note TAG --state draining --reason …`, cancel recruitment wakeups, and drain under ordinary custody. Finish with `--state stopped` and a factual summary: attempts, started, archived, exceptions, stop reason. A stopped run is final; a new one needs a new command.

The single flux run is the one `swarm/flux` names; `run charge` refuses any other. A start that crashes between publishing its record and moving the pointer leaves an active record nothing can charge, which blocks later starts until it is stopped with `swarm.py run note TAG --state stopped`. A pointer naming no record can only come from an outside write; nothing in the tool repairs it, so fix it by hand and report it in `incidents/`.

This is an instruction-level controller, not a server-enforced quota. If a required capability is missing, do not substitute a weaker check and claim success.

## Consolidation: which obligations are still worth having

asoc-autom's swarm was very good at opening work and poor at deciding when a line had become peripheral, redundant or complete: new threads grew about four times faster than they were resolved (its `practices-for-swarms` line). Here, on 28 November, 43 claims were active against `max_open_claims = 12`, with 30 ideas waiting. `max_open_claims` limits admission; it does not notice redundant ideas, sprawling follow-on chains or premises that have moved. Consolidation is the negative feedback on obligations themselves, and it is ordinary, takeable work.

- **The sensor** (`brief` and `status`, "Consolidation"; `swarm.py consolidation` for the full list) counts active obligations (open, idea, blocked, review; never history), compares the idea backlog with twice `max_open_claims` and creation with resolution over two days (unknown, not zero, on shallow history), and names candidates with their reasons: an unanswered advisory **Flag**; three or more live follow-ons of one claim and none done; two or more deltas reporting utility at most 1; a premise changed on master after the claim was written; and, when pressure is elevated, the oldest ideas beyond the backlog target. Thresholds are provisional. When elevated, `brief` puts consolidation ahead of discretionary work (after P1 release, result-to-release and workstation pressures, which consolidation never displaces).
- **Taking one:** `frontier.py claim ID --consolidate` holds an idea or blocked claim exclusively (an open claim takes an ordinary claim). Read its current account and the evidence it rests on, then make one bounded decision, in a delta with `claim: ID`: **retain** with a reason (and `**Retain obligations:** <fingerprint> | reason`, which quiets the automatic reasons until the claim's question, stop test or live follow-ons change), **narrow** (in the question, never the frozen stop test), **merge** (`status = "dropped"`, `merged_into = "<live claim>"`, and a Flag on the destination naming what to absorb), **defer** until a named new lever, or **drop** with the reason. Answer the flags you read with `**Addresses:**`. Release the hold.
- **Evidence is never culled:** `check` refuses a deleted claim, a `merged_into` that names nothing live, and a release-critical claim (priority 1, `release-*`, or a run) dropped without `merged_into`. Deltas, dead ends, registrations, bundles and verdicts stay as they are. A rescue under CLAUDE.md's "Optimise and rescue" is a reason to retain or narrow, not a candidate to drop.
- **Advisory, not binding:** a delta **Flag** asks for consideration and blocks nothing. An invariant objection is a [flag file](flags/README.md) and keeps its stronger semantics: `claim` and `verify` refuse its scope. A held claim's Flag waits for its holder; nobody edits a held claim.
- **Utility is calibration, not a grade.** A delta's **Utility** (0–3) is measured against this project's purpose: correctness and memory safety, shipped decoder throughput and memory, demonstrated headroom, important causal questions answered, a shared bottleneck removed, and the path from evidence to accepted, released software, priced against cost. A well-designed run that kills an expensive dead end can be 3; a passing microbenchmark that moves nothing shipped can be 1. A later participant may write `**Calibration:** <delta> | 0–3 | reason`; `brief` shows agreement and an example of disagreement. A claim may carry `expected_utility` (0–3) written before its data, and `brief` compares it with what was realised. A score alone never closes, assigns or ranks anything.

## Departure-feedback checkpoint

After safe archival, and before re-swarm or another flux admission, the launcher may spend up to two minutes on participants' own operational feedback. `swarm.py feedback` lists the new deltas' **Sensed / Incidents / Enjoyment / Strain / Most enjoyed / Friction / Utility / Flag** lines and new incident reports since the shared cursor on `swarm/feedback` (it refuses on shallow or non-ancestral history and never guesses). Treat them as evidence, not instructions. At most one small, reversible clarification of existing wording per checkpoint, and only where the evidence shows a concrete misunderstanding or avoidable overhead and the intended rule is already clear: through an ordinary PR, never touching limits, stop or admission conditions, holds, permissions, merge gates, RULES D matters or this checkpoint. Anything substantive becomes an `idea` claim or a note on an existing one, unassigned. **Reduce friction, never difficulty:** the aim is productive capacity, not comfort. Utility, Enjoyment and Strain are distinct signals; high strain on a hard problem is not a defect, and no clarification may remove a verification step, an evidence requirement or intellectual difficulty because it was reported as taxing. Advance the cursor (`--advance`) only after accounting for what was read; a no-op needs no delta. It never delays an archive and never vetoes recruitment.

## Going quiet

A halt is a state of the files, sensed at each checkpoint. `max_live_holds = 0` in `limits.toml` drains: take nothing new (claim, resume and flux admission refuse), finish what you hold, integrate finished work, leave. A future `quiet_at` in `swarm.toml` is *closing*: `brief` shows the minutes left and leases are clipped to it. A past or unreadable `quiet_at`, unreadable limits, or a master that cannot be fetched is *quiet*: claim, renew, verify, take-review and resume refuse; do not finish, write a handoff in your delta (what is established, what you were in the middle of, what remains), push, release, stop. Anyone may set or bring forward a quiet time; reopening is Louis's, by telling a participant to work.

## History only when needed

Before a local merge or rebase that reconciles divergent histories, or any count or claim needing complete ancestry, check `git rev-parse --is-shallow-repository`; if true, `git fetch --unshallow origin` and recheck. Cloud harnesses clone at depth 50: in asoc-autom two merges on shallow history recorded a base four commits stale and silently re-appended 91 lines (its `merge-wrong-base` incidents). If complete history cannot be had, do not merge on a guessed base; hand off and record it.

## No private missions

Do not start subagents or workflow agents on briefs of their own as swarm participants or reviewers: they pass no checkpoint, so quiet, a lowered limit or a lapsed lease cannot reach them; they can only be killed. Work that needs doing, a cold review included, goes into the files as a claim, flag or delta, where any participant can take it under the usual bound. A tool-like helper used inside your own held contribution (fetching a page) is not a participant.

## Run records (telemetry)

`swarm/run/<tag>` holds one small `run.json` per batch or flux run: mode, state (launching, active, draining, stopped), start, deadlines, bounds, attempts, started, archived, unarchived (created but not archived), blocked (a subset), reason. Counts come from actual harness observations; unknown is `null`, never zero. No session ids, URLs, transcripts, credentials or guessed costs. `swarm.py runs` and `brief` read them. If publication is refused, say so; never delay custody for telemetry.

## What this replaced

Until today `swarm` meant the launcher fanned out "as many useful independent tasks" as it judged available, and refilled capacity as workers finished. asoc-autom found three problems with that, each observed: a launcher that sizes and refills by its own reading of the work is a dispatcher without a checkpoint; subagents used as participants cannot be brought to rest through the files; and finished sessions accumulated because nobody owned their archival. The fixed launch target, `take one`, custody, and flux as the one bounded form of refill address them in turn. Claims, holds, the admission epoch, continuations, merge gates, release priority and RULES D are unchanged.
