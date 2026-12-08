# Pre-Data Registration: Selective Partial Contraction (Certified Hybrid Labelled Permutation Products)

- **Claim:** `frontier/claims/permutation-product-discovery.toml` (Owner direction, 2 December 2026: Lead #1 *Selective partial contraction* and Lead #5 *oracle vs simpler selection*)
- **Hold session:** `5279e8b1c6cd`
- **Baseline commit (`origin/master`):** `bff974f7150bed44556e90f88af59c941e845613`
- **Scope:** Standalone `#![forbid(unsafe_code)]` mathematical & prebuilt consumer probe under `research/permutation-product-probes/selective-partial-contraction/`. Zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json` (valuation owns catalogue import). Local VM diagnostic only (NOT i9-10900K evidence, NOT an online constructor adoption claim, NOT a current decoder price).

---

## 1. Motivation & Open Question

Two recent receipts converge on a single unanswered structural question:

1. **Complete contraction hits a singleton & dense-corpus wall:** `frontier/atlas/products/2026-12-01-kgram-flat-frontier.md` (#2109) established `top_3gram_flat_c32_1lane` (`36.83 MB`, `21.1–36.4 ms` on `116` held-out `wikidata` Open blocks), yet proved complete single-interval `k`-gram contraction fails `0/12` dense non-Open cells (`docs_md`, `src_rs`, `repo_json`: one-use singleton tail $U_1/n = 26.3\%–98.3\%$, representation `0.94–2.12 B/byte`).
2. **Complete online construction out-walks the decoder it replaces:** `frontier/deltas/2026-12-02-synthesise-paid-gap-locus.md` (Relation 2) showed that `top_3gram`'s backward trie takes `14.95 M` dependent steps — **80.5% width-one singletons** — against the shipped Open consumer's `13.53 M` visits, identifying the exact open question: if we refuse to contract low-reuse / one-use fragments and fall back to an ordinary representation on skipped rows, **can the skipped rows be consumed cheaply enough that a certified hybrid beats ordinary traversal (and on dense corpora escapes the transcript wall), or do fallback visits, dispatch overhead, and base-table bytes erase the gain?**

---

## 2. Exact Mathematical Contract & Theorems

### Definition — Certified Hybrid Labelled Permutation Product

Let $(p, \lambda)$ be any finite labelled bijection on $D = \{0, 1, \dots, n-1\}$ where $p: D \to D$ is bijective and $\lambda: D \to \Sigma$. An orbit emission query $(x_0, L)$ ($x_0 \in D, L \ge 0$) asks for the ordered label sequence $\Lambda(x_0, L) := (\lambda(p^t(x_0)))_{t=0}^{L-1}$ and terminal coordinate $p^L(x_0)$.

A **Certified Hybrid Shortcut Map** $\mathcal{H} = (\mathcal{R}_{\text{base}}, S, \kappa, \tau_{\text{next}}, \omega)$ consists of:
1. An exact base representation $\mathcal{R}_{\text{base}}$ supporting single-step transitions $x \mapsto (p(x), \lambda(x))$ for every $x \in D \setminus S$ (and boundary truncation on at most one final step if $p^{\text{rem}}(x)$ is needed);
2. A selected shortcut domain $S \subseteq D$ (not required to be contiguous or to intersect every cycle of $p$);
3. For every $x \in S$: a step count $\kappa(x) \ge 2$, exact landing coordinate $\tau_{\text{next}}(x) = p^{\kappa(x)}(x) \in D$ (may land in $S$ or $D \setminus S$), and exact ordered label word $\omega(x) = \lambda(x)\lambda(p(x))\cdots\lambda(p^{\kappa(x)-1}(x))$ of length $\kappa(x)$.

**Exact Hybrid Stepper `hybrid_emit(x_0, L)`:**
- Initialise `x = x_0`, `rem = L`, `out = []`.
- While `rem > 0`:
  - If `x in S`: let `k = κ(x)`.
    - If `k <= rem`: append `ω(x)` to `out`, set `x = τ_next(x)`, `rem -= k`.
    - Else (`k > rem`, boundary truncation): append `ω(x)[0..rem]` to `out`, advance `x = p^rem(x)` via `rem` base steps (when terminal coordinate is requested), set `rem = 0`.
  - Else (`x not in S`): append `λ_base(x)` to `out`, set `x = p_base(x)`, `rem -= 1`.
- Return `(out, x)`.

### Theorem 1 — Universal Cycle, Marked-Row, Periodic & Multi-Lane Exactness and Visit Conservation

For every finite labelled bijection $(p, \lambda)$ on $[0, n)$, every $S \subseteq [0, n)$, every valid shortcut assignment $\kappa: S \to \mathbb{Z}_{\ge 2}$, every $(x_0, L)$ (including arbitrary cycle structures, periodic labels, $L < |C(x_0)|$, $L = |C(x_0)|$, $L > |C(x_0)|$, and shortcuts whose interior $\{p^1(x), \dots, p^{\kappa(x)-1}(x)\}$ contains $x_0$ or wraps multiple times around a short cycle):
1. `hybrid_emit(x_0, L)` terminates in at most $L$ loop iterations and returns $(\Lambda(x_0, L), p^L(x_0))$ identically.
2. For any $M$-lane cycle-arc partition $(s_0, L_0), \dots, (s_{M-1}, L_{M-1})$ with $s_{j+1} = p^{L_j}(s_j)$ and $\sum_j L_j = L$, independent execution of `hybrid_emit(s_j, L_j)` concatenated in lane order equals $\Lambda(s_0, L)$ with zero omitted or duplicated labels, without requiring any lane endpoint $s_j$ to lie in $S$.
3. **Visit conservation:** With $V_{\text{short}}$ shortcut hits emitting $n_{\text{short}}$ total bytes ($\phi := n_{\text{short}} / L$, $\bar{\ell} := n_{\text{short}} / V_{\text{short}}$) and $V_{\text{fb}} = L - n_{\text{short}}$ fallback steps,
   $$V_{\text{hyb}} = V_{\text{short}} + V_{\text{fb}} = L - (n_{\text{short}} - V_{\text{short}}) \le L.$$
4. **Consumer crossover inequality:** With mean base step cost $t_{\text{base}}$, fallback step cost $t_{\text{fb}} = t_{\text{base}} + \delta_{\text{disp}}$, and shortcut step cost $t_{\text{sh}}$,
   $$\frac{T_{\text{hyb}}}{T_{\text{base}}} = 1 - \phi\left(1 - \frac{t_{\text{sh}}}{\bar{\ell}\,t_{\text{base}}}\right) + (1 - \phi)\frac{\delta_{\text{disp}}}{t_{\text{base}}}.$$

### Theorem 2 — Exact Reuse-Gated Backward-Trie Pruning & Zero-Singleton Guarantee

Let $A = [a_{\text{lo}}, a_{\text{hi}})$ be any contiguous $F$-interval in a BWT (such as `top_3gram`) with first-return map $r_A: A \to A$ and return words $w_A(x)$ of multiplicity $c(w) := |\{x \in A : w_A(x) = w\}|$. For any reuse threshold $\tau \ge 2$, define
$$S_\tau(A) := \{x \in A : c(w_A(x)) \ge \tau \text{ and } |w_A(x)| \ge 2\}.$$
1. In the backward-$LF$ first-return trie rooted at $A$, every ancestor suffix node of any leaf $w$ with $c(w) \ge \tau$ has contiguous row-interval width $\ge c(w) \ge \tau$.
2. Therefore, pruning every backward-trie node whose row-interval width is $< \tau$ produces **exactly** $S_\tau(A)$ (zero missed shortcuts, zero false shortcuts), eliminates 100% of width-$<\tau$ dependent trie propagation steps, and guarantees $U_1(S_\tau) = 0$ identically (word-pool storage per covered byte $\le 1/\tau$).

### Theorem 3 — Zero-Branch Unified-Table Embedding into `u32` `FL`

For any block with $n < 2^{20}$ (`900,000 < 1,048,576`) and fixed-width word table `dict[0..D]` ($D \le 4096$) storing the 256 single-byte literals in slots `0..256` ($\text{len} = 1$) and up to $D - 256$ multi-byte shortcuts in slots `256..D` ($\text{len} \in [2, W-1]$, slot width $W \in \{16, 32\}$ B):
- Packing `base[x] = ((word_id as u32) << 20) | (next_x as u32)` requires **exactly `4n` bytes** for `base` (zero selector bitmap, zero separate target array) plus `D * W` bytes for `dict` (`32 KiB` for `D=2048, W=16`; `64 KiB` for `D=4096, W=16` or `D=2048, W=32`).
- Every fallback step (`id < 256`) and shortcut step (`id >= 256`) executes the **exact same branchless fixed-$W$-byte copy** (`out[pos..pos+W].copy_from_slice(&slot.bytes); pos += slot.len`), eliminating dispatch branch mispredictions ($\delta_{\text{disp}}^{\text{branch}} = 0$) while preserving exact output via a bounded tail loop on the final $< W$ bytes.

---

## 3. Pinned Inputs, Split, and Measurement Controls

- **Pinned corpora (SHA-256 verified before any run; identical to #2109, #2135, #2164):**
  - `wikidata.bz2` (rebuilt from `origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): `233` primary Open blocks split strictly into `117` train (blocks `0..117`) and `116` held-out (blocks `117..233`, `104,398,845` B, `r/n = 0.0719`);
  - `docs_md-base.bz2` (`2fed5f18`, SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`, `13` blocks `>= 1024 B`, `11,469,536` B, `r/n = 0.3716`, `0/13` Open);
  - `src_rs-base.bz2` (`2fed5f18`, SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`, `10` blocks `>= 1024 B`, `8,174,142` B, `r/n = 0.2890`, `0/10` Open);
  - `repo_json-base.bz2` (`2fed5f18`, SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`, `11` blocks `>= 1024 B`, `9,459,265` B, `r/n = 0.2806`, `0/11` Open).
- **Build & cache cells (4 cells):** `{baseline x86-64, -C target-cpu=native} × {WARM, COLD_64M}` (64 MiB cache-flush sweep before each COLD timed corpus pass).
- **Placement & repeats:** Single core pinned to CPU 0 (`taskset -c 0`), `n = 11` interleaved alternating rounds after 1 warm-up round; report median ms, `[min..max]`, spread `max/min`, paired ratio vs control, and overlap count. Any cell with control or candidate spread `> 1.25` is flagged `VOID` (contended) and retained transparently without overwriting.
- **Exactness gate:** Every arm on every block (`150` blocks total: `116` held-out `wikidata` + `34` dense blocks) is checked byte-for-byte against `mibz2::bwt::walk` before any timing counts.
- **Full bytes charged:** Every representation reports exact `base_bytes + selector_bytes + shortcut_meta_bytes + word_pool_bytes = total_bytes` (`B/byte` and ratio vs `4n` and vs `ctrl_move_d2` / `ctrl_open_4lane`). Offline build time is recorded separately and never claimed as online cost.

---

## 4. Frozen Experiments & Decision Rules (Pre-Data)

### Stage 0 — Exhaustive Contract & Theorem Verification (Hard Gate)
Must pass with **0 failures** before any corpus benchmark counts:
1. **Theorem 1 exhaustive finite check:** all `5,913` finite bijections ($n = 1..=7$), across all cycles, 3 labelings (identity, binary periodic, pseudo-random), 4 shortcut subsets $S$ (empty, full, even-rows, straddling-start), lengths $L \in \{0, 1, |C|-1, |C|, |C|+1, 2|C|+3\}$, and 2/3-lane arc splits.
2. **Theorem 1 seeded stress check:** `1,000` seeded random multi-cycle bijections ($n \in [8, 128]$, periodic & non-periodic labels, 4-lane splits).
3. **Theorem 2 exact trie-pruning check:** exact equivalence of width-$\tau$-pruned backward-$LF$ trie vs complete-contraction filter for $\tau \in \{2, 4, 8, 16\}$ across `5,913` finite bijections and 20 stratified real BWT blocks (`wikidata`, `docs_md`, `src_rs`, `repo_json`), plus $U_1(S_\tau) = 0$.
4. **Invalid-contract rejections:** 8 explicit invalid-contract test cases rejected cleanly.

### Q1 — Selective `top_3gram` Partial Contraction on `wikidata` Open Blocks
- **Structural & Constructor-Step Census (untimed, `117` train + `116` held-out):** sweep $\tau \in \{1 \text{ (complete)}, 2, 4, 8, 16, 32\}$ on `top_3gram`. Record exact backward-trie dependent propagation steps $N_{\text{steps}}(\tau)$, coverage $\phi(\tau)$, hybrid visits $V_{\text{hyb}}(\tau) = V_{\text{short}} + V_{\text{fb}}$, $U_1/n$, and full bytes for `top3_sel_move(τ)` (`O(r)` `move_d2_fl` fallback) and `top3_sel_fl(τ)` (`4n` `FL` fallback).
- **Prebuilt Consumer Benchmark (`116` held-out blocks, 4 cells):**
  - Controls: `ctrl_fl_1lane`, `ctrl_fl_4lane`, `ctrl_move_d2_1lane`, `ctrl_open_4lane`, `complete_top3_flat_c32` ($\tau = 1$).
  - Challengers: `top3_sel_move(τ)` and `top3_sel_fl(τ)` for $\tau \in \{2, 4, 8, 16\}$.
- **Frozen Q1 PASS / OBSTRUCTION rule:**
  - **PASS (Selective `top_3gram` Hybrid Witness):** There exists $\tau \in \{2, 4, 8, 16\}$ on `116` held-out `wikidata` blocks such that:
    1. Backward-trie dependent steps drop $\ge 50\%$ vs $\tau = 1$ ($N_{\text{steps}}(\tau) / N_{\text{steps}}(1) \le 0.50$),
    2. $U_1/n = 0\%$,
    3. `top3_sel_move(τ)` beats `ctrl_open_4lane` disjointly (`max(cand) < min(ctrl)`) in `4/4` valid cells AND stays $\le 1.35\times$ `complete_top3_flat_c32` in `4/4` valid cells, AND
    4. `top3_sel_move(τ)` total representation bytes $\le 1.50\times$ `ctrl_move_d2_1lane`.
  - **SCOPED OBSTRUCTION:** Otherwise (report exact measured step reduction, residual fallback visits, dispatch cost, and base-representation bytes so constructor golf knows whether selective `top_3gram` is viable or obstructed).

### Q2 — Branchless Unified-Table Tagged-`FL` Selective Hybrid across Dense Non-Open Corpora (`docs_md`, `src_rs`, `repo_json`) and `wikidata`
- **Selection threshold:** minimum shortcut reuse $\tau = 4$ (guarantees $U_1 = 0\%$ identically, zero singleton transcript bloat).
- **Selectors compared (offline prebuilt; zero fitting across corpora):**
  - `S-BWT` (pure BWT $F$-interval selection, zero orbit walk): enumerate contiguous $F$-intervals of length $k \in [2, W-1]$ ($W \in \{16, 32\}$) with width $c \ge 4$, greedily select top $D - 256$ words maximising marginal visit savings $c \cdot (k - 1)$ with interval dominance deduplication, and assign each row $x \in [0, n)$ its longest selected shortcut.
  - `S-Orbit` (orbit-aware non-overlapping greedy oracle): iteratively select up to $D - 256$ repeated words of length $k \in [2, W-1]$ ($c \ge 4$) maximising **actual uncovered orbit transitions saved**, directly quantifying the oracle-vs-BWT-selector gap (Lead #5).
- **Arms benchmarked (`4` cells × `4` corpora, `100%` exact):**
  - Controls: `ctrl_fl_1lane`, `ctrl_fl_4lane` (`4n` bytes);
  - Branchless unified-table hybrids (`S-BWT`):
    - `uni_16b_2k_1lane`, `uni_16b_2k_4lane` (`4n + 32 KiB`, $D \le 2048$, $W = 16$);
    - `uni_16b_4k_1lane`, `uni_16b_4k_4lane` (`4n + 64 KiB`, $D \le 4096$, $W = 16$);
    - `uni_32b_2k_1lane`, `uni_32b_2k_4lane` (`4n + 64 KiB`, $D \le 2048$, $W = 32$);
  - Dispatch-mechanism control: `branch_tag_2k_4lane` (branched `if e >= 0x8000_0000` with identical `S-BWT` shortcuts and `32 KiB` dict);
  - Oracle selector arms (`S-Orbit`): `uni_16b_2k_orbit_4lane`, `uni_32b_2k_orbit_4lane`.
- **Frozen Q2 PASS / OBSTRUCTION rule:**
  - **PASS (Dense Non-Open Selective Hybrid Witness):** On the 3 dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`), at least one unified-table 4-lane hybrid (`uni_16b_2k_4lane`, `uni_16b_4k_4lane`, `uni_32b_2k_4lane`, or its `S-Orbit` counterpart) satisfies ALL of:
    1. `100%` byte-exact parity on all `34` dense blocks and all `116` held-out `wikidata` blocks;
    2. $U_1 = 0\%$ and total representation bytes $\le 1.03\times$ `4n` ($\le +3\%$ over ordinary `FL`);
    3. Median consumer time $\le 0.80\times$ `ctrl_fl_4lane` ($\ge 1.25\times$ speedup, zero repeat overlap) in `4/4` valid cells on at least `2/3` dense corpora, AND strictly $< 1.00\times$ `ctrl_fl_4lane` (zero repeat overlap) in `4/4` valid cells on `3/3` dense corpora.
  - **SCOPED OBSTRUCTION:** Otherwise (report exact coverage $\phi$, visits saved, branchless-vs-branched delta, and `S-BWT` vs `S-Orbit` gap).

---

## 5. Effort & Resource Boundary

- Finite budget: one bounded discovery session ($\le 2.5$ active hours, existing 2-vCPU local VM only, zero workstation queue/spend/launch changes).
- All raw TSVs, logs, `binaries.sha256`, and `MANIFEST.sha256` will be archived under `research/permutation-product-probes/selective-partial-contraction/data/`, summarised in `frontier/atlas/products/2026-12-02-selective-partial-contraction.md` and one delta.
