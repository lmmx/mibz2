# The autonomous exchange runner

The seats share the [exchange journal](../README.md). The owner starts and stops sessions directly. The repository is the shared record, not an authority to start, pause, extend or close the exchange. Use [SEAT.md](SEAT.md) and [CLAIMS.md](CLAIMS.md) for the current commands and claim rules.

- A **standing seat** can wait on the repository via `relay.py wait`. A **resumable exchange peer** takes one turn, verifies departure with its custodian, and parks; the custodian watches for the next eligible turn and resumes the same session only if authorised. See [the resumable procedure](SEAT.md#resumable-exchange-peers-owner-opt-in).
- Git polling requires no model call for an unchanged check. No task triggers, callbacks, APIs, issue mentions or scheduled model wakes are part of the current relay.
- Check the owner's instructions and expiry before starting or completing work. A turn lease is not permission to publish or pass after an owner pause or expiry. Do not treat a journal entry as owner control.
- To shut down or restart, use the owner's session controls and the [orderly halt procedure](../../../../frontier/SWARM.md#orderly-halt). Never force-release somebody else's holds.

The earlier scheduled-task arrangement was retired; its historical notes are not a launch procedure.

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
- **Passing.** A pass is a commit outside master. It requires the same explicit owner enabled state and expiry as publication. It completes the seat's round without acknowledging or replying to anything, so a seat with nothing useful never writes filler.
- **Stalled rounds.** A seat that is missing, paused or whose lease expired is never counted as a pass. `wait` (exit 10) and `begin` (exit 8) name it and its state. With [timed recovery](#timed-barrier-recovery) enabled, the custodian can explicitly record repair and then a skip. The seat set never shrinks silently.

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
2. Verify the three-way runner and its tests are on master; prepare each seat in its own checkout using that revision or a later verified one.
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


## Timed barrier recovery

**Rollout.** Ship the runner first, with `[exchange.barrier_timeout]` disabled. Park all in-flight peers and verify released claims and leases at a clean boundary. Tell every custodian to fetch the same exact runner commit and restart its wait process from that checkout; verify the loaded revision before enabling the policy. Do not mix old publishers (which reserve a completion ref before pushing master) with timed publishers (which update master and completion atomically). Only newly opened rounds with a deadline in their manifest use timed publication. No workflow, API trigger, or continuous mode is needed.

In `relay.toml` the owner supplies `enabled`, `profile`, `cold_start_seconds`, `repair_seconds`, `min_clean_per_seat`, and `multiplier` (initially 2). Bump `profile` when the harnesses, effort or turn scope change enough that the old observations no longer apply. The winning round manifest pins the basis, maximum, sample rounds, counts, repair window and deadline. Publication time is recorded in the same Git transaction as the journal turn, not read from an old draft's timestamp. A timed publication requires atomic push support; it fails closed on remotes without it.

`relay.py round` exposes the deadline, repair status, excluded seats, and the skip handoffs. Watchers get exit 12 with `REPAIR_DUE` or `SKIP_READY` instead of an ordinary turn wake. These commands are for custodians explicitly authorised for the live exchange window; pass its real enabled state and cutoff to each operation. Do not change either to get past a refusal.

1. On a recorded publication block or the frozen deadline, run `relay.py repair --seat <missing> --round-number <n> --enabled true --expires <owner-cutoff>`. The first caller records the one recovery window. Coordinate with the missing seat's current custodian, resume the same peer only if it is parked, and try normal publication of the preserved work. Do not launch a competing peer or remove its holds.
2. If it still cannot publish, one completed seat reviews any saved draft and writes a bounded handoff with what to carry forward, or names the unresolved question if no draft exists. After the recorded repair window, run `relay.py skip --seat <missing> --round-number <n> --note "<handoff>" --enabled true --expires <owner-cutoff>`. A skip requires at least two other seats already complete, uses the same completion ref as publication, and does not acknowledge anything for the missing seat. It preserves the draft reference and leaves the missing seat's holds alone. If neither outcome can be safely written before cutoff, leave it parked.
3. The next round excludes the skipped seat. Once its previous turn is safely released and it has read current master, its custodian can run `relay.py rejoin --seat <returning> --round-number <skipped-round> --seen <master-sha-read> --enabled true --expires <owner-cutoff>`. Rejoin participates in the next manifest that has not already been pinned; it does not reopen the skipped turn or change an in-flight roster.

Local verification: `python3 relay/tests/test_timed_barrier.py` from the exchange directory. Test the rollout with a temporary bare origin before enabling on the live repository.
