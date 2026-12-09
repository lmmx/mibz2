# Bottom-Order Successor Live-Twin Recognition in the W16 Cells Constructor

- **Investigation:** `grothendieckian-synthesis--cells-successor-twin-reuse`
- **Mechanism:** `cells-bottom-successor-twin-certificate`
- **Status:** Frozen pre-data protocol (no Wikidata measurements run yet)
- **Draws on:**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568` (01:26Z, 01:52Z, and 02:12Z entries)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/monodromy/2026-11-15-equal-words.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/2026-11-15-memory-lever.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/2026-11-16-lazy-ring.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells_lazy_induce.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells_owned.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`

---

## Frozen Pre-Data Registration (9 December 2026)

### 1. Central Question

When two joins in the W16 Cells right-end induction (`src/cells.rs::induce_cells` and `src/cells_lazy_induce.rs::induce_lazy`) will produce the same canonical child pair `(canon(A), canon(B))`, can Cells certify that from **bottom-order successor (`next_bottom`) live-twin geometry** without a hash table early enough to skip the second join's construction work — cleanly separating:

1. **Inline `<= 16 B` arena reuse** (which keeps `> 16 B` rules fresh and stays compatible with unmodified `write_owned`) vs **inductive `<= 16 B` + `> 16 B` physical-handle reuse** (where canonicalising `<= 16 B` arena offsets at birth enables zero-hash, two-`u64` `(S.left, S.right) == (aw, bw)` checks at `> 16 B` births, paired with a sharing-aware first-claim writer);
2. **Word/rule materialisation** vs **per-occurrence slot routing and readiness updates** that remain mandatory even on a duplicate hit;
3. **Marked-band barriers** and the exact soundness invariant (with constructive counterexamples to tempting weaker certificates); and
4. **Actual constructor work avoided vs recognition, pointer-chasing, and `next_bottom` maintenance work added** on all 233 real Wikidata blocks?

### 2. Scope and Orthogonality to Active Investigations

This investigation leaves T91's writer-side global hash-interning experiment (`cells-birth-interning`), step-before register equality / future-join replay (`cells-equal-word-join-avoidance`), same-winner phase pointer splicing (`cells-phase-chain-splice`), T92 per-cut cost attribution (`cells-phase-cut-attribution`), next-slot alias overlap (`cells-next-slot-readiness`), and selective materialisation (`cells-selective-word-materialisation`) untouched. T88–T90 are closed. Zero production files (`src/`, `bench/`, or root `Cargo.toml`) are modified.

### 3. Propositions and Counterexamples (stated before data)

- **Proposition 1 (Exact bottom-order successor reuse invariant and marked-band barrier).**
  In W16 right-end Cells induction with `slots()`'s primary-row split, let an unmarked join `C = (A, B)` be placed at bottom slot `bs`. By the Contiguity Lemma (`2026-11-15-equal-words.md`) and the midpoint-rank theorem (`0212-chatgpt.md`), every older live band with byte string `w = W(A) || W(B)` lies strictly to the right of `bs` in the bottom order, forming a contiguous run immediately starting at `S = next_bottom(bs)` — except that the unique marked band `M`, if it carries the same byte string `w`, may occupy `S = next_bottom(bs)` between `C` and an unmarked live twin `T = next_bottom(M)`. Therefore, reusing `S`'s physical word descriptor `sw` for `C` is sound (zero false positives) under the exact certificate:
  1. `C` is unmarked: `(la | lb) & MARK == 0`;
  2. `S = next_bottom(bs)` exists (`S != NONE`), or if `S` is marked, optional 1-step probe `S' = next_bottom(S)` exists;
  3. `S` is unmarked and `len(S) == la + lb`;
  4. Exact payload equality holds:
     - if `len <= 16`: `bytes(S) == bytes(A) || bytes(B)`;
     - if `len > 16`: `(canon(S.left), canon(S.right)) == (canon(A), canon(B))`; when every previously shared physical offset represents a unique byte string, raw descriptor equality `(S.left, S.right) == (aw, bw)` is unconditionally sound (zero false positives) and inductively recovers `> 16 B` duplicates without hashing or reading child bytes, missing only cascades from dead twins or marked barriers.

