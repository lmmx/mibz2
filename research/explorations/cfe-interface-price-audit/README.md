# Independent Interface, Price, and Double-Work Audit (`compressed-front-end`)

**Branch:** `research/cfe-interface-price-audit` (branched from `claude/quirky-hopper-j5ap9r` at `7b5b542af55e21259bc3ed1a32a6458c2fac17c0`)
**Mechanism:** `cfe-interface-price-double-work-audit`
**Scope:** Formal Lean 4 cost/pairing/regression/fallback/working-set model (`lean/CfePriceAudit.lean`, pure core Lean 4.37.1, no Mathlib, zero `sorry`, zero custom axioms) plus a zero-dependency Rust semantic-twin and real-corpus analyzer (`audit/`) tested across all four pinned corpora (`wikidata.bz2`, `cargo.bz2`, `librustc_driver.bz2`, `text.bz2`) and `results/huffman-mean-prices.txt`.

> Note: All numbers below are **exact byte/count measurements on real blocks** or **replayed model-cycle figures** from `results/huffman-mean-prices.txt` and `prices/J-join.md`. Nothing here claims i9 wall-clock timings.

## 1. Headline Findings

1. **Exact reproduction of the frozen baseline models.**
   - Our pure-std Rust parser reproduces `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) block counts (`431` total, `233` full `>= 3200`, `198` tiny, `0.99968` symbols in full, `232` dense-admitted, block 73 = `104,353` symbols / `64,630` literals), `results/pairing.txt` (`429.8k` / `393.2k` / `396.3k` / `277.1k` / `267.9k`, makespan `126.74` / `120.29` / `120.13 ms`), and `results/huffman-mean.txt` (`shipped [5.1542, 0.8752]` = `609.3k`, `lean pair [4.6798, 4.4335, 0.4504]` = `291.8k/blk`).

2. **Discrepancy between `pairing.py` and `mean.py` + Tiny-block poisoning.**
   - `waves/pairing/pairing.py` hardcodes `[joint=5.0, tail=4.01, lit=0, head=20k]` from block `73+75` alone, whereas `waves/pairing/mean.py` fits `[joint=4.68, tail=4.43, lit=0.45, head=22.1k]`.
   - Under `mean.py`'s fitted tail coefficient (`4.43` > single-lane `4.01`), Lean proves (`mean_fit_tiny_block_poison`, `mean_fit_vs_one_lane_breakeven`) that pairing a full block `L` with a tiny block `s <= L` loses to two independent single-lane runs whenever **`21 * L >= 188 * s`** (`s / L <= 0.1117`).
   - On real `wikidata.bz2`, **`187 / 215` (87.0%)** of neighbouring even pairs violate this threshold. Under `mean.py`, `neighbours even` costs **`453.4k`**, which is **`+23.6k` cycles/block worse than running one lane directly (`429.8k`)** — whereas `pairing.py` falsely reported `393.2k` (appearing `36.6k` better than one lane).
   - Re-running the 10-worker x4 makespan simulation with `mean.py` + actual `head = 22.1k` lowers the predicted pairing saving from **`6.61 ms` (`stop2W`) to `6.31 ms` (`-0.30 ms`)** before L2/L3 eviction or fallback costs.

3. **Sample bias and negative intercept in `results/huffman-mean-prices.txt`.**
   - The 19-block sample is biased toward larger, more imbalanced blocks: population mean is `107,171` symbols, vs `ship-19` mean **`123,507` (`1.15x`)** and `lean-19` mean **`121,576` (`1.13x`)**; imbalance `|x - y|` averages **`17,002` (`6.99%`)** in the sample vs **`11,244` (`5.25%`)** in the population (`26.3%` vs `14.7%` of pairs exceed `20k`).
   - The Lean-proved zero-intercept bias pivot `sum(x^2) / sum(x)` is **`133,834` symbols** (`1.25x` population mean).
   - Adding an intercept yields **negative intercepts** (`-37.5k` shipped, `-61.5k` lean pair) and **improves LOOCV RMSE** (`22.3k -> 21.6k` shipped, `20.3k -> 17.8k` lean pair). Negative intercepts with steeper slopes (`6.31` vs `4.68`) indicate that the true per-block cost curve is slightly superlinear (larger blocks carry higher literal fraction, branch mispredicts, and cache pressure), while no-intercept OLS masks that curvature.
   - `r1` (header/selectors) was taken as an unweighted sample mean (`90.2k` shipped, `12.8k` lean) rather than population-fitted on selectors/runs; population-fitting reduces shipped `r1` to `85.0k` (`-5.2k`) and lean `r1` to `11.6k` (`-1.2k`), shifting total Huffman stage saving from **`385.5k` (`J-join.md`) to `378.9k` (`-6.6k/blk`)**.

4. **Working-set overflow and L2-to-L3 double-touch across all four corpora.**
   - Exact struct sizes verified from `lanes/src/tree.rs` and `lanes/src/head.rs` (Lean `tree_and_room_bytes`): `Tree = 13,824 B` (raw `13,781 B`, aligned to 256), `Room = 7 * 13,824 + 18,003 * 8 = 240,792 B` (`235.15 KiB`), so **`2 * Room = 481,584 B` (`1.84x` 256 KiB L2)**.
   - During `lanes::two`, active working set `symsA + symsB + 12 * 4096 + 8 * (runsA + runsB)`:
     - **`wikidata.bz2`:** single block exceeds L2 **`0 / 233` (0%)**; paired exceeds L2 **`44 / 116` (37.9%)**, `p50 = 251,934 B` (`96.1%` of L2), `p90 = 377,222 B` (`1.44x`), `max = 453,458 B` (`1.73x`).
     - **`cargo.bz2`:** single `35 / 39` (`89.7%`), paired **`19 / 19` (100.0%)**, `p50 = 1,353,791 B` (`5.16x` L2).
     - **`librustc_driver.bz2`:** single `147 / 170` (`86.5%`), paired **`85 / 85` (100.0%)**, `p50 = 1,304,718 B` (`4.98x` L2).
     - **`text.bz2`:** single `34 / 35` (`97.1%`), paired **`17 / 17` (100.0%)**, `p50 = 1,147,061 B` (`4.38x` L2).
   - Beyond `lanes::two`, `OutQ` alone for block A is **`p50 = 320 KiB, max = 592 KiB`** on Wikidata (`> 256 KiB L2`), so running `F` on block A inevitably evicts block B's symbol array from L2 into L3 before `F` reads block B back. Across Wikidata x4 this is ~`49.6 MiB` of symbol-array L3 readback traffic (plus `10 * 2 * Room ≈ 4.7 MiB` and link tables across 10 workers sharing 20 MiB L3).

5. **Reconciliation of `0.0185 ms / 1,000 cycles` (`J-join.md` vs `BUDGET.md`).**
   - Lean `conversion_rate_reconciliation` proves: for x4 Wikidata (`4 * 233 = 932` full blocks) across `10` workers at `BUDGET.md`'s measured `4.90 GHz`, `1,000 cycles/block` corresponds to **`0.01902 ms`** (`932 / (10 * 4.90)`).
   - Using `BUDGET.md` line 6's effective parallelism factor `10.3` workers yields **`0.01847 ms`**, matching `J-join.md`'s `0.0185`.

6. **Concrete failed/outlier cases caught.**
   - **Wikidata block 270** (`syms = 199,449`, `lits = 179,972`, `strips = 568`, `chunks = 253`): full block admitted by `H`, **refused by `F`** (`literals > 16% * max_len`). Without passing literal count from `H` to `F`, `F` runs `count(syms)` across all `199,449` bytes just to reject it.
   - **Odd-count sorted-pairing trap (`text.bz2`, 35 blocks):** globally sorted ascending pairing (`1244.8k`, `max_diff = 332,630`) is **worse** than `neighbours even` (`1224.2k`, `max_diff = 98,270`) because sorting ascending leaves the *largest* block unpaired (`573,138` symbols) and pairs the lone small outlier against the smallest remaining block. (For even counts, sorted pairing is provably optimal by `pairCost_sorted_le_cross1`.)
   - **Fallback double-work:** On Wikidata, `F` refuses `1/233` (`0.43%`) full blocks — comfortably below the Lean-proved `9.23%` stop-rule cap (`join_stop_rule_fallback_cap`) and `49.40%` break-even cap (`join_full_double_work_breakeven`). On secondary corpora, `F` refuses `87.2%` (`cargo`), `86.5%` (`librustc_driver`), and `97.1%` (`text`) — far above the `44.91%` break-even cap (`front_full_double_work_breakeven`), confirming that early single-admission gating is mandatory before calling `F`.
   - **Note on `text.bz2` corpus version:** `/home/antigravity/shared-corpora/text.bz2` is `7,763,112` bytes (`35` blocks, `1` static dense-admitted), whereas `FACTS.md` references an earlier `52`-block `text` file (`3` admitted). `cargo.bz2` (`39` blocks) and `librustc_driver.bz2` (`170` blocks) match `FACTS.md` exactly. Static `dense_admitted` on `cargo` is `5/39` (upper bound vs `FACTS.md`'s `4/39` runtime-admitted); `librustc_driver` matches `23/170` exactly.

## 2. Double-Work & Interface Seam Matrix

| Seam | File & Line | Work Paid Twice / Unnecessarily | Measured Frequency / Magnitude | Recommendation |
|---|---|---|---|---|
| `H -> F` admission scan | `kern/src/dense.rs:243` | `F` calls `count(syms)` scanning the entire symbol array to check `literals <= 16% * max_len` | `107 KB` avg (`199 KB` on refused Wikidata block 270) | Have `H` count literals in-register (or accumulate byte counts) and pass `literals` directly to `F`. |
| `H -> F` symbol buffer | `lanes/src/lib.rs:34,90` | `H` writes `o0.bytes` and `o1.bytes`; `F` re-reads both; `F` on block 0 (`OutQ` p50 `320 KiB`) evicts `o1.bytes` to L3 | `44/116` (`37.9%`) Wikidata pairs overflow L2 in `H` alone; `100%` in secondary corpora | Price the joined `H -> F` pair directly on the i9 (or consider chunked/pipelined `H -> F` handoff if L3 readback shows up). |
| `T -> H` tail arrays | `tables/with-lanes/src/lib.rs:28,41` | Copies `lens` into `self.lens.0`; builds `limit`/`base`/`perm` (`arrays=true`) for all 6 used tables even though `Tree::walk` runs only at block end | `eob<=10`: `0/233` Wikidata, `16/39` `cargo`, `96/170` `librustc_driver` | Defer `limit`/`base`/`perm` construction to cold `Tree::walk` fallback (saves work per block when tables are never walked). |
| `T -> H` oversubscribed | `tables/src/fast.rs:179` vs `prices/T-suffix-tables.result.md:28` | **Doc drift:** report states lanes send oversubscribed sets to slow `Plain`; current `tables/src/fast.rs` implements `cut()` directly | `0` oversubscribed tables across all 4 real corpora | Keep `cut()` (or refuse cleanly) and update the stale line in `T-suffix-tables.result.md` during integration. |
| `Room` layout stride | `lanes/src/tree.rs:30-42` | `root` (4 KiB) interleaved with `sub` (8.7 KiB) + `limit/base/perm` (`13,824 B` stride); `list` allocates `140.6 KiB` when Wikidata uses mean `6.5 KiB` | `2 * Room = 481,584 B` (`1.84x` L2) | Separate `root` arrays (`6 * 4 KiB = 24 KiB` contiguous) from cold `sub`/`limit`/`base`/`perm` arrays to cut TLB/cache footprint. |
| `H` / `F` fallback | `prices/J-join.md:32`, `lanes/src/lib.rs:136` | Late refusal runs `self.stage.read` from bit 0 (full header + shipped tables + shipped decode) | Wikidata `0.43%` (safe); secondary `86.5–97.1%` for `F` (catastrophic without early admission) | Never run `F` on unadmitted blocks; assert early admission before `F` and monitor late fallback rate against the `9.23%` stop-rule cap. |

## 3. `sim/src/model.rs` Blind Spots Found by Source Inspection

| Line(s) | Observation | Direction of Bias |
|---|---|---|
| `model.rs:420-424` | `self.l3.put(p, 0)` populates L3 but **never queries L3** for DRAM miss latency; every L2 miss unconditionally returns `c.l3 = 55` cycles. | Under-prices DRAM misses & multi-worker L3 eviction (`OutQ` + paired `bytes`). |
| `model.rs:372` | Only 64-entry L1 dTLB (`Level::new(16, 4)`) with flat `c.tlb = 7` cycle miss; no 1536-entry L2 STLB, no 2 MiB huge pages. | Over-prices sequential misses within 6 MiB, under-prices true page-table walks. |
| `model.rs:359-364` | `physical(line)` hashes virtual page numbers. | Masks real 4 KiB aliasing / conflict misses. |
| `model.rs:973,981` | `Flow::Ret => true` (perfect RSB, zero BTB misses); zero wrong-path cache/TLB/BP pollution. | Slightly under-prices branch-heavy stages (`H`, `F`). |
| `model.rs:821` | `let _ = v;` in `MOV` elimination counts `shared.len()` without skipping already-shared values. | Minor conservative bias on `MOV`-elimination saturation. |
| `model.rs:10` / `model.rs:644` | Zero multi-worker L3 queueing contention across 10 workers sharing 20 MiB L3. (Store ring `stores[64]` vs `c.stores = 56` is safe: proved by `sim_store_ring_safe`.) | Under-prices 10-worker shared-L3 contention on paired blocks. |

## 4. Real-Corpus Summary Table (`audit/report.out`)

| Corpus | Blocks (full/tiny) | Dense admitted | Full syms mean (p50/max) | `pair_over_L2` | `pair_active` p50 (max) | `OutQ` p50 (max) | `next full` (`pairing.py` / `mean.py`) | `globally sorted` (`mean.py`) | `ideal` (`mean.py`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 431 (233/198) | 232 (99.6%) | 107,171 (96k / 200k) | 44/116 (37.9%) | 252 KiB (453 KiB) | 320 KiB (592 KiB) | 277.1k / **292.4k** | 281.8k | 280.0k |
| `cargo` | 39 (39/0) | 5 (12.8%)* | 509,602 (588k / 815k) | 19/19 (100.0%) | 1,354 KiB (1,540 KiB) | 1,596 KiB (1,830 KiB) | 1,343.3k / **1,456.2k** | 1,412.4k | 1,364.3k |
| `librustc_driver` | 170 (170/0) | 23 (13.5%) | 508,167 (585k / 829k) | 85/85 (100.0%) | 1,305 KiB (1,734 KiB) | 1,604 KiB (1,980 KiB) | 1,308.2k / **1,407.7k** | 1,361.4k | 1,355.4k |
| `text` | 35 (35/0) | 1 (2.9%) | 479,999 (514k / 573k) | 17/17 (100.0%) | 1,147 KiB (1,252 KiB) | 1,468 KiB (1,586 KiB) | 1,224.2k / **1,299.6k** | 1,316.4k** | 1,266.2k |

`*` Static admission upper bound (`FACTS.md` runtime count: 4/39 on `cargo`, 23/170 on `librustc_driver`).
`**` Odd block count (35): ascending sort leaves the largest block (`573k`) unpaired.

All four corpora had **`0` oversubscribed tables, `0` tables over `1,024` or `4,356` sub-cells (max `336`), `0` blocks with `> 18,002` selectors, and `0` unused tables** except `text` (`2` unused tables).

## 5. Verification Outputs

- **Lean 4.37.1 (`lean/CfePriceAudit.lean`, log in `lean/verify.out`):** `EXIT=0`, **32/32 theorems verified**, zero `sorry`, zero custom axioms (only standard Lean core axioms `[propext, Classical.choice, Quot.sound]` or no axioms at all).
- **Rust semantic twin & corpus audit (`audit/`, logs in `audit/test.out` and `audit/report.out`):** built and tested in isolated `CARGO_TARGET_DIR=/home/antigravity/peers/20261226T212810Z-c09be7-2/target/cfe-twin`, **7/7 unit tests passing** (including `n_in_use == 256` on binary corpora).

## 6. Reproducing

```sh
# Lean 4 proof & axiom check
/home/antigravity/.elan/bin/lean research/explorations/cfe-interface-price-audit/lean/CfePriceAudit.lean

# Rust semantic twin tests & full 4-corpus audit
CARGO_TARGET_DIR=$PWD/target/cfe-twin cargo test --release --manifest-path research/explorations/cfe-interface-price-audit/audit/Cargo.toml
CARGO_TARGET_DIR=$PWD/target/cfe-twin cargo run  --release --manifest-path research/explorations/cfe-interface-price-audit/audit/Cargo.toml
```
