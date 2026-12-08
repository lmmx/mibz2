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

(Pending.)
