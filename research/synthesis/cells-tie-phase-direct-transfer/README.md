# Exact tie-streak <-> hoisted-phase direct transfers, invariant V, and lazy pool-chain splicing on #2946 W16 Cells

- **Investigation:** `grothendieckian-synthesis--cells-tie-phase-direct-transfer`
- **Mechanism:** `cells-tie-phase-direct-transfer`
- **Base commit:** `181d94677ce09c53f4ffd07d4ff0323d716e87c9`
- **Draws on (pinned to `181d94677ce09c53f4ffd07d4ff0323d716e87c9`):**
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (#2946 unchanged splice baselines `induce_cells_splice_geo` and `induce_lazy_splice`)
  - `research/synthesis/cells-phase-chain-splice/README.md` (#2946 exact splice invariant and census)
  - `docs/journal/2026-12-08-exchange/0920-claude.md` (§3 transition question: tie-streak exit <-> hoisted-phase direct handoff)
  - `docs/journal/2026-12-08-exchange/0920-chatgpt.md` (§2 lazy pool-chain splice, §3 loaded-width invariant $V$, §5 branch census)

---

## Frozen registration (written and committed before any census, execution, or timing)

### 1. Question

Starting from the unchanged #2946 W16 Cells splice baselines (`induce_cells_splice_geo` for eager Cells and `induce_lazy_splice` for lazy Cells), with identical joins, rule IDs, arena bytes, `lz.peak`, and unmodified `write_owned`:

1. **Exact transition characterization and invariant-$V$ boundary:**
   - What are the exact slot reads, slot writes, and exit preconditions for every transition edge between tie streaks (`ra == rb`), top-winner phases (`ra > rb`), bottom-winner phases (`rb > ra`), common-front closures (`bs == fb`, marked terminal vs unmarked multi-cycle), self-alias breaks (`nb == bs0` / `na == ts0`), and lazy stream boundaries (`na == 0` / `nb == 0`, tagged vs untagged)?
   - Under what exact condition does a tie streak exit directly into a hoisted strict phase loop (`TOP_PHASE` or `BOT_PHASE`) with zero generic 3-way dispatch, and under what exact condition does a phase exit transfer directly into the settled tie loop or opposite phase loop?
   - Across every transition edge, when does the loaded-width invariant $V: \operatorname{mem}[ts+4] = r_b$ hold (permitting elision of `wr32(base, ts + 4, ra)` / loser-1 `wr32(base, ts + 4, rb)`), and when does it fail? Provide minimal constructive witnesses demonstrating corruption whenever any guard is omitted:
     1. `BOT_PHASE -> tie` stale promised-slot width ($V$ fails),
     2. lazy `settle_bottom!()` uninitialized/recycled `ts+4` width ($V$ fails),
     3. unmarked multi-cycle common-front closure exiting a tie streak (`bs == fb`, `aw & MARK == 0`),
     4. self-alias phase exit (`nb == bs0` / `na == ts0`) repeating the same winning direction,
     5. lazy `na == 0` TAG-bridged slot breaking the physical free-pool `prev` chain,
     6. in-streak tie survivor re-entry (`na == ts` or lag-$d$ reuse) remaining exact under scalar-order `TIE_LOOP` + $V$-elision + deferred pool splicing.
2. **Real 233-block Wikidata transition and invariant-$V$ census:**
   - Across all 233 real Wikidata blocks (`bench/wikidata.json`, corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 27,439,756 cells), measure exact counts of every transition edge, $V$-valid vs $V$-stale transitions, alias breaks, stream/TAG breaks, and contiguous settled tie-chain pool-store savings.
3. **Paid executable Rust comparison and concrete per-test branch attribution:**
   - Charging every guard, loop-exit test, and pool-chain close in a standalone Rust crate (`research/synthesis/cells-tie-phase-direct-transfer/`, zero production `src/` edits), compare against unchanged #2946 baselines:
     - Eager: `eager_splice_base` (verbatim #2946 `induce_cells_splice_geo`) vs `eager_direct_transfer` (dedicated $V$-valid `TIE_LOOP` <-> hoisted `TOP_PHASE` / `BOT_PHASE` direct transfers + $V$-valid width-store elision).
     - Lazy: `lazy_splice_base` (verbatim #2946 `induce_lazy_splice`) vs `lazy_direct_transfer` (dedicated settled `TIE_LOOP` + $V$-guarded width-store elision + direct transfers, scalar `give!`) vs `lazy_direct_transfer_pool` (+ 09:20Z deferred free-pool chain splice `m+1` vs `2m` pool stores on contiguous `na != 0` chains).
   - Attribute `Bc` and `Bcm` to **concrete source-line branch tests** via `callgrind_annotate --auto=yes` (never assuming the aggregate geometry bucket means ties or outcome dispatch), and measure 7-round interleaved paired container wall timing across all 233 Wikidata blocks.

### 2. Relation to parallel live investigations (zero overlap)

- `cells-width1-tie-batching` (T95): holds width-1 tie-streak zip/batching (`research/synthesis/cells-width1-tie-batching/`).
- `cells-step-outcome-lookahead` (T96): holds one-step outcome lookahead and branchless selection (`research/synthesis/cells-step-outcome-lookahead/`).
- `cells-splice-transition-audit`: holds read-only transition automaton audit, next-outcome determinability / missing-load witness, and unchanged #2946 Bcm attribution (`research/synthesis/cells-splice-transition-audit/`).
- **This investigation (`cells-tie-phase-direct-transfer`):** independently tests and prices the 09:20Z Claude §3 / ChatGPT §2–§3 two-loop direct-transfer architecture (`TIE_LOOP <-> TOP_PHASE/BOT_PHASE`), exact loaded-width invariant $V$ width-store elision, and lazy deferred free-pool chain splicing on top of unchanged #2946.

### 3. Frozen three-way correctness contract (mandatory, zero failures allowed)

Every candidate arm must pass **all three** checks with zero failures:
1. **Direct LF-walk oracle:** byte-exact decoded output on every exhaustive binary column $n \le 10$ (every primary $p \in [0, n)$, 18,434 cases), every exhaustive ternary column $n \le 7$ (every primary, 21,324 cases), explicit multi-cycle periodic columns, all 21 blocks across the 5 repository guard corpora (`text`, `runs`, `pattern`, `records`, `random`), and all 431 Wikidata blocks (including all 233 blocks $\ge 65{,}536$ rows).
2. **Bit-for-bit grammar parity vs unchanged #2946 baseline:** identical `cells` count, identical `(word, len)` root, bit-for-bit identical `rule_bytes()`, bit-for-bit identical `arena_bytes()`, and (for lazy arms) identical `lz.peak` against `eager_splice_base` / `lazy_splice_base`.
3. **Unmodified `write_owned` exactness:** unmodified `write_owned` expands every produced grammar to the exact LF-walk bytes.

Plus unit tests asserting that each of the 5 constructive counterexamples fails/corrupts when its specific guard is removed, and that tie survivor re-entry remains bit-for-bit exact.

### 4. Frozen measurement protocol and journal decision gate

- **Deterministic Callgrind (24 real Wikidata blocks, `every=10`, `min_rows=65536`, 2,979,262 cells):**
  - `valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_*' --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64`
  - Report `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm` (ratios vs unchanged #2946 baseline), plus concrete per-test source-line `Bc`/`Bcm` breakdown via `callgrind_annotate --auto=yes`.
- **Interleaved paired container wall timing (all 233 real Wikidata blocks, 27,439,756 cells):**
  - 7 interleaved rounds with alternating/rotated arm order on this 2-vCPU Xeon VM (`rustc 1.99.1`, `lto = "fat"`, `codegen-units = 1`), reporting median ms, `[min, max]`, control stability, paired median ratio `[min, max]`, and rounds faster. Explicitly flagged as container-only evidence (NOT workstation i9-10900K).
- **Frozen journal gate (evaluated explicitly on every candidate arm vs unchanged #2946 splice baseline):**
  - **Primary T96 journal branch gate:** `Bcm <= 0.80x` (at least 20% fewer branch mispredictions) AND `Ir <= 1.05x` (no more than 5% extra instructions), plus report wall time.
  - **Disposition categories:**
    - `PASS-GATE`: 0 exactness failures, passes `Bcm <= 0.80x` AND `Ir <= 1.05x` (earns i9 diagnostic on branch reduction).
    - `LATENCY/WORK-CANDIDATE (FAILS-20%-BCM-GATE)`: 0 exactness failures, misses the `Bcm <= 0.80x` branch-misprediction gate (with concrete per-test branch attribution explaining the irreducible floor), yet achieves material instruction/store reduction (`Ir <= 0.95x`) and disjoint paired container wall win (`median <= 0.95x`, `>= 6/7` rounds faster) warranting an i9 latency/work diagnostic per 09:20Z re-gating.
    - `BOUNDARY / OBSTRUCTION`: fails `Bcm <= 0.80x` AND does not clear the latency/work bar (`Ir > 0.95x` or wall ratio `> 0.95x`), or adds instructions (`Ir > 1.05x`).

### 5. Effort budget

One standalone probe crate under `research/synthesis/cells-tie-phase-direct-transfer/` (zero `src/` or workstation queue edits), plus `findings.tsv`, `data/*.tsv`, delta, and exact-head PR within one session.

---

## Results

**Verdict under frozen decision rule: `BOUNDARY / OBSTRUCTION` on both eager and lazy #2946 splice baselines (all 6 candidate arms fail the frozen `Bcm <= 0.80x` branch-misprediction gate; all 4 lazy arms also lose on `Ir` [+11.24% to +20.00%], `Dr` [+26.02% to +42.45%], and paired container wall time [1.068x–1.124x]; eager compact direct transfer reduces `Ir` −3.67%, `Dw` −12.56%, and container wall 0.9657x [6/7 faster], just short of the 5% latency/work bar while raising `Bcm` +3.21%).**

- **Zero exactness failures across 40,213 verified blocks/columns (8/8 arms pass the frozen 3-way check):** 18,434 exhaustive binary columns ($n \le 10$, every primary), 21,324 exhaustive ternary columns ($n \le 7$, every primary), all 431 real Wikidata blocks (27,447,503 cells), and all 24 blocks across all 5 repository guard corpora (`text`, `runs`, `pattern`, `records`, `random`: 10,833,736 cells). Every candidate emits bit-for-bit identical `rule_bytes()`, `arena_bytes()`, `(word, len, cells)`, and (for lazy) `lz.peak` to unchanged #2946 baselines, and unmodified `write_owned` matches the direct LF walk byte-for-byte.
- **Root cause #1 — concrete per-test branch attribution disproves the "geometry bucket = ties" assumption:**
  - On unchanged #2946 eager `induce_cells_splice_geo` (`695,777 Bcm`), **99.96%** of all branch mispredictions sit in inherently data-dependent width comparisons (`ra == rb` 44.08%, `ra > rb` 11.65%, phase `k=1`/`k>=2` exit tests 28.82%) and word size (`if small` 15.42%); only **266 Bcm (0.04%)** come from closure, alias, or budget checks. Direct control transfer preserves the exact same data-dependent width outcomes, cutting `ra == rb` mispredictions by only 1.75% while duplicating `make_word!` adds `+0.85%..+3.21%` `Bcm`.
  - On unchanged #2946 lazy `induce_lazy_splice` (`1,483,926 Bcm`, 2.13× eager), **52.94% (`785,643 Bcm`)** come from lazy stream/TAG/pool handling — with **one single test (`if e & TAG != 0` inside `read_top!`) generating 28.62% (`424,757 Bcm`)** of all lazy mispredictions! Width comparisons account for **39.15% (`580,983 Bcm`)** and `if small` for **7.86% (`116,590 Bcm`)**.
- **Root cause #2 — lazy `na == 0` TAG-bridge fragmentation collapses tie streaks from 6.380 (eager) to 1.159 (lazy):**
  - On 233 real Wikidata blocks (27,439,756 cells), eager tie streaks average **6.380** and **94.30%** of ties (`14,278,027`) satisfy invariant $V: \operatorname{mem}[ts+4] = r_b$.
  - In lazy Cells, **39.95%** of all ties (`6,049,269`) arrive from `settle_bottom!()` where $V$ fails (`4,395,603` total live stale width slots on Wikidata), and among the remaining **54.35%** (`8,228,758`) settled ties, **62.44%** of settled tie-loop exits (`4,432,117` of `7,098,502`) hit `na == 0` on a **`TAG`-bridged pre-settled slot** whose physical `prev` link is `0`! Another 29.62% (`2,102,696`) hit raw top stream entries and 4.77% (`338,287`) hit `nb == 0`.
  - Consequently, contiguous physical settled tie streaks in `induce_lazy` average only **1.159 steps**, capping `0920-chatgpt.md`'s deferred free-pool chain splice at **1,130,256 saved `prev` stores (7.46% of ties)** — dwarfed by the **+11.24% to +20.00% `Ir`** and **+26.02% to +42.45% `Dr` stack-spill blowup** (`rsp_ops: 283 -> 385..514`) from adding a second tie loop into the register-starved lazy kernel.

---

### A. Exact transition predicates, invariant $V$, and minimal constructive counterexamples (`src/lib.rs`)

#### Exact transfer and invariant-$V$ rules across all #2946 splice transitions

| Transition edge | Next outcome domain | Invariant $V: \operatorname{mem}[ts+4] = r_b$ | Direct transfer permitted? |
|---|---|---|---|
| `FRESH` (eager) | `{closure_mark, closure_unmarked, tie, top, bot}` | **Holds** (100% loaded from `ts+4`) | Check `bs == fb` first; then `TIE_LOOP` or `if ra > rb` |
| `FRESH` (lazy, `fb & ENTRY == 0`) | `{closure_mark, closure_unmarked, tie, top, bot}` | **Holds** (settled bottom slot) | Check `bs == fb` first; then `TIE_LOOP` or `if ra > rb` |
| `FRESH` (lazy, `fb & ENTRY != 0`) | `{closure_mark, closure_unmarked, tie, top, bot}` | **FAILS** (`settle_bottom!()` leaves `ts+4` uninit/recycled) | Must take full `ts+4` write on tie (`nb == 0` forces `'fresh` next) |
| `TIE_LOOP` exit (eager, `bs != fb`, `ra != rb`) | `{top, bot}` (exact 2-way) | **Holds** | Direct `if ra > rb` -> `TOP_PHASE` else `BOT_PHASE` |
| `TIE_LOOP` exit (lazy, `na == 0 \|\| nb == 0`) | Any (including TAG-bridged settled slot!) | Unknown until stream read | **Must close deferred pool chain** and return to `FRESH` |
| `TOP_PHASE` normal exit (`s != 0 && s != bs0`, `ra <= rb`) | `{tie, bot}` (exact 2-way) | **Holds** (`cur_ts`/`next_ts` just loaded) | Direct `if ra == rb` -> `TIE_LOOP` else `BOT_PHASE` |
| `TOP_PHASE` alias exit (`s == bs0`) | `{top, tie, bot}` (full 3-way!) | **Holds** (cell 1 just wrote `ts_1+4 = rb_1`) | **Must keep 3-way test** (`ra > rb` can repeat!) |
| `TOP_PHASE` lazy stream exit (`s == 0`) | `{top, tie, bot}` (full 3-way) | **Holds iff `e & TAG != 0`**; FAILS on raw stream | Must guard tie width elision on `v_ok` |
| `BOT_PHASE` normal exit (`s != 0 && s != ts0`, `rb <= ra`) | `{tie, top}` (exact 2-way) | **FAILS** (`ts = fa1` promised slot is stale!) | `if ra == rb` -> **mandatory full tie write**; else `TOP_PHASE` |
| `BOT_PHASE` alias (`s == ts0`) or stream (`s == 0`) exit | `{bot, tie, top}` (full 3-way!) | **FAILS** (`ts = fa1` promised slot is stale!) | Must keep 3-way test + mandatory full tie write on tie |

#### Six minimal constructive witnesses (`tests::constructive_counterexamples_and_minimal_witnesses`)

1. **`BOT_PHASE -> tie` violates $V$ (`ll = [1, 1, 1, 0, 0]`, `p = 2`):** `mem[ts+4] != rb` on the exiting tie; `induce_eager_buggy_omit_v_on_bot_tie` (omitting `wr32(base, ts+4, ra)`) corrupts output. Real Wikidata frequency: **863,358** `BOT_PHASE -> tie` transitions (**272,635** actually stale in live memory).
2. **Lazy `settle_bottom!() -> tie` violates $V$ (`ll = [1, 1, 0]`, `p = 0`):** `settle_bottom!()` leaves `ts+4` uninitialized/recycled; `induce_lazy_buggy_omit_v_on_settle_bot` corrupts output. Real Wikidata frequency: **6,049,269** ties (contributing to **4,395,603** actually stale live tie slots).
3. **Unmarked multi-cycle closure exits a tie streak without `ra != rb` (`ll = [0, 1, 0]`, `p = 0`):** `bs == fb` triggers with `aw & MARK == 0` right inside a tie streak, proving `TIE_LOOP` must test `bs == fb` before `ra != rb` and distinguish marked terminal closure from unmarked cycle skip.
4. **Self-alias phase breaks repeat the same direction (`[1, 0, 0, 0, 0, 0]` `p = 0` and `[1, 1, 1, 1, 1, 0]` `p = 5`):** `top_exit_alias_top = 3` (then `tie = 1`) and `bot_exit_alias_bot = 3` (then `tie = 1`), proving alias exits cannot use the 2-way `{tie, opposite}` handoff. Real Wikidata frequency: **74** alias breaks (`top`: 6 top, 14 tie, 0 bot; `bot`: 23 bot, 30 tie, 1 top).
5. **Lazy `na == 0` TAG-bridge breaks the physical free-pool chain (`ll = [1, 0, 0]`, `p = 0`):** settled tie has `na == 0` even though `BPAD[4*k] & TAG != 0` points to a pre-settled slot, so deferred pool splicing must stop and close `wr32(base, last, free); free = first;` at `na == 0`. Real Wikidata frequency: **4,432,117** exits (62.44% of all settled tie-loop exits!).
6. **In-streak tie survivor re-entry stays bit-for-bit exact (`ll = [1, 0, 0]`, `p = 1`):** lag-1 re-entry (`78,345` times = `0.517%` of ties on 233 Wikidata blocks) is preserved bit-for-bit by scalar-order `TIE_LOOP`, $V$-elision, and deferred pool splicing across all 8 arms.

---

### B. Real 233-block Wikidata transition and invariant-$V$ census (`data/wikidata_233_transitions.tsv`)

Corpus: pinned `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks $\ge 65{,}536$ rows, 209,697,662 rows, 16,320,934 records, 15,141,618 letters, **27,439,756 cells**).

| Quantity | Eager (`splice_geo`) | Lazy (`lazy_splice`) |
|---|---:|---:|
| Total ties (`ra == rb`) | 15,141,385 (55.18%) | 15,141,385 (55.18%) |
| Ties with invariant $V$ guaranteed | **14,278,027 (94.30%)** | **8,228,758 (54.35%)** |
| Ties entering from `BOT_PHASE` ($V$ unguarded) | 863,358 (5.70%) | 863,358 (5.70%) |
| Ties entering from `settle_bottom!()` ($V$ unguarded) | — | **6,049,269 (39.95%)** |
| Ties with `mem[ts+4] != rb` actually stale in memory | 272,635 | **4,395,603** |
| Tie streaks / mean length / max length | 2,373,308 / **6.380** / 7,058 | 7,098,502 / **1.159** (settled) |
| Deferred pool `prev` stores saved (`m - 1` per settled streak) | — | **1,130,256 (7.46% of ties)** |
| Settled tie exits: `na == 0` TAG-bridge / raw stream / `nb == 0` only | — | **4,432,117 (62.4%)** / 2,102,696 (29.6%) / 338,287 (4.8%) |
| Settled tie direct phase handoffs (`top` / `bot` / `mark`) | 1,507,723 / 865,352 / 233 | 146,449 / 78,913 / 40 |
| `TOP_PHASE` exits (`k=1` share 60.17% of 1,621,657) | 1,509,890 tie / 111,747 bot / 20 alias | 559,767 tie($V$) / 45,237 bot / 13 alias / 2,813,257 stream |
| `BOT_PHASE` exits (`k=1` share 67.97% of 977,122) | 863,328 tie / 113,740 top / 54 alias | 289,316 tie / 34,499 top / 34 alias / 2,029,163 stream |

---

### C. Deterministic Callgrind L1/L2 + branch simulation (`data/callgrind_24blocks_l2.tsv`, `data/branch_attribution_24blocks.tsv`)

Geometry: Comet Lake private caches `I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`, `--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_*'` on 24 real Wikidata blocks (`every=10`, `min_rows=65536`, **2,979,262 cells**). Unchanged #2946 baselines reproduce #2946's exact instruction counts bit-for-bit (`162,602,702` eager; `283,641,061` lazy).

| Arm | Code insns (`rsp` ops) | `Ir` (Ir/cell) | `Ir` ratio | `Dr` ratio | `Dw` ratio | `D1mr` ratio | `DLmr` ratio | `Bc` ratio | `Bcm` ratio | Journal gate (`Bcm <= 0.80x`, `Ir <= 1.05x`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `eager_splice_base` (#2946) | 488 (98) | 162,602,702 (54.58) | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | Baseline |
| `eager_direct_transfer` | 732 (163) | 157,178,252 (52.76) | 0.9666× (−3.34%) | 0.8676× (−13.24%) | 0.9740× (−2.60%) | 0.9460× | 0.9386× | 1.0133× | **1.0096× (+0.96%)** | **FAIL (`Bcm`)** |
| `eager_compact_transfer` | 626 (127) | 156,641,720 (52.58) | 0.9633× (−3.67%) | 0.8909× (−10.91%) | 0.8744× (−12.56%) | 1.0033× | 1.0028× | 1.0133× | **1.0321× (+3.21%)** | **FAIL (`Bcm`)** |
| `lazy_splice_base` (#2946) | 1,046 (283) | 283,641,061 (95.21) | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | Baseline |
| `lazy_direct_transfer` | 1,641 (494) | 315,512,847 (105.90) | **1.1124× (+11.24%)** | 1.3193× | 1.1636× | 1.0000× | 1.0000× | 1.0564× | **1.1058× (+10.58%)** | **FAIL (`Bcm`, `Ir`)** |
| `lazy_direct_transfer_pool` | 1,751 (514) | 330,078,058 (110.79) | **1.1637× (+16.37%)** | 1.3222× | 1.1960× | 0.9999× | 1.0004× | 1.0564× | **1.0184× (+1.84%)** | **FAIL (`Bcm`, `Ir`)** |
| `lazy_compact_transfer` | 1,361 (420) | 340,366,719 (114.25) | **1.2000× (+20.00%)** | 1.4245× | 1.3065× | 1.0001× | 1.0001× | 1.0635× | **0.9971× (−0.29%)** | **FAIL (`Bcm`, `Ir`)** |
| `lazy_compact_transfer_pool` | 1,373 (385) | 333,887,677 (112.07) | **1.1771× (+17.71%)** | 1.2602× | 1.1842× | 0.9999× | 1.0003× | 1.0635× | **1.0326× (+3.26%)** | **FAIL (`Bcm`, `Ir`)** |

#### Concrete per-test `Bcm` attribution on unchanged #2946 baselines (`data/branch_attribution_24blocks.tsv`)

- **Eager `eager_splice_base` (695,777 `Bcm`):** `if ra == rb` 306,680 (**44.08%**, 15.80% miss); `if small` 107,257 (**15.42%**, 3.60%); `else if ra > rb` 81,028 (**11.65%**, 28.31%); `if ra > next_rb` 77,723 (**11.17%**, 11.82%); `if ra <= cur_rb` 65,064 (**9.35%**, 36.36%); `if rb > next_ra` 33,535 (**4.82%**, 8.81%); `if rb <= cur_ra` 24,224 (**3.48%**, 22.59%); all closure/alias/budget checks combined **266 (0.04%)**.
- **Lazy `lazy_splice_base` (1,483,926 `Bcm`):**
  - **Lazy stream/TAG/pool mechanics (52.94% = 785,643 `Bcm`):** `read_top! if e & TAG != 0` **424,757 (28.62%, 25.67% miss)**; `read_bottom! if s == 0` 110,712 (7.46%); `read_top! if s == 0` 106,952 (7.21%); `top k=1 s==0||s==bs0` 45,056 (3.04%); `bot k=1 s==0||s==ts0` 22,050 (1.49%); `top int next_s==0||bs0` 20,563 (1.39%); `settle_top! bs&ENTRY` 20,470 (1.38%); `read_bottom! e&TAG` 16,283 (1.10%); `take! free!=0` 11,149 (0.75%); `bot int next_s==0||ts0` 5,858 (0.39%); `kb==0` 1,793 (0.12%).
  - **Outcome & phase width comparisons (39.15% = 580,983 `Bcm`):** `if ra == rb` 395,089 (26.62%, 17.29% miss); `else if ra > rb` 89,096 (6.00%); `if ra > next_rb` 34,560 (2.33%); `if ra <= cur_rb` 31,233 (2.10%); `if rb > next_ra` 19,290 (1.30%); `if rb <= cur_ra` 11,715 (0.79%).
  - **Word size (`if small`):** 116,590 (**7.86%**, 3.91% miss).

---

### D. Interleaved paired container wall timing (`data/container_bench_233blocks.tsv`)

> **Environment warning:** Container-only measurement on a 2-vCPU Intel(R) Xeon(R) CPU @ 2.30 GHz Linux VM (`rustc 1.99.1`, `lto = "fat"`, `codegen-units = 1`, shared with concurrent peer containers so control stability is 1.13–1.14×). Strictly separate from workstation i9-10900K evidence.

Summed `induce_ns` across all **233 real Wikidata blocks** (27,439,756 cells), 7 interleaved rounds with rotated/reversed arm order:

| Arm | Median ms | `[min, max]` ms | Control `max/min` | Paired ratio median `[min, max]` vs #2946 base | Rounds faster |
|---|---:|---|---:|---|---:|
| `eager_splice_base` | 321.92 | `[308.31, 350.73]` | 1.1376× | 1.0000× | — |
| `eager_direct_transfer` | 322.34 | `[309.63, 336.61]` | — | 1.0043× `[0.9483, 1.0303]` | 2 / 7 |
| `eager_compact_transfer` | 309.04 | `[299.83, 347.04]` | — | **0.9657× `[0.8813, 1.0446]`** | 6 / 7 |
| `lazy_splice_base` | 569.20 | `[554.12, 627.75]` | 1.1329× | 1.0000× | — |
| `lazy_direct_transfer` | 613.55 | `[589.60, 640.16]` | — | 1.0692× `[1.0198, 1.1180]` | 0 / 7 |
| `lazy_direct_transfer_pool` | 609.17 | `[594.64, 680.23]` | — | 1.0684× `[0.9652, 1.1910]` | 1 / 7 |
| `lazy_compact_transfer` | 642.23 | `[622.96, 671.91]` | — | 1.1242× `[1.0344, 1.1765]` | 0 / 7 |
| `lazy_compact_transfer_pool` | 622.71 | `[590.66, 639.11]` | — | 1.0734× `[0.9924, 1.1209]` | 1 / 7 |

---

### E. What this changes and next concrete step

1. **Closes two-loop direct tie<->phase specialization and deferred free-pool chain splicing on `induce_lazy_splice` (`SCOPED STOP`):** On real Wikidata, `induce_lazy` is already at x86-64 register-allocation saturation (`283` stack-spill ops in `lazy_splice_base`). Splitting out a settled tie loop pushes stack spills to `385–514` ops (`+11.2%` to `+20.0%` `Ir`, `+26%` to `+42%` `Dr`, zero cache-miss reduction), while `na == 0` TAG-bridges (4.43M exits, 62.4%) and `settle_bottom!()` (6.05M ties, 39.95%) collapse contiguous settled streaks to mean length **1.159** (`7.46%` pool `prev` store ceiling).
2. **Identifies the real #1 branch bottleneck in `induce_lazy_splice`:** **`if e & TAG != 0` inside `read_top!`** alone accounts for **28.62% (`424,757 Bcm`)** of all lazy mispredictions, and lazy stream/TAG/pool mechanics account for **52.94%** — more than all width/outcome comparisons combined (39.15%). Future branch-reduction work on `induce_lazy` should target `read_top!` stream-vs-TAG handling (or compare eager vs lazy slot initialization under multi-worker L3 pressure on i9) rather than tie/phase dispatch restructuring.
3. **Eager #2946 `splice_geo` stays the cleaner eager baseline unless paired with #2953 winner-register hoisting:** `eager_compact_transfer` removes `14.28M` (`94.30%`) redundant `ts+4` width writes (`-3.67% Ir`, `-12.56% Dw`, `0.9657x` container wall), but does not clear either the 20% `Bcm` gate (`+3.21%`) or the 5% `Ir`/wall latency bar on its own.

---

### F. Reproduce

```sh
# 1. Exhaustive 3-way verification (39,758 binary/ternary cases) + 6 constructive witnesses + clippy
cargo test --release --manifest-path research/synthesis/cells-tie-phase-direct-transfer/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-tie-phase-direct-transfer/Cargo.toml -- -D warnings

# 2. Extract pinned 233-block Wikidata corpus (SHA-256 82f65ace...) and verify all 431 blocks + 5 guards
cargo build --release --manifest-path research/synthesis/cells-tie-phase-direct-transfer/Cargo.toml
BIN=research/synthesis/cells-tie-phase-direct-transfer/target/release/cells-tie-phase-direct-transfer
"$BIN" extract-wikidata <WINDOWS_DIR> <OUT>/wikidata.bz2
"$BIN" verify <OUT>/wikidata.bz2 1

# 3. 233-block transition & invariant-V census + 7-round interleaved paired container bench
"$BIN" census <OUT>/wikidata.bz2 65536 research/synthesis/cells-tie-phase-direct-transfer/data/wikidata_233_transitions.tsv
"$BIN" bench <OUT>/wikidata.bz2 7 65536 research/synthesis/cells-tie-phase-direct-transfer/data/container_bench_233blocks.tsv

# 4. Deterministic Callgrind L1/L2 + concrete per-test branch attribution (24 real Wikidata blocks)
for arm in eager_splice_base eager_direct_transfer eager_compact_transfer lazy_splice_base lazy_direct_transfer lazy_direct_transfer_pool lazy_compact_transfer lazy_compact_transfer_pool; do
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_*' \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    "$BIN" callgrind-target "$arm" <OUT>/wikidata.bz2 10 65536
done
```