- **Proposition 2 (Counterexamples to four tempting weaker invariants).**
  Explicit minimal BWT-block witnesses will be asserted for:
  - **W1 (Length / split / boundary-byte successor certificate):** Even knowing `S = next_bottom(bs)` is the immediate bottom-order successor of unmarked `C`, matching `len(S) == la + lb` — and even matching `(len, la, lb, first_byte, last_byte)` — does NOT certify `W(S) == W(A) || W(B)`.
  - **W2 (Omitting the `MARK` guard):** Reusing unmarked `S` for marked `C` drops `MARK`; reusing marked `S` for unmarked `C` clones `MARK`. Both corrupt decoding.
  - **W3 (Skipping per-occurrence slot routing / readiness updates):** Even when `C` and `S` are adjacent in bottom order, carry identical words `cw`, and share equal widths, skipping `C`'s `ts`/`bs`/`other`/width writes alters the induced interval exchange `pi_m` and corrupts output bytes.
  - **W4 (`write_owned` compatibility asymmetry):** Reusing `<= 16 B` arena offsets via `S` is 100% compatible with unmodified `src/cells_owned.rs::write_owned`; reusing `> 16 B` rule offsets via `S` breaks `owned_scan`'s consecutive-use `w == later` owner rule and `tail > j` command-slot bound, requiring a sharing-aware first-claim reverse scan.

- **Proposition 3 (`next_bottom` maintenance and the `induce_lazy` unsettled-stream asymmetry).**
  In eager `induce_cells`, maintaining `next_bottom` costs `0` link writes on `ra < rb`, `1` on `ra == rb` (`next[nb] = NONE`), `3` on `ra > rb` (`next[nb] = NONE`, `next[fb] = bs`, `next[prev[bs]] = fb`), and `1` on cycle close (`next[nb] = NONE`), plus 4 bytes per bottom slot (`BSLOT`: 8 -> 12 B or parallel `next_b: Vec<u32>`). In production lazy `induce_lazy`, unsettled bottom entries have no slot and `BPAD + 4*(k+1)` stores the **rightmost** settled slot of entry `k+1`, whereas entry `k`'s true immediate bottom-order successor after `ra > rb` cuts on `k+1` is the **leftmost** spliced slot inside `k+1`'s image; recovering `next_bottom` lazily therefore requires an additional per-entry leftmost-slot pointer updated on every `ra > rb` cut.

- **Proposition 4 (Information-arrival and net constructor-work boundary).**
  Safe reuse via `next_bottom` requires paying maintenance on every `ra >= rb` cut and chasing `bs -> next_bottom[bs] -> s_ts -> sw` (2 dependent loads) on every unmarked cut before even evaluating the length filter `len(S) == la + lb`. For `<= 16 B` words, exact verification must still read `A` and `B`'s bytes (the exact two source loads of `copy16`) plus `S`'s bytes (a third load) just to skip two sequential L1-hot stores into `base[top..]`. For `> 16 B` rules, verification adds a third dependent load (`rule[sw]`) to skip two sequential L1-hot stores into `base[rp..]`, while shifting output sourcing in the writer.

### 4. Experimental Contract

Standalone `#![forbid(unsafe_code)]` Rust crate under `research/synthesis/cells-successor-twin-reuse/harness/` (faithful slice-indexed implementation of production W16 `slots`, `induce_cells`, `write_owned`, `write_cells`, and a sharing-aware first-claim writer; zero edits to `src/`, `bench/`, or root `Cargo.toml`).

