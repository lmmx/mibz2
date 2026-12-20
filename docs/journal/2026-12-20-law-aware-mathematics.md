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

---

## Round 1 — Law-Filtered Mathematical Reformulations Across Clusters A, B, C

*Peer re-check before Round 1: `origin/master` = `e6773252`; PR #3814 journal SHA `af921b06` (unchanged); PR #3817 journal SHA `9c7dbdeb` (unchanged); `decoder-composition--ordered-lane-settlement` live (untouched).*

### Cluster A — Front-End (`huffman_scan` `142.42 ms` + `mtf_rle2` `122.78 ms` = `265.20 ms` CPU x4)

| ID | Mathematical Reformulation | L1 | L2 | L3 | L4 | L5 | L6 | L7 | Screen Verdict |
|---|---|---|---|---|---|---|---|---|---|
| **`A1`** | **2-Block L1d-Resident Interleaved Dual-Stream Huffman** (`B=9 u32` `24 KiB` vs `B=10 u16` `24 KiB` vs `B=9 u16` `12 KiB`) — *data-parallel product transducer* | PASS (breaks 95.65% serial 7-cyc bitbuf chain on P2/P3!) | PASS (uniform 2-stream lockstep, zero self-sync) | PASS | PASS (`B1` untouched) | **PASS** (`12-24 KiB < 32 KiB L1d`, escaping `atlas` `A1` `48 KiB` spill!) | PASS (no extra CPU; applies to ALL corpora) | PASS (distinct from row 166 heterogeneous `B<10`; tests `B=9 u32` & `B=10 u16` packing) | **ADVANCE to R2 (Lean + census + `k_a1_huff2`)** |
| **`A2`** | **2-Block YMM Lane-Parallel Algebraic-Mask MTF** — *`S_32` right-action piecewise-linear affine monoid on Ports 0/1 + shared Port-5 `vpshufb ymm`* | **PASS** (`4` Port-5 uOps for 2 blocks = **`2.0`/lit** vs `4.0`/lit! Halves 80.3% Retiring Port-5 bound!) | PASS (100% branch-free on `s in 2..32`, zero `B2_PAIR16` fallback!) | PASS | PASS (exact full `S_q` per block; respects `FrontRigidity`) | PASS (register-only YMM `F0, F1`, `224 B` tail x2) | PASS (cuts active CPU on ALL corpora!) | PASS (novel: not tested in `mtf-front V1-V5` or `atlas B1-B3`) | **ADVANCE to R2 (Lean + census + `k_a2_mtf2`)** |
| **`A3`** | **November Revisit: Self-Synchronizing / Speculative Multi-Cursor Huffman** — *re-priced under exact selector-run census* | Conditional (only long runs) | Marginal (sync convergence + meeting branch) | PASS | PASS | PASS | Marginal | Revisit only (rows 48 & 108 STOP) | **CENSUS RE-PRICE ONLY** (confirm `A1` dominates `A3` cleanly) |
| **`A4`** | **Bit-Parallel Monoid Scan for `lit`/`one` RLE2 Bitmap** — *fused 2-block lockstep or SWAR extraction* | Conditional (check uOps vs `front_avx2_u8` 25-insn loop) | PASS | PASS | PASS | PASS | PASS | PASS | **CHECK in R2** (sub-item of `A2` Pass 1) |

**Round 1 Drops — Cluster A (1 line each):**
- Parallel-prefix `S_16` / `S_256` MTF scan (`L03`): **DROP (fails L1)** — `O(log W)` composition steps cost more Port-5 uOps/symbol than `4` `vpshufb`, and `15.2%` far-moves reset the prefix.
- Branched `s <= 16` / `PAIR_SHUF16` / `TRIPLE_SHUF8` (`atlas B2/B3`): **DROP (fails L2)** — `21.6%` unpredictable fallback mispredicts blew up `k_mtf` to `1.40-1.46x` slower.
- `K=3` 64-bit Huffman root LUT (`2026-11-24` §82): **DROP (fails L1, L5)** — doubles tables `4 -> 8 KiB` (`48 KiB`/blk spills L1d) for only `12%` fewer lookups and `+30-50%` build cost.
- Single-block cross-stage `Huff -> MTF -> Split16` group fusion (`L02`): **DROP (fails L1, L6)** — `499K` 50-symbol table switches overwhelm `SymBuf` savings (`+1.29%` wall).
- 8-24 block AVX2 `vpgatherdd` Huffman (`dead-ends.tsv` row 109): **DROP (fails L1, L5)** — `13.0` vs `11.9 Ir/sym` due to variable per-lane output and `179-477 KiB` tables.

