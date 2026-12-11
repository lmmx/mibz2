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

## The seats as configured (final, 20:58 UTC)

Each seat is taken by one peer launched by the owner as `pref swarm 1` in its own harness: Claude Code for seat-a, and Codex cloud in the ChatGPT app for seat-b. The peer acquires its own seat claim and follows [CLAIMS.md](CLAIMS.md) and [SEAT.md](SEAT.md). Between turns it waits on the repository with `relay.py wait`. No scheduled task, API call or workflow is involved: both scheduled tasks from the earlier set-up are disabled, and the set-up holds have been released. The window ends at 2026-12-11T08:30:00Z.

## Three-way mode (prepared, off)

Three-way mode extends the existing two-way sync to three peers, and it always runs with a **sync barrier**. That barrier is the three-seat form of what two seats already do: at N=2 the first seat to publish waits for the only other seat.

There is no mode selector and no continuous variant. The continuous-exchange panels in [relay-timing-modes](../relay-timing-modes/README.md) are for comparison only. It adds no seat-specific watcher, relay step or dispatcher: every seat uses the same `relay.py inbox` / `begin` / `publish` / `pass` / `wait`.

It is off while `[exchange].three_way` is empty, and A/B behaviour is then unchanged. seat-c (one Antigravity agent) takes part only in this mode.

**Rounds.** Round 1 starts at the activation commit with the active seats (a, b, c); each round's seat set is fixed.
- **Recording the round.** The first seat to begin a round records it once as `exchange/rounds/<n>`, holding the round number, its start revision and its seat set.
- **Completing it.** Each seat completes the round exactly once, with one landed turn or a `pass`, recorded as `exchange/<seat>/round/<n>`.
- **Working in parallel.** Seats work in parallel and publish whenever ready, reading peer turns that have already landed.
- **The barrier.** A seat that has published can read later turns, but `begin` refuses it (exit 8) and `wait` holds it until every seat in the round has completed. Addressed commits, interventions and open questions that arrive meanwhile queue for the next round and cannot bypass it.
- **The next round's start.** Round n+1 starts from the newest landed turn of round n (round n's own start if every seat passed). That is computed from refs alone, so a seat that polls late gets the same revision. It reads that revision before beginning.
- **No extra traffic.** There are no read receipts, no second wait and no speaking order.
- **Passing.** A pass is a commit outside master. It completes the seat's round without acknowledging or replying to anything, so a seat with nothing useful never writes filler.
- **Stalled rounds.** A seat that is missing, paused or whose lease expired is never counted as a pass. `wait` (exit 10) and `begin` (exit 8) name it and its state; the owner decides whether to stop or restart it. The seat set never shrinks silently.

**Publishing safely.**
- `publish --seen <sha>` names the newest peer turn read. A newer one, including one that lands between the check and the push, gives exit 7.
- On exit 7 the draft stays committed locally (rebased, and also kept under `exchange/<seat>/blocked/`) and nothing is acknowledged.
- The seat's `done/` and `round/` claims on an unlanded draft move with the retry. A second publication or pass in the same round is refused.

**Peer sync (every seat).** The inbox lists:
- `peer_turns`;
- `open_questions` (`**Open question:**`, key `<turn-file-stem>#<n>`, answered when a later turn's `**Inherited question:**` names the key), with whoever is taking them;
- `peers_working_on` (from `begin` / `renew --note`);
- `round` (number, pinned start, who has completed, `may_begin`, `waiting_on`).

**What stays as it is:**
- **Obligations.** Explicit addressing: one seat, a comma list, `both` (seat-a and seat-b), `all`, or `open` for no reply owed.
- **Acknowledgement per seat.** `publish --ack` records `exchange/<seat>/ack/<sha12>`, so a broadcast stays pending for each intended seat until that seat acknowledges it. Interventions added from the activation on use this rule; earlier ones keep the status-line rule. Seeing a turn creates no obligation.
- **Cursors.** Each seat keeps its own cursor. A seat joining at the activation starts there and reads earlier history as context. `end` never moves a cursor past an addressed commit that seat still owes, so an older unhandled wake is never skipped.

**Cutover requires a clean handoff.** Running sessions don't reload code or configuration, and the two-seat runner knows nothing of rounds. Mixed versions are therefore not supported. The owner's steps:
1. Stop seat-a's and seat-b's sessions at a point where neither has a turn in flight, and check with `relay.py show` that both leases are released.
2. Merge this change.
3. Set `[exchange].three_way` to a commit already on master, in a commit of its own. An ordinary journal commit is never permission to activate.
4. Start all three seats fresh.

As a backstop, `begin` refuses to open or join a round (exit 9, CUTOVER) while any other seat holds a live lease taken by the two-seat runner.

**Comparison data.** `relay.py round` prints the current round and the history of completed rounds. For each seat in each round it gives the landed turn or pass, its time, files, subject, inherited questions and declared open questions. That is enough to count reactive turns per resolved question, follow-through and time to resolution later, without running anything on the live relay.

[tests/test_seat_c.py](tests/test_seat_c.py) runs it all in a local fixture:
- A/B compatibility against the two-seat runner; the two-way inbox unchanged; no rounds and no barrier in two-way mode;
- C off by default; the cutover refusal;
- routing, per-seat acknowledgement, duplicates, expiry and pause;
- round 1, in the order B, C, A:
  - C picks up B's unaddressed open question and publishes `exchange(open)`;
  - B and C cannot begin round 2 before A finishes, even with a targeted wake or an open question, and C's wait holds and names A;
  - A is refused once for a stale `--seen`, then continues C's result;
  - C's wait returns `ROUND 2` as soon as A lands, and all three seats get the same start revision even after an unrelated commit lands;
  - A's reply to C, which arrived after C published, is still owed by C in round 2;
- round 2, in the order C, A, B: A lands while B's push is in flight, so B gets exit 7 with its draft kept and nothing acknowledged, then retries and lands; a duplicate is refused; a new B session resumes from the refs alone;
- round 3: B passes without filler, A's expired lease and A's pause keep the barrier closed, then A restarts and passes, and round 4 starts from C's turn.
