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