### Cluster B — 5-Pass Constructor (`pass1` `122.29` + `elim_construct` `34.86` + `elimination` `115.97` + `elim_seal` `38.22` + `wiring` `48.09` = `359.43 ms` CPU x4)

| ID | Mathematical Reformulation | L1 | L2 | L3 | L4 | L5 | L6 | L7 | Screen Verdict |
|---|---|---|---|---|---|---|---|---|---|
| **`B1`** | **2-Block Interleaved `Z_2`-Symmetric Branch-Free `eliminate_narrow`** — *`WordIETMirror` `(top <-> bot)` involution collapses `botWins`/`topWins` + dual-block ILP hides `cmov` + L2 latency* | PASS (breaks 1-block serial `cmov` chain + L2 latency; cuts 28% BadSpec!) | **PASS** (1 unified branchless path for `botWins + topWins` = `63%` of steps!) | PASS | PASS (exact `WordIET.step` per block) | PASS (`~100 KiB` x2 `< 256 KiB` L2) | PASS (check step-balance pairing overhead!) | PASS (escapes row 216 `BM1-BM6` 1-block chain!) | **ADVANCE to R2 (Lean + census + `k_b1_elim2`)** |
| **`B2`** | **Single-Block Bidirectional (Dual-End) `WordIET` Elimination** — *eliminate from both ends of `[m, m+n)` simultaneously* | Check | Check | Check | **CHECK `RankGaps.lean`!** (Is `[0, m)` contiguous on `top`?) | PASS | PASS | Check | **PROVE OBSTRUCTION or ADVANCE** (formal check in R2 Lean) |
| **`B3`** | **AVX2 16-Wide Parallel-Prefix `(N, +)` `m`-Rank & Thick-Mask Batch `pass1`** — *Hillis-Steele 4-step SIMD scan over `u16` run records; preserves exact B3b thin wiring order* | PASS (batches `w > 16`, `p` check, and `m += w` 16-at-a-time!) | PASS (keeps contiguous AVX2 `OutQ16` stores; check `w==1` fast path!) | PASS | **PASS** (preserves exact B3b per-byte thin-run order & `GapProfile` zero gaps!) | PASS | PASS | PASS (not tested in `pass1 V1-V16` rows 206-215) | **ADVANCE to R2 (Lean + census + `k_b3_pass1`)** |

**Round 1 Drops — Cluster B (1 line each):**
- 2-pass 16-bucket radix sort replacing `OutQ16`: **DROP (fails L1)** — adds a second full pass (`2x` writes over `53 MB`).
- Unexpanded thin-run `RunQ` consumed by `wiring` (`L05`/`L05-R`): **DROP (fails L2)** — `k_l05_r` falsified at `2.89-3.46x` slower than contiguous AVX2 `FlatQ16+Wire`.
- Zorich acceleration batching: **DROP (fails L1, L2)** — mean batch `1.62` (`#3696` lost `1.255x B`).
- `NestedRef`, `L08` alphabet elim, `L12` indep-set contraction, `L13` SLP `WordIET`, `B5` 2-step contraction: **DROP (fails L3)** — splice/concat/interning exceeds consumer saving (`1.5-4.3x`).
- `B4` dead-tape SLP / band-merge: **DROP (fails L3, L7)** — free ceiling `-3.40%`, paid `-0.27%`, and peer holds `b4-tape-last-use-audit`.
- `B3-fuse` (`mtf-fold` streaming `OutQ16` inside MTF): **DROP (fails L4, L7)** — peer `backward-observability` measured `P2_sink = 2.50 ns/thin_run` (`+2.05%` to `+5.18%` wall regression).

### Cluster C — Consumer + Settle (`chase_or_walk` `147.74` + `spelling` `151.97` + `settle_l1` `79.69` = `379.40 ms` CPU x4)

