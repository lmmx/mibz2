claim: explore--pass1-out-zero-audit
by: pass1-out-zero-audit
outcome: done
evidence: research/explorations/pass1-out-zero-audit/REPORT.md, origin/master bb7417c9ddf059f56614563561a107a48c794277, wikidata.bz2 sha256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

Audited the #3838 lead (`src/open.rs:703`, `out.resize(n + INLINE, 0)`) and every hot-path zero-fill across `src/` on `origin/master` (`par-fused,worker-kernel-stack,retained-ranks`).

Key findings:
- **Not every byte is written before read:** `FlatSlice::put` (`src/open/endpoint/out_scratch_flat.rs:106-110`), `eliminate_narrow` (`:1685-1693`), and `short_array` (`:124-126`) load 16-byte slices that over-read up to 15 unwritten bytes in `v[256..271]` and `v[stop..stop + 15]` (empirical proof: `atom_overread=13`, `short_arr_poison=13`, `tail_overread=8`), and `construct_capped` returns `None` (`:723-725`) with `out.len() == n + INLINE`. `MaybeUninit`/`set_len` without rewriting `FlatSlice` is UB. `OutQ16` writes only `39.37%` of `n` (`82.55M / 209.70M B`).
- **Stale-byte safe reuse IS sound:** `233/233` exact Open Wikidata parity under `0xA5 ^ (blk.id as u8)` poison fill and `10/10` identical `Error { kind, block, bit }` across `decode-1t`, `stream`, `par-fused`, and `decode-parallel`.
- **Resolves the #3838 `pass1_out_zero_byte` discrepancy:** `i9-prices.json`'s `0.045 ns/B` (`9.44 ms x1` / `37.75 ms x4`) came from a 1T OLS intercept where runts shrink `Scratch::ll` (`decode-1t`: `170.96M Ir`, `0.815 B/B`, `6.379% Ir`). On `10t_par_fused` (`wikidata-x4.bz2`), `POOLED_FROM = 64 KiB` preserves buffer lengths, so `out.resize` zeroes only `31.26M Ir` (`0.037 B/B`, `0.302% Ir`, and `+0.99M` = **`0.0016 B/B`** steady-state marginal across reps 2..4).
- **VM kernel benchmark (`bench_zero`, CPU 0, 11 rotated rounds, identical `pass1_slot8_avx2_inner` asm `139 insns`):** `uninit_upper_bound` vs `reused_len_preserved` is `+0.014 ms` D / `+0.432 ms` J (null); `clear_then_resize` costs `+6.390 ms` D / `+6.792 ms` J (`0.0305`/`0.0324 ns/B` VM).
- **`plan.py` pricing (`alpha=0.1641`):** Actual `par-fused` 10T x4 removal forecasts `-1.407 ms x4` CPU (`-0.122 ms` wall, **`-0.124%`**) vs `#3812` (`98.552 ms` D / `98.646 ms` J) and `atlas-stack` standalone/composed; warm steady-state is `-0.005%`. No real 10T scenario clears 3%.
- **Other hot-path zero-fills in `par-fused` 10T x4:** every other `memset` caller in the entire binary is `<= 0.038% Ir` (`endpoint.arena.resize` `0.038%`, `PageSettlement` `0.007%`, `grow_edges` `0.006%`, `construct_first_slot8` `0.005%`, `ScanScratch` `0.005%`).
- **Verdict:** keep `src/open.rs:703`, no `src/` edit, no i9 recipe frozen. (On 1T `mibz2::decode` alone, safe `Scratch::small` from `runt-ll-memset` addresses the `6.38% Ir` / ~`2.75%` wall runt refill without `unsafe`.)
