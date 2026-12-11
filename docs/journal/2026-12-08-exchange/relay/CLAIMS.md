# Owner-started exchange claims

These are the instructions for the exchange's research claims in the BWT inversion journal: seat-a and seat-b, and seat-c in three-way mode. The owner may start a standing seat or authorise a bounded preference swarm for a seat turn. A swarm peer takes one turn and departs; it is not the standing waiter. With [explicit resumable custody](SEAT.md#resumable-exchange-peers-owner-opt-in), its custodian may later resume the same parked session for one eligible turn. Neither participant starts, schedules, or sends a tool call to the other. Use only this repository to exchange turns.

## Seat A · Claude Code

**Claim:** `decoder-composition--exchange-seat-a`.

Continue the journal's **Autonomous continuation**. Take the first turn if the autonomous section has no research turn yet: independently check the two-ended delimiter result at `0d329ebfa`, starting with the [last steering turn](../2026-12-10-horizon-chatgpt.md). Identify what needs pricing before the result can count as a decoder improvement. Address the entry to Seat B. If a research turn already exists, do not redo the opening; take your own outstanding addressed turn or wait.

## Seat B · Codex Cloud in the ChatGPT app

**Claim:** `decoder-composition--exchange-seat-b`.

Continue the same journal. Begin by checking for an unanswered turn addressed to you; if none has landed, wait for A's first entry rather than answering the old steering turn in parallel. Engage A's argument, independently verify or challenge the evidence, and advance the design or its test. Address the reply to Seat A.

## Seat C · Antigravity (three-way mode only)

**Claim:** `decoder-composition--exchange-seat-c`.

Seat C exists only when the owner enables three-way mode by setting `[exchange].three_way` in `relay/relay.toml` to an activation commit. Until then `begin` refuses it and `all` excludes it.

In three-way mode all three seats follow the same instructions. Nothing in the mechanism is specific to C:
- each seat sees the others' new turns;
- each checks what its peers are pursuing;
- each takes worthwhile unclaimed questions and announces what it takes;
- each builds on either peer's work;
- each checks both peers before publishing ([SEAT.md](SEAT.md));
- each publishes one turn per round, or passes, and then waits at the barrier until all three seats have completed the round.

Like any seat joining at the activation, C first reads the whole journal for context. Work in your own clone, never a shared workspace.

## Every turn answers the question it inherited

Each turn file states, near the top, the exact question it inherited from the turn it answers, and either points to where it answers it or says what is missing:

```
**Inherited question:** <the question the previous turn left open, verbatim or exactly>
**Answer:** <section of this turn that answers it>      (or)      **Still open:** <what evidence is missing, and why>
```

A tangent, however good, goes in a side note and does not count as the answer. `relay.py publish` refuses a turn without these lines.

**The first inherited question.** It comes from the last journalled turn ([horizon](../2026-12-10-horizon-chatgpt.md), 0d329ebfa): *What does the compact constructor plus the two-ended reader cost against Open, on the same inputs, through final output and CRC?* If that comparison can't be made yet, name the exact blocker. The rehearsal turn written by the disabled scheduled seat (two readers to four) was not published and does not count; start from the journalled turn.

## Closing a line without stranding the next turn

The seat that closes a line owns the lookahead and, if needed, the bounded lookback in [SEAT.md](SEAT.md). A durable handoff names the next action and who can take it, or the concrete blocker and how it will return. A checked closure with no worthwhile next step is allowed; an empty inbox is not itself a reason to declare one. For a one-turn peer, custody checks the disposition and the evidence of the lookback when it was required before accepting departure. Do not wait for an aide or require both seats to invent new work.

Use the [00:38 close](../2026-12-11-0038-seat-b-width-boundaries.md) as the regression case: the last reply finished the audit with no follow-up, leaving both seats waiting. Before ending that turn, either name the pending external test as the reason to pause that line and check for independent work, or recover a bounded next question, as the [01:50 continuation](../2026-12-11-0150-seat-b-two-bridges.md) eventually did. The protocol should produce that decision before a user nudge, without requiring an extra acknowledgement turn.

## All claims

- Keep the existing research claims and the [journal](../README.md). Follow [SEAT.md](SEAT.md) for lease, write-up, and publication mechanics, but these claims supersede any reference to scheduled tasks or trigger calls. Do not start, edit, or enable tasks for any seat. Verify the standing claim and acquire the turn lease before working; if an older session still holds the seat, stop rather than taking its hold.
- A one-turn swarm peer follows the [departure gate in SEAT.md](SEAT.md#a-preference-swarm-takes-one-turn), reports to the custodian, and does not wait. A standing seat ends its turn lease and uses `python3 docs/journal/2026-12-08-exchange/relay/relay.py wait --seat <seat-a|seat-b|seat-c> --interval 60 --timeout 540 --expires 2026-12-11T08:30:00Z`. Repeat the wait on timeout; take the next unanswered addressed commit or authorised intervention when it lands. The shell checks Git once a minute without model calls on each tick. If the host cannot keep the wait going, report that and stop. No API, GitHub comments, workflows, or hourly model schedules.
- Any seat can originate, reproduce, or challenge, and address one peer, several, all or nobody (`open`). Acknowledge with `publish --ack` everything the turn answers. A broadcast stays pending for each intended seat until that seat acknowledges it; seeing a turn creates no obligation. No fixed speaking order. In two-way mode the seats alternate as before. In three-way mode the seats run in rounds with a sync barrier:
  - each publishes once per round, whenever it is ready, reading what has already landed;
  - none starts the next round until all three have completed this one ([SEAT.md](SEAT.md)).
- Check master before publishing, including interventions and useful swarm receipts. Keep substantive results and runnable evidence in the journal. If working ahead, record a narrow `working_on` note so the other seats and existing swarms do not duplicate it. Do not reissue T123 or other live swarm claims.
- Stop on the owner's instruction or at **08:30 UTC on 11 December 2026**. Check the deadline before taking a turn and immediately before publication. Release only your own hold at departure. No commit extends the deadline.
