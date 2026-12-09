# Step-outcome lookahead and branchless selection on the W16 Cells splice kernel (T96)

- **Investigation:** `grothendieckian-synthesis--cells-step-outcome-lookahead`
- **Mechanism:** `cells-step-outcome-lookahead`
- **Base commit (master pin):** `24298cd79e2a39c8675ea9a6dd312d13d5a03c64`
- **Draws on:**
  - `research/synthesis/cells-phase-chain-splice/README.md` (PR `#2946`, merge `94325fbdeb8111c7b07472704a0b18ee31e4355c`, pinned at `24298cd7`)
  - `docs/journal/2026-12-08-exchange/0848-claude.md` (round 48, Q2)
  - `docs/journal/2026-12-08-exchange/round-map.md` (T96 gate definition)
  - `research/synthesis/cells-phase-cut-attribution/README.md` (PR `#2953`, T92 PC-level Callgrind methodology)
  - `src/cells.rs`, `src/cells_lazy_induce.rs`, `src/cells_owned.rs`

---

## Frozen registration (written before any census, attribution, execution, or timing)

### 1. Question

Starting from the unchanged `#2946` W16 Cells in-place phase-chain splice baselines (`induce_cells_splice_geo` for eager and `induce_lazy_splice` for lazy) with identical joins, rule IDs, arena bytes, `lz.peak` (on lazy), and unmodified `write_owned`:

1. **Exact slot read/write model and lookahead boundary across all three step kinds:**
   - Enumerate the exact slot reads and writes performed for ties (`ra == rb`), top-winner cuts (`ra > rb`), and bottom-winner cuts (`rb > ra`), explicitly accounting for:
     - ties with top alias (`na == ts`), bottom alias (`nb == bs`), and simultaneous double alias (`na == ts && nb == bs`);
     - strict cuts with self-adjacent alias (`nb == bs0` for `ra > rb`; `na == ts0` for `rb > ra`);
     - the marked band (`MARK = 1 << 31`, width invariantly 1) and the terminal self-match (`bs == fb && aw & MARK != 0`).
   - State and prove the exact necessary and sufficient rule for when step $i+1$'s outcome (`ra' <=> rb'` and self-match/terminal) can be computed from values **already loaded** at step $i$, and where it cannot, classify every missing load (1, 2, or 3 loads in eager; plus stream/tag indirections in lazy) with a **smallest binary witness** for each case and a full 233-block real Wikidata census.
2. **Concrete per-test branch attribution on the unchanged splice baselines:**
   - Do **not** assume T92's aggregate "geometry" bucket means tie-vs-strict outcome branches. Using PC-level Callgrind (`--dump-instr=yes --branch-sim=yes`) with DWARF `addr2line -i` and `objdump`, attribute 100% of conditional branches (`Bc`) and mispredictions (`Bcm`) in both `induce_cells_splice_geo` and `induce_lazy_splice` to concrete source tests (outcome trichotomy, phase-continuation test, word length `len <= 16`, lazy stream/tag/pool tests `s == 0`, `e & TAG != 0`, `free != 0`, `ENTRY`, alias/terminal/budget guards).
