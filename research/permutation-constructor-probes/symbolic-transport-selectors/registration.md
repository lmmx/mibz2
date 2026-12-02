# Pre-Data Registration: Child-Specific Transport Refinement, Symbolic Selector Induction & Discriminated Cost Models

- **Investigation:** `permutation-constructor-golf--symbolic-transport-selectors`
- **Session:** `2db812834653`
- **Mechanisms:** `child-refinement-prescore-weiner`, `bongard-island-selector-induction`
- **Base commit (`origin/master`):** `4506ffb56623d8329729e1c764a0b01cf3031473`
- **Draws on (exact pins):**
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (#2264)
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (#2257)
  - `frontier/atlas/products/2026-12-01-labelled-band-composition.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade`
  - Case & Danger (2026), *Understanding is Compression, Problem-Solving is Search, Intuition is Pattern-Matching* (`alexnot` & `alexnot-ode` computational mechanisms: Bongard 1–2 clause selector induction, island-model execution-guided symbolic search, transformation-simplicity representation selection, approximate Bayesian posterior / out-of-model mass, and condensation into executable operations).

## 1. Bounded Question & Exact Contract

1. **Exact mathematical corollary:** For any finite array $L \in \Sigma^n$ ($n \ge 1$, allowing multiple cycles, fixed points, periodic orbits, and arbitrary $k \ge 0$), verify and prove the child-specific refinement identity
   $$m(c \cdot u) = r_c(I(u)) + h_c(u)$$
   where $r_c(I(u))$ counts maximal $L$-runs of byte $c$ overlapping $I(u)$ and $h_c(u)$ counts interior breakpoints of $S(u)$ strictly inside $c$-runs, together with its non-materialising $O(m(u) + r(I(u)))$ pre-score algorithm and adversarial separation families isolating $r_c$ vs $h_c$ and non-monotone subtree $\kappa_{\text{trans}}$.
2. **Transferable symbolic induction & DSL search:** Using strictly training data (`wikidata_train20`, first half of `docs_md`/`src_rs`/`repo_json`, and labelled synthetic families), test whether Bongard-style symbolic selector induction and execution-guided island-model evolutionary search over a small exact DSL of existing permutation operations (`FL` run-ramp Weiner, `LF` backward-gather, selective pre-scored Weiner, dual-stage hybrid) induce:
   - compact, scale-invariant pre-materialisation gates $\Phi_{\text{expand}}$ and dictionary scoring rules $\Psi_{\text{select}}$ that escape `#2264`'s Open-vs-dense `GainOnly` / `GainPerSeg` dichotomy;
   - competing symbolic cost models for paid `C` and `E` with an approximate Bayesian posterior whose divergences generate discriminating synthetic & held-out tests.
3. **Condensation & paid execution:** Condense the winning induced rules and construction paths into safe `#![forbid(unsafe_code)]` Rust, charging 100% of run extraction, pre-scoring, selective materialisation, dictionary packing, predecessor-guarded sentinel stitching, consumer walk `E`, and persistent/peak scratch bytes, preserving exact `mibz2::bwt::walk` output across all finite, multicycle, periodic, real, and guard inputs.

## 2. Frozen Train / Held-Out Split & SHA-256 Pinned Corpora

- `wikidata.bz2` (`origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `233` Open blocks):
  - **Train (search/induction only):** `blocks[0..20]` (`wikidata_train20`, `20` blocks, `18.00 MB`).
  - **Held-out (never touched by search/fitting):** `blocks[117..233]` (`wikidata_heldout`, `116` blocks, `104.40 MB`, identical to `#2257`/`#2264`).
- `docs_md-base.bz2` (`2fed5f18`, SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`, `13` blocks):
  - **Train:** `blocks[0..6]` (`6` blocks); **Held-out:** `blocks[6..13]` (`7` blocks). Full `13`-block totals also logged separately for `#2264` comparability.
- `src_rs-base.bz2` (`2fed5f18`, SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`, `10` blocks):
  - **Train:** `blocks[0..5]` (`5` blocks); **Held-out:** `blocks[5..10]` (`5` blocks). Full `10`-block totals also logged separately.
- `repo_json-base.bz2` (`2fed5f18`, SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`, `11` blocks):
  - **Train:** `blocks[0..5]` (`5` blocks); **Held-out:** `blocks[5..11]` (`6` blocks). Full `11`-block totals also logged separately.
- **Guards (deterministic synthetic):** `guard_random` (`8` blocks x `100 KB`), `guard_runs` (`8` blocks x `200 KB`), `guard_periodic` (`8` blocks x `100 KB`) — identical generator/seeds to `#2264`.
- **Synthetic discriminating families (strictly separated from real-corpus results):** `E1a` ($h_c = 0, r_c = M$) vs `E1b` ($r_c = 1, h_c = M - 1$) matched on $(n, |I(cu)|, m(cu))$, `E2` (non-monotone child $\kappa_{\text{trans}}$ increase), `E3` (single-defect rotation).

## 3. Frozen Pre-Data Decision Rules (Strict C2)

- **Rule 0 (Exactness — mandatory hard gate):** `0` failures across:
  - all `510` binary $L$ ($n=1..8$) and all `363` ternary $L$ ($n=1..5$, wrap-around $k \le n+2$),
  - `300` seeded multicycle/periodic $L$ ($n \in [8, 128]$),
  - synthetic adversarial families `E1a`, `E1b`, `E2`, `E3`,
  - `150/150` real blocks and `24/24` guard blocks checked byte-for-byte against `mibz2::bwt::walk`.
- **Rule A (Selective Materialisation Win vs `#2264` `ctrl_v4_weiner_k6`):** On strictly held-out `wikidata_heldout` AND held-out dense corpora (`docs_md_heldout`, `src_rs_heldout`, `repo_json_heldout`), at least one condensed induced selector cuts materialized Weiner segments by `>= 50%` AND cuts paid Weiner constructor CPU `C` by `>= 2.0x` (`<= 0.50x ctrl_v4_weiner_k6`, zero repeat overlap) while retaining `>= 95%` of `ctrl_v4_weiner_k6`'s visit reduction (`1 - vis/n`).
- **Rule B (Paid End-to-End `C + E` & Regime-Invariance Comparison):** Evaluated on held-out `wikidata_heldout` and held-out dense corpora across `{baseline, native} x {WARM, COLD_64M}` (`n = 7` interleaved order-rotating rounds, pinned CPU 0, thread CPU time `/proc/thread-self/schedstat` + wall time, `VALID` iff control spread `<= 1.25`):
  - Beat `ctrl_v4_weiner_k6` on paid `C + E` with zero repeat overlap in `4/4` held-out corpora across valid cells;
  - Beat `ctrl_fl_online_4lane` (`<= 0.90x` `C + E`, zero overlap) on `wikidata_heldout`;
  - Report exact paid ratios against `ctrl_v6b_lf2_8lane`, `ctrl_lf_online_8lane`, and shipped `ctrl_mibz2_open` / `ctrl_mibz2_segmented` without cherry-picking.
- **Rule C (Cost-Model Discrimination & Held-Out Generalization):** Competing induced symbolic cost models must diverge by `>= 20%` on at least one synthetic or held-out regime; the top posterior condensed model must achieve `<= 15%` median absolute percentage error (MAPE) on held-out real blocks for both `C` and `E` and beat an `n`-only baseline.
- **Rule D (Causal Ablation & Guards):** `24/24` guards byte-exact; high-entropy `guard_random` bails cleanly without Weiner blowup (`C <= 1.5x ctrl_fl_online_4lane` or exact `bail == true`); and `s4_ablation_no_hc` isolates the causal contribution of $h_c(u)$ on both synthetic `E1a`/`E1b` and held-out real blocks.

## 4. Finite Compute & Scope Budget

- Total VM wall budget across Stages 0–2: `<= 25 minutes`.
- Zero edits to `src/`, root `Cargo.*`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`.
- No workstation queue run, no new permanent programme or administrative mechanism, no AI attribution in commits or PR metadata.
