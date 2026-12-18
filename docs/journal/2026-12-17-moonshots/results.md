# Moonshots swarm results: empirical re-ranking (17–18 December 2026)

Six independent peer sessions (run `20261217T224914Z-3db384`) tested the top six entries of the [17 December moonshot ranking](README.md) plus the multi-block vector Huffman disagreement on the VM, each in its own clone with a frozen kill rule committed before timing, byte-exactness + CRC + malformed-input verification, zero `src/` edits, default and 32-byte branch-aligned (`JCC-32B`) builds, and both Wikidata and non-Wikidata corpora.

**Headline outcome:** **1 of 7 investigations cleared** its frozen VM kill rule (**Reuse output memory**, originally rank 3, for 4 KiB `OutputBuf` and 4 KiB `MADV_FREE` `SlabPool`, while unconditional `MADV_HUGEPAGE` was killed on Call 0). The other **6 of 7** — including rank 1 (write output once), all three construction moonshots (ranks 2, 4, 5), the multi-block vector Huffman disagreement, and rank 6 (copy list from BWT) — **triggered their frozen STOP/KILL rules** on the VM. Only **Reuse output memory** deserves an i9 workstation run (queued behind existing i9 work after owner API sign-off).

---

## Re-ranked results table

| New Rank | Prior Rank | Idea (Session) | Verdict | Key VM Result (`default` / `JCC-32B`) | i9 Run Deserved? | Artifacts (Branch / PR / Delta) |
|---:|---:|---|---|---|---|---|
| **1** | 3 | **Reuse output memory** (Session 2) | **CLEARED** (4 KiB `OutputBuf` & 4 KiB `MADV_FREE` `SlabPool`); **KILLED on Call 0** for unconditional `MADV_HUGEPAGE` | Wikidata repeat: `O_slice_4k` **`0.771×` / `0.724× B0`** (Call 0 `0.625×` / `0.589× B1`); `P_slab_4k_madv_free` **`0.788×` / `0.775× B0`** (`100% LazyFree`, 0 output re-faults). `text_x4` repeat: `P_slab_4k_madv_free` **`0.820×` / `0.928× B0`**. Unconditional THP failed K3 Call 0 (`1.121× B1` `default`, `+78–91%` vs `B0`). | **Yes** (`bench-reuse-output-slab-pool-i9`, after owner API sign-off on PR #3653) | `origin/research/reuse-output-slab-pool` @ `7fb2a9f7`, [PR #3653](https://github.com/lmmx/mibz2/pull/3653), `frontier/deltas/2026-12-17-reuse-output-slab-pool.md` |
| **2** | 5 | **Build the structure backwards** (Session 5) | **KILLED** on Wikidata (scoped win on `open_dense_rn` only) | Wikidata `A3_fused_opt`: `1.048×` / `1.029×` `Ctrl` (failed `< 0.96×`). Proved `-8%` chase win (`chase_pages_rev` `0.918×` / `0.919×`) and `-6.5%` to `-8.4%` win on `open_dense_rn` (`0.916×` / `0.935×`), but `5.44%` unpredictable band crossings on Wikidata + breaks `interval_rle::edited_length`. | **No** | `origin/research/backward-lf-reverse-page-tour` @ `56ddd30d`, `frontier/deltas/2026-12-17-backward-lf-reverse-page-tour.md` |
| **3** | 2 | **Construction without placeholders or word copying** (Session 3) | **KILLED** (decisive STOP) | Carbon 5a (`c5a_cons`) beat Carbon 5b and Neon 5 on every cell, yet all lost to shipped `OSF` (`FlatSliceElim`): Wikidata `seq` ind `1.417×` / `1.386×` (`c5a`), `1.569×` / `1.603×` (`c5b`), `2.542×` / `2.656×` (`n5`); `whole4` ind `1.320×` / `1.615×` (`c5a`). `struct_csv` ind `1.362×` / `1.421×` (`c5a`). | **No** | `origin/research/open-cons-coord-elim` @ `b9f58732`, `frontier/deltas/2026-12-18-open-cons-coord-elim.md` |
| **4** | 1 | **Write output once** (Session 1) | **KILLED** (decisive STOP) | Wikidata ×4 `W=4` quiet API: `Q` `709` / `887 ms` vs `N` `1.093×` / `1.130×`, `H` `1.181×` / `1.441×`, `HN` `3.572×` / `3.285×`, `HNA` `1.142×` / `1.173×` (`+116 MiB` HWM; speedup lived in `drop_ms` `66–69 → 2.6 ms`). Idle prep (`W=2+2`): `HNA 1.022×`. Fragmented RAM: `HNA 4.153×` (worst `6.8 s`). Non-Wikidata `JCC-32B`: `records_x16` `1.169×`, `random_x16` `1.514×`. | **No** (i9 ordinary-write THP tracked separately in #3478) | `origin/research/write-output-once` @ `5f366a27`, [PR #3655](https://github.com/lmmx/mibz2/pull/3655), `frontier/deltas/2026-12-17-write-output-once.md` |
| **5** | 4 | **Merge unsplit runs before construction** (Session 4) | **KILLED** (decisive STOP) | Wikidata best arm `M1d`: `1.112×` / `1.094× M0` (`4.03×` / `4.13×` shipped `OpenCells`); Carbon 3 `M2c`: `1.917×` / `1.805× M0` (`6.95×` / `6.81×` shipped). `M2c` cuts `m` `-55%` to `51,259` (`85% <= 64K`, `edges 200 KiB` fits L2), but explodes unique words `7.65×` (`hot_walk 399 KiB > 256 KiB L2`). `0%` of `rust_src`/`docs_md` blocks fit `<= 64K` (`6.35×–24.21×` slower than `Segmented`). | **No** | `origin/research/fanout1-unsplit-run-merge` @ `8b738c0a`, [PR #3654](https://github.com/lmmx/mibz2/pull/3654), `frontier/deltas/2026-12-17-fanout1-unsplit-run-merge.md` |
| **6** | Disagreement 1 (Rank 11) | **Multi-block vector Huffman** (Session 6a) | **DECISIVE STOP** | **Neon 8-lane beats Carbon 16-block** by `1.25–1.82×` (`10.19` vs `18.53 ns/sym` Wikidata `JCC-32B`), **but Carbon's rejection verdict wins**: shipped `Scanner` beats all exact multi-block register arms by **`2.28×–7.70×`** across `wikidata`, `docs_md`, and `rust_src` on both builds. | **No** | `origin/research/huffman-register-disagreement` @ `a0ea510f`, `frontier/deltas/2026-12-17-huffman-register-disagreement.md` |
| **7** | 6 | **Copy list from BWT for `< ~33 ns/copy`** (Session 6b) | **DECISIVE STOP** (ruled out) | Irreducible BWT coordinate-discovery floor (`lf + walk_8lane`) ALONE costs **`276.2 ns/oracle_copy`** on Wikidata `JCC-32B` (**`8.4×`** over `33 ns/copy`; `633.6 ns`, `19.2×` over on `default`), and `324–400 ns/copy` (`9.8–12.1×` over) on `rust_src`/`docs_md`. Constructive `RunCopy` is `7.61×–11.58×` slower than shipped. | **No** | `origin/research/copy-list-from-bwt` @ `6255e323`, `frontier/deltas/2026-12-17-copy-list-from-bwt.md` |

---

## Per-session summaries

### 1. Reuse output memory (Session 2 — Rank 3 → New Rank 1: CLEARED)
- **Claim:** `decoder-composition--reuse-output-slab-pool` (frozen kill rule at `8bbfc0dc2`).
- **What was tested:** Caller-owned reusable 4 KiB and THP buffers (`O_slice_4k`, `O_slice_thp`) and Linux `MADV_FREE` reclaimable slab pools (`P_slab_4k_madv_free`, `P_slab_thp_madv_free`, `P_slab_thp_warm`) against `decode_parallel` (`B0`) and fresh `decode_whole` (`B1`) on `wikidata.bz2` (209.7 MB) and `text_x4.bz2` (127.0 MB), `t = 4`, 5 alternating fresh-process rounds (722/722 bit-exact).
- **Why it cleared:** Warm 4 KiB reuse eliminates ~54k minor page faults and `29–34 ms` `munmap` per decode, cutting repeat decode by **23–28%** on Wikidata (`0.7705×` default, `0.7238×` JCC-32B) and **7–18%** on `text_x4` without Call-0 regression (`0.556–0.728× B1`). `MADV_FREE` marks 100% of the slab `LazyFree` in `/proc/self/smaps_rollup` with **0 output re-faults** across 10 consecutive repeats and `1.6–4.5 ms` drop time.
- **Why unconditional `MADV_HUGEPAGE` was killed:** Under Linux's default `thp/defrag=[madvise]`, synchronous kernel direct compaction on fragmented VM RAM pushed Call 0 to `1.121× B1` (`+78–91%` vs `B0`, up to `1,400 ms` sys time) for only `3–6%` extra repeat gain over warm 4 KiB pages.
- **Proposed public API (`needs_louis`, `API_PROPOSAL.md` in PR #3653):**
  - **Tier 1 (recommended first):** `ParallelDecoder` (persistent threads & worker scratch from PR #3634) + `OutputBuf` (4 KiB demand-zeroed default, zero `memset` on repeat) + `DecodeSliceError { BufferTooSmall, Decode(Error) }` with `decode`, `decode_into(&mut Vec<u8>)`, `decode_into_buf(&mut OutputBuf)`, `decode_into_slice(&mut [u8])`.
  - **Tier 2 (optional):** `decode_pooled(&mut self, data: &[u8]) -> Result<DecodedBuf, Error>` backed by 4 KiB `MADV_FREE` `SlabPool`; `MADV_HUGEPAGE` opt-in only, never default.
  - **Error safety (adversarially tested):** never exposes unverified bytes after any error (truncates `Vec` to `initial_len`, resets/unmaps `OutputBuf`, zeroes slice on `BufferTooSmall`/`Decode`, immediately drops speculative slab).
- **What could still be wrong:** Shared-VM load added variance and RAM fragmentation; worker-scratch reuse was not combined yet (`src/` untouched); `> 24×` expansion streams fall back to `decode_parallel`; `slab.rs` (~160 lines FFI) needs full B5 audit before `src/` port.

### 2. Build the structure backwards (Session 5 — Rank 5 → New Rank 2: KILLED on Wikidata)
- **Claim:** `decoder-composition--backward-lf-reverse-page-tour` (frozen kill rule at `b8a26e2bb`, baseline `4436c674769e`).
- **What was tested:** `A1_lf_safe`, `A2_lf_avx2` (8-wide sequential ramps), `A3_fused_mtf`, and `A3_fused_opt` (inlined band advance + branchless 2×32B ramp stores) paired with reverse-page chase (`chase_pages_rev`), across `wikidata`, `open_dense_rn`, `open_mid_rn`, `open_low_rn`, `rust_src`, and `docs_md` (`REUSE_OUT` & `FRESH_OUT`, `default` & `JCC-32B`, 100% byte/CRC/malformed parity).
- **Key finding:** `chase_pages_rev` is genuinely **8% faster** than forward chase (`0.918×` / `0.919×` on Wikidata), solving `open-lf-seq-wire`'s backward spelling bottleneck, and `A3` wins **6.5–8.4%** on `open_dense_rn` (`0.916×` / `0.935×`). On Wikidata, however, L-order `wire_lf` hits `782,155` unpredictable band crossings (`5.44%` of thin runs vs `0.63%` on `open_dense_rn`), losing to shipped `OutQ16` + band-ordered `wire_fwd_edges` (`1.048×` / `1.029×`), and backward `edges_lf[j]` cannot serve `interval_rle::edited_length` in `decode_parallel`.

### 3. Construction without placeholders or word copying (Session 3 — Rank 2 → New Rank 3: KILLED)
- **Claim:** `decoder-composition--open-cons-coord-elim` (frozen kill rule at `e261948e`, baseline `4436c674769e`).
- **What was tested:** Carbon 5a (`c5a_cons`, `c5a_cons_dedup`), Carbon 5b (`c5b_implicit_gap`), and Neon 5 (`n5_coord_lazy`) against shipped `OSF` (`FlatSliceElim`) on `wikidata` (233 Open blocks), `struct_csv` (43 Open blocks), and `rust_src` (0 Open blocks), `seq` and `whole4`, `default` and `JCC-32B`, `#![forbid(unsafe_code)]`, `lto = "fat"`.
- **Key finding:** **Carbon 5a beat Carbon 5b and Neon 5** on every corpus and build, but **shipped `FlatSliceElim` beat all of them by `1.32–2.68×` on induction+sealing**. At `LIMIT = 16`, L2-resident `FlatSlice` (`~141 KiB/block`) hides its two 16-byte `movups` copies behind linked-list pointer-chase latency, saving only `10.05 ms` in `c5a_cons` (`19.46 ms` in `n5_coord_lazy`) during elimination while inflating `seal` by `+54.12 ms` (`c5a_cons`) to `+202.94 ms` (`n5_coord_lazy`, `11.2M` lazy trace steps = `1.06 ns/B`, `17×` over Neon 5's `0.06 ns/B` budget). Implicit-gap cuts nodes `-47.5%` without reducing Rauzy step count (`2,668,970`).

### 4. Write output once (Session 1 — Rank 1 → New Rank 4: KILLED)
- **Claim:** `decoder-composition--write-output-once` (frozen kill rule at `fbf270c01`, base `21a7b15bc085`).
- **What was tested:** `Q` (baseline direct whole-output), `H` (`MADV_HUGEPAGE`), `N` (zero-tile `_mm256_stream_si256` + in-register `PCLMULQDQ` CRC on 4 KiB), `HN` (sync THP + `MADV_POPULATE_WRITE` + `N`), and `HNA` (async prep thread + `N`), measuring inside-API wall/CPU separately from `drop_ms` (`munmap`), plus `W = 2 + 2` idle-thread prep, `--frag-mb 4096` checkerboard fragmentation, and `records_x16`/`random_x16`.
- **Key finding:** The earlier VM speedup lived in `drop_ms` (`66–69 ms → 2.5–2.6 ms`), not inside the API. Inside the API on quiet Wikidata ×4 `W = 4`, every candidate regressed (`H 1.18–1.44×`, `N 1.09–1.13×`, `HN 3.28–3.57×`, `HNA 1.14–1.17×`) and `HN`/`HNA` inflated peak RSS by `+116 MiB`. Even on 4 KiB pages, `NtCrcWriter`'s 64-byte line buffer added `+137–245 ms` userspace CPU on short codes. Under fragmented RAM, `Q` stayed immune (`712 ms`) while `HNA` spiked `4.15×` (worst `6.8 s`).

### 5. Merge unsplit runs before construction (Session 4 — Rank 4 → New Rank 5: KILLED)
- **Claim:** `decoder-composition--fanout1-unsplit-run-merge` (frozen kill rule at `dc3ff32b7`, baseline `4436c674769e`).
- **What was tested:** Neon #4 fanout-1 pullback (`M1a–M1d`), Carbon #3 exact 1:1 thin-run welding (`M2a`, `M2c`), combined (`M3a`), and `M4` variants on `wikidata` (233 Open blocks), `rust_src` (40 blocks), and `docs_md` (27 blocks), `#![forbid(unsafe_code)]`, `default` and `JCC-32B`, warm and fresh.
- **Rows retained, memory/block, and 16-bit cache fit:**
  - `M1a` (Neon #4): reduces `m` `-22.1%` (`114,024 → 88,826`, only `2.6% <= 64K`), but multiplies strips `3.43×`, steps `4.20×`, and dict `8.84×` (`530 KiB`), inflating `hot_walk` from `505.4 KiB` to `877.4 KiB` (`0% <= 256 KiB L2`).
  - `M2c` (Carbon #3): commutes with `endpoint.rs` (`ns`/`steps`/`arena` unchanged) and cuts `m` `-55.0%` to `51,259` (`85.0% <= 64K`), fitting `next16` (`125.7 KiB`) and `edges` (`200.2 KiB`) inside 256 KiB L2 — **but** explodes unique words `7.65×` (`1,059 → 8,103`, `dict = 198.8 KiB`, `inline16 = 129.6 KiB` spilling 32 KiB L1d `4×`), leaving `hot_walk = 399.1 KiB` (`0.0% <= 256 KiB L2`).
  - Non-Wikidata (`rust_src`, `docs_md`): `0.0%` of blocks fit `m <= 64K` in any arm.

### 6. Multi-block vector Huffman & Rank 6 copy list (Session 6 — New Ranks 6 & 7: DECISIVE STOP on both)
- **6a (`decoder-composition--huffman-register-disagreement`, frozen at `df0260d01`):** Rebuilt Neon's 8-lane register draft (`neon_8lane_reg`), Carbon's 16-block word version (`carbon_16lane_word`), an optimized 16-lane variant (`opt_16lane_reg`), and an impossible same-table `vpshufb` floor against shipped `Scanner` on `wikidata`, `docs_md`, and `rust_src` (100% symbol-exact). **Neon's 8-lane draft beats Carbon's 16-block draft (`1.25–1.82×`), but shipped `Scanner` beats all of them by `2.28×–7.70×`.** Cause: AVX2 `vpshufb` holds 1 table per 128-bit lane; 16-lane escape amplification hits `26.5–48.5%` of steps; 16 YMMs spill; canonical sweeps decode `1 sym/lane/step` vs `Scanner`'s `2.08 sym/lookup`.
- **6b (`explore--copy-list-from-bwt`, frozen at `6ae267fd4`):** Tested irreducible BWT coordinate-discovery floor (`floor_run_lf_build + floor_min_cycle_walk`) and constructive `RunCopy` (100% safe Rust, 100% byte/CRC exact on 126 blocks). Even the floor ALONE costs `276.2 ns/oracle_copy` on Wikidata `JCC-32B` (`8.4×` over `33 ns/copy`; `633.6 ns` on `default`) because Wikidata has `52.22` non-contractible rows per oracle copy (`204,265` rows vs `3,912` copies). Stronger contraction *is* `Open` interval elimination (`~120–170 ns/oracle_copy`), which already produces a spellable program directly.

---

## Construction composability matrix (Sessions 3, 4, 5)

All three construction sessions used the same `origin/master` (`4436c674769e`, v0.5.33) baseline. None of the three beat shipped `OSF` on Wikidata, and combining them makes matters harder rather than easier:

| Pair | Composability | Mechanism |
|---|---|---|
| **3 (No placeholders) × 4 (Pre-merge runs)** | **Harder / harmful** | `M1` multiplies strips `3.4×`, steps `4.2×`, and dict `8.8×` (`530 KiB`), erasing elimination gains. `M2c` explodes unique words `7.65×` (`199 KiB`), defeating Session 3's L1d-resident dedup dictionary. Shipped `FlatSlice` concatenates pre-welded multi-byte strips more cleanly than cons cells. |
| **3 (No placeholders) × 5 (Build backwards)** | **Orthogonal at `endpoint::induced`, net negative** | `Stock` and Carbon 5a compose neutrally with backward `LF` by swapping `put(x, y)` → `put(y, x)`, but inherit Session 5's `+3–5%` wiring regression on Wikidata and break `interval_rle::edited_length`. Carbon 5b is harder (finished bands must be re-sorted by the opposite side's coordinate). |
| **4 (Pre-merge runs) × 5 (Build backwards)** | **Harder** | `M1` requires `counts`/`F`-bucket boundaries before thin/thick classification (breaking `A3`'s single-pass MTF+Pass1 fusion). `M2` enters chains at `to(r_L)` and exits at `from(r_0)`, breaking monotonic `F`-bucket order for sequential vector-ramp wiring. |

---

## Next action

1. **Owner API decision (`needs_louis`, PR #3653):** Approve the proposed `ParallelDecoder` + 4 KiB `OutputBuf` (and optional 4 KiB `MADV_FREE` `SlabPool`, keeping `MADV_HUGEPAGE` opt-in only) public API shape.
2. **i9 workstation run:** Queue `bench-reuse-output-slab-pool-i9` behind existing i9 work once the API shape is confirmed.
3. **Do not spend i9 budget** on Sessions 1, 3, 4, 5, 6a, or 6b under their tested mechanisms.