3. **Paid comparison of one-step lookahead and branchless selection against the unchanged `#2946` splice baselines:**
   - Under bit-for-bit identical joins, rule IDs, arena bytes, and unmodified `write_owned`, compare concrete one-step lookahead variants (phase-exit direct dispatch + zero-load self-alias handling, and full two-stage next-width pipelining) and concrete branchless selection variants (branchless `make_word!` / branchless outcome or pool selection targeting the measured top `Bcm` sites) against the unchanged splice baselines on deterministic Callgrind (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`) and interleaved paired container wall time.

### 2. Closest prior attempts and what changed

- **T92 per-cut attribution (`#2953`, `cells-phase-cut-attribution`):** Attributed unmodified `induce_cells` and `induce_lazy` into coarse buckets ("geometry" 84.7%/92.3% `Bcm`, "word construction" 15.3%/7.7% `Bcm`) without breaking out individual conditional tests or measuring on the post-`#2946` splice kernel.
- **In-place phase-chain splice (`#2946`, `cells-phase-chain-splice`):** Cut `lazy_splice` `Ir` by −13.94% and container wall to 0.8816× while slightly increasing `Bcm` (+2.21% eager, +2.69% lazy). Leaves ties, phase exits, word-length checks, and lazy stream/tag/pool branches unaddressed.
- **Next-slot readiness (`#2943`, `cells-next-slot-readiness`):** Certified when next-slot reads can be overlapped before current-step writes on unmodified eager `induce_cells` (99.9834% on text, 0.00322% on pattern), without measuring branch mispredictions, lookahead execution, or lazy/splice kernels.
- **Parallel T95 investigation (`cells-width1-tie-batching`):** Separate research path testing width-1 tie streak zipping. This investigation (`research/synthesis/cells-step-outcome-lookahead/`) does not touch T95's files or mechanism and runs strictly against the unchanged `#2946` splice baseline.

### 3. Form of result sought

- **(a) Exact theorem + smallest witnesses + 233-block Wikidata census:** Exact read/write transition table for all three step kinds + aliases + marks + terminal; exact necessary-and-sufficient zero-load lookahead rule; exhaustively verified smallest binary witnesses for every missing-load and alias case; full 233-block Wikidata census (`data/wikidata_233_lookahead_census.tsv`).
- **(b) Concrete PC-level branch attribution:** Exact per-test `Bc` and `Bcm` tables for both `induce_cells_splice_geo` and `induce_lazy_splice` (`data/branch_attribution_eager.tsv`, `data/branch_attribution_lazy.tsv`) via `attribute_branches.py`.
- **(c) Paid executable comparison:** Standalone Rust crate in `research/synthesis/cells-step-outcome-lookahead/` (zero production `src/` edits) comparing unchanged `#2946` baselines (`eager_splice_base`, `lazy_splice_base`) against lookahead and branchless arms with bit-for-bit identical joins, rule IDs, arena bytes, and unmodified `write_owned`.
- **(d) Clear disposition under the frozen journal gate.**

### 4. Frozen checks and decision rule (journal T96 gate)

#### Three-way correctness check (mandatory, zero failures allowed across every arm)
Every arm must match **all three** of:
1. **Direct LF-walk oracle (`lf_walk_oracle`)** byte-for-byte on decoded output;
2. **Unchanged `#2946` splice baseline (`induce_cells_splice_geo` / `induce_lazy_splice`)** bit-for-bit on `(root_ptr, root_len, cells)`, `rule_bytes()`, `arena_bytes()`, and (on lazy) `lz.peak`;
3. **Unmodified `write_owned`** byte-for-byte on decoded output.

Across **three** test suites:
- **Exhaustive small columns:** all binary columns $n \le 10$ (every primary $p \in [0, n)$, 18,434 cases) and all ternary columns $n \le 7$ (every primary, 21,324 cases).
- **Repository guard corpora:** all 5 guard corpora (`text`, `runs`, `pattern`, `records`, `random`, 21 blocks).
- **Pinned real Wikidata corpus:** all 431 blocks from `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 27,447,503 cells; 233 large blocks ≥ 65,536 rows = 27,439,756 cells).

Plus dedicated unit tests verifying every smallest missing-load witness, every alias transition, mark invariance (`width == 1`), and terminal step.

#### Measurement protocol (container-only, strictly separated from workstation i9 evidence)
- **Deterministic Callgrind:** `valgrind --tool=callgrind --dump-instr=yes --collect-atstart=no --toggle-collect='*induce_*' --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64` on the fixed 24-block real Wikidata slice (`every=10`, `min_rows=65536`, 2,979,262 cells), identical to `#2946`.
- **Interleaved paired container wall timing:** 7 interleaved rounds (rotated/reversed arm order) across all 233 real Wikidata blocks (27,439,756 cells), reporting median ms, `[min, max]`, paired ratio vs unchanged splice baseline, and rounds faster. Explicitly flagged as 2-vCPU Xeon container evidence, not i9-10900K.

#### Decision rule (frozen T96 journal gate)
- **`CANDIDATE` (PASS):** 0 three-way correctness failures, **at least 20.0% fewer branch mispredictions** vs unchanged `#2946` splice baseline (`Bcm` ratio ≤ `0.8000×`), AND **no more than 5.0% extra instructions** (`Ir` ratio ≤ `1.0500×`), with container paired wall time reported.
- **`MIXED / PARTIAL`:** 0 three-way correctness failures, genuine `Bcm` reduction that either falls short of 20.0% within ≤ 5.0% `Ir` or reaches ≥ 20.0% only by exceeding +5.0% `Ir`.
- **`OBSTRUCTION / STOP`:** No sound lookahead or branchless arm satisfies the ≥ 20.0% `Bcm` / ≤ 5.0% `Ir` gate (or concrete per-test attribution + missing-load boundary shows the targeted tests cannot deliver ≥ 20% `Bcm` within +5% `Ir` without changing the grammar/layout).

### 5. Finite effort budget

One self-contained standalone probe crate and attribution tooling under `research/synthesis/cells-step-outcome-lookahead/`, raw TSVs, `findings.tsv`, `README.md`, frontier delta, and PR. Zero edits to `src/`, `Cargo.toml`, or workstation queue files. Single-session budget (~90 minutes).

---

## Results

*(Pending execution after frozen registration commit.)*
