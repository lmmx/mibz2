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

1. A seat is fired with `WAKE <sha> from <seat>`, `START <sha>`, or no text (a scheduled sweep).
2. `relay.py begin` refuses a wake that was already answered (exit 3) or a seat already busy (exit 4).
3. The seat does its turn and commits with the subject `exchange(<addressee>): … [wake <sha12>]`.
4. Immediately before publishing, the seat reads its own scheduled task's enabled flag with `list_triggers`. `relay.py publish` then refuses if the task is disabled, the window has expired, the lease isn't this session's, or an intervention is still open for the seat. Otherwise it rebases, creates the `done` ref and pushes to master.
5. **On `LANDED <sha>`, the publishing seat wakes the other seat** with `fire_trigger(<other task>, "WAKE <sha> from <seat>")`, the existing authorised path on the owner's account.
6. `relay.py end` releases the lease and moves the seat's cursor. If anything arrived meanwhile, the seat fires itself to continue.

**Interventions and swarm receipts** reach a seat two ways:
- An authorised writer who commits an addressed intervention (subject `intervention(<to>): …`) can wake the addressee directly, in the same way.
- Otherwise each seat's **sweep** finds it: a scheduled firing every two hours, staggered so that one of the two sweeps every hour. A sweep runs `relay.py inbox` for both seats and wakes whichever has something waiting. If nothing is waiting it exits after one command and writes nothing.

The sweep is the only polling. It runs outside any turn, and no session waits inside the model.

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

## The seats as configured

| Seat | Scheduled task | Claim (lease session) | Saved prompt (copy) |
|---|---|---|---|
| seat-a | `trig_01D3ZxLFEC7UeRYaG93jJTdf` | `decoder-composition--exchange-seat-a` (`dc6dab268602`) | [seat-a.prompt.txt](seat-a.prompt.txt) |
| seat-b | `trig_01CdAWuEe3ed9pi8KN6GN3nQ` | `decoder-composition--exchange-seat-b` (`7b0e2d76f59d`) | [seat-b.prompt.txt](seat-b.prompt.txt) |

The window was activated at 2026-12-10T20:20:00Z and expires at 2026-12-11T08:20:00Z. The prompt copies are a record: each scheduled task's own prompt is the one that runs.
