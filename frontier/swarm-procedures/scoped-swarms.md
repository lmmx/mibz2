# Scoped and preference swarms

**When to read:** Load only on an explicit `coverage swarm`, `pref swarm`/`preference swarm`, `regulatory swarm` or `release swarm`, as the launcher of that batch; a peer told `take one with preference for …`, `take one within regulation` or `take one within release` reads only the section naming its own scope.

*Moved verbatim from [SWARM.md](../SWARM.md) on 13 December 2026 (claim `standing-instruction-context-budget`); only relative links were rewritten. "Above" and "below" keep their SWARM.md meaning: SWARM.md retains a stub heading, in the original order, for every moved section. The common contract in SWARM.md still binds.*
## Coverage swarm

`coverage swarm N` is an explicit owner request for one coverage and consolidation pass, with
one bounded preference swarm of up to N independent peers if justified. Without N, cap it at
one. It is a lexicon procedure using existing tools, not a new runner mode, recurring watch,
automatic successor or standing launch authority.

1. **Read the two views together.** Pin fresh master and run the existing frontier brief with
   actual capabilities. Use the six-way [claim-flow breakdown](../../docs/journal/2026-12-08-exchange/claim-flow-analysis/README.md):
   decoder research and proofs, decoder implementation and API, benchmarks and measurement,
   swarm and workstation operations, release preparation and publication, and writing and
   documentation. Compare a recent completed window with a prior comparable one when useful.
   Exclude the partial day from rate comparisons. Counts describe the register, not effort,
   quotas or all work. Check actual landed results, current holds and arrivals, review heads,
   queue/receipts, owner decisions and live aide work.
2. **Distinguish quiet, blocked and neglected.** For each type find its last meaningful move
   and smallest useful next action or actual blocker. A quiet category need not supply work.
   Neglect means a concrete, still-useful obligation with no owner or meaningful progress and
   an independently takeable next step. A low count alone is not a candidate. Reconcile stale
   rows against authoritative merge, release and evidence receipts. Do not recreate completed
   work or admit new ideas to fill a category. Count a shared remedy once even when it unblocks
   several categories.
3. **Honour pressure, then spend on gaps.** All safety and owner gates and existing recovery,
   P1 release, result-to-release, workstation and consolidation precedence still apply.
   Coverage guides choices within that order. Prefer closing, integrating, narrowing or
   unblocking existing work over opening another claim. Check conflicts, arrivals, actual
   capabilities, admission, spending and custody before sizing the batch, including zero.
   When inputs needed for a safe launch are unknown, report that and launch nobody.
4. **Execute once and report.** Give peers the same bounded preference brief; each independently
   chooses and takes eligible work through the ordinary atomic path. Do not duplicate another
   run, skip dependencies, fill spare slots or refill a batch. Use existing run records,
   custody and departure. Return a compact six-category readback: what moved, what's blocked
   or already owned, and the next useful action if any. No change to release authority,
   hardware dispatch permissions, relay settings or seats is implied.

## Preference swarm

Owner direction, 2 December 2026. `pref swarm` and `preference swarm` are performative instructions for one ordinary finite swarm on the invoked harness, not a request for advice. This is a recruitment and selection preference, not a scoped or assigned swarm. The owner may add a plain-language preferred activity or mix (and an explicit smaller batch bound); no new command-line parser, role registry, score or priority field is introduced.

Read [HARNESS-PROFILES.md](../HARNESS-PROFILES.md) at this point of use. Sense current demand, actual harness and native headroom from fresh state. The default preferred activities are:

- Antigravity / AGY (including a known Antigravity Neon runtime): experimental algorithm design, native composition and empirical performance dissection.
- Codex: mathematical discovery, exact reusable operations and constructive counterexamples.
- Claude Code: production engineering, validation and integration, and regulatory engineering.

Use an explicit owner preference or mix in place of the default. If the harness is unidentified or has no evidenced profile and the owner did not specify a preference, use ordinary `take one` and report that no default preference was established. Do not infer model identity from a harness name, start another harness remotely, partition the wave into assignments, or launch a successor. The profiles also help the owner choose which harness to invoke for the work mix; that recommendation is not a launch.