- **Arms compared:**
  - **Arm A (Baseline):** Unmodified W16 `induce_cells` + `write_owned` / `write_cells`.
  - **Arm B (Inline-only `<= 16 B` successor reuse):** Maintains `next_bottom`; checks successor only on unmarked `len <= 16` joins; skips arena stores and `top` bump on exact byte match; keeps `> 16 B` rules fresh so unmodified `write_owned` runs unchanged.
  - **Arm C (Inductive inline + `> 16 B` successor reuse, zero hash table):** Maintains `next_bottom`; checks successor on all unmarked joins (`<= 16 B` via exact inline byte compare; `> 16 B` via raw two-`u64` `(S.left, S.right) == (aw, bw)` enabled by inductive `<= 16 B` canonicalisation); paired with sharing-aware first-claim writer.
  - **Arm C+ (Optional 1-step marked-barrier skip):** Same as Arm C, stepping once past a marked `S` to `next_bottom(S)` to measure exact marked-barrier recovery.
  - **Arm D (Long-only raw `(S.left, S.right) == (aw, bw)` without inline canonicalisation):** Quantifies the W16 physical-handle visibility gap on real Wikidata.
  - **Oracle (Full canonical interning across all lengths):** Exact upper bound on total canonical duplicates (`<= 16 B` and `> 16 B`).

- **E0 (Exhaustive & adversarial verification, 0 mismatches required):**
  - All primitive binary blocks `2 <= n <= 12` (every primary `p in 0..n`), all primitive ternary blocks `2 <= n <= 7` (every primary `p in 0..n`), and 1,000 seeded random blocks (`n <= 64`, alphabet `2..=16`).
  - Byte-exact parity of Arms A, B, C, C+, D against direct LF BWT inversion on every block.
  - Explicit assertions on counterexample witnesses W1, W2, W3, W4, plus an exhaustive search for marked-band intervention `C < M < T`.

- **E1 (Real 233-block Wikidata census & parity):**
  - Input: `wikidata.bz2` built from `origin/bench-data` windows, verified SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (233 blocks: 117 train `[0..117)`, 116 held-out `[117..233)`). Report both all-233 (train/held-out split) and Cells-admitted subset (`10 * recs < n && 64 * recs >= n`).
  - Byte-exact parity of Arms A, B, C, D against direct LF BWT inversion on all 233 blocks.
  - Exact constructor work-avoided vs work-added ledger:
    - Duplicate breakdown (`<= 16 B` vs `> 16 B`; `ra > rb` / `ra == rb` / `ra < rb`; step-before vs non-consecutive successor vs dead-twin vs marked-barrier).
    - Fast length-filter (`len(S) == la + lb`) pass count, true positives, and **false-positive rate**.
    - Inductive physical-handle capture rate: Arm D vs Arm C vs Arm C+ vs Oracle.
    - Exact operation counts: avoided arena `copy16` stores, arena bytes, rule `wr64` stores, rule records vs added `next_bottom` maintenance writes, dependent pointer-chase loads (`next_bottom`, `s_ts`, `sw`, payload reads), and writer deferred-copy / sourced-byte deltas.

- **E2 (Container-only indicative constructor comparison):**
  - Standalone `--release` build (fat LTO, 1 CGU) comparing Arm A, Arm B, and Arm C on the 233 Wikidata blocks (interleaved, `slots` timed separately, charging all recognition and `next_bottom` maintenance work; both constructor-only and constructor+writer). Explicitly labelled container-only indicative evidence, separate from workstation i9 timing.

### 5. Frozen Decision Rule (evaluated on held-out 116 Wikidata blocks)

- **BRIDGE (earns a distinct follow-on workstation candidate):** 0 byte mismatches in E0 and E1, **and** Arm B or Arm C achieves both net operation-cost reduction (avoided constructor work outweighs maintenance + recognition loads/writes) **and** `>= 5%` faster container indicative constructor+writer time than unmodified Arm A on the held-out 116 blocks (and admitted subset).
- **BOUNDARY / SCOPED OBSTRUCTION (no workstation queue entry):** 0 byte mismatches in E0 and E1, and successor recognition recovers `>= 90%` of live-twin duplicates with zero hash table, **but** safe recognition arrives only after dependent pointer chasing and per-cut `next_bottom` maintenance whose added work outweighs the avoided L1-hot stores (yielding slower or `< 5%` indicative time vs unmodified Arm A), while per-occurrence routing/readiness updates remain unskippable.

### 6. Budget

