# Investigation Protocol: Baseline-Conditioned Residual-Visit Selection & Exact Band-Level Marginal Shortcut Accounting (`decoder-composition--residual-visit-contraction`)

- **Claim / Investigation:** `decoder-composition--residual-visit-contraction`
- **Session:** `8cf0deb9d49a`
- **Mechanisms:** `baseline-conditioned-residual-selector`, `band-marginal-shortcut-accounting`
- **Base `origin/master`:** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Draws on (provenance only; owns nothing):**
  - `research/encounters/2026-12-02-residual-contraction/findings.tsv@f9113c954811e66c2ed2142f51a298cb6a5c780b`
  - `docs/journal/2026-12-02-from-permutation-products-to-paid-composition.md@f9113c954811e66c2ed2142f51a298cb6a5c780b`
  - `research/composition-probes/open-selective-contraction/RESULTS.md@f9113c954811e66c2ed2142f51a298cb6a5c780b`
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Safety invariant:** `#![forbid(unsafe_code)]`; zero edits to `src/`, root `Cargo.toml`, `Cargo.lock`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`.
- **Finite effort budget:** 1.5 active hours within the current 2-hour swarm custody window (custody deadline `2026-12-02T18:53Z`; lease until `2026-12-02T20:07Z`).

## 1. Frozen Research Questions & Mathematical Contracts

Recent investigations (`#2297`, `#2311`, `#2314`) established that reuse-gated frequency-ranked `top_3gram` ($\tau \ge 2$, `U_1 = 0%`) covers `83.0%` of decoded Wikidata bytes yet removes at most `18.8%` of `OpenCells(L=16)` navigation visits (exact zero-split floor `10.98 M` vs `13.53 M`), because `62.7%–65.6%` (`8.49 M–8.71 M`) of `OpenCells`'s visits live inside the `17.0%` uncontracted thin-run remainder at `2.03–2.09 B/visit`. Meanwhile, post-wire per-row edge contraction on `OpenCells`'s `edges[0..m]` pays `1.8–2.3` loads per saved step (`#2314`, `#1013`).

This investigation settles two coupled, falsifiable questions directly derived from `research/encounters/2026-12-02-residual-contraction/findings.tsv` and `docs/journal/2026-12-02-from-permutation-products-to-paid-composition.md` §4:

### Q0 (Offshoot 2): Exact Combinatorial Marginal Accounting in Band Space
Given a finite labelled bijection $\pi: [0, m) \to [0, m)$ represented as $B$ translation bands $\mathcal{B} = \{([l_i, r_i), d_i, c_i)\}$, a barrier set $M \subseteq [0, m)$ containing the marked row $p$ (and optional $K$-lane anchor barriers), and candidate shortcut families $\mathcal{F}_1, \dots, \mathcal{F}_r$:

1. **Exact Model Dichotomy (Theorems & Minimal Witnessed Counterexamples):**
   - **Model A (Greedy Overlapping Explicit Shortcuts):** Each active shortcut at $u \in S$ jumps $d(u) \ge 2$ steps of $\pi$, clamped at the first barrier in $M$. Realised visit saving $\Delta V_A(S)$ on the marked orbit $\mathcal{C}$ is **neither additive nor monotone** (adding a shorter shortcut at $u$ that bypasses a longer shortcut's start at $\pi(u)$ strictly *decreases* $\Delta V_A$), suffers bypassed-start waste and off-orbit inflation on multi-cycle bijections, and induces $\Theta(w)$ alternating fired/bypassed parity cascades on self-overlapping translation bands $[l, r) \mapsto [l+\delta, r+\delta)$ unless stride-folded.
   - **Model B (First-Return Subset Elimination $A' = A \setminus E$, $E \cap M = \emptyset$):** Eliminating retained subset $E$ yields exact realised saving $\Delta V_B(E) = |E \cap \mathcal{C}|$, which is strictly monotone, strictly submodular (additive on disjoint subsets of $\mathcal{C}$), and incurs **zero bypassed-start waste**; its cost is strictly band fragmentation and word/spelling growth during pre-wire band elimination.
2. **Band-Level Accounting Operation (`src/marginal.rs`, zero $m$-row `edges` table):**
   - For **Model B**, compute exact visit savings (exact on single-cycle BWTs; exact upper bound with off-orbit audit on multi-cycle bijections) and exact output band count, word count, `LONG` fraction, and intermediate step count directly by pre-wire band-level interval elimination in $O(|\mathcal{B}|)$ space.
   - For **Model A**, compute (i) a **safe O(|S|+|B|) band-level upper bound** accounting for exact barrier clamping and self-overlapping 1-step stride parity ($\lfloor w / \text{period} \rfloor$), and (ii) a **stride-aware exact band-level sweep** with an explicit fragment-count certificate measuring when band-level exact accounting stays sublinear in $m$ versus fragmenting toward $O(m)$.
   - Verify against an exact explicit-walk finite oracle across all `1,956` exhaustive finite bijections ($n = 1..=6$), `500` seeded random multi-cycle/periodic bijections ($n \in [8, 128]$), all 4 explicit structural counterexamples, and real `OpenCells` Wikidata band partitions.

### Q1 (Offshoot 1): Baseline-Conditioned Residual-Visit Oracle on `OpenCells`
On the real `OpenCells(L=16)` baseline (`wikidata[0..117]` train split for exploration; `wikidata[117..233]` held-out for Stage 3 confirmation), measure the exact anatomy of the `13.53 M` retained visits and compare four candidate families strictly by **realised `OpenCells` visits avoided** (NOT raw decoded byte coverage), charging every added strip/band, dictionary/word byte, `LONG%`, bypassed start, and persistent table byte:

1. **Comparator F0:** Frequency-ranked `top_3gram` ($\tau \ge 2$, `U_1 = 0%`, reproducing `#2297`'s `0.812x` zero-split floor).
2. **Family F1 (Residual-Visit-Ranked $k$-Gram / Thin-Context Shortcuts, $\tau \ge 2$, `U_1 = 0%`):** Rank candidate $k$-grams / thin-row $F$-intervals ($k \in \{1, 2, 3, 4\}$) strictly by **realised `OpenCells` visits avoided per dictionary entry** (charged via Q0 exact marginal accounting, penalising bypassed starts and extra anchors) rather than raw byte frequency. Discriminate whether residual-visit ranking breaks `#2297`'s `0.812x` floor at `reuse >= 2`, or whether `U_1` thin-run entropy creates a tight structural bound even for an offline oracle.
3. **Family F2 (Pre-Wire Residual-Byte / Thin-Run Selective Elimination inside `endpoint::induced`):** Eliminate thin $L$-runs ($w \in [w_{\min}, 16]$, including $w_{\min} = 1$) of bytes selected by **residual `OpenCells` visits `thin[c]`** and **efficiency `thin[c] / thin_runs[c]`** (saved visits per added strip, zero substring-reuse requirement!) directly inside `Pass 1 + endpoint::induced` BEFORE `wire_edges`, charging exact `ns`, `steps`, `bands`, `words`, `LONG%`, `spelling`, and `edges` bytes.
4. **Family F3 (Pre-Wire Post-`Open` Band-Space Residual Elimination):** Starting directly from `OpenCells`'s post-`induced` band table $\mathcal{B}_{\text{open}}$ (BEFORE `wire_edges` builds `edges[0..m]`), eliminate residual bands ranked by **realised visits per band ($w_b$)** or **residual $F$-bucket efficiency** using exact band-space interval elimination (Model B), charging exact band splits, word expansion, `LONG%`, and wiring savings.

**Q1 Discriminator Bar (evaluated on `wikidata[0..117]` train):** A candidate family shows credible paid headroom iff it achieves `<= 0.75x` realised `OpenCells` visits (`>= 25%` visits removed) while keeping `LONG% <= 15%`, persistent bytes `<= 1.15x OpenCells`, and pre-wire strip/band work bounded enough for a paid candidate to plausibly beat `OpenCells` end-to-end.

### Q2: Paid Pre-Wire End-to-End Decoder Composition
Implement the best pre-wire residual mechanism surviving Q1 (and up to 3 distinct justified variants/rescues within the finite budget — including testing pre-wire residual-byte / band-space elimination even if F1 hits an entropy wall) as a complete `#![forbid(unsafe_code)]` decoder charging EVERY stage (`Pass 1 + residual selection + pre-wire elimination + wiring + 4-lane slab walk + RLE1 + CRC32` + peak/persistent memory) against:
- **Primary production control:** verbatim `mibz2::bwt::OpenCells` + `mibz2::rle::unrle` + `mibz2::crc::crc32`;
- **Matched standalone control:** `open_core_L16` (matched codegen + `unrle` + `crc32`).

## 2. Frozen Evaluation & Decision Rules (Pre-Data C2)

### Corpora & Splits (Identical to `#2109`/`#2132`/`#2257`/`#2297`/`#2314`)
- **Primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `233` admitted Open blocks):
  - **Train split:** `wikidata[0..117]` (`117` Open blocks) — ALL exploratory anatomy, selector design, parameter sweeps, and rescue iterations stay strictly here.
  - **Held-out confirmation split:** `wikidata[117..233]` (`116` Open blocks, `104,398,845` B) — evaluated ONLY on frozen Stage 3 binaries.
- **Deterministic guard corpora:** `guard_runs` (`8 × 200,000` B), `guard_random` (`8 × 100,000` B), `guard_text` (`8 × 40,000` B), plus malformed bzip2 stream error fixtures (`NotBz2`, `BadOrigPtr`, truncated stream, bad CRC).

### Timing & Validity Controls
- Single-thread pinned to CPU 0 (`taskset -c 0`), recording **both** monotonic wall time (`std::time::Instant`) and nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0, `#![forbid(unsafe_code)]`) side-by-side in every repeat TSV.
- Stage 3 frozen builds:
  1. `baseline` (default x86-64 release, `opt-level=3`, `codegen-units=1`);
  2. `native` (`-C target-cpu=native`);
  3. `jcc32` (`-C target-cpu=native -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- Cache regimes: `WARM` and `COLD64M` (`64 MiB` LLC eviction buffer flushed between rounds).
- Interleaved rotating repeats (`n = 7` for Stage 3). A timing cell is `VALID` iff control thread-CPU `max/min <= 1.25` (at most one retry on `VOID`; raw VOID logs retained append-only). Note: if VM kernel `schedstat` is 4 ms jiffy-quantized, sub-20 ms guard cells may read quantized and are reported honestly beside monotonic wall time.

### Frozen Verdicts
- **Rule 0 (Exactness & Error Parity):** `0` mismatches on all `1,956` exhaustive finite bijections ($n = 1..=6$), `500` seeded random multi-cycle/periodic bijections, all `431/431` Wikidata blocks (`unrle + crc32` exact), all `24/24` guard blocks, and `100%` error-kind parity on malformed bzip2 inputs.
- **Rule 1 (Q0 Exact Band-Level Marginal Accounting):** `0` oracle discrepancies on exhaustive/seeded finite bijections and real Wikidata band partitions; all 4 structural counterexamples proved and witnessed; exact fragment-growth ratios and safe-bound tightness archived.
- **Rule 2 (Q2 Paid End-to-End Break-Even on Held-Out `wikidata[117..233]`):**
  - Frozen paid candidate achieves `C + E + R <= 0.95x prod_open_rle_crc` with zero repeat overlap (`DISJOINT_FASTER`) in `>= 3/4` valid `{baseline, native} × {WARM, COLD64M}` cells AND `<= 0.95x` in `jcc32`;
  - Peak memory (persistent + construction scratch) `<= 1.10x` control;
  - Guard `C + E + R <= 1.05x` control on `guard_runs`, `guard_random`, and `guard_text`.
- **Scoped Obstruction Rule:** Any failure of Q1's headroom bar or Q2's paid break-even bar (after bounded distinct rescues within budget) is recorded honestly as a **SCOPED OBSTRUCTION** with the exact phase breakdown, memory ledger, and structural law — never relaxing frozen bars or retrying unchanged arms.