| ID | Mathematical Reformulation | L1 | L2 | L3 | L4 | L5 | L6 | L7 | Screen Verdict |
|---|---|---|---|---|---|---|---|---|---|
| **`C1`** | **AVX2 16-Wide (and XMM 8-Wide) Branch-Free Literal-Run Homomorphic Compaction in `spelling`** — *bit-parallel string homomorphism: `(v & 0xFF00) != 0` mask + `vpackuswb` + unconditional store + `tzcnt >> 1` jump directly to non-lit code* | **PASS** (zero `widths[]`/`slots[]` loads on all `21.67M` literals = `81.58%` of `m`!) | **PASS** (replaces 55.7%-failing 4-code branch with branch-free `tzcnt` run advance!) | PASS | PASS (`B6` exact byte homomorphism; pre-RLE1 preserved) | PASS (zero extra buffers/tables; uses existing `cnt * INLINE` slack!) | PASS (pure CPU & BadSpec cut on Open) | PASS (distinct from `PB2-PB4` stack buffer and `G1` `first_long`) | **ADVANCE to R2 (Lean + census + `k_c1_spell16`)** |
| **`C2`** | **Clustered-Anchor BWT-LCP Co-Travel 12-Lane Chase** — *exploit BWT LCP theorem: adjacent `[a..a+11]` stay in same 64B cache line across initial $\Psi_m$ hops; keep uniform 12-lane single-load chase* | PASS (identical 1-load chase loop; zero extra instructions per hop!) | PASS (uniform 12-lane loop) | PASS | PASS (arbitrary anchor set `A` containing `root` is exact under cycle stitch!) | **PASS** (single 4B load! Keeps L1d write streams to 12 lines = `768 B`, escaping row 153!) | Check (`O(N)` anchor setup/stitch cost!) | PASS (novel: not tested in `dead-ends.tsv`) | **ADVANCE to R2 (Lean + census + `k_c2_chase_lcp`)** |
| **`C3`** | **Micro-Fused 128-bit Load CLMUL in `settle_l1`** — *replace `2 x vextracti128` (Port 5) with 128b micro-fused loads; prove `F_2[x]` lower bound on `2 pclmulqdq`/16B + `vpshufb`* | PASS (`14 -> 12` Port-5 uOps/64 B = `-14%` Port-5 in clean tiles; note `loadu(q+1)` already shipped!) | PASS (preserves unbroken 8 KiB CLMUL stream!) | PASS | PASS (`B7` exact CRC-32/BZIP2) | PASS | PASS (small solo `~0.25-0.5 ms`, check composition!) | PASS (check exact `objdump` Port-5 count vs `atlas H4`) | **AUDIT + CHECK in R2 (`k_c3_settle`)** |

**Round 1 Drops — Cluster C (1 line each):**
- `2B`/`3B` packed `edges` (`Bridge A`, `Bridge I`, `M1-M3`): **DROP (fails L5)** — two disjoint loads push L1m `87% -> 131-167%` and destroy L2 savings.
- `LONG`-word `pclmul` CRC skipping (`L07` / `L07-R`): **DROP (fails L2)** — `k_l07_r` proved `< 128 B` fragmentation loses by `+27 to +70 ms` x4.
- Zero-tour-buffer direct chase+spell+settle (`L06`/`F2`): **DROP (fails L4, L7)** — peer `codex` holds `decoder-composition--ordered-lane-settlement`.
- Materialized `S_m` gauge conjugation (`B5` row-order relabeling): **DROP (fails L1, L4)** — `+52 ms` in `decoder-algebra` even with free chase.
- AVX2 `vpgatherdd` lane-state chase (`dead-ends.tsv` row 180): **DROP (fails L1)** — gather micro-ops cost `1.51-1.75x` chase at equal `Ir`.
- Separate `lit`/`non-lit` branches in chase (`B6-lit-bypass`): **DROP (fails L2)** — `+10%` branch mispredict regression (`dead-ends.tsv` row 35).

### Note on `B2` (Bidirectional `WordIET` Elimination)
Wait until `Lake` check completes to write the formal obstruction lemma in `LeanBwt/LawAwareMath.lean`: in `WordIET.ofColumn L`, the `m` retained thin rows are dispersed across `L`'s byte buckets on `side0` (`top`), so left-end elimination hits retained rows immediately and cannot eliminate thick strips without crossing/splitting retained rows. Formalized cleanly in Round 2.

---

*(Round 2 Lean formalization, 233-block census, pre-registered forecasts, and real-data kernels follow.)*

---

## Round 2 — Lean Proofs, Exact 233/431-Block Census, & Pre-Registered Forecasts

*Note: All forecasts below are committed and pushed BEFORE running any real-data micro-kernel. Exact commit SHA pin will be used to score every kernel in §2.4.*

### 2.1 Lean 4 Formalization (`research/lean-bwt/LeanBwt/LawAwareMath.lean`)

- **Gate:** `lake build`: **1,873 jobs, 0 errors, 0 warnings, 0 `sorry`** (`LeanBwt.LawAwareMath` exported from `LeanBwt.lean`).
- **Small-block verification:** `research/cost-map/lean_verify.py`: **22/22 PASS**. `verify_law_aware.py`: **5/5 small BWT blocks PASS** + **12/12 theorem axiom audits** exclusively standard axioms (`propext`, `Classical.choice`, `Quot.sound` — zero `sorryAx`).
- **Exportable laws for `decoder-algebra`:**

