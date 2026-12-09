# In-place slot-chain splicing for same-winner phases in W16 Cells

- **Investigation:** `grothendieckian-synthesis--cells-phase-chain-splice`
- **Mechanism:** `cells-inplace-phase-chain-splice`
- **Draws on (pinned to `5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`):**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md` (01:26Z, 01:52Z, 02:12Z entries)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md`
  - `docs/journal/2026-12-08-exchange/0212-claude.md`
  - `docs/journal/2026-12-08-routing-and-spelling/emission_envelope/same_winner_phases.py`
  - `src/cells.rs` (`induce_cells`, `slots`)
  - `src/cells_lazy_induce.rs` (`induce_lazy`)
  - `src/cells_owned.rs` (`write_owned`)

---

## Frozen registration (written before any census, execution or timing)

### 1. Question

In W16 Cells right-end induction (both eager `induce_cells` in `src/cells.rs` and lazy `induce_lazy` in `src/cells_lazy_induce.rs`), when a single physical winner consumes $k \ge 2$ consecutive strict losers in either direction (`ra > rb` top-winner or `rb > ra` bottom-winner):

1. **Exact reuse/splice invariant and boundary:** Under what exact necessary and sufficient condition can the constructor splice interior losers $2 \dots k$ **in place** in $O(1)$ pointer updates—eliminating per-cut opposite-order scatter writes (`bb[bs+4]` in `rb > ra`, `bb[bs]`/`bb[fb]` in `ra > rb`), `.other` writes, `prev` ping-ponging, redundant width stores (`ra`/`rb`), and `rd_other` loads while keeping the emitted rule stream and unmodified `write_owned` bit-for-bit identical? Where do tempting weaker invariants fail (explicit constructive counterexamples)?
2. **Real Wikidata work-avoided census (233 blocks, pinned `bench/wikidata.json`, SHA-256 `82f65ace…`):** Counting actual constructor operations avoided—not merely duplicate rule IDs—what fraction of the 27,439,756 cuts are interior cuts ($i \ge 2$) of non-aliasing same-winner phases in eager `induce_cells` and (split by slot-born vs stream-born losers) in lazy `induce_lazy`? How many phases are cut short by the exact aliasing boundary (`nb == bs0` / `na == ts0`), and how many consecutive inline-word (`len <= 16`) same-loser joins occur inside phases?
3. **Paid executable constructor comparison:** Charging every recognition branch, alias guard, and phase-exit commit in a standalone Rust harness comparing against verbatim unmodified `src/cells.rs` (`induce_cells` + `induce_lazy`), does in-place phase chain splicing (and an ablated arm adding winner-register caching + inline same-loser reuse) actually reduce deterministic instructions/cache misses (Callgrind) and container wall time on the 233 Wikidata blocks, or does branch/register pressure consume the saving?

### 2. Closest prior attempts and what changed

- **Shipped Cells kernels (`src/cells.rs`, `src/cells_lazy_induce.rs`, `src/cells_owned.rs`):** Every elementary cut in a same-winner phase shifts each loser's cell one slot backward through the promised-slot chain, rewriting `prev`, `ra`/`rb`, `.other`, and the opposite-order slot (`bb`) on every step—even though losers $2 \dots k$ already sit in a contiguous linked chain in the exact destination order with matching `.other` and width fields.
- **Word deduplication attempts (`docs/journal/2026-11-15-memory-lever.md`, `2026-11-16-lazy-ring.md`):** Eager previous-pair word deduplication raised induction instructions 115.5 → 163.2 Ir/letter (+41%); the 8-entry lazy ring lost 3.0% wall at 8W on i9. Those added word-table probes on every cut without touching linked-list slot relinking.
- **02:12Z phase measurements (`0212-chatgpt.md`, `0212-claude.md`, `same_winner_phases.py`):** Identified equal-loser cohorts and general same-winner phases (61.6% of cuts on a 200 kB synthetic JSON proxy) and considered a split/join tree (`O(log d)`) or phase-native grammar. **What changed:** we observe that Cells' existing singly-linked slot arrays already support an $O(1)$-per-phase in-place chain splice with zero auxiliary data structures, zero new allocations, and zero changes to `write_owned`, and we measure it on all 233 real Wikidata blocks in executable Rust.
- **Live parallel investigations (distinct mechanisms):** `cells-birth-interning` (T91 >16 B canonical interning + sharing-aware writer), `cells-equal-word-join-avoidance` (canonical duplicate rule names and equal-word band deduplication), `cells-next-slot-readiness` (single-step next-letter alias certificate), `cells-selective-word-materialisation` (discarded word materialisation). None holds in-place slot-chain splicing for same-winner phases.