One bounded session on this cloud host (<= 2 hours wall time). Zero edits to `src/`, `bench/`, or root `Cargo.toml`. No workstation queue submission unless BRIDGE clears the frozen decision rule.

---

## Results and Verdict (9 December 2026)

### Verdict: BOUNDARY / SCOPED OBSTRUCTION (STOP for `cells-bottom-successor-twin-certificate`; no workstation i9 queue entry)

Under the frozen decision rule (pre-data checkpoint `3616f6eb`), bottom-order successor (`next_bottom`) live-twin reuse is **mathematically exact and structurally complete without a hash table** — inductive inline + long successor reuse (`Arm C`) recovers **99.85%** of all canonical duplicates and **100.00%** of live twins on held-out Wikidata (`Arm C+` with 1-step marked-barrier skip recovers **100.0000%** of all live twins with **0** cascade misses!) — **but fails the constructor-work and wall-time gates decisively**:

- Safe reuse arrives **only after** paying `1.400` scattered `b_next` maintenance stores/cut (`19,124,764` held-out stores — already exceeding the `0.876`–`1.056` sequential L1-hot stores/cut avoided!) plus `2.604`–`3.673` dependent pointer-chasing loads/cut (`bs -> b_next[bs] -> bots[S].top -> tops[s_ts].word -> payload`) on every unmarked cut.
- On the standalone `#![forbid(unsafe_code)]` `--release` container benchmark (held-out 116 Wikidata blocks, 9 interleaved reps, explicitly non-workstation indicative evidence):
  - **Arm B (inline `<= 16 B` successor reuse + unmodified `write_owned`):** `induce +46.73%` (`316.93 -> 465.03 ms`), `ind+wr +39.10%` (`384.04 -> 534.22 ms`).
  - **Arm C (inductive `<= 16 B` + `> 16 B` successor reuse + sharing-aware `write_owned_shared`):** `induce +68.50%` (`+217.09 ms`), `write -14.87%` (`-9.98 ms`, overwhelmed `21.8x` by the constructor tax), `ind+wr +53.93%` (`384.04 -> 591.15 ms`).
- No workstation i9 queue entry is warranted.

---

### 1. E0: Exhaustive Conformance, Marked-Band Intervention, and Counterexamples W1–W4

Receipt: `data/e0_output.txt` (SHA-256 `70c7d74c…e7c6a3cc`), standalone `#![forbid(unsafe_code)]` release build (`rustc 1.100.0`, `cargo clippy --release -- -D warnings` clean).

- **Exhaustive + random parity:** **12,464** total cases (`8,188` unique binary `(L, p)` for `n = 2..=12`, `3,276` unique ternary `(L, p)` for `n = 2..=7`, `1,000` seeded random blocks `n <= 64`, `sigma in 2..=16`), **128,836** cells:
  - **0 byte mismatches** across all 5 arms (`A, B, C, C+, D`) against direct LF BWT inversion.
  - **0 doubly-linked bottom-list (`b_prev`/`b_next`) invariant failures** on all checked cases.
  - **`dup_other_live == (0, 0)`** identically: every live unmarked twin sits at `S = b_next[bs]` or (behind the unique marked band `M`) at `b_next[M]`.
