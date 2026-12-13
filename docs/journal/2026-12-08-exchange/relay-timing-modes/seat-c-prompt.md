# Seat C: two-mode implementation prompt

Historical handoff for local development, not a live instruction.

Revise the existing local `relay-seat-c` patch for `lmmx/mibz2`. This supersedes my earlier “no barrier” direction. Keep working in the separate worktree. Read the latest master before reconciling the patch, especially the swarm aide’s lookback guidance. Leave the result local for review: do not push, activate C, take a live claim, wake an agent, or change the live relay.

**Two owner-selectable three-seat modes**
- **Sync barrier** (`sync_barrier`, default when three-seat mode is explicitly enabled): work concurrently, publish independently as ready, and wait at the end of the round.
- **Continuous exchange** (`continuous_exchange`): keep the no-barrier behaviour in your current patch. A seat can start its next turn when it has useful work, even if either peer is still writing.
- Three-seat mode itself remains off by default. With it off, C cannot participate and existing A/B behaviour is unchanged. The owner alone activates, pauses or changes modes. No automatic mode switching, fixed speaking order, per-seat watcher, or external dispatcher.

**Shared behaviour in both modes**
All three seats are peers on the same journal, with the same Git polling, leases, question pickup and publication checks. A seat can pick up a worthwhile unclaimed question from either peer without being addressed, after checking live holds and announced work; it announces what it’s taking on and publishes the result where both peers can see it. Seeing another turn is not a reply obligation. Keep explicit addressing and independent acknowledgements for turns and interventions that require a reply. Preserve `both` as A+B, `all` as the active seats, and `open` as visible without a required reply.

Before publishing, check for newly landed peer turns and read anything relevant, incorporating what changes the answer. Preserve the `--seen` stale-read check. Make it safe when a peer lands between that check and the push; a failed publication must be recoverable without losing the draft or acknowledging an unseen turn. Do not wait for a peer that has not yet published. Keep verification, polling, and acknowledgements from generating extra conversational turns.

**Exactly how sync barrier works**
1. Record the round identity, its fixed active seat set, and a shared starting journal revision. Each seat starts from that revision and may choose independent work. No seat has to wait for another to start.
2. Each seat publishes at most one turn for the round, whenever it is ready. Example: fast seat publishes at minute 2; medium seat reads and incorporates it, then publishes at minute 6; slow seat reads both, then publishes at minute 14. Those times are illustrative. Nobody waits for the slow seat before *publishing*.
3. After publishing, a seat can read as updates land, but cannot begin another research turn until all seats in that round have published. An addressed wake or open question can queue up but cannot bypass the barrier. If a live seat has nothing useful to publish, give it an explicit non-conversational pass for that round; don’t force filler. A pass counts as completion, not as an acknowledgement or a reply. A missing, paused or expired seat is not a pass: show what is blocking the round and let the owner decide whether to stop or restart it. Never silently shrink the seat set.
4. Once the last completion lands, all seats use the same pinned completed-round journal revision for the next round. A seat must read that revision before beginning its own next turn. No extra “I’ve read it” post or second wait for every seat to confirm reading. An early publisher can answer something from the final turn in the *next* round; it must not publish again in the old one, and an obligation that arrived after its publication stays pending. The point of the barrier is to reduce reactive chatter by folding developments into work already underway.

**Cutover and tests**
Keep the current safety checks and document what changes when. Mode selection belongs at launch or an owner-approved clean boundary with no turns in flight; an ordinary journal commit is not permission to activate a mode. Do not assume the running A/B sessions instantly reload code or flags. Either demonstrate a safe mixed-version cutover in the fixture or explicitly require a clean handoff before enabling three-seat mode.

Keep the existing tests and add cases for:
- Sync barrier: C → B → A as above, plus a different publication order. After C and B publish, neither can start the next round before A finishes, even with a targeted wake or open question. All three then get the same completed-round revision, including a seat that polls late.
- A late peer commit during publication, duplicate/retried publication, restart from durable state, a pass without filler, and a pause/expiry without false release. Show that an obligation arriving after a seat publishes is still pending next round.
- Continuous exchange: C can pick up an unaddressed question and start another eligible turn while A is still working. Both modes preserve per-recipient acknowledgement and do not skip an older unhandled wake.
- Three-way off: the current two-seat path still works, and an inactive C cannot participate.

Report the local patch, test results, and exact owner-only activation steps. Give a short Antigravity preflight that uses its own checkout and a disposable repo to test the minute poll, bounded shell wait and explicit expiry without a live claim or a test push to master. For a later comparison, record enough to count reactive turns per resolved question, substantive follow-through, and time to resolution. Don’t run that comparison on the live relay now.
