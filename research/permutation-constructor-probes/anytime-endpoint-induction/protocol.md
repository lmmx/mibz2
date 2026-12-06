# Frozen Pre-Data Protocol: Anytime & Selective Bucket/Width-Stratified Conjugated Labelled Endpoint Induction

- **Date:** 2026-12-02
- **Investigation:** `permutation-constructor-golf--anytime-endpoint-induction` (programme `permutation-constructor-golf`, mechanism `anytime-bucket-width-endpoint-induction`)
- **Owner leads:** `frontier/claims/permutation-constructor-golf.toml` (2 December 2026 selective & anytime construction direction), `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md` (`v4d_endpoint_direct7`), `docs/notebook/2026-12-02-explore-open-limit-landscape/README.md`, `frontier/atlas/products/2026-12-02-selective-partial-contraction.md`.
- **Target contract:** Exact BWT forward first-return map on a dynamically retained coordinate set $K_t \subseteq [0, n)$ containing `orig_ptr`, consumable by zero-fallback forward emission (`emit_fwd_4lane_online` 4-lane sampled-anchor and `emit_fwd` 1-lane; matched against `ctrl_open_fwd_4lane` production OpenCells and `v4d_endpoint_direct7` complete `top_3gram_flat_c32_1lane`).
- **Scope & constraints:** Standalone `#![forbid(unsafe_code)]` probe crate under `research/permutation-constructor-probes/anytime-endpoint-induction/`. Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. Unpriced constructor research receipt only (not i9-10900K target measurement or decoder adoption). All prior `v0`–`v3`, `BandBipartite`, `selective-partial-contraction`, `selective-open-fallback`, and `v4d` frozen STOPs remain untouched.

## 1. Research Questions & Four Compared Mechanisms

1. **Engine 1 — True Anytime Prefix-Suffix Endpoint Induction (`anytime_prefix_suffix`):**
   Orders all 256 $F$-buckets by ascending Pass-1 leverage $\text{lev}(c) = \text{count}[c] / (r_F[c] + r_L[c])$ with `orig_ptr` isolated at coordinate $0$ ($\le 257$ Side-1 cuts, $0$ Side-0 cuts). Maintains an exact consumable first-return bijection on $[0, m_t)$ at **every** elimination step $t \in [0, T]$ including $t = 0$ (`anytime_s0`) and arbitrary mid-bucket interruption.
   - **Frozen anytime budget ladder:** `anytime_s0` ($0$ steps, exact initial state), `anytime_s2k` ($2{,}000$), `anytime_s5k` ($5{,}000$), `anytime_s10k` ($10{,}000$), `anytime_s20k` ($20{,}000$), `anytime_s40k` ($40{,}000$), plus cheap Pass-1 bucket-aligned stops `anytime_lev8` ($\theta = 8$), `anytime_lev4` ($\theta = 4$), `anytime_lev2` ($\theta = 2$).
2. **Engine 2 — Zero-$K \to K$-Node Auxiliary Bucket Induction (`bkt_aux_skip_kk`):**
   For Pass-1 bucket selection $E_{\text{bkt}}(\theta) = \{c : \text{lev}(c) \ge \theta\}$, writes all $K \to K$ literal runs directly into `edges[0..m]` via an $O(1)$ 256-entry `delta[b]` offset table and runs endpoint elimination strictly on runs touching $E$.
   - **Frozen ladder:** `bkt_aux_lev16`, `bkt_aux_lev8`, `bkt_aux_lev4`, `bkt_aux_lev3`, `bkt_aux_lev2`, `bkt_aux_lev1_5`, `bkt_aux_lev1`.
3. **Engine 3 — Hybrid Thick-Strip + High-Leverage Bucket Auxiliary Induction (`hybrid_open_bkt`):**
   Generalizes `OpenCore` to per-byte threshold `lim_of[c] = if lev(c) >= θ { 0 } else { L }`, eliminating entire high-leverage $F$-buckets (zero internal Side-0 holes, zero `OutQ` pushes for byte $c$) alongside thick runs $w > L$ in kept buckets.
   - **Frozen ladder:** `hyb_L32_lev64`, `hyb_L32_lev32`, `hyb_L16_lev32`, `hyb_L16_lev12`, `hyb_L16_lev4`.
4. **Engine 4 — Synchronized $k$-Gram Anchor Ladder (`sync_top1g`, `sync_top2g`, vs complete `v4d_endpoint_direct7` `top_3gram`) & Width-Stratified `OpenCore` Ladder (`open_L128`..`open_L4` + cheap Pass-1 `open_pass1_stop`):**
   Tests whether keeping a synchronized $k$-gram context interval (`k=1` largest bucket, `k=2` largest 2-gram, `k=3` `v4d`) avoids the unsynchronized $U_1$ explosion of low-leverage bucket elimination, and evaluates a 2-regime cheap Pass-1-only cost selector `open_pass1_stop` ($\alpha = 290\text{ ns/strip}$, $\beta = 6\text{ ns/row}$ when $4m \le 256\text{ KiB}$ L2 else $12\text{ ns/row}$, calibrated strictly on train `wikidata[0..117]`) against fixed stops and the offline per-block ideal oracle.