- **Marked-band intervention (`C < M < T`) exists constructively:** **764** occurrences in E0, minimal witness **`L = "bbbaaaa"`, `p = 5`** (`n = 7`). In this block, an unmarked band `C` is born immediately left of the marked band `M` carrying the same byte string, which in turn sits immediately left of an older unmarked twin `T` (`C < M < T` in bottom order). Proposition 1's marked-barrier clause is therefore necessary for live-twin completeness.
- **Constructive counterexamples to all four tempting weaker invariants:**
  - **W1 (Length / boundary-byte / split successor certificate):**
    - `text = "abacadac"` (`n = 8`): trusting `len(S) == la + lb` at `S = b_next[bs]` triggers 1 false reuse and corrupts output (`"abadadac" != "abacadac"`).
    - Minimal binary `(len, first_byte, last_byte)` false-positive witness at `S = b_next[bs]`: **`text = "aaabbaababa"`** (`n = 11`, 1 small FP).
    - Across E0, `len_fp = (2845 small, 4 long)`, `len_ends_fp = (319 small, 3 long)`, `len_split_fp_long = 2`.
  - **W2a (Omitting `!marked(C)`):** **`text = "baba"`, `p = 2`** (`n = 4`): marked `C` has an equal-byte unmarked successor `S = b_next[bs]`; reusing `S` drops `MARK` and fails to close the marked cycle.
  - **W2b (Omitting `!marked(S)`):** **`text = "babaa"`, `p = 4`** (`n = 5`): unmarked `C` has an equal-byte marked successor `S = b_next[bs]`; reusing `S` clones `MARK` and corrupts output (`"\0aba\0" != "babaa"`).
  - **W3 (Skipping per-occurrence slot routing / readiness updates on an exact duplicate hit):** **`text = "ababaaa"`** (`n = 7`): an exact bottom-adjacent unmarked twin `S = b_next[bs]` has a non-adjacent top slot; absorbing `C` into `S` instead of routing `C`'s own top/bottom slots changes the closed period `7 -> 5` and corrupts output.
  - **W4 (`write_owned` compatibility asymmetry):** **`n = 87` full-period witness** (`dadbddcacbcabdbbbbbcadbddccdabccdaabcabdbbbbbcadbddccdacddabcabdbbbbbcadbddccdaaaddacdd`): Arm B (`<= 16 B` inline successor reuse, 18 rules) passes unmodified `write_owned` byte-exact; Arm C (`> 16 B` rule successor reuse, 16 rules) **corrupts** unmodified `write_owned` and passes `write_owned_shared` byte-exact (2 deferred copies).

---

### 2. E1: Real 233-Block Wikidata Parity and Constructor Work-Avoided Census

Input: `wikidata.bz2` assembled from `origin/bench-data` (`w00.bin..w11.bin`), verified SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`11,854,933` bytes; 431 total stream blocks, standard **233** blocks with `n >= 65,536`: 117 train `[0..117)`, 116 held-out `[117..233)`; 198 Cells-admitted total, 96 held-out Cells-admitted under `10 * recs < n && 64 * recs >= n`). Receipts: `data/e1_summary.txt` (`ccc6194b…`), `data/wikidata_census.tsv` (`cd6c56c6…`).

- **Parity & theorem check:** **233/233** blocks byte-exact across Arms A, B, C, C+, D against direct LF walk (`0` mismatches); **`27,439,756`** total cells (matching `cells-step-counters` identically); **`dup_other_live == (0, 0)`** on 233/233 blocks.

#### Duplicate structure and zero-hash capture rates

| Metric | All 233 blocks | Train (117) | **Held-out (116)** | Admitted held-out (96) |
|---|---:|---:|---:|---:|
| Total cells (`<=16B` / `>16B unmarked` / `marked`) | 27,439,756 (70.20 / 29.77 / 0.03%) | 13,782,804 | **13,656,952** (69.82 / 30.15 / 0.03%) | 9,919,785 |
| Step kinds (`ra>rb` / `ra==rb` / `ra<rb`) | 28.33 / 55.18 / 16.49% | 28.31 / 55.38 / 16.31% | **28.35 / 54.98 / 16.67%** | 28.82 / 53.60 / 17.59% |
| Oracle canonical duplicates (`<=16B` + `>16B`) | 14,534,890 (52.97%) | 7,314,118 (53.07%) | **7,220,772 (52.87%)** | 5,225,473 (52.68%) |
| — `<=16B` dups: step-before / non-consec `S` / marked-barrier / dead | 39.08 / 60.74 / 0.0008 / 0.18% | 39.06 / 60.76 / 0.0008 / 0.18% | **39.10 / 60.72 / 0.0009 / 0.18%** | 39.91 / 59.90 / 0.0011 / 0.19% |
| — `>16B` dups: step-before / non-consec `S` / marked-barrier / dead | 58.29 / 41.71 / 0.0000 / 0.00% | 58.36 / 41.64 / 0 / 0.00% | **58.22 / 41.78 / 0 / 0.00%** | 58.06 / 41.94 / 0 / 0.00% |
| **Arm D** (`>16B` raw `(S.a,S.b)==(aw,bw)`, no `<=16B` sharing) | 27,276 (**1.13%** of long) | 10,928 (0.92%) | **16,348 (1.33%)** | 15,867 (1.59%) |
| **Arm B** (inline `<=16B` successor reuse, unmodified writer) | 12,104,402 (**99.82%** of small) | 6,121,323 (99.82%) | **5,983,079 (99.82%)** | 4,218,167 (99.81%) |
| **Arm C** (inductive `<=16B`+`>16B` successor, zero hash table) | 14,513,186 (**99.85%** total; 99.996% long; 72 cascade misses) | 7,303,135 (99.85%) | **7,210,051 (99.85%; 20 cascade misses)** | 5,217,235 (99.84%) |
| **Arm C+** (Arm C + 1-step marked-barrier skip) | 14,513,360 (**100.0000%** of all live twins; 0 cascade misses) | 7,303,237 | **7,210,123 (100.0000% live)** | 5,217,301 |

