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
