# What nine retained scanners have to wait for

[Prediction](SCANNER-RULE.md) at `07fbff729` ·
[Implementation](team/team.rs) · [Model](team/protocol.py) ·
[Counts](results-T/protocol.txt)

T still has **one global scan barrier**. On success there is no
requirement for the caller to wait a second time until every scanner
acknowledges its assignment. None of the nine sends depends on the
previous recipient starting work. A scheduler could still delay any
recipient. No estimate of wakeup latency comes from this model.

## Actual ordering

Let N = W−1 be the requested scanner count excluding the caller and
K ≤ N the number of helpers the decoder will use. W is clamped to
1…10 before [launch](team/t.patch). The shape can only narrow it.

1. The caller alone owns the job senders. Each scanner has one
   unique receiver, capacity one, and one report sender. Each can
   send at most once to the shared N-slot report queue. At its send
   at most N−1 other messages have arrived, even if the caller has
   yet to finish its own stripe. If the caller has already left, a
   disconnected report queue is also terminal for that scanner.
2. On partial launch, error or unwinding before collection, dropping
   all job senders releases every receiver, including any that have
   yet to issue a receive. The scope waits only after that drop.
   Reaching collection instead requires the caller to have dropped
   its own report sender. A worker drops its sender before receiving
   a job. Thus when the FIFO empties, every live sender has a finite
   task independent of assignment, or can simply drop the sender.
   A missing message eventually gives disconnection. A received
   `None`, including a caught scan panic, ends collection directly.
   Either result drops all job senders on return.
3. With N valid reports, setup may still decline. Otherwise each
   unused receiver closes via sender truncation. For the first K,
   either the receiver has gone, or the sole assignment fits an
   empty slot. Its resources are borrowed from owners outside the
   scope. The caller sends in index order and runs the primary. If
   send i fails, cancel the pool after i preceding messages, drop
   the remaining senders and return. Earlier messages can still be
   received after disconnect. Their workers see cancellation in the
   ordinary pool. There are no assignments to the missing recipient.
4. A worker can start decoding before all K sends. If all running
   workers could be blocked, the [queue predicate](FRONT-PROOF.md)
   would require a missing issued front. Its plan is in a worker
   that has already taken it, independent of any unassigned thread.
   Completion wakes the queue. A worker failure or panic in the
   guarded work calls `cancel` and wakes waiters too. A finite
   sequence of assignments thus ends, or a growth request stops
   the epoch. Validation and output growth are outside the scope.
   No next epoch is needed for the scope to end.

As in the original, this uses eventual service of runnable work,
normal channel, lock and unwind semantics, and finite block work.
It gives no service bound or fairness guarantee.

## Finite check

    python3 -B "$P/team/protocol.py" | diff -u "$P/results-T/protocol.txt" -

The report model can postpone launching all child actions until
the caller finishes launching. Before collection, no received
message frees capacity that is needed for another child to send.
Interleaving with an incomplete launch is covered by early closure
at every prefix. The report check retains the FIFO of good and bad
messages. It distinguishes scanners yet to publish, those that
posted but still hold a sender, and those waiting for work.
Identity is immaterial up to the final receive. The independent
delivery check uses the ordered worker identities again.

| Across W = 1…10 | Count |
|---|---:|
| Distinct report states | 202,643 |
| Stalls in those states | 0 |
| Ordered scanner outcome vectors × choices of K | 3,378,745 |
| Valid delivery | 2,036 |
| Receiver lost during handoff | 7,181 |
| Masks of receivers already waiting, over launch and send prefixes | 10,230 |

The rest of the vectors fail before delivery. For fixed N,K a normal
delivery requires K healthy receivers and N good reports. The N−K
surplus may have disappeared before assignment, giving 2^(N−K)
accepting vectors. For a first lost receiver at i < K, the first i
must be intact. The remaining N−i−1 are unconstrained apart from
having reported, giving 2^(N−i−1). Both counts held at every width.
Each launched worker receives the buffered job or sees closure in
all tested masks. The masks test only live receivers, with the lost
receivers counted independently above.

The two negative controls stalled at the predicted minimum widths.

* W=2, one silent scanner exit. The caller waits for report one
  with its own last sender still alive.
* W=3, one successful report, one silent exit. The reporter waits for
  a job while retaining its sender. The caller waits for report two
  while retaining the assignment sender.

Sending a refusal breaks each wait. Faults 4 and 5 of the [real
tests](team/README.md) cover missing reports and receivers separately.
The model checks channel contracts and construction, not a particular
Rust scheduler. Keep the local T result and price unchanged.