Key structural findings from E1:
1. **W16 physical-handle visibility gap on real Wikidata:** Arm D recovers only **1.13%** (`1.33%` held-out) of `> 16 B` duplicates without `<= 16 B` canonicalisation. Turning on inductive `<= 16 B` successor sharing (`Arm C`) lifts zero-hash `> 16 B` recovery from **1.33% to 99.998%** (`1,226,972 / 1,227,001` held-out; only `20` cascade misses, ALL eliminated by `Arm C+`'s 1-step skip past the `52` marked-barrier occurrences!).
2. **No cheap filter at `S = b_next[bs]` is safe:**
   - On held-out `<= 16 B` joins: `len(S) == la + lb` passes on `72.96%` of checked joins, with a **13.99% false-positive rate** (`973,439` FPs; even adding first+last byte equality leaves `152,019` FPs).
   - On held-out `> 16 B` joins: `len(S) == la + lb` passes on `56.62%` of checked joins, with a **46.95% false-positive rate** (`1,086,116` FPs; even matching `(len, la, lb)` child-length splits leaves `1,022,624` FPs — **94.1%** of all long length FPs also match `(la, lb)`!).
3. **Real Wikidata writer delta vs 200 kB JSON proxy:** Unlike the 02:12Z JSON proxy where sharing long IDs increased deferred copies (`2,796 -> 4,274`, `+52.9%`), on real held-out Wikidata blocks Arm C's sharing-aware writer **cuts rules by `-29.77%`** (`4,121,204 -> 2,894,232`), **cuts arena dispatches by `-34.00%`** (`2,864,395 -> 1,890,401`), and **cuts deferred output copies by `-20.13%`** (`1,256,925 -> 1,003,947`), while shifting `+9.64%` more sourced bytes from output (`80.17 -> 87.91 MB`) with `13,124` double-command parents. By ChatGPT's `1 - d` identity, real Wikidata eliminates more 2-long-child rules than 0-long-child rules.

#### Constructor memory-operation ledger (held-out 116 blocks, `13,656,952` cuts)

| Arm | Avoided stores (L1-hot sequential) | Avoided bytes | Added `b_next` maintenance stores | Added recognition loads (dependent chases) | **Net memory ops vs Arm A** |
|---|---:|---:|---:|---:|---:|
| **Arm B** (inline `<=16B`) | `11,966,158` (`0.876/cut`) | `23.82 MB` | `19,124,764` (`1.400/cut`) | `35,561,126` (`2.604/cut`) | **`+42,719,732` (`+3.128/cut`)** |
| **Arm C** (inductive `<=16B`+`>16B`) | `14,420,102` (`1.056/cut`) | `43.45 MB` | `19,124,764` (`1.400/cut`) | `50,162,501` (`3.673/cut`) | **`+54,867,163` (`+4.018/cut`)** |

Even under an optimistic lower bound that elided `b_next[nb] = NONE` on `ra == rb` (keeping only the mandatory `3` pointer writes per `ra > rb` splice = `0.850` scattered stores/cut), `b_next` maintenance + `2.60–3.67` dependent pointer-chasing loads/cut still adds **`+2.58` to `+3.47` net memory operations per cut** to save `0.88–1.06` sequential L1-hot append stores/cut. And in production lazy `induce_lazy` (`src/cells_lazy_induce.rs`), unsettled bottom entries lack slots and `BPAD + 4*(k+1)` points to the **rightmost** settled slot rather than the **leftmost** spliced slot, requiring an extra per-entry leftmost-slot table updated on every `ra > rb` cut (Proposition 3).

---

### 3. E2: Container-Only Indicative Constructor Comparison (Non-Workstation)

Receipt: `data/e2_container_timing.txt` (`84e1a2ad…`), standalone `#![forbid(unsafe_code)]` `--release` build (fat LTO, 1 CGU), 9 interleaved reps (`ABC/BCA/CAB`) on the cloud container. **Container-only indicative evidence; separate from workstation i9 measurements.**

| Split & Arm | `slots` | `induce` (ns/cut, vs A) | `write` | **`induce + write` (vs A)** | `total` (vs A) |
|---|---:|---:|---:|---:|---:|
| **All 233 — Arm A (Baseline)** | 131.88 ms | 631.66 ms (23.02 ns/cut) | 131.23 ms | **762.89 ms** | 894.77 ms |
| **All 233 — Arm B (Inline `<=16B` succ)** | 142.85 ms | 922.01 ms (33.60, **+45.97%**) | 135.58 ms | **1057.59 ms (+38.63%)** | 1200.44 ms (+34.16%) |
| **All 233 — Arm C (Inductive `<=16B`+`>16B`)** | 142.70 ms | 1053.15 ms (38.38, **+66.73%**) | 111.47 ms (-15.06%) | **1164.62 ms (+52.66%)** | 1307.32 ms (+46.11%) |
| **Held-out 116 — Arm A (Baseline)** | 66.35 ms | 316.93 ms (23.21 ns/cut) | 67.11 ms | **384.04 ms** | 450.40 ms |
| **Held-out 116 — Arm B (Inline `<=16B` succ)** | 71.77 ms | 465.03 ms (34.05, **+46.73%**) | 69.19 ms (+3.10%) | **534.22 ms (+39.10%)** | 605.99 ms (+34.55%) |
| **Held-out 116 — Arm C (Inductive `<=16B`+`>16B`)** | 71.79 ms | 534.02 ms (39.10, **+68.50%**) | 57.13 ms (-14.87%) | **591.15 ms (+53.93%)** | 662.95 ms (+47.19%) |
| **Admitted held-out 96 — Arm A (Baseline)** | 46.37 ms | 223.10 ms (22.49 ns/cut) | 49.85 ms | **272.95 ms** | 319.32 ms |
| **Admitted held-out 96 — Arm B (Inline `<=16B` succ)** | 50.38 ms | 325.53 ms (32.82, **+45.91%**) | 51.66 ms (+3.63%) | **377.18 ms (+38.19%)** | 427.56 ms (+33.90%) |
| **Admitted held-out 96 — Arm C (Inductive `<=16B`+`>16B`)** | 49.81 ms | 372.67 ms (37.57, **+67.04%**) | 40.91 ms (-17.93%) | **413.58 ms (+51.52%)** | 463.39 ms (+45.12%) |

### 4. Reproduce

```sh
cargo clippy --release --manifest-path research/synthesis/cells-successor-twin-reuse/harness/Cargo.toml -- -D warnings
cargo build --release --manifest-path research/synthesis/cells-successor-twin-reuse/harness/Cargo.toml
BIN=research/synthesis/cells-successor-twin-reuse/harness/target/release/cells-successor-twin-reuse
"$BIN" e0
# With wikidata.bz2 (SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915):
"$BIN" e1 /path/to/wikidata.bz2 /tmp/wikidata_census.tsv
"$BIN" e2 /path/to/wikidata.bz2 9
```
