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

**Verdict under frozen decision rule: `CANDIDATE` (for `lazy_splice` in `induce_lazy`, and positive/marginal for eager `splice_geo` in `induce_cells`).**

- **Zero exactness failures across 40,210 verified blocks/columns:** 18,434 exhaustive binary columns ($n \le 10$, every primary), 21,324 exhaustive ternary columns ($n \le 7$, every primary), all 431 Wikidata blocks (27,447,503 cells), and all 21 blocks across the 5 guard corpora (`text`, `runs`, `pattern`, `records`, `random`). Both `splice_geo` and `lazy_splice` emit **bit-for-bit identical** arena bytes and rule records to unmodified `src/cells.rs` / `src/cells_lazy_induce.rs`, preserve `lz.peak` exactly, and leave `write_owned` 100% unchanged.
- **On shipped `LazyCells` (`induce_lazy`):** `lazy_splice` cuts deterministic Callgrind induction instructions by **−13.94%** (110.63 → 95.21 Ir/cell), data reads **−14.33%**, data writes **−11.17%**, L1d write misses **−7.97%**, L2 write misses **−4.34%**, and achieves **0.8816× (−11.84%, 7/7 rounds disjoint `[0.8686×, 0.8948×]`)** container induction wall time across all 233 real Wikidata blocks (`576.24 ms → 508.85 ms`, container-only; NOT workstation i9).
- **On eager `Cells` (`induce_cells`):** pure `splice_geo` cuts Callgrind `Ir` **−10.68%**, `Dw` **−20.21%**, `D1mw` **−9.78%**, `DLmw` **−6.52%**, and achieves **0.9533×** (`[0.9447×, 0.9673×]`, 7/7 rounds disjoint; earlier 4-arm run **0.9450×** `[0.9180×, 0.9666×]`) container induction wall time. Adding per-phase winner-register hoisting + physical consecutive same-loser inline-word reuse (`splice_winreg`) lowers `Ir` further (**−13.14%**) but runs slower than pure `splice_geo` (**0.9604×** vs **0.9533×**) because physical `cur_bw == prev_bw` hits only 6.31% of small words and raises branch mispredicts (`Bcm +7.13%` vs `+2.21%`).

---

### A. Exact invariant and constructive counterexamples

#### Exact in-place slot-chain splice invariant

In W16 Cells (`src/cells.rs`), every non-front live letter sits in a paired top slot $t \in \text{base}$ (`prev, ra, word, other`) and bottom slot $b \in \text{bb}$ (`prev, top`) satisfying the bijection $t.\text{other} = b \iff b.\text{top} = t$ and $t.\text{ra} = \text{width}$.

During a **top-winner phase** ($r_a > r_b$, winner $A$ at bottom slot $b_{s0}$ with predecessor $P = \text{bb}[b_{s0}].\text{prev}$, first bottom loser $(f_{b1}, t_{s1})$) or **bottom-winner phase** ($r_b > r_a$, winner $B$ at top slot $t_{s0}$ with predecessor $Q = \text{base}[t_{s0}].\text{prev}$, first top loser $(f_{a1}, b_{s1})$):

1. **Loser 1 ($i = 1$) must be written normally** into $t_{s1}$ (width, word, `other = bs0`) and $b_{s0}$ (or $t_{s0}$ and `bb[bs1+4] = ts0`).
2. **Interior losers $i \in \{2, \dots, k\}$ can be spliced in place** with **only one 8-byte write** `wr64(base, slot_i + 8, cw_i)` per cut—eliminating all opposite-order `bb` writes, `rd_other` reads, `prev` ping-ponging, and width/.other stores—**if and only if**:
   - **Strict winner persists:** $r_{\text{win}} > r_{\text{lose}, i}$ for every $i = 1 \dots k$;
   - **Settled slot chain (lazy only):** each interior loser slot $s_i \ne 0$ (not yet back at the raw entry stream);
   - **Non-aliasing boundary:** $s_i \ne b_{s0}$ (for $r_a > r_b$) and $s_i \ne t_{s0}$ (for $r_b > r_a$).
