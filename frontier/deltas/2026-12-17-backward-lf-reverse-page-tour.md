claim: decoder-composition--backward-lf-reverse-page-tour
by: antigravity
outcome: done
evidence: research/composition-probes/backward-lf-reverse-page-tour/README.md, research/composition-probes/backward-lf-reverse-page-tour/results/bench_default.txt, research/composition-probes/backward-lf-reverse-page-tour/results/bench_jcc.txt, research/composition-probes/backward-lf-reverse-page-tour/results/audit.txt
verdict: killed on Wikidata (scoped dense-Open win only); no i9 run

# Backward-LF construction + reverse-indexed deferred tour pages: KILLED on Wikidata (v0.5.33)

- **Claim:** `decoder-composition--backward-lf-reverse-page-tour` (programme `decoder-composition`, mechanism `backward-lf-seq-ramp-reverse-page-tour`, draws on `frontier/deltas/2026-12-02-open-lf-seq-wire.md`)
- **Pinned baseline:** `origin/master` `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33); frozen contract `b8a26e2bb`; zero edits to root `src/`, root `Cargo.toml`, or workstation queue files.
- **Frozen kill rule:** CLEAR requires Rule 1 100% PASS, `>= 25%` cut on `Pass1 + Wire` (or `MTF + Pass1 + Wire`) on Wikidata without regressing `Chase`, disjointly faster paid worker time (`95% CI_hi < 0.96`) on BOTH `default` and `JCC-32B` builds on Wikidata, non-regressing on non-Wikidata corpora, and `<= 1.00x` scratch. Otherwise KILL (no i9 run).
- **Rule 1 (Exactness & Safety): 100% PASS.** `35,860` exhaustive binary (`n = 1..=8`) + `9,846` exhaustive ternary (`n = 1..=5`) + `301` edge/seeded/non-injective checks byte-exact vs `mibz2::bwt::Plain`; `578 / 578` real blocks (`292` Open, `286` Segmented) across `wikidata.bz2`, `open_dense_rn.bz2`, `open_mid_rn.bz2`, `open_low_rn.bz2`, `open_low_rn_runts.bz2`, `rust_src.bz2`, and `docs_md.bz2` 100% byte- and CRC-32-exact across `A1`/`A2`/`A3`/`A3_opt`; `4 / 4` malformed-input `ErrorKind` parity (`BadOrigPtr`, `BlockCrc`, `BlockTooLong`, `RunTooLong`).
- **Rule 2 (VM `default` & `JCC-32B`, pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`, `n = 15`):**
  - **`wikidata.bz2` (233 Open / 198 Seg, 209.7 MB):**
    - `REUSE_OUT` (`default` `Ctrl = 446.16 ms` / `JCC-32B` `Ctrl = 409.28 ms`): `A1_lf_safe` `1.2255` / `1.1945`; `A2_lf_avx2` (8-wide ramps) `1.1394` / `1.1317`; `A3_fused_mtf` `1.0753` / `1.0783`; `A3_fused_opt` (inlined band advance + branchless 2x32B stores, `n=11`) **`1.0484 [1.0273, 1.0629]` (0/11)** / **`1.0293 [0.9985, 1.0647]` (3/11)**.
    - `FRESH_OUT` (`default` `Ctrl = 448.26 ms` / `JCC-32B` `Ctrl = 419.88 ms`): `A1` `1.2182` / `1.1856`; `A2` `1.1380` / `1.1255`; `A3` `1.0873` / `1.0681`.
  - **Non-Wikidata corpora (`REUSE_OUT`, `default` / `JCC-32B`):**
    - `open_dense_rn.bz2` (12 Open, `0.63%` band crossings): `A3_fused_mtf` wins **`0.9170 [0.911, 0.930]` (15/15)** / **`0.9349 [0.926, 0.949]` (15/15)** (`FRESH_OUT`: `0.9296` / `0.9343`; `A3_opt`: `0.9159` / `0.9433`).
    - `open_mid_rn.bz2` (16 Open): `A1` `1.30–1.37x`, `A2` `1.21–1.30x`, `A3` `1.08–1.10x`.
    - `open_low_rn.bz2` (15 Open): `A1` `1.25–1.31x`, `A2` `1.19–1.22x`, `A3` `1.12–1.15x`.
    - `rust_src.bz2` (0 Open / 34 Seg) & `docs_md.bz2` (0 Open / 36 Seg): `A1`/`A2` neutral (`0.99–1.05x`); `A3` `1.24–1.45x` only from out-of-tree private `Runs` double-MTF on declined blocks.