Execute the ordinary Launch and applicable independent-peer preflight/custody procedure, with the same configured target bounded by actual permitted headroom, explicit smaller owner bound, quiet, exclusion and spending limits. Use the existing finite `swarm.py run start --mode swarm` record; mention the shared preference in its ordinary reason/checkpoint text. No new mode in the run schema. A preference is not a reason to count claims as slots, launch unavailable work, or change any ordinary admission or integration gate.

The only change to the common peer brief is `take one with preference for <activity or mix>`; for an inherited workspace using independent clones it is `take one with preference for <activity or mix> in your own clone: <DIR>`. The phrase is identical across the batch apart from the clone directory. It means: read fresh `brief`, honour the ordinary recovery, returned-evidence and release obligations first, then **favour** eligible discretionary questions in the stated activity when comparably useful. Independently formulate the question, choose and acquire through the ordinary atomic path. If preferred work is held, blocked, unavailable, exhausted or less useful than another eligible opportunity, take that other work without requesting permission; a preference is neither a gate nor a veto. It follows neither that every peer must do the preferred activity nor that a contribution may omit its own implementation, review, validation or integration responsibilities. No fixed ratio within a mix; no new priority, ownership, role or capability requirement. Ordinary `swarm`, `take one`, regulatory swarm, flux and pulse are unchanged.

## Release swarm

Owner direction, 1 December 2026: release scope restricts work selection; it is not a different scheduler or spending authority. On an explicit `release swarm`, fetch fresh master and read the existing release-completion pressure and the current release's next unmet gates (`frontier.py brief`, `docs/RELEASING.md` §2a). Eligible work is independently takeable work on the current release and its necessary transitive dependencies: exact-head integration, registered regression repair, recalibration, preparation and queueing, returned-evidence readback, publication, package verification and required post-release reporting. An unrelated result, a release-shaped filename, ordinary P1 work or spare capacity is not enough. The bound is the distinct eligible atomic actions less pending arrivals, capped by the configured target, native headroom and reservation capacity; held, externally waiting, unknown, unavailable-capability and not-yet-unblocked downstream actions attract nobody, and shared dependencies count once. Every peer gets the identical `take one within release`; a lost acquisition means another in-scope action or departure, never general research. Ordinary custody, quiet/drain and all spending, integration, safety and evidence gates apply; a finished batch does not extinguish release pressure or start another.