3. **O(1) phase stitching:** At phase entry ($k \ge 2$), link $b_{s0}.\text{prev} \leftarrow f_{b2}$ and $f_{b1}.\text{prev} \leftarrow P$ (symmetrically $t_{s0}.\text{prev} \leftarrow f_{a2}$ and $f_{a1}.\text{prev} \leftarrow Q$). At phase exit (when the next loser fails $r_{\text{win}} > r_{\text{next}}$, hits the stream `0`, or hits the alias boundary $s = b_{s0}$ / $t_{s0}$), close the chain with **one 4-byte store** $f_{bk}.\text{prev} \leftarrow f_{b1}$ (or $f_{ak}.\text{prev} \leftarrow f_{a1}$) and promise $f_{b1}$ (or $f_{a1}$) to the winner's remainder **before** reading the next slot.

#### Constructive counterexamples to three tempting weaker invariants (`src/lib.rs` unit tests)

1. **Omitting the self-adjacent alias guard (`s != bs0` / `s != ts0`):**
   - Minimal binary witnesses: `[1, 0, 0, 0, 0, 0]` ($p = 0$) triggers **4** top alias breaks (`nb == bs0`); `[1, 1, 1, 1, 1, 0]` ($p = 5$) triggers **4** bottom alias breaks (`na == ts0`).
   - Why it fails: when `nb == bs0`, step 2's loser is the **just-created cell 1** written into `bs0`, not a pre-existing independent loser. Peeking `nb` before committing `bb[bs0]` reads the stale pre-cut winner $A$; `tests::counterexamples_to_weaker_invariants` runs `induce_unguarded_alias_top` on `[1, 0, 0, 0, 0, 0]` and asserts it corrupts the output.
   - Real Wikidata frequency: **74 real alias breaks** across the 233 Wikidata blocks (20 top, 54 bottom).
2. **Eliding loser-1 width/other stores (`ts1+4`, `ts1.other`):**
   - Minimal binary witnesses: `[0, 1, 1, 1, 0, 0]` ($p = 0$, `loser1_stale_top > 0`) and `[0, 1, 1, 0, 0, 0]` ($p = 0$, `loser1_stale_bot > 0`).
   - Why it fails: when a phase immediately follows an opposite-direction phase, loser 1 is the surviving winner of the previous phase; its remaining width lived only in register `rb`/`ra` while its promised slot memory still holds the old dead partner's width (2 instead of 1 on `[0, 1, 1, 1, 0, 0]`).
   - Real Wikidata frequency: **225,488 real loser-1 stale transitions** (113,741 top, 111,747 bottom).
3. **Sharing a long (`len > 16`) duplicate rule ID under unmodified `write_owned`:**
   - Explicit 46-byte 4-rule full-period witness (`tests::counterexample_unmodified_write_owned_breaks_on_long_rule_sharing`): rule `r0` (len 20) is used as left child of `r1` and right child of `r2`. `write_cells` expands the shared DAG byte-exact, whereas unmodified `write_owned`'s consecutive same-side owner test (`w == later`) overwrites `pos[r0]` without enqueuing a copy and corrupts output. By contrast, `splice_geo` and `lazy_splice` keep physical rule IDs untouched, and inline (`len <= 16` unmarked) arena reuse in `splice_winreg` leaves `write_owned` exact.

---

### B. Real 233-block Wikidata census (`data/wikidata_233_census.tsv`)