- **Mechanism diagnosis (`A4` chase audit + census):**
  1. **Reverse-indexed paged chase works and is 8% faster than forward chase:** `chase_pages_rev` vs `chase_pages_fwd` on the exact same 233 Wikidata Open blocks measured **`0.9182x` (`default`, 43.90 vs 47.81 ms)** and **`0.9188x` (`JCC-32B`, 46.18 vs 50.26 ms)** because page prepending removes `seg_tail` and the `tpage == NONE_PAGE` branch. v0.5.33's reverse code tape fully removed `open-lf-seq-wire`'s backward byte-spelling bottleneck.
  2. **Why backward-LF still loses on Wikidata:** Shipped v0.5.33 `construct_first_slot8` (`OutQ16` AVX2) scatters in L-order with `< 0.5%` chunk spills and then `wire_fwd_edges` iterates **by band** with zero band-crossing branches. By contrast, `wire_lf` scans all `14.39M` thin runs in L-order and hits **`782,155` unpredictable band crossings (`5.44%` of thin runs, vs `0.63%` on `open_dense_rn`)** plus `755K` thick runs (`5.0%`), spending `79–87 ms` in `wire_lf` even with branchless 2x32B AVX2 ramps.
  3. **Deferred `Program` (`decode_parallel`) structural conflict:** v0.5.33 `Program::capture` calls `interval_rle::edited_length` before `chase_pages` using forward `FL` `edges[r]` (`cmp2_single_hop`/`cmp3_single_hop`); backward `edges_lf[j]` cannot serve `edited_length` without rebuilding a forward lookup.
- **Composability with Sessions 3 & 4:**
  - **Session 3 (placeholder-free / copy-free induction):** Orthogonal at `endpoint::induced` (same forward-order contract), but net negative to combine on Wikidata (`+3–5%` wiring/fusion cost + breaks `edited_length`). Keep Session 3 on forward `FL`.
  - **Session 4 (merge unsplit runs before construction):** **Harder to combine** — Session 4's fanout-1 pre-filter needs `counts`/`F`-bucket boundaries before thin/thick classification (breaking `A3`'s single-pass MTF+Pass1 fusion), while Session 4's `38.7%` reduction in `m` shrinks forward `OutQ16` proportionally and keeps `edited_length` intact.
- **What could still be wrong:** 1T VM measurements do not test 10C/20T i9 L3 write-miss pressure, and hoisting `NO_MARK` per 64-symbol word in `A3_fused_mtf` could trim ~10–15 ms (bringing Wikidata near `~1.00x`, still far short of the frozen `CI_hi < 0.96` gate and still blocked by `edited_length`).
- **i9 run:** None registered (killed on VM under frozen Rule 2).

Utility: 3 | Decisively settles Moonshot Rank 5 (Neon 3 + Carbon 2) on v0.5.33: proves reverse-indexed tour pages eliminate the backward-spelling penalty (`0.918x` chase) but L-order band-crossing branch mispredicts (`5.44%` on Wikidata vs `0.63%` dense) and `interval_rle::edited_length`'s forward-`FL` dependency keep forward `OutQ16` + band-ordered `wire_fwd_edges` strictly ahead on Wikidata and better aligned with Sessions 3 and 4.
