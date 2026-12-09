# Two-handed induction at scale (journal task T13)

- **Investigation:** `grothendieckian-synthesis--two-handed-induction-at-scale`
- **Mechanism:** `rauzy-two-handed-schedule`
- **Frozen protocol base:** `origin/master` `04e37daf33` (8 December 2026). Written before any checker code; nothing below was measured when it was written.
- **Draws on (provenance only):** `docs/journal/2026-12-08-routing-and-spelling/README.md` (17:01Z, item 4 and task T13; `two_handed_check.py`), `docs/journal/monodromy/2026-11-15-width-orders/width_orders.rs.txt` (the recorded free-first largest-cell schedule, policy 1, and its per-block output `closure_wikidata.jsonl`).

---

## Frozen pre-data protocol

### 1. Question

The 17:01Z entry found, on 911 small single-cycle columns, that admitting *flush-left* moves (the mirror image of a corner move: two tiles sharing a left end, the narrower deleted and its band re-seated at the left end of the other band's tile) keeps the floor r₂ − 1 and lowers the exact total U_min from 836 to 802. On Wikidata the recorded free-first largest-cell schedule takes 1.279r steps against the floor 1.220r, so U ≤ 0.059r.

> T13: with flush-left moves added to the free-first largest-cell schedule, does U = S − (r₂ − 1) fall measurably below 0.059r on the 233 Wikidata Open blocks, and at what cost in kernel complexity?

Form: a census of schedule counts with a pre-stated decision rule, plus a counted (not timed) complexity comparison. No decoder change.

### 2. Material

- Corpus `corpora/wikidata.bz2` (SHA-256 `82f65ace…9915`, built by `bench/corpus.sh` from `bench-data` `a0692452b6`), the 233 blocks of at least 65,536 rows, columns exactly as `width_orders.rs.txt` takes them.
- The fixed-coordinate model of `width_orders.rs.txt`: bands keep row coordinates, a removed cell is a hole in both tilings, S counts moves until one band remains, and the terminal band's word is checked (61-bit hash) to be a rotation of the block.

### 3. Arms

All arms take free (reducing) moves first, then a paid move by largest cell (the narrower tile's width), ties broken as in policy 1 (largest row).

| arm | free moves | paid moves |
|---|---|---|
| R (control) | right-handed | right-handed, largest cell |
| F2 | either hand | right-handed, largest cell |
| T2 | either hand | either hand, largest cell |

A left move exists at a common left end c of a top tile A and a bottom tile B (A ≠ B, unequal widths; equal widths are already right-handed ties). With la > lb it deletes [c, c + lb), A's top becomes [c + lb, c + la), B's image becomes [bs_A, bs_A + lb) and A's image [bs_A + lb, bs_A + la); with la < lb symmetrically. It is free iff the new boundary (bs_A + lb, resp. ts_B + la) is already a boundary of the other tiling.

### 4. Validity checks (any failure invalidates the census)

- Arm R reproduces the recorded `reducing_then_largest_cell` step count of `closure_wikidata.jsonl` exactly on all 233 blocks (a different count means a different control, and the census stops).
- Every arm ends in one band whose word is a rotation of the block (hash), with S ≥ r₂ − 1.
- On small columns the two-handed step agrees with the mirror construction of `two_handed_check.py` (state after each move equal).

### 5. Decision rule

U is pooled: ΣU / Σr over 233 blocks, for each arm.

- **MEASURABLE** if U(T2) or U(F2) ≤ U(R) − 0.005r (about 8% of the 0.059r excess, about 76,000 steps), the better arm named.
- **SLIGHT** if the best two-handed arm lowers U, but by less than 0.005r.
- **NONE** if no two-handed arm lowers pooled U.

Also reported, not decided: blocks improved and worsened, per-block distribution, the exact floor attainment count.

### 6. Cost of kernel complexity (counted)

Per arm: coincidence tests per step, heap pushes per step, the fraction of moves that are left-handed, and the extra state (start-of-tile maps for both tilings). A development-host wall time of the simulation is recorded as indicative only.

### 7. Budget

One development container, under two CPU-hours. No workstation queue.

---

## Results

Run on a development container (Intel Xeon @ 2.10 GHz, 4 vCPU, rustc 1.99.1), one thread, about 3.5 minutes for five arms. `sh checker/run.sh` from the repository root regenerates `data/`; every count column of `data/blocks.jsonl` is deterministic (checked across two full runs), the last column (ns) is not.

### Validity (all passed)

- **Control reproduced exactly.** Arm R equals the recorded `reducing_then_largest_cell` of `closure_wikidata.jsonl` on 233 of 233 blocks in steps, floor and coincidence tests.
- Every arm on every block ends in one band whose word is a rotation of the block, with S = (r₂ − 1) + (paid moves) and S ≥ r₂ − 1.
- `checker/left_step_check.py`: 11,293 left moves along random two-handed schedules on 5,350 small single-cycle columns (binary ≤ 12, ternary ≤ 8, quaternary ≤ 7). The explicit update used in the Rust equals the journal's mirror construction after every move, and the explicit free test equals "landing in the footprint" (`data/left_step_check.txt`).

### Census (`data/summary.txt`)

233 blocks, 209,697,662 rows, r = 15,141,602 runs, floor r₂ − 1 = 18,477,468 = 1.2203r.

| arm | S / r | U / r (pooled) | U | median U / r | improved / worse than R | left moves / steps | left share of paid | tests / step | heap pushes / step | simulation time / R |
|---|---|---|---|---|---|---|---|---|---|---|
| R (control) | 1.2788 | 0.0585 | 886,071 | 0.0570 | — | 0 | 0 | 2.258 | 2.190 | 1.00 |
| F2 | 1.2693 | 0.0490 | 741,393 | 0.0469 | 232 / 1 | 0.096 | 0 | 2.482 | 1.974 | 1.13 |
| **T2** | **1.2658** | **0.0455** | **689,161** | 0.0412 | 220 / 13 | 0.128 | 0.454 | 2.463 | 2.382 | 1.18 |

No arm reaches the floor on any block.

**Verdict (frozen rule §5): MEASURABLE.** U(R) − U(T2) = 0.0130r (threshold 0.005r) and U(R) − U(F2) = 0.0096r. The best arm, T2, removes 22.2% of the control's excess (196,910 steps), lowering steps per run from 1.2788 to 1.2658 (−1.02%).

- **Free left moves do most of it.** F2, which only adds *free* flush-left moves and still pays right-handed, takes three quarters of T2's gain (0.0096 of 0.0130r) and is better than the control on 232 of 233 blocks. So a large part of the control's excess is paid at right corners while a free move is ready at a left corner.
- **Paying left-handed is a mixed blessing.** T2 lowers pooled U further but is worse than R on 13 blocks (F2 on 1): with both hands, the largest cell is sometimes a left cell whose payment costs later. 45% of T2's paid moves are left-handed.

### Added after the data (attribution only; not part of the frozen rule)

The 1.279 schedule is known to pay sometimes while a free right move is ready (journal 17:01Z, item 2), because its waiting list re-tests a parked corner only when that corner's landing row becomes a boundary. To check that T2's gain is not just this defect repaired from the other side, two arms re-test, after every move, the corners at the current ends (and, two-handed, starts) of both surviving participants, as Proposition 4 of the 17:01Z entry prescribes:

| arm | S / r | U / r | improved / worse than R | tests / step | simulation time / R |
|---|---|---|---|---|---|
| RW (right-handed, participant wake) | 1.2769 | 0.0566 | 226 / 7 | 6.306 | 1.11 |
| T2W (two-handed, participant wake) | 1.2642 | 0.0439 | 223 / 10 | 10.594 | 1.51 |

The wake repairs only 0.0019r of the right-handed excess, so **the two-handed gain is structural, not a scheduling repair**: 0.0127r of T2W's 0.0146r improvement over R is the left hand.

### Cost in kernel complexity (counted)

- **State.** A left move needs a start-of-tile index for both tilings next to the end-of-tile index (`tst`, `bst` beside `te`, `be`): in fixed coordinates the holes left by removed cells separate starts from ends, so one cannot be read off the other. This doubles the boundary index the step maintains.
- **Step.** The left move is the mirror of the right one (same word composition ν ← β·α, the narrower tile deleted, the band re-seated at the *left* end of the other tile), touching 7 or 8 boundary-index entries; a right move touches 3 to 5 in the control and 6 or 7 once starts are indexed.
- **Search.** Per step, T2 makes 9% more coincidence tests (2.463 against 2.258) and 9% more heap pushes (2.382 against 2.190). The simulation, which is hash-map bound and not the Cells kernel, is 13–19% slower per block (two full runs) despite 1% fewer steps.
- **Break-even.** One step fewer in 99 means a left-capable kernel breaks even only if its average step costs at most 1.0% more (1.2788 / 1.2658 = 1.0103). At the recorded 7.68 ns per step, the gain is about 0.10 ns per run. The counted overheads (+9% tests, a doubled boundary index) are an order of magnitude larger than that margin, so in step-cost terms two-handed induction is **not worth building into the kernel** as an addition to largest-cell. This is a paper price: no kernel was built or timed.

### Reading

- **The excess is not intrinsic to one-handedness at production scale.** The small exact census (17:01Z) found two-handed optimisation lowered U_min by 4% (836 → 802); on Wikidata the greedy two-handed schedule lowers U by 22% (25% with the wake). Real BWT exchanges have many more left coincidences relative to their excess than the small columns.
- **What the step count is worth.** The count lever was already within 4.8% of optimal (1.279 / 1.220), and production runs the right-end order (1.812r), not largest-cell. Two-handed moves move the best known count from 1.2788r to 1.2642r, i.e. from 4.8% to 3.6% above the floor. The value is mathematical (the residual excess of a greedy schedule is mostly in the hand, not in the schedule's waiting rule) rather than a decoder lever.
- **Fragmentation reading.** By the fragmentation theorem, U = Σ_{d≠d*}(k_d − 1) + k_{d*}: flush-left moves let an atom whose right end is blocked leave whole from its left end. Which atoms this saves (per-atom k_d under T2 against R) is the natural join with T11's census and was not computed here.

### Not done

- No exact two-handed optimum at scale (the gap from 1.2642r to the floor is unknown to be removable).
- No kernel implementation or timing; the complexity cost is counted in a hash-map simulation.
- Per-atom k_d under the two-handed schedule (joins T11).