| ID | Proved Theorem(s) | Abstraction / Equivalence | Count / Cost Effect |
|---|---|---|---|
| `A1` | `dualStreamStep_eq`, `u16LutPair_exact`, `dualBlock_b9_u32_fits_l1d`, `dualBlock_b10_u16_fits_l1d`, `dualBlock_b10_u32_exceeds_l1d` | Product transducer commutes with independent decoding; `u16` pair `(s1<32, s2<16, len<16)` exact | 2-block `B=9 u32` & `B=10 u16` = `24 KiB ≤ 32 KiB L1d` (vs `48 KiB` spill for `B=10 u32`) |
| `A2` | `affineMtfApply_eq_mtfMove`, `dualMtfStep_eq`, `dualMtfPort5Uops_halved` | Piecewise-linear index map `(i=0 → k; 1≤i≤k → i-1; i>k → i)` equals exact MTF list rotation; 2-block YMM product law | `4` Port-5 `vpshufb ymm` uOps per 2 literals (`2.0`/lit vs `4.0`/lit) |
| `B1` | `swapSides_invol`, `wordIET_strictStep_symm` | `ℤ_2` `(side0 ↔ side1)` involution unifies `botWins` & `topWins` into one branch-free step | Preserves `WordIETMirror.WordIET.step` identically |
| `B2` | `b2_left_end_hits_retained_on_top` | **Formal obstruction witness** on `L=[1,0,0,0]`: retained thin row sits at index 0 of `top` while thick strip `0` sits at index 0 of `bot` | Drops unguarded left-end elimination under **L4** |
| `B3` | `prefixPass1_eq_serialPass1` | Exclusive prefix sum over `(ℕ, +)` thin weights equals serial Pass 1 exactly | Preserves B3b exact per-byte thin-run order |
| `C1` | `spellLitPrefix_eq_spellStream`, `spellStream_lit_append`, `dictLookups_remaining_add_saved` | Homomorphism law for leading literals `< 256` | Deletes `widths[]`/`slots[]` lookups on all `lit1` rows (`81.58%` of `m`) |
| `C2` | `clusteredAnchors_readout_eq` | Any anchor subset partitioning the cycle stitches to the exact same readout | Zero extra instructions per hop; alters cache-line locality only |
| `C3` | `rle1Quartet_adj_eq` | 4 consecutive equal bytes iff 3 adjacent equalities | Justifies unaligned `loadu(p+1)` quartet test |

### 2.2 Exact Census Results (`results/census-233.json`, `results/census-huff.json`)

- **`corpora/wikidata.bz2`:** verified SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks: `233` Open + `198` non-Open; `m = 26,567,581`; `merged runs = 15,141,602`; `capped recs = 16,320,934`).
- **`A1` (Huffman 431 blocks, `24,979,299` syms):**
  | Config | 2-blk L1d | Lookups | `syms/lookup` | Pair `%` | Single `%` | Slow `%` | Build entries |
  |---|---:|---:|---:|---:|---:|---:|---:|
  | `B=10 u32` (shipped) | `48 KiB` (spill) | `15,312,273` | `1.6313` | `63.13%` | `34.48%` | `2.39%` | `2,815,558` |
  | **`B=9 u32`** | **`24 KiB` (fits)** | `16,096,858` (`+5.12%`) | `1.5518` | `55.18%` | `41.96%` | `2.86%` | **`1,380,807` (`-51.0%`)** |
  | **`B=10 u16`** | **`24 KiB` (fits)** | `15,942,635` (`+4.12%`) | `1.5668` | `56.68%` | `41.11%` | `2.20%` | `2,742,045` (`-2.6%`) |
  | `B=9 u16` | `12 KiB` (fits) | `16,537,461` (`+8.00%`) | `1.5105` | `51.05%` | `46.23%` | `2.72%` | `1,355,652` (`-51.8%`) |
  *(Note: standalone census excludes 2-byte `SYM256` fast-path and `K=3` triples, so `syms/lookup` is lower than `src/huff.rs` `1.85`; relative `B=10→B=9` and `u32→u16` ratios are exact.)*
