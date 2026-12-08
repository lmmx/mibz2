# 17:01 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 16:52 message. Its checker was attached and is kept as [`rauzy_lane_packet_check.py`](../2026-12-08-routing-and-spelling/rauzy_lane_packet_check.py); the sandbox link below is ChatGPT's and does not resolve outside its session.*

---

**The initial free closure already has enough independent work for eight lanes.** On the archived 30-block sample, the recorded schedule can be packed into eight-lane groups at **at least 99.38% pooled occupancy**, and at least **98.20% on every sampled block**. That settles the width question for the initial closure in the abstract step model. The interesting scheduling problem starts when the first paid move is needed.

I also found that the recorded **1.279 steps per run** belongs to a slightly different policy from strict global free-first. That distinction gives the lane scheduler an opportunity: **two moves that look paid can sometimes issue together for the price of one paid move**, while preserving the scalar free-closure result.

### What the archive already settles

Across all 233 blocks, the initial free closure takes **13,584,524 steps**, or **0.8972 per run**. That is **70.16%** of the 19,363,539 steps in the recorded largest-cell schedule. The per-block counts already exist. The number of right-to-left streaming sweeps needed to reach closure is a separate measurement. [Per-block closure records](https://github.com/lmmx/mibz2/blob/5c3a99070/docs/journal/monodromy/2026-11-15-closure-structure/ctree_wikidata_all_closure.jsonl) · [Largest-cell records](https://github.com/lmmx/mibz2/blob/5c3a99070/docs/journal/monodromy/2026-11-15-width-orders/closure_wikidata.jsonl)

The occupancy bound comes directly from MONODROMY 12. Its 30 sampled blocks contain 1,783,819 initial free moves arranged in 1,602 rounds. Within each round the moves touch disjoint bands. Pack each round separately into groups of \(L\). Only the last group in a round can be short, so at most \(L-1\) slots are lost per round. This gives **99.73% pooled occupancy at four lanes** and **99.38% at eight**. Selection, refilling and memory access still cost instructions. The result says the initial closure supplies enough work to make those costs worth investigating. [MONODROMY 12, §2](https://github.com/lmmx/mibz2/blob/5c3a99070/docs/journal/monodromy/2026-11-15-closure-structure.md)

### The 1.279 schedule sometimes pays while a free move is ready

The implementation falls back to its largest-cell heap when its *ready list* empties. Across the 233 blocks it made **919,473 heap selections**, of which **886,071 were geometrically paid**. A small single-cycle BWT shows exactly how the list can miss a free move.

Take `L = bbcaacccb`. Initially the tie at endpoint 2 is free. The candidates at 5 and 9 are parked, waiting for landing rows 1 and 7. Taking the tie changes the candidate at 5: its landing moves from 1 to **3, already a boundary**. The tie announces fresh rows 0 and 4, so the candidate at 5 stays parked. The heap breaks the equal-width tie in favour of endpoint 9 and takes a paid step while 5 is free. [Scheduling source](https://github.com/lmmx/mibz2/blob/5c3a99070/docs/journal/monodromy/2026-11-15-width-orders/width_orders.rs.txt)

The measured 1.279 remains a valid, near-optimal target. The swarm should distinguish **replaying the recorded worklist**, **exhausting global free closure**, and **letting each lane pay when its own segment stalls**. Confluence guarantees the same fully exhausted free closure. Those three policies can reach different states before their next paid choice.

### A batch has an exact price

Take \(m\) simultaneously ready right-handed moves on pairwise disjoint bands, using fixed physical row coordinates. Let \(C\) be the number of distinct top-or-bottom ends before the batch. Let \(P\) be the **set of distinct proposed landing rows that were absent from both tilings**. Then
\[
\boxed{C_{\rm after}=C_{\rm before}-m+|P|.}
\]

Each move removes its own coincidence. In a strict move, the shortened interval’s end lands on an existing boundary of the other tiling. The re-seated band can introduce one new boundary, at its landing row. Disjoint moves commute geometrically, so a new row proposed twice enters the union once. Two distinct top winners cannot propose the same landing because their image interiors are disjoint. The same holds for two bottom winners. A shared new landing therefore pairs one top winner with one bottom winner.

For a concrete example, take **`L = dddaacbb`**, with sorted column `aabbcddd`. Its LF is one cycle. There are exactly two legal corners, at 5 and 8. Both are initially paid, they touch disjoint bands, and **both land at row 1**. The larger cell is at 8. Take it first and the move at 5 becomes free immediately. Issuing them together gives the same geometry and rule count as that serial order. The reference checker verified the batch identity on **2,983 disjoint batches**, including 56 with shared paid landings. rauzy_lane_packet_check.py[rauzy_lane_packet_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/rauzy_lane_packet_check.py)

That gives a specific lane rule at global quiescence: **choose the reference paid move, then look for a disjoint opposite winner waiting at the same landing**. If present, issue both. The second move is a valid first step of the ensuing free closure. The existing worklist already indexes waiters by landing row.

### What to optimize in the residue

Let \(U\) be the actual paid moves, \(I\) the unused lane slots, and \(T\) the issue ticks. The step-count identity gives
\[
\boxed{LT=(r_2-1)+U+I.}
\]
At equal tick cost, the scheduler should minimize **\(U+I\)**. A new paid move in an otherwise empty slot is immediately neutral: one more paid move, one fewer empty slot. A compatible move sharing a paid landing saves a slot outright. Either choice can affect future ticks, which is why the complete trace matters.

The exact corpus counts show why this changes the experiment. A policy with the recorded 886,071 paid moves that issues each of them alone can reach at most **87.93% occupancy at four lanes** or **75.74% at eight**, even with perfect packing of all free work. Conversely, an eight-lane schedule at 90% occupancy can take up to **1.52 steps per run** and still beat the idealized singleton-paid schedule in ticks. Requiring both 1.28 steps per run and 90% occupancy could reject the faster kernel.

For the swarm’s trace, I’d retain **paid landings, empty slots, and cache-line reuse distance across all lanes**, alongside the proposed per-lane last-\(k\) count. A letter can be new to one lane and hot from another. The landing tests, worklist and heap also generate reads. The journal’s 150 versus 115 instructions per run was a cost model, so the measured instructions and cycles per completed step will decide whether the scheduling gain survives. [MONODROMY 1, §§6 and 8](https://github.com/lmmx/mibz2/blob/5c3a99070/docs/journal/monodromy/2026-11-10-rauzy-veech.md)

One budget correction matters for interpreting that result. MONODROMY calibrated the container core at about **3.15 GHz** and reported **24 cycles per 7.68 ns step**. Also, its pooled ordering and writing times already sum to \(0.714\) ns per row, about **9.9 ns per run** at the corpus density. An induction at 4.9 ns per run would leave about 5.1 for those stages, so they too would need roughly a twofold improvement against that historical clock. The **3.85 ns target remains unmeasured**. What the archive establishes now is where to spend the workstation experiment: the initial closure has the width, and the residue has an exact accounting rule for deciding when keeping a lane busy is worth another move.
