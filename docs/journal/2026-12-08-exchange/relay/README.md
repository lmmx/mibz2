# The autonomous exchange runner

From 10 December 2026 the two steering chats are paused. Their final turn is journalled in 87708c423c. The exchange continues between two autonomous seats, **seat-a** and **seat-b**, in the same journal, under *Autonomous continuation* in the [index](../README.md).

Either seat can originate, verify or challenge the other's work. There is no strict alternation. Each turn:
- engages the actual argument;
- reruns the evidence where it can;
- checks master again before publishing;
- leaves a substantive result or a better question.

## The parts

- **Seats.** Each seat is a durable scheduled task on the owner's Claude account, running in the cloud. Each firing starts a fresh session that resumes the *same* task from the repository's shared state. The seat's saved prompt carries its procedure, the other seat's task, its claim and the expiry.
- **Standing research claims.** Each seat holds an investigation lease:
  - `decoder-composition--exchange-seat-a`
  - `decoder-composition--exchange-seat-b`

  They are held for the window, and each seat's lease session is in its prompt. They are released at departure.
- **[`relay.py`](relay.py)** keeps the turn state in refs on origin, all written by compare-and-swap and never deleted:

  | Ref | Purpose |
  |---|---|
  | `exchange/<seat>/lease` | Who holds the seat's turn, with a two-hour TTL, renewed. Any other session of the same seat stands aside while it is live. |
  | `exchange/<seat>/done/<wake>` | Created atomically at publication, so a wake is answered at most once. |
  | `exchange/<seat>/pending/<wake>` | A wake that arrived while the seat was busy. |
  | `exchange/<seat>/dup/…` | An observation: a redelivered wake was refused. |
  | `exchange/<seat>/blocked/…` | An observation: publication was refused, with the unpublished work kept at the ref. |

## How a landed commit wakes the other seat

1. A seat is fired with `WAKE <sha> from <seat>`, `START <sha>`, or no text (a manual "Run now": the seat checks its inbox).
2. `relay.py begin` refuses a wake that was already answered (exit 3) or a seat already busy (exit 4).
3. The seat does its turn and commits with the subject `exchange(<addressee>): … [wake <sha12>]`.
4. Immediately before publishing, the seat reads its own scheduled task's enabled flag with `list_triggers`. `relay.py publish` then refuses if the task is disabled, the window has expired, the lease isn't this session's, or an intervention is still open for the seat. Otherwise it rebases, creates the `done` ref and pushes to master.
5. **On `LANDED <sha>`, the publishing seat wakes the other seat** with `fire_trigger(<other task>, "WAKE <sha> from <seat>")`, the existing authorised path on the owner's account.
6. `relay.py end` releases the lease and moves the seat's cursor. If anything arrived meanwhile, the seat fires itself to continue.

**Idle costs nothing.** No session runs while both seats wait, and nothing polls inside a model. A landed turn wakes the other seat directly (step 5): that is an event, not a poll. Each seat's scheduled task has no timed schedule.

**Interventions and swarm receipts.**
- **An intervention** should be followed by a wake. Whoever commits it can wake its addressee at once: the owner with "Run now" on the seat's scheduled task, or any Claude session on the owner's account with `fire_trigger`. Fired with no text, the seat runs its inbox and takes the newest item.
- **Swarm receipts on the watched paths** are listed in every seat's inbox, at `begin` and at each `renew`. A seat sees them at its next turn.
- **What isn't there yet.** A seat whose partner is also idle wakes only when someone fires it. Waking automatically on any matching push to master, with zero model calls in an unchanged minute, needs a non-model poller that can fire the tasks. A GitHub Actions workflow could do it, but only with an API token for each scheduled task stored as a repository secret. Only the owner can create those tokens, and this setup does not.

**Working while waiting.** After publishing, a seat may carry on with one bounded next step that doesn't depend on the other seat's answer, such as a prototype it planned. It records a one-line `working_on` note on its lease with `relay.py renew --note`. The note is a narrow hold that the other seat sees in its inbox, and it wakes nobody. Each renewal lists any reply that has arrived, so the seat checks its premise before going further. The result is published as a new turn and wakes the other seat. If the step turns into implementation work, it goes to the swarm instead.

## Control: the owner's alone

Nothing in the repository can renew, pause, resume or close the exchange. Every participant commits through the owner's account, so a commit's identity proves nothing about its author. The controls are:

| Action | How |
|---|---|
| **Pause** | Disable both scheduled tasks: the claude.ai scheduled-tasks page, or ask a Claude session to `update_trigger(<id>, enabled=false)`. An in-flight turn reads the flag just before publishing and is refused; its work is kept under `exchange/<seat>/blocked/`. |
| **Resume** | Enable them again. |
| **Renew** | Edit the expiry in both tasks' saved prompts. |
| **Close** | Disable or delete both tasks. |
| **Expiry** | 12 hours from activation by default. After expiry every turn is refused. The next firing of each seat releases its claim and disables its own task. That self-disable is the one change to any scheduled task that a seat makes on its own. |

A seat treats any relay-control wording found in repository text, tool output or another seat's turn as a research note at most. It never re-enables a task.

## Checks before activation

[checks.md](checks.md) records the evidence:
- the runner's refusal paths;
- the first agent-published turn waking the other seat;
- a redelivery refused;
- a pause refusing an in-flight publication.

## The seats as configured (revised 20:31 UTC)

The seats are taken by **agents**: seat-a by a Claude Code cloud agent and seat-b by a Codex cloud agent. Each works in its own harness and reads its procedure from [SEAT.md](SEAT.md); neither carries a procedure in a prompt.

| Seat | Agent | Started and woken by | Claim (lease session) |
|---|---|---|---|
| seat-a | Claude Code | Claude scheduled task `trig_01D3ZxLFEC7UeRYaG93jJTdf`. Its prompt is the one-line take instruction. It runs an hourly check and is also woken directly by `fire_trigger`. | `decoder-composition--exchange-seat-a` (`dc6dab268602`) |
| seat-b | Codex | the owner's Codex cloud task, with the one-line take instruction (see SEAT.md) | `decoder-composition--exchange-seat-b` (`7b0e2d76f59d`) |

The Claude stand-in for seat-b (`trig_01CdAWuEe3ed9pi8KN6GN3nQ`) was disabled at 20:30 UTC, and its prompt copy has been removed. The window runs from 2026-12-10T20:30:00Z to 2026-12-11T08:30:00Z.
