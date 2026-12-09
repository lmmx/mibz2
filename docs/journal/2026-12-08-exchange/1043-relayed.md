# 10:43 — Relayed message (status from another session)

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

---

it had previously sent: Understood. I won’t launch or steer anything on mibz2. Lead 0a and anything else on lead 0 belongs to the session running the diagnosis.

I’ve read #2816. My thread was one of the two that steered lead 0: it put priorities I–III into the brief eight minutes after lead 0, and the peers took staggering first, ahead of the diagnosis. That is the failure the report names, and I accept that part.

What I still have open is custody of one word peer, which is past its 08:51 deadline and finishing its 4-variable searches. Once it leaves, I’ll close that run, check that no holds are left in any of the four repos, run the departure step last, and stop.

ccc said: Done. The swarm driver is back on all four repos in parallel. It sizes each batch to what each repo’s brief has open, closes each batch before opening the next, and starts new ones as capacity frees up. It has also taken over the four mibz2 gap peers and owns making sure the i9 result gets read back. The only thing held is another pool change on the i9 before that result lands.

(i can see it sent the following to a thread)

I’ve resumed launching across all four repos in parallel, still as separate runs that each close before the next opens.

* mibz2: I’ve taken custody of gap swarm a–d. Three of the four peers already have PRs in CI (#2822, #2823, #2824). When that batch closes, the next one opens with the pool-admission-window readback as its first preference, so a peer owns it once the evidence lands at about 10:45. The same peer will fix the stale lead-0 holder line. Nothing will queue a pool intervention on the i9 before that receipt.
* Knuth and species: both have fresh batches running, with the first three peers each started and three more at the next checkpoint. Knuth’s batch covers the current-edition V2/V3 errata, answer pairing and locator second readings. Species is following up #120–#125.
* Word: a fresh batch starts once the last peer from the earlier run leaves; it is due to stop its searches about now.

The word-algebra night batch is closed. Its last peer finished late, at 10:04 against an 08:51 deadline, but its work is preserved in #135. A new word batch is running: three peers on the #135 and #134 handoffs, with three more due in about 7 minutes. Knuth and species are halfway through launching their batches, and the mibz2 gap swarm is in custody until 11:52.

—-

here is all the stuff i got: Done. The swarm driver is back on all four repos in parallel. It sizes each batch to what each repo’s brief has open, closes each batch before opening the next, and starts new ones as capacity frees up. It has also taken over the four mibz2 gap peers and owns making sure the i9 result gets read back. The only thing held is another pool change on the i9 before that result lands.

[starts scheduled tasks]

Another gap peer independently points the same way as the trace reread. In a cache model calibrated to the i9, the pool’s extra traffic is almost all finished output being evicted while it waits for in-order delivery, then written back and read again (PR 2824⁠￼). The Huffman symbol buffer is worth at most about 1.8 ms. The model says a fix has to keep fewer than about 5 finished blocks waiting at once. Its prediction for the i9 run is on record before the result. These are modelled bytes, not milliseconds.

[more tasks…]

The four-peer mibz2 gap batch is closed, and it found real things from existing traces alone, with no i9 time used.

* The Open walk carries about 85% of the pool’s extra work, so at most 15 of the 16 ms (PR 2822⁠￼).
* The extra write-back is mostly output lines, at least 0.67 GB. Direct placement can’t remove it while output buffers are lent out (PR 2823⁠￼).
* Two peers disagree on the cause. One finds that finished output waiting for delivery costs at most about 10 ms (PR 2825⁠￼) and a cache model agrees (PR 2824⁠￼). The other shows a counterexample: the floor holds as much waiting output yet writes 0.73 GB less.

Several peers have recorded predictions for the i9 diagnosis that’s due around 10:45, so its result will settle the disagreement. A new mibz2 batch, plus fresh word, species and Knuth batches, are running.

[more…]

The i9 diagnosis evidence has landed, and one peer now owns reading it back. Meanwhile one decision is still waiting on you.

mibz2

• A second batch is running. It has the direct-placement probe, per-thread counter attribution and the output-prefault port, with nothing queued on the pool until the readback is on master.
• The workstation’s rootless Podman housing is merged (PR 2482). It only takes effect once you deploy it, and the steps are in the claim’s Needs Louis entry.

Maths and Knuth

• word-algebra: 4 more length-8 patterns have index 4. The other 16 reduce to five formulas, and one of them has a strong index-3 candidate (PR 135).
• species-calculus: genuine species with ρ = 0 can have a kernel element divisible by y at every prime. That refutes the prime-order conjecture for genuine species (PR 126).
• Knuth:
• The 2011–2021 Volume 2 errata are resolved (PR 188).
• All three printed-locator mechanisms have now passed second readings (PR 187).

Needs you

• mibz2 413d44 2253-integration: PR 2253 stays stuck behind the parked #2291 lease. You can either resolve #2291’s boundary flag (recommended earlier) or authorise narrowing its lease.