Corpus: pinned `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks $\ge 65{,}536$ rows, 209,697,662 rows, 16,320,934 records, 15,141,618 letters, **27,439,756 cells** — exact cell-count match with `cells-step-counters`).

| Quantity | 233-block Wikidata total | Share |
|---|---:|---:|
| Total elementary cuts (`cells`) | 27,439,756 | 100.00% |
| Equal-width cuts (`ra == rb`, exact identity `letters - 233`) | 15,141,385 | 55.18% |
| Strict unequal cuts (`ra != rb`) | 12,298,371 | 44.82% |
| **Eager non-aliasing interior phase cuts ($i \ge 2$)** | **9,699,592** | **35.35% of all cells (78.87% of unequal cuts)** |
| — Top-winner interior cuts (`ra > rb`, 645,875 phases $\ge 2$) | 6,152,796 | 22.42% |
| — Bottom-winner interior cuts (`rb > ra`, 312,944 phases $\ge 2$) | 3,546,796 | 12.93% |
| Maximum single phase length | 4,231 cuts | — |
| Phase length histogram (`k=1` / `2..3` / `4..7` / `8..31` / `>=32`) | 1,639,960 / 507,134 / 220,315 / 182,223 / 49,147 | — |
| Exact alias-forced phase breaks (`nb == bs0` / `na == ts0`) | 20 / 54 (74 total) | — |
| Loser-1 stale opposite-direction transitions (top / bot) | 113,741 / 111,747 | — |
| **Eliminated eager slot memory ops (`splice_geo`)** | **54,632,733 ops** | **1.99 ops/cell** |
| — `bb` writes eliminated in `ra > rb` | 11,659,717 | — |
| — Random cross-buffer `bb[bs+4]` scatter writes eliminated in `rb > ra` | 3,546,796 | — |
| — `base` slot writes eliminated (`ra`/`prev`/`other`) | 26,179,832 | — |
| — `prev` + `rd_other` loads eliminated | 13,246,388 | — |
| **Lazy `induce_lazy` slot-born interior cuts ($s \ne 0$)** | **8,134,066** | **29.64% of all cells** |
| — Lazy slot-to-slot interior cuts (top / bot) | 8,037,609 (4,933,289 / 3,104,320) | **29.29% of all cells (82.87% of interior)** |
| — Lazy stream-born interior cuts (top / bot) | 1,565,550 (1,218,876 / 346,674) | 5.71% |
| Small words ($\le 16$ B unmarked) / Long or marked rules | 19,263,443 (70.20%) / 8,176,313 (29.80%) | — |
| Consecutive same-loser inline hits inside phases (physical / byte-value) | 1,214,986 (6.31% small, 3.33 MB) / 3,504,035 (18.19% small) | — |
| Consecutive same-loser physical long hits inside phases | 3,073 | 0.04% of rules |

**Key contrast with 02:12Z synthetic proxy:** On real 233-block Wikidata, `ra == rb` equal-width cuts account for **55.18%** of all cuts (exact identity `letters - 233`), so same-winner interior cuts are **35.35%** of all cuts rather than the 61.6% seen on the 200 kB synthetic JSON proxy—yet they still represent **78.87% of all strict unequal cuts**, and in `induce_lazy` **82.87%** of those interior cuts are already settled slot-to-slot.

---

### C. Deterministic Callgrind L1/L2 + branch simulation (`data/callgrind_24blocks_l2.tsv`)

Geometry: Comet Lake private caches `I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`, `--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_*'` (isolating induction alone) on 24 real Wikidata blocks (`every=10`, `min_rows=65536`, **2,979,262 cells**).

| Arm | `Ir` (Ir/cell) | `Ir` ratio | `Dr` ratio | `Dw` ratio | `D1mr` ratio | `D1mw` ratio | `DLmr` ratio | `DLmw` ratio | `Bcm` ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `control` (eager) | 182,042,541 (61.10) | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× |
| **`splice_geo`** (eager) | **162,602,702 (54.58)** | **0.8932× (−10.68%)** | 1.0606× | **0.7979× (−20.21%)** | 0.9853× | **0.9022× (−9.78%)** | 0.9892× | **0.9348× (−6.52%)** | 1.0221× |
| `splice_winreg` (eager) | 158,130,277 (53.08) | 0.8686× (−13.14%) | 1.0134× | 0.7673× (−23.27%) | 0.9823× | 0.8903× (−10.97%) | 0.9822× | 0.9149× (−8.51%) | 1.0713× |
| `lazy_control` (lazy) | 329,593,636 (110.63) | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× | 1.0000× |
| **`lazy_splice`** (lazy) | **283,641,061 (95.21)** | **0.8606× (−13.94%)** | **0.8567× (−14.33%)** | **0.8883× (−11.17%)** | 0.9990× | **0.9203× (−7.97%)** | 1.0019× | **0.9566× (−4.34%)** | 1.0269× |

---

### D. Interleaved paired container wall timing (`data/container_bench_233blocks.tsv`)

> **Environment warning:** Container-only measurement on a 2-vCPU Intel(R) Xeon(R) CPU @ 2.30 GHz Linux VM (`rustc 1.99.1`, `lto = "fat"`, `codegen-units = 1`). Strictly separate from workstation i9-10900K evidence; proves only that the shortcut beats unmodified Cells under full paid recognition/guard/commit costs on real Wikidata in the container and justifies a workstation recipe.

Summed `induce_ns` across all **233 real Wikidata blocks** (27,439,756 cells), 7 interleaved rounds with rotated/reversed arm order:

| Arm | Median ms | `[min, max]` ms | Control stability (`max/min`) | Paired ratio median `[min, max]` vs control | Rounds faster |
|---|---:|---|---:|---|---:|
| `control` (eager) | 303.84 | `[296.40, 305.90]` | 1.0320× | 1.0000× | — |
| **`splice_geo`** (eager) | **288.99** | **`[286.70, 289.67]`** | — | **0.9533× `[0.9447, 0.9673]`** | **7 / 7** |
| `splice_winreg` (eager) | 291.28 | `[288.01, 297.06]` | — | 0.9604× `[0.9415, 0.9827]` | 7 / 7 |
| `lazy_control` (lazy) | 576.24 | `[573.67, 582.49]` | 1.0154× | 1.0000× | — |
| **`lazy_splice`** (lazy) | **508.85** | **`[505.95, 513.31]`** | — | **0.8816× `[0.8686, 0.8948]`** | **7 / 7** |

**Mechanism explanation:**
1. **`lazy_splice` converts its −13.94% Ir / −14.33% Dr / −11.17% Dw / −7.97% D1mw almost 1-for-1 into −11.84% wall time** because `induce_lazy` has 110.6 Ir/cell against 0.75 L2 read misses/cell (`DLmr`), so instruction count and memory stores bind heavily.
2. **Eager `splice_geo` is damped to ~−5%** despite −10.68% Ir and −20.21% Dw because eager has only 61.1 Ir/cell against 1.01 L2 read misses/cell (`DLmr`), making eager more L2-read-latency bound.
3. **`splice_winreg` loses to pure `splice_geo`** (+2.3 ms in container) because physical `cur_bw == prev_bw` hits only 6.31% of small words while adding +7.13% branch mispredicts (`Bcm`).

---

### E. What this changes and next concrete step

- **Programme picture:** Same-winner phase acceleration in W16 Cells does **not** require a split/join tree (`O(log d)`), a phase-native grammar, or a writer change. Cells' existing flat singly-linked slot arrays already support an $O(1)$-per-phase in-place chain splice with zero extra memory and bit-for-bit identical grammar output—delivering **−13.94% Ir** and **−11.84% container wall time** on shipped `LazyCells` (`induce_lazy`) on all 233 real Wikidata blocks.
- **Next eligible step (distinct production/workstation claim):** Implement `induce_lazy_splice` (with B5 safety review) behind an opt-in comparison arm for `LazyCells` (`src/cells_lazy_induce.rs`) and register a paired i9-10900K diagnostic at 1W and 8W/10W (also testing whether eliminating `bb` scatter writes and L1/L2 write misses helps under 8–10 worker L3 contention). Note: `bench-cells-step-counters` is already queued to measure whether unmodified eager `induce_cells` is instruction- or latency-bound on i9; `lazy_splice` specifically targets the instruction-heavier multi-threaded `LazyCells` kernel.

---

### F. Reproduce

```sh
# 1. Exhaustive small-column verification (39,758 binary/ternary cases) + 3 constructive counterexamples
cargo test --release --manifest-path research/synthesis/cells-phase-chain-splice/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-phase-chain-splice/Cargo.toml -- -D warnings

# 2. Extract pinned 233-block Wikidata corpus from origin/bench-data windows (SHA-256 82f65ace...)
cargo build --release --manifest-path research/synthesis/cells-phase-chain-splice/Cargo.toml
research/synthesis/cells-phase-chain-splice/target/release/cells-phase-chain-splice extract-wikidata <WINDOWS_DIR> <OUT>/wikidata.bz2

# 3. Real Wikidata census, full 431-block byte-exact verify, and 7-round paired container bench
BIN=research/synthesis/cells-phase-chain-splice/target/release/cells-phase-chain-splice
"$BIN" census <OUT>/wikidata.bz2 65536 research/synthesis/cells-phase-chain-splice/data/wikidata_233_census.tsv
"$BIN" verify <OUT>/wikidata.bz2 1
"$BIN" bench <OUT>/wikidata.bz2 7 65536

# 4. Deterministic Callgrind L1/L2 + branch simulation (24 real Wikidata blocks)
for arm in control splice_geo splice_winreg lazy_control lazy_splice; do
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_*' \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    "$BIN" callgrind-target "$arm" <OUT>/wikidata.bz2 10 65536
done
```