## 2. Frozen Train / Held-Out Split & Pinned Corpora

- **Primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), 431 total blocks, 233 Open-admitted blocks:
  - **Train (development & parameter calibration only):** `wikidata[0..117]` (117 blocks, `105,298,817` B). Already inspected in Stage 0; parameters (`α = 290`, `β_L2 = 6`, `β_L3 = 12`, `L* = 24`, bucket leverage cutoffs) are frozen from train before touching held-out.
  - **Held-out (Stage 3 confirmation only):** `wikidata[117..233]` (116 blocks, `104,398,845` B) — **untouched until Stage 3 confirmation**.
- **Guard corpora (exact deterministic generators matching `top3gram-flat-c32` and `band-bipartite-f1a`):**
  - `guard_runs`: 8 × 200,000 B synthetic run-heavy blocks;
  - `guard_text`: 8 × 40,000 B synthetic JSON-like BWT blocks;
  - `guard_random`: 8 × 100,000 B uniform random BWT blocks.

## 3. Frozen Decision Rules (C2 — Never Relaxed After Data)

- **Rule 0 (Exactness & Contract Integrity — hard gate):**
  100% byte-for-byte parity against `mibz2::bwt::walk` across:
  - `3/3` invalid-input rejections (`n == 0`, `p >= n`, `n > MAX_BLOCK_N`);
  - `642/642` exhaustive binary BWT columns ($n = 1..=6$) and `1,641/1,641` exhaustive ternary columns ($n = 1..=5$) across ALL stop modes (`Steps(0)`, `Steps(1)`, `Steps(3)`, `ElimFrac(1/2)`, `Leverage(2/1)`, `AllButOrig`, `bkt_aux`, `hybrid_open_bkt`, `sync_kgram`) and BOTH 1-lane and 4-lane consumers;
  - `8/8` synthetic spiral (`n = 35,000 > CERTIFIED_WIDTH`), `rotation_one_anchor_1024`, periodic, multicycle, `n = 1`, and all-same stress cases;
  - `24/24` guard blocks and `431/431` canonical Wikidata blocks (`233` Open + `198` non-Open).
  Any single byte mismatch or `debug_assert` violation fails Rule 0 immediately.

- **Rule A (Paid `C+E` vs Complete `v4d_endpoint_direct7`):**
  An anytime/selective challenger passes Rule A in a `VALID` held-out cell iff its median thread-CPU `C+E` is `<= 0.85x` of `v4d_endpoint_direct7` with zero repeat overlap across `n = 7` interleaved rounds.

- **Rule B (Paid Break-Even vs Shipped Production `ctrl_open_fwd_4lane`, `L = 16`):**
  A challenger passes Rule B in a `VALID` held-out cell iff its median thread-CPU `C+E` is `<= 0.95x` of `ctrl_open_fwd_4lane` with zero repeat overlap and persistent bytes `<= 1.25x` of `ctrl_open_fwd_4lane`.

- **Rule C (Cheap Pass-1 Stopping Rule Regret & Guards):**
  1. On held-out `wikidata[117..233]` (`116` blocks), report the complete anytime stopping curve (`C`, `E`, `C+E` CPU & wall, eliminated visits, persistent MB, peak scratch KiB, `U_1%`) and compute exact per-block regret of fixed stops and cheap Pass-1 rules (`anytime_lev4`, `open_L24`, `open_pass1_stop`) against the offline per-block ideal stopping oracle (`min_arm CE_cpu(block, arm)` within each ladder). A practical cheap rule passes low-regret iff aggregate regret vs its ladder's offline per-block ideal is `<= 5.0%`.
  2. On guards (`guard_runs`, `guard_text`, `guard_random`), report exact `C+E` vs `ctrl_open_fwd_4lane` and `v4d_endpoint_direct7` (`n = 5` WARM repeats). Preserve any guard failure honestly (`<= +5%` vs `ctrl_open_fwd_4lane` is guard PASS).

## 4. Measurement Hygiene & Finite Effort Budget

- **Builds (3 pinned release binaries, SHA-256 archived):**
  1. `baseline`: default x86-64 release (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`);
  2. `jcc32`: Intel JCC-erratum 32B branch-aligned control (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`);
  3. `native`: `-C target-cpu=native`.
- **Timing & cache control:** Pinned single-thread (`taskset -c 0`), `n = 7` interleaved rotating repeats on held-out `wikidata[117..233]` in both `WARM` and `EVICT64` (`64 MiB` cache flush before each arm), recording BOTH thread CPU time (`/proc/thread-self/schedstat` field 0) and monotonic wall time side-by-side in raw append-only TSVs.
- **Validity gate:** A cell is `VALID` iff `ctrl_open_fwd_4lane` thread-CPU spread (`max / min`) is `<= 1.25`. At most **1** retry per `VOID` cell (both attempts retained append-only); a second `VOID` is reported as `UNRESOLVED (VOID x 2)`.
- **Finite effort budget:** One bounded session (<= 2 hours compute/wall, <= 3 builds × 2 cache modes + 1 regret sweep + 1 guard suite); no new root dependencies, no hardware queue submission, no repeated retries to manufacture a pass.
