# Frozen Forecast (Written Before Reading Any HELD Split)

**Investigation:** `decoder-composition--literal-visit-cost-dissection`
**Session:** `6b7280d41a29` | **Branch:** `research/literal-visit-cost-dissection`
**Frozen:** 2026-12-26 (prior to any read of `x1 ord >= 117` or `distinct ord % 50 == 25`)
**Pinned inputs:** `origin/master` `8e2cd5509706`, `b95d013c8803` (`research/uc-intermediate/`), `e1a43808` (`research/explorations/compressed-front-end/`)
**Train/dev basis:** `x1 TRAIN` (117 blocks, `n = 105,298,817`, `m = 13,042,101`, `lit = 10,692,603`) and `distinct DEV` (60 blocks, `n = 53,996,782`, `m = 12,148,478`, `lit = 9,323,620`).

## Frozen Predictions for HELD Splits

1. **Structural invariants (E0 exact capture counts):**
   - `x1 HELD` (116 blocks): literal visits `81.2% ± 1.5%` of `m`; clustering `P(lit) / (m/n) >= 5.0×`; ASCII digits `'0'..'9'` share of literal visits `54% ± 4%`; thin L-run all-literal purity `>= 99.5%`; `links` 64 B lines all-literal `>= 73%`; monotone injection bound `log2 C(q_c, k_c) <= 0.75 b/lit`; `K >= 16` greedy pure-literal repeats `same-L >= 93%`.
   - `distinct HELD` (59 blocks): literal visits `77.0% ± 2.0%` of `m`; clustering `>= 3.0×`; digits share `53% ± 4%`; thin L-run all-literal purity `>= 99.5%`; monotone injection bound `<= 0.85 b/lit`; `K >= 16` greedy pure-literal repeats `same-L >= 95%`.

2. **Candidate forecast — `rigid dr==1 same-F interval contraction` (`W_min = 3, max_len = 16 + restart`):**
   - **Verdict (FROZEN):** **STOP (sub-bar on x1, negative on distinct)**.
   - `x1 HELD` (scaled to 233 Open blocks = 26.57M visits):
     - Visits removed: `26.5% ± 2.5%` of `m` (`~6.4M–7.7M` visits).
     - Gross `chase + short spell` saved (`g1.71 = 1.71 ns/visit`, since `front`/`seal`/`wire` still run): `10.9–13.2 ms x1`.
     - Constructor cost (`scan 0.08..0.20 ns/m`, `probe 2.0 ns/interval-step`, `misp 3.65 ns/exit`, `dict 2.5 ns/word`, `head_rw 0.5 ns/row`, before L1d misses from `+30 KiB` `inline16` growth): `8.0–12.0 ms x1`.
     - Central net (`g1.71`): **`+0.0 to +4.5 ms x1`** (`[-3.5, +2.0] ms x1` with `1.3×` bookkeeping margin; `< 9.80 ms` bar even at `scan = 0.00`).
     - Even at optimistic `g2.17`: **`+3.0 to +7.8 ms x1`** (`< 9.80 ms` bar).
   - `distinct HELD` (scaled to 119 blocks = 24.02M visits):
     - Visits removed: `20.5% ± 2.5%` of `m`; `inline16` growth `+55..+75 KiB/blk`.
     - Central net (`g1.71`): **`-6.0 to -0.5 ms x1`** (regression).
   - **Exactness requirement:** independent re-implementation of `rigid dr==1` contraction must reproduce `T` byte-for-byte (including `p_rank` inside chains, `max_len=16` restarts, and `edited_length`/RLE1-free pre-RLE1 `T`) on multiple `x1` and `distinct` blocks.

3. **Wider structural conclusion (FROZEN):**
   - No candidate excluding the live W1 angles and STOP atlas beats the `9.80 ms x1` bar.
   - `K >= 16` pure-literal repeats (including 40 B SHA-1 hashes) sit below `9.80 ms` even with a zero-cost oracle (`6.3 ms x1` at `g1.71`, `8.0 ms` at `g2.17`).
   - `K >= 12` oracle is `7.5 ms` (`g1.71`) / `9.5 ms` (`g2.17`).
   - `27.8%` of `x1` literal visits (`25.2%` `distinct`) have `max_lcp <= 3` (high-entropy unique local contexts).
   - The `81.6%` literal visits cost `~67.25 ms x1` attributed (`49.0%` of the lane pool, `21.8%` of the whole `0.5.38` call, `3.10 ns/B` vs `0.14 ns/B` for long words) and drive `~376 MB x4` (`39.0%`) of the 2 MiB L3 write-miss cliff, **not** because of arithmetic complexity but because of representation overhead across 5 stages (`OutQ16` 2B + `links` 4B + `tape` 2B + 16B overlapping store for 1B output).
