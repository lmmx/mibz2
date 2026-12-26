claim: explore--literal-visit-lower-bounds
by: antigravity
outcome: done
evidence: research/explorations/literal-visit-lower-bounds/REPORT.md; branch origin/research/literal-visit-lower-bounds

**Scoped STOP (no candidate clears the frozen 9.80 ms x1 net bar; no i9 dispatch, heavy CI or production merge).**

## Key Empirical Findings (exact bytes + CRC32 verified; train/dev and held-out replicated)
- **Data-level cause of 81.6% literal visits / 10.3% bytes:** Across all 233 Wikidata x1 Open blocks (`m = 26,567,581`, `lit = 21,672,913`), **57.3% of literal visits (46.7% of all `m` visits, 12,413,253 visits)** are incompressible cryptographic randomness:
  - `uuid` (`$<8-4-4-4-12>`): **36.6%** of lit (**29.9%** of `m`), **100.0000%** unique on x1 (`221,253/221,253`), **99.9901%** on distinct (`131,110/131,123`), **99.84%** literal, `H(c_t|c_{t-1}) = 4.06 b/B`.
  - `sha1_hash` (`"hash":"<40 hex>"`): **20.6%** of lit (**16.8%** of `m`), `H(c_t|c_{t-1}) = 3.9958 b/B` (uniform 16-hex = `4.0000 b/B`). On x1, `47.83%` repeat `> 16x` and are already absorbed into thick strips (`0.00/40` lit); `52.17%` (`<= 16x`) contribute `37.77/40` lit visits.
  - `qid_or_num`: **19.3%** of lit (**15.8%** of `m`). Together with `uuid + sha1_hash` = **76.6% of lit (62.5% of `m`)** on x1; **69.2% of lit (53.2% of `m`)** on distinct. Non-Wikidata `text-x8` has only **0.50%** of literal visits in 33..64B streaks (vs **52.21%** x1, **48.30%** distinct).
- **Exact lower bounds I1–I3 (0 violations):** Verified on **5,225 / 5,225** exhaustive small/random cyclic BWT strings (`n=2..12` binary, `n=2..8` ternary, random/motif `n=150..600`) and **354 / 354** real Open blocks (233 x1, 119 distinct, 2 `text-x8`). Thin runs are **99.91% monochromatic** on x1 (`86.08%` pure lit, `0.09%` mixed, `13.83%` pure nl); the 23-byte hex/UUID F-subset (`[0-9A-Fa-f-]`) holds **71.6% of `m`** (`319 KiB` x1, `524 KiB` distinct — both `> 256 KiB` L2) and is **96.2–97.0% literal**.
- **Visit count vs elapsed time:** On the 0.5.38 `~303 ms x1` call (`MODEL.md`), literal visits represent **~58–67 ms x1 (~19–22%)**, not 81.6%.
- **Independent refutations (`cfe-sim` Coffee Lake OoO model at `e1a43808`, Wikidata block 73, exact bytes/CRC32 verified):**
  - `chase_N192` / `chase_N384`: **+3.1% / +7.5%** OoO cycles (regresses: segment-close mispredicts `1,107 -> 1,478 / 1,954`, extra partial-page L2 misses) despite cutting corpus turn waste (`21.59% -> 13.40% / 10.81%`).
  - `chase_BAL96` (unreachable zero-imbalance oracle): **-16.5%** cycles on b73 (`~6.3 ms x1` corpus-mean ceiling `< 9.80 ms x1` bar).
  - `chase_skip_idle` (branch in inner loop): **+51.7%** cycles.
  - `spell_no_lit_slot` (branch `w < 256` skipping `slots[0..256]` + 16 B overshoot): **-18.2%** insts, **-22.3%** slots, **-5.0%** L1 misses, yet **+9.1%** cycles (mispredicts `7,369 -> 13,747`); `oracle=1` drops **-21.3%** (`399.9k -> 314.5k` cyc), confirming the mispredict wall (`dead-ends.tsv:35`).
  - `LIMIT` sweep `{4, 8, 12, 16, 24, 32}`: `lit/m` stays **80.3–82.1%** across all `LIMIT`s; `16 -> 8` loses `~-10 ms x1`; `16 -> 24` nets `~0..+1.5 ms x1` before `+72 KiB/blk` `edges[]` cliff pressure.
  - Oracle `SHA-1` `k=9..16` strip promotion: `~+3.88 ms x1` gross minus `~4.1 ms x1` construction = `~-0.2 ms x1` net.

## Next Action
None owed on this scoped STOP. Reopen only for (a) a branch-free way to skip `slots[0..256]` + 16 B overshoot in `Program::emit`, (b) compact `hex23` links fitting `<= 256 KiB` L2 (actively scoped under W1 `compressed-permutations-residency`), or (c) workloads lacking high-entropy UUID/SHA-1 payloads.