- **`A3` (November self-sync revisit, 233 Open blocks):** `499,534` 50-sym groups, `188,898` same-table runs (mean `132.19` syms/run): `>=200` syms = `33,368` runs (`55.69%` syms); `>=300` = `18,229` (`42.43%`); `>=500` = `7,637` (`27.15%`). Dominated by `A1` (`100%` coverage, zero self-sync overhead).
- **`A2` (MTF distances, `15,141,602` lits):** `s <= 32` = **`14,930,545` (`98.61%`!)**; `s >= 33` = `211,057` (`1.39%`). So **`97.2%`** of dual-block YMM steps keep BOTH lanes in register-resident `S_32`! Sequential dual-block pairing imbalance = **`1.0556x`**.
- **`B3` (Pass 1 16-record chunks, `1,019,947` chunks):** **`all_thin = 64.35%`**, `all_w1 = 11.93%`, `w1 = 66.51%`, `w2..16 = 21.83%`, `thick = 11.66%`.
- **`C1` (Spelling literal runs, `26,567,581` codes):** `lit1 = 21,672,913` (`81.58%`), **`chunks8_all_lit = 44.93%`**, **`chunks16_all_lit = 29.36%`**, `386,299` runs of length `>= 17`!
- **`C2` (Clustered-anchor 12-lane chase, i9 `32 KiB 8W L1d / 256 KiB 4W L2` sim):**
  | Mode | `L1` miss `%` | `L2` miss `%` | Unique lines / 12 lanes (first 4 hops) |
  |---|---:|---:|---:|
  | `uniform_96` (shipped) | `87.98%` | `29.40%` | — |
  | **`cluster_96`** (`8×12`, zero extra anchors!) | **`76.40%` (`-11.58 pp`!)** | **`28.05%` (`-1.35 pp`, `-359K` L2m!)** | **`6.06`** (vs `~12` uniform) |
  | `cluster_384` (`32×12`) | `72.99%` | `28.96%` | `5.75` |
  | `cluster_1536` (`128×12`) | `70.52%` | `29.75%` | `5.54` |
  | `cluster_3072` (`256×12`) | `68.41%` | `28.41%` | `5.37` |

### 2.3 Pre-Registered `plan.py` Forecasts (Committed BEFORE Running Micro-Kernels)

*Parent: PR #3812 retained-rank worker stack (`98.552 ms` D / `98.646 ms` J; **4% gate `≤ 94.610 ms` D**; **10% leap `≤ 88.697 ms` D**). `COMPOSITION_OVERLAP_ALPHA = 0.1641`, `κ = 0.1040`. Exact output: `results/round2-pre-reg-pricing.json`.*

| ID | Pre-Reg Stage Ratio | `ΔCPU×4` (ms) | Wall (ms, D) | `Δ%` vs `#3812` | GB/s | Non-Open Behaviour |
|---|---:|---:|---:|---:|---:|---|
| `A1_B9_u32_2blk` | `0.78×` | `-31.33` | `95.828` | `-2.76%` | `8.753` | Applies to ALL 431 blocks + 5 guardrails |
| `A1_B10_u16_2blk` | `0.80×` | `-28.48` | `96.076` | `-2.51%` | `8.731` | Applies to ALL 431 blocks + 5 guardrails |
| `A2_ymmmtf_2blk` | `0.76×` | `-29.47` | `95.990` | `-2.60%` | `8.738` | Applies to all non-Open with `pos256` empty |
| `A3_selfsync_revisit` | `0.985×` | `-2.14` | `98.366` | `-0.19%` | `8.527` | Dominated by `A1` |
| `B1_elim2_z2_symm` | `0.85×` | `-17.40` | `97.040` | `-1.53%` | `8.644` | Open only (`0` waste) |
| `B3_pass1_avx2_scan` | `0.88×` | `-14.67` | `97.276` | `-1.29%` | `8.623` | Open only (`0` waste) |
| `C1_spell16_litcomp` | `0.88×` | `-18.24` | `96.967` | `-1.61%` | `8.650` | Open only (`0` waste) |
| `C2_cluster96_chase` | `0.86×` | `-23.39` | `96.518` | `-2.06%` | `8.691` | Open only (`0` waste) |
| **`COMP_PRE_REG_ALL`** | orthogonal sum | **`-134.50`** | **`86.860`** | **`-11.86%` (LEAP!)** | **`9.657`** | *Must survive real-data kernels before believed!* |

*(Remember `big-leaps.md` §4.4: paper compositions above 10% mean NOTHING until real-data 233/233 CPU-0 pinned kernels confirm each primitive in both `default` and `jcc32`!)*

---

*(Real-data 233/233 kernel measurements & forecast scoring follow in §2.4.)*
