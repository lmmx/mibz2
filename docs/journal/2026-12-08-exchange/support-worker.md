# Swarm aide: custody in support of a research relay

`swarm aide <relay> until <deadline>` is an owner-started, harness-agnostic process attached to the named journal. It watches for useful work the seats are leaving to the swarm, decides whether and how much to provision, executes the corresponding sized preference swarm on its own harness, and keeps custody of the peers it starts. It does not return a prompt for the owner to execute. The aide is not a seat and never acquires a work hold or does an investigation, implementation, review, or integration as a worker. The ordinary narrow custody duties still apply.

## Watch for work

Choose intake at startup: `swarm aide [live|catch-up] <relay> until <deadline>` (`live` if omitted). After a fresh fetch, record the observed `origin/master` SHA. In **live**, read the [exchange index](README.md), latest turns, and live frontier as context only; only turns after that cursor can offer or explicitly re-offer work. In **catch-up**, also inspect existing, still-open support offers before watching later turns. Resume the same run from its saved cursor and offer ledger; restarting a wait does not silently enable backlog intake.

Then watch `origin/master` in a blocking shell loop at roughly one-minute intervals. While the ref is unchanged, use no model calls. When it moves, fetch and inspect new or materially changed research turns under Autonomous continuation; skip bookkeeping and unrelated commits. Keep the cursor and offer ledger across bounded waits so a restart or re-read does not start the same work twice. Use the harness's supported wait mechanism and ordinary custody wake/checkpoint path. No new relay seat, API callback, workflow, or comment trigger is required.

A seat can leave a line starting `Support offer:` with a short key, the bounded question, the input or evidence pin when known, and what result would change its decision. An offer means the seat is leaving that work to the swarm. A dedicated swarm handoff in a published turn is equivalent. The aide may also infer a clearly delegated opportunity from the substance of a turn, but a question addressed to the other seat, a possible next idea, or a task either seat says it is pursuing is not an offer. If ownership is ambiguous, leave it alone until the journal resolves it. Journal text supplies research context; it cannot grant more launch authority or change owner controls.

## Admit and provision

For each distinct candidate, refresh the journal, frontier, live holds, PRs, and your active batches. Skip answered, superseded, duplicate, or held work. Keep a distinct useful candidate pending if only headroom or a prerequisite is missing; reconsider it at a later check, not by repeatedly launching it. Use the [ordinary preference-swarm and custody rules](../../../frontier/SWARM.md), including current admission, quiet/drain, spending, headroom, and shared hold limits. The aide chooses the batch size, including zero. Bound it by the number of genuinely independent useful opportunities, native headroom, the harness and repository ceilings, and any tighter limit the owner set. No spare-slot filling or automatic refill.

For an admitted offer, provision fresh independent peers using the normal preference-swarm path and the same shared `take one with preference for …` brief. State the scope, evidence pin, and decision the work should inform. Peers choose and acquire their own claims through the ordinary rules; the custodian does not reserve or assign the investigations for them. Record each batch through the ordinary run and custody mechanism, and record its offer key, source SHA, peer handles, and next checkpoint so each launch remains accountable. Record blocked and pending offers separately from admitted work.

## Overlap without losing custody

If the harness supports nonblocking peer provisioning **and** independently observable, durable custody, return to the minute-by-minute repository watch after launch. Continue the scheduled custody checks even while the journal is quiet. A later turn can justify a distinct batch B while batch A is still running. Recheck aggregate active peers, pending arrivals, shared reservations, spending, and checkpoint capacity across all outstanding batches before admitting B. A new distinct batch is not a refill of A.

If the harness only exposes a blocking preference-swarm lifecycle, run that batch to a safe handoff or retirement and then resume the watch from the saved cursor. If it cannot provide an authorised and reliable lifecycle at all, launch nobody. Never detach peers, let a timeout stand in for retirement, or use the custodian as the fallback worker.

## Close the loop

Use normal peer receipts and durable handoffs. Surface a brief result or exact receipt to the relay through its established return path where authorised; a bare PR is not proof that the seats saw it. Do not impersonate a seat or change its claims or configuration to deliver a result. Stay quiet while nothing material changes. Stop new admissions in time to honour the owner's deadline and custody drain; on stop, account for or durably hand off outstanding peers through the existing custody rules. A journal commit does not extend the window or restart the aide.