**Command:** `python3 frontier/tools/swarm.py release --arrivals N --headroom N --can CAPS` (the read-only projection in `frontier/tools/release_scope.py`, reviewed in #3223) prints the live release demand, its eligible actions, the visible obstructions and the launch bound, or refuses (`unavailable; launch nobody`) on unfetchable master, quiet, drain, unknown arrivals or any unreadable shared state. Launch at most the bound it prints, never more and never on a refusal; zero eligible actions means launch nobody. A peer told `take one within release` reads the same command (with `--arrivals 0`) and chooses only among the eligible actions it lists, acquiring atomically; a lost acquisition means another listed action or departure. The projection follows registered dependencies one level and does not model a release's own unregistered recalibration or preflight work, so a release whose only leaf is its own claim admits at most one peer: that is the serial path, not a reason to raise the bound.

**Qualification:** multi-peer launch uses only that command's bound. If the command is unavailable on the fetched master, or refuses, do not estimate a batch or reuse the ordinary target: with no outstanding custody and a single independently takeable release action at a fresh checkpoint, a serial `take one within release` is the permitted fallback; otherwise report the exact blocker or use the existing continuation, and launch nobody.

## Regulatory swarm

*The `regulatory swarm` / `swarm on regulation only` row of SWARM.md's Words table, verbatim; "this file" there meant SWARM.md.*

Explicit owner request for one scoped batch. From fresh shared state, restrict the sensed first-priority recovery subset to work restoring the swarm's regulatory mechanisms and their necessary dependencies. Deduplicate by independently takeable action, not by PR or symptom: shared dependencies count once. Start at most `min(eligible distinct actions minus pending arrivals, swarm_size, claude_swarm_size, actual permitted headroom)` fresh siblings (floor zero). Each receives the same scoped `take one` instruction, chooses independently and acquires exclusive ownership before substantive work. Held, unknown, external and unavailable-capability work supplies no launches. Do not fill spare slots, fall back to ordinary research, refill, or launch a successor automatically. Stop on exhausted eligible scope; normal custody and all existing admission, quiet, spending and integration gates apply. `swarm.py regulate --arrivals N [--headroom N]` computes this from fresh state through the same recovery projection `brief` shows and keeps three things apart. **Demand** is every unterminated regulatory claim, recognised by the function it declares (`regulates`, from the closed vocabulary `REGULATORY_FUNCTIONS` in `tools/swarm.py`: ownership, admission, integration, reservation liveness, contribution terminality, preservation, custody, recruitment, pressure sensing, recovery), not by the file its mechanism lives in; undeclared cards premised on this file, `swarm.toml`, `tools/swarm.py` or `sensate-backpressure.md` are inferred and labelled so, and `regulates = []` opts out. **Eligibility** follows each demand's dependencies through admission (`admit:`, i.e. `claim ID --consolidate` within `max_open_claims`; a non-P1 idea whose latest delta retains it at its current fingerprint is instead an obstructed root naming that delta, until a changed fingerprint, a later delta or a live hold; the `max_open_claims - open` free slots are charged once across all `admit:` actions, so with k free slots at most k count toward supply and the rest are listed as sharing them), its PR's integration, and the open PRs its card links for operational verification, classified only by the existing acquisition paths. **Supply** is the launch bound. It lists every demand with its functions, each eligible action with its acquisition command, each obstructed root with its exact reason and legitimate remedy, and the bound. Zero eligible actions with nonzero demand launches nobody, but is reported as unmet demand with its blockers, never as a healthy regulatory system; it says "unavailable; launch nobody" whenever the live projection, arrivals or shared state is unknown. Use only once the reviewed live recovery projection and atomic exclusion are operational; otherwise report unavailable without improvising a batch. Ordinary `swarm` is unchanged.

## Exchange and aide words

*Rows of SWARM.md's Words table, verbatim.*

| say | it means |
|---|---|
| **Exchange seat preference** | In `pref swarm 1: exchange seat <seat> … until <deadline>`, prefer one eligible research turn, not a standing seat. The deadline caps custody and publication; the peer ends, releases its hold, and passes `depart` and the custodian's turn check. Do not keep the peer polling or launch a successor without separate standing authority. See [seat custody and departure](../../docs/journal/2026-12-08-exchange/relay/SEAT.md#a-preference-swarm-takes-one-turn). |
| **Resumable exchange peer** | Explicit owner opt-in for a named exchange seat and deadline: the same native session takes one turn, passes `depart`, and parks between turns. Only its custodian can resume it for a fresh eligible turn. Parked is not retired; retirement remains terminal, and ordinary peers are not resumable. Requires verified same-session resume and custody. See [resumable exchange custody](../../docs/journal/2026-12-08-exchange/relay/SEAT.md#resumable-exchange-peers-owner-opt-in). |
| **swarm aide** | As a role, a swarm custodian attached to a research relay. As a command, `swarm aide <relay> until <deadline>` defaults to live intake, watches the journal for delegated, unclaimed work, sizes and executes bounded preference swarms, and retains custody. Distinct batches may overlap when the harness supports durable custody and the shared limits allow it. The aide never takes a work claim or occupies a relay seat. See [the standing swarm-aide instruction](../../docs/journal/2026-12-08-exchange/support-worker.md). |
| **swarm aide live** | The default intake mode. At a fresh start, record the current `origin/master` SHA. Only relay turns published after that cursor can offer or explicitly re-offer work for admission. Read older turns for context and duplicate checks, not to fill the queue. |
| **swarm aide catch-up** | Explicit opt-in to consider still-open offers already in the journal at startup, then follow new turns as in live mode. Existing claims, answered work, and all ordinary admission and custody limits still apply. |
| **lookback swarm** | `lookback swarm [N] <journal or question>` commissions one bounded preference swarm to recover missed continuations from a pinned research record. Find an older lead made actionable by newer evidence and give the cheapest decisive test. An owner may invoke it directly; a swarm aide may commission it after a consequential dead end within its existing limits. Prefer two independent peers when there are distinct angles worth checking; use one or none when warranted. No backlog refill or automatic successor. See [lookback guidance](../../docs/journal/2026-12-08-exchange/support-worker.md#look-back-for-missed-continuations). |