### 3. Form of result sought

- **(a) Exact invariant and constructive counterexamples:** Proof of the exact non-aliasing and loser-1 preconditions for in-place chain splicing in both `ra > rb` and `rb > ra`, plus explicit minimal counterexamples to three tempting weaker versions: (i) splicing across self-adjacent aliasing (`nb == bs0` or `na == ts0`), (ii) eliding loser-1 width/other stores after an opposite-direction phase, and (iii) sharing a long (`len > 16`) duplicate rule within a phase under unmodified `write_owned`.
- **(b) Real 233-block Wikidata census:** Exact operation counts (cuts, phase lengths, interior phase cuts by direction, alias-forced phase breaks, eliminated `bb`/`base` loads and stores, slot-born vs stream-born interior cuts in `induce_lazy`, and consecutive inline same-loser hits) on all 233 pinned Wikidata blocks.
- **(c) Byte-exact executable Rust comparison (container-only + deterministic Callgrind):** Standalone probe crate in `research/synthesis/cells-phase-chain-splice/` with zero production `src/` edits, comparing:
  - Eager `induce_cells`: `control` (verbatim) vs `splice_geo` (in-place chain splice, identical rule/arena stream) vs `splice_winreg` (`splice_geo` + winner-register hoisting + inline same-loser `cw` reuse).
  - Lazy `induce_lazy`: `lazy_control` (verbatim) vs `lazy_splice` (slot-born in-place chain splice + invariant `prev` register hoisting for stream-born losers), if the census shows material slot-born interior phase share (≥ 20% of cuts).
- **(d) Clear disposition:** Determine whether any arm earns a distinct workstation i9 diagnostic follow-up (e.g. ≥ 5% Callgrind instruction reduction and positive paired container wall speedup on real Wikidata blocks, zero correctness defects), or record the exact boundary if guard/branch overhead consumes the savings.

### 4. Checks and decision rule

- **Correctness (mandatory, zero failures allowed):**
  - Exhaustive small columns: every binary column $n \le 10$ (every primary, $p \in [0, n)$) and every ternary column $n \le 7$ (every primary), checking byte-exact output against the direct LF walk AND (for `splice_geo` / `lazy_splice`) bit-for-bit identical rule stream and arena bytes against verbatim control.
  - All 5 repository guard corpora (`text`, `runs`, `pattern`, `records`, `random`).
  - All 233 real Wikidata blocks (`bench/wikidata.json`, corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), byte-exact against direct LF walk and unmodified `src/cells.rs`.
  - Constructive counterexample unit tests verifying every failure mode of the weaker invariants.
- **Measurement (container-only, strictly separated from workstation evidence):**
  - Deterministic Callgrind (`--cache-sim=yes`, Skylake/Comet Lake geometry `I1=32768,8,64`, `D1=32768,8,64`, `LL=20971520,16,64` and `256 KiB` private L2 check) on a fixed representative slice of real Wikidata blocks (isolating `induce` calls via separate `slots` vs `slots+induce` or function-level `callgrind_annotate` attribution).
  - Interleaved paired container wall timing across all 233 Wikidata blocks (alternating arm order per round, 7 rounds, reporting median and min/max ratio, clearly flagged as 2-vCPU container evidence, not i9).
- **Decision rule (frozen):**
  - `CANDIDATE` (earns a distinct i9 diagnostic recipe): 0 exactness failures, Callgrind induction `Ir` reduced by ≥ 5% (or `D1mw+DLmw` reduced ≥ 15% with `Ir` ≤ 1.02×), AND paired container induction median ratio ≤ 0.95× with disjoint or consistent direction across ≥ 6/7 rounds.
  - `MIXED / MARGINAL`: exactness passes, real work avoided, but container wall ratio in `(0.95, 1.02)` or Callgrind `Ir` improvement < 5%.
  - `OBSTRUCTION / BOUNDARY`: guard/branch/register overhead makes candidate slower (`> 1.02×`) or adds instructions (`Ir > 1.00×`) despite eliminating slot writes.

### 5. Effort budget

One self-contained probe crate under `research/synthesis/cells-phase-chain-splice/` plus `findings.tsv`, delta, and exact-head PR. Zero modifications to `src/` or workstation queue files. Target completion within one session.

---

## Results

*(Pending execution of census, exactness suite, Callgrind, and container paired screen.)*
