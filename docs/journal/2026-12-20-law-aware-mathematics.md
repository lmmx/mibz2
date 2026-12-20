# Law-Aware Mathematical Speed Search (20 December 2026)

*Owner direction, 20 December 2026: search mathematics again for speed, generating only ideas that already have the shape today's findings say can win. Target: full decode of Wikidata x4 (`838,800,784 B`) on Intel Core i9-10900K toward **83.88 ms (10.00 GB/s)**.*

*Hold: `explore--law-aware-mathematics-2026-12-20` (session `40e599f20c00`). Branch: `research/law-aware-mathematics-2026-12-20` off `origin/master` `e6773252`. Working directory: `research/explorations/law-aware-mathematics-2026-12-20/`. Lean module: `research/lean-bwt/LeanBwt/LawAwareMath.lean`.*

---

## 0. Setup, Baselines & Peer Non-Duplication

- **Base commit:** `origin/master` = `e6773252` (includes PR #3811 shared Open+non-Open cost model, PR #3813 `mathematical-sourcing`, PR #3815 `big-leaps`, and PR #3816 `decoder-algebra`).
- **Rust:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`.
- **Lean 4.37.1:** `elan 4.5.0` installed; `lake exe cache get && lake build` in `research/lean-bwt/` required before Round 2 proofs (zero `sorry`). Status updated below upon completion.
- **Host VM (diagnostic only; all i9 walls come from calibrated `plan.py`):** 4-vCPU Intel Xeon @ 2.00 GHz (Skylake-SP, single Port-5 shuffle unit matching Comet Lake i9-10900K; 32 KiB L1d / 1 MiB L2 per core equivalent).
- **Peer branches checked (non-duplication):**
  - PR #3812 (`perf/retained-ranks-worker-stack` @ `bcb9c9d0`): primary parent baseline (retained-rank worker stack).
  - PR #3814 (`research/atlas-hill-climb-stack` @ `af921b06` journal SHA): `I1b` AVX2 magic scan, `D1` `BM8`, `D9` `V6c`, `D5` fused seal+wire, `H2` settle V6; STOPs: `A1` (6-table 2-block `B=10 u32` `48 KiB`), `B1-B3`, `D2-D3`, `G2`, Family J.
  - PR #3817 (`research/backward-observability-2026-12-20` @ `9c7dbdeb` journal SHA): B1-B8 Myhill-Nerode quotients (`Pass1Induction`, `InductionWiring`, `WiringChase`, `ChaseSpelling`, `FrontRigidity`), `B3-fuse` STOP.
  - Live hold `decoder-composition--ordered-lane-settlement`: `ordered-chase-settlement-action`, `b4-tape-last-use-audit` (avoided).
  - Merged `docs/journal/2026-12-20-big-leaps.md` (`L01-L14` STOP), `docs/journal/2026-12-20-decoder-algebra.md` (16 reachable pipelines, 5 laws, 2 named missing laws), `docs/journal/2026-12-20-mathematical-sourcing.md` (22 frameworks dropped, `NestedRef`, `Bridge A/G/H/I` STOP).

### Parent Baselines & Gates (Wikidata x4 = `838,800,784 B`; 10 GB/s = `83.88 ms`)

| Parent | Features / Pin | Wall (ms) D / J | GB/s (D) | **4% Climb Gate (≤ ms)** | **10% Leap (≤ ms)** |
|---|---|---:|---:|---:|---:|
| **Retained-rank worker stack (primary)** | PR #3812 (`bcb9c9d0`, `par-fused,worker-kernel-stack,retained-ranks`) | **`98.552` / `98.646`** forecast | `8.511` | **`≤ 94.610` / `≤ 94.700`** | **`≤ 88.697` / `≤ 88.781`** |
| `10t_par_fused` (ref) | `plan.py` default / `#3762` measured | `110.040` / `109.081` | `7.62` / `7.69` | `≤ 105.638` | `≤ 99.036` |
| `worker-kernel-stack` (ref) | `#3772` measured | `101.130` / `102.130` | `8.29` | `≤ 97.085` | `≤ 91.017` |
| `A1 retained ranks` (ref) | `#3786` measured (with `split-flatq`) | `94.494` / `94.980` | `8.88` | `≤ 90.714` | `≤ 85.045` |

### Backwards Budget Clusters (`10t_par_fused` = `1,058.08 ms` active CPU x4, `F3` floor = `653.98 ms`)

- **Cluster A — Front-End:** `huffman_scan` `142.42 ms` (`95.65%` serial 7-cycle bit-buffer dependency bound, IPC `~1.4`) + `mtf_rle2` `122.78 ms` (`80.3%` Retiring Port-5 bound, IPC `2.81`) = **`265.20 ms`** (`25.1%` today, `53.7%` of `F1`).
- **Cluster B — 5-Pass Constructor:** `pass1` `122.29` + `elim_construct` `34.86` + `elimination` `115.97` + `elim_seal` `38.22` + `wiring` `48.09` = **`359.43 ms`** (`34.0%` today).
- **Cluster C — Consumer + Settle:** `chase_or_walk` `147.74` + `spelling` `151.97` + `settle_l1` `79.69` = **`379.40 ms`** (`35.9%` today).
- **Non-Open:** `198/431` Wikidata blocks = `8,895 B` (`0.00424%` output, `1.54 ms` x4 CPU); `0` waste on PR #3812 post-`cap` path. Guardrail corpora: `text`, `runs`, `pattern`, `records`, `random` (all 100% non-Open).

---

## Round 0 — The Shape (7-Law Filter Checklist)

Every mathematical candidate in Round 1 must pass this checklist **before** it is priced. A failure on any law drops the candidate in one line with the violated law and prior dead-end citation.

| Law | Requirement | Evidence Anchor |
|---|---|---|
| **L1 — Fewer Instructions / Bottleneck-Port uOps** | Must cut instructions or bottleneck-port uOps per symbol, run, or row. Latency hiding inside "empty stalls" cannot pay on issue/ROB/Port-5-bound stages (`mtf_rle2`, edge construction, `spelling`). *Explicit exception from evidence:* `huffman_scan` (`95.65%` serial 7-cycle bit-buffer dependency bound) and `elimination` (`28%` BadSpec + L2 pointer-chase latency bound), where breaking the serial chain via uniform multi-stream/symmetric ILP IS valid if it does not spill registers or L1d/L2. | `big-leaps.md` §5 law 2 (`L02/L03/L14` falsified even at 100% L3); `dead-ends.tsv` rows 109, 219-227 |
| **L2 — Uniform, Contiguous, Branch-Free Data-Parallel Work** | Must preserve uniform-width, contiguous, branch-free SIMD work. Never fragment an unbroken SIMD stream into `< 128 B` gaps, never add tag/escape branches to the `75-82%` common case (`w=1`, `lit1`, `s<=16`), and never replace contiguous SIMD stores with scattered 4B RFO stores. | `big-leaps.md` §5 law 1 (`k_l05_r`: `FlatQ16+Wire` `40.2 ms` vs `DirectBandScatter` `116-140 ms`; `k_l07_r`: unbroken 8 KiB CLMUL `34.6 ms` vs fragmented CRC `42.9-57.7 ms`); `atlas-hill-climb.md` (`B2_PAIR16`, `D2`, `D3` killed by tag/fallback branches); `dead-ends.tsv` rows 216-218 |
| **L3 — No Splicing or Contracting Constructor** | Never introduce a word-contraction, nested-reference, or splicing constructor that pays more in splices/concats/interning than consumers save. Conserved token dereferences kill non-expanding nesting. | `big-leaps.md` §5 law 3 (`L08/L12/L13` STOP); `mathematical-sourcing.md` (`nestedRef_chases_eq_m1`: `1.5-4.3x` over budget); `backward-observability.md` B5 (`<= 1.40 ns`/eliminated row break-even) |
| **L4 — Proved Boundary Quotients & Rigidity Laws Respected** | **B1/B2 (`FrontRigidity.lean`):** full active `S_q` MTF permutation is rigid across cuts; every byte of `L` is observable pre-EOB. **B3a/B3b (`Pass1Induction.lean`, `decoder-algebra.md` §5):** Induction observes `GapProfile` with zero-length gaps preserved (`dropped_zero_gaps_not_sound`), **and** Wiring still requires exact per-byte thin-run order without an extra traversal or `2.50 ns/thin_run` `OutQ16` scatter inside MTF (`B3-fuse` STOP). **B4 (`InductionWiring.lean`):** coherent bands (`-27.3%`) and dead tape (`68.7%`) only pay with zero extra pass/DAG tax (peer holds `b4-tape-last-use-audit`). **B5 (`WiringChase.lean`):** `S_m` gauge freedom (`orbitOutput_conj`) only pays with zero extra conjugation pass (`+52 ms` materialized). **B6/B7 (`ChaseSpelling.lean`):** pre-RLE1 is strictly finer than post-RLE1 (`rle1_collision_n5_unfinished`); lane-preserving chase+settle needs an ordered settlement monoid (peer holds `ordered-chase-settlement-action`). | `backward-observability.md` §1-4 (`9c7dbdeb`); `decoder-algebra.md` §4c-5 |
| **L5 — Single-Load & 32 KiB L1d-Budget Law** | Do not replace one aligned 4B `chase` load (`87.05%` L1m, `32.04%` L2m) with two disjoint loads (`131-167%` L1m destroys L2 savings on i9's `32 KiB L1d`). Active per-worker hot tables (`Huffman LUTs`, `inline16 + lens` at `27.5 KiB` mean + `8 KiB` settle tile) must stay within `32 KiB L1d`. | `mathematical-sourcing.md` §5.3 (`Bridge A/I`, `M1-M3`); `atlas-hill-climb.md` (`F4`, `G2`, `A1`) |
| **L6 — 10T Saturated Throughput Law (`α = 0.1641`, `κ ≈ 0.104`)** | On 10T `10t_par_fused`, wall tracks total active CPU x4. Never trade lower 1T latency for higher 10T CPU (`L01-R` block-half 2T Huff) or introduce speculative non-Open waste (`#3800` `SplitMtf` `+14.59%` on `runs.bz2`). | `big-leaps.md` §4.1 (`L01-R`); `decoder-algebra.md` §3 (`#3800` STOP); `plan.py` (`COMPOSITION_OVERLAP_ALPHA = 0.1641`) |
| **L7 — Real-Data Kernel Pricing, Non-Open Honesty, & Non-Duplication** | Every new operation gets its price from an exact 233/233 real-data kernel (`default` + `jcc32`, CPU-0 pinned) before its `plan.py` forecast is believed (no synthetic register-only mocks). Every forecast states non-Open behaviour (`198/431` Wikidata blocks + 5 guardrail corpora) and avoids duplicating peer holds (`atlas-stack`, `backward-observability`, `decoder-algebra`, `ordered-lane-settlement`). | `big-leaps.md` §4.4 (all 3 `C2_real` compositions killed by real-data kernels); `OPERATIONS.md` |

### Key Source Findings Before Round 1

1. **`dead-ends.tsv` row 48 & 108 (November self-sync Huffman):** Bit-level sync is cheap (p50 3, p99 43 codewords), **but** symbol index drift persists (`0/699` collapse after 16 kbit; `~30x` redundant decoding). Two-cursor speculative same-table scanning (`row 108`) kept only `0.958-0.989x` on Wikidata runs `>= 200` syms (`0.99-1.01x` text).
2. **`dead-ends.tsv` row 109 (SIMD multiblock Huffman):** 8-24 block AVX2 `vpgatherdd` lanes cost `13.0 Ir/sym` vs shipped `11.9 Ir/sym` because variable per-lane output costs `~6 Ir`/lane-lookup and tables fill `179-477 KiB`.
3. **`dead-ends.tsv` row 166 (`budgeted-multilane-entropy`):** Shrinking `B=10 -> B=9/8` under heterogeneous 14/12 KiB budgets cut L1d misses `-48.4%` (`-55.8%` text), **but** collapsing `K=2/3` packing inflated `Ir` `+7.8%..+14.7%`. Any `A1` dual-block Huffman test must price `K=2` packing loss honestly (`u16` packing vs `B=9 u32` vs `B=10 u32`).
4. **`dead-ends.tsv` row 216 (`BM1-BM6`):** Single-block `cmov` collapse on `aw.cmp(bw)` put the compare onto the critical next-node chase chain (`BM1` `1.17x` slower, `BM3` `1.05-1.10x`). Only interleaving **two independent blocks** escapes the single-block dependency chain — and must be measured against both `V6b` and `BM8` on real 233/233 data!
5. **`dead-ends.tsv` rows 206-215 (`hot-loop-chain-pass1` `V1-V16`):** Scalar `u16` record decoding tweaks hit `0.916-0.979x` on `jcc32` (`V14` `0.892 D / 0.974 J`). A genuine AVX2 16-wide parallel-prefix scan over `u16` records has NOT been tested.
6. **`src/crc.rs:280-354` (`clmul_update_clean_rle1_avx2`):** Already uses unaligned `loadu(q+1)` and `loadu(q+33)` for RLE1 quartet detection (no `vpalignr`!). Remaining Port-5 uOps per 64 B loop iteration: `4 × _mm_shuffle_epi8` (byte reversal) + `2 × _mm256_extracti128_si256` (`vextracti128`, Port 5!) + `8 × _mm_clmulepi64_si128` (`pclmulqdq`, Port 5 on Skylake/Comet Lake!) = `14` Port-5 uOps/64 B (matching `settle.md`).
7. **`RankGaps.lean` & `src/open.rs:281-311` (`Pass::piece`):** Retained coordinates are strictly additive along `image` (`scatter_rank`), confirming `top` and `bot` in `eliminate_narrow` are symmetric under `WordIETMirror` (`side0 <-> side1`). However, in `WordIET.ofColumn L`, the `m` retained thin rows are dispersed across `L`'s byte buckets on `top` (`side0`) rather than grouped contiguously on the left — checked formally in Round 1/2 (`B2`).

---

*(Round 1 follows in next checkpoint.)*
