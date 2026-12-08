# Coarser (`ff ≤ 1`) derived-column move structure (`move_ff1_struct_src`) and paid `v4e` balancing cost

- **Investigation:** `permutation-product-discovery--derived-move-warm-gap` (mechanisms
  `coarser-move-balancing-ff1`, `v4e-paid-move-balancing`).
- **Target / lever:**
  - **Part A (prebuilt product):** two-phase `ff ≤ 1` balancing (`ff1_d1_then_slack`: Nishimoto–Tabei
    `d = 1` followed by slack-interval `c = 2` resolution) over the `741,399` canonical `F`-bands of
    the derived column on `A = I(top_3gram) ∪ {orig_ptr}`, stored as `#[repr(C)] struct { code: u16,
    delta: u16, dest: u16, c1: u16 }` (`8 B/band`, native 16-bit fields, zero bit-masks, one
    source-coordinate compare `dest + [r ≥ c1]` in parallel with `r' = r + delta`).
  - **Part B (paid online balancing pricing):** embedding `d = 1` (`BTreeMap` vs flat two-level
    bitset + `rank_1` packing) and `ff1_d1_then_slack` (flat bitset) directly inside `v4e`
    (`derived-column-rle-constructor`), charging all balancing, packing, emission, and scratch.
- **Frozen registration:** commit `f2bbfb9dfffb7814153e570f72a9ea38e3ad5e7c`,
  [`registration.md`](../../../research/permutation-product-probes/derived-move-warm-gap/registration.md)
  (SHA-256 `f4e06c4a…c8887`), base `origin/master` `0bd367fb`.
- **Pre-timing code pin:** `27f014ebd07cfdd09b5153dfeb2a7886435f5304`; Addendum A frozen at
  `d1e391b27ba82b65958853cd6cfcbbb7a77c023d`. Standalone `#![forbid(unsafe_code)]` crates under
  [`research/permutation-product-probes/derived-move-warm-gap/`](../../../research/permutation-product-probes/derived-move-warm-gap/)
  (`part_a/`, `part_b/`, `theory_ff1.py`, `INVESTIGATION.md`, `data/SHA256SUMS`); `cargo fmt --check`
  and `cargo clippy --release --all-targets -- -D warnings` clean. No `src/`, root `Cargo.*`,
  `bench/`, or `frontier/atlas/catalog.json` edits.

## Verdicts (frozen rules, 116 held-out Wikidata blocks, `104,398,845` B)

### Part A — Prebuilt `ff ≤ 1` product: **A-BYTE PASS; A-G1 & A-G2 PASS on all 3 valid cells**

1. **Theory & adversarial dichotomy (`theory_ff1.py`, `data/theory_ff1.json`):**
   - **Universal termination:** every strict-interior `ff ≤ 1` cut rule terminates in `≤ k − B_0`
     splits (`B = |S| ≤ k` strictly increases).
   - **Strict separation from both `ff = 0` and `d = 1`:** unlike `ff = 0` (forced to `B = k` on
     every single-cycle map), `ff ≤ 1` admits constant-size refinements; unlike `d = 1` (`B ≤ 2 B_0`
     universally), **every** 1-step local greedy `ff ≤ 1` policy (`ff1_left`, `ff1_right`, `ff1_minc`,
     `ff1_slack`, `ff1_d1_then_slack`) blows up to `Θ(k)` bands (`515–517` bands at `k = 1026,
     B_0 = 8`, `64.6× B_0`) on our glued two-sided family **Family 1+1R**, where `d = 1` stays at
     `B = 8` (`0` splits) and an explicit global `ff ≤ 1` witness exists at `B = 12` (`4` splits for
     all `w`).
2. **Held-out band inflation (`A-BYTE PASS`):** on the `741,399` base bands of held-out Wikidata
   (`packed_edges = 11,328,176 B`, `0.75×` gate = `8,496,132 B`):
   - `ff1_left` (`1,200,870`, `1.620 r_D`, `0.849×`), `ff1_minc` (`1,187,084`, `1.601 r_D`,
     `0.839×`), and one-phase `ff1_slack` (`1,098,740`, `1.482 r_D`, `0.777×`) all **FAIL** `≤ 0.75×`.
   - **Two-phase `ff1_d1_then_slack` PASSES:** `1,039,000` bands (`1.4014 r_D`, `B_max = 15,912 <
     65,536`, `8,318,032 B = 0.7343× packed_edges`, `-178,100 B` under gate; only `+4.80%` bands
     above `move_d1_p64`, walk `ff 0/1 = 68.49% / 31.51%`). Running `d = 1` first resolves `c ≥ 3`
     without cascade (`243,053` splits), leaving slack-interval `ff ≤ 1` only `54,548` residual splits.
3. **Warm and cold consumer speed (`A-G1 PASS`, `A-G2 PASS` on all 3/4 valid cells):**
   - `move_ff1_struct_src` beats **`packed_edges` itself** warm and cold while using **`26.6%` fewer
     routing bytes**:
     - **Baseline warm (VALID, spread `1.1540`):** **`21.205 ms` (`[20.586..21.479]`)** vs
       `packed_edges` `23.513 ms` (`[22.083..25.482]`) = **`0.9018×`** (`-9.8%`, strictly disjoint;
       paired `0.8800×`), vs `move_d1_p64` `26.004 ms` = **`0.8155×`** (paired **`0.8229×`**), vs
       `derived_select_rle_u8` `27.733 ms` = **`0.7646×`**.
     - **Baseline cold (VALID, spread `1.0975`):** **`30.057 ms`** vs `packed_edges` `36.795 ms` =
       **`0.8169×`** (`-18.3%`, strictly disjoint), vs `move_d1_p64` `38.968 ms` = **`0.7713×`**
       (paired **`0.7559×`**).
     - **Native cold (VALID, run 1 spread `1.0656`):** **`30.363 ms`** vs `packed_edges` `36.333 ms`
       = **`0.8357×`** (`-16.4%`, strictly disjoint), vs `move_d1_p64` `36.332 ms` = **`0.8357×`**.
     - **Caveat (native warm VOID ×2):** native warm hit transient shared-VM contention (`spread
       1.5123` run 1, `1.7779` retry; retained unmodified). Descriptively, native warm run 1 was
       `21.817 vs 21.563 ms = 1.0118×` (`paired 1.0034×`) and `0.8904× move_d1_p64`.
   - **Mechanism (`objdump -d`):** eliminating the second compare and bitfield masks cuts the hot
     band-transition critical path in `move_ff1_struct_src` to **3 instructions** (`movzwl` dest +
     memory-operand `cmp` old `r` against `c1` + `sbb $-1`, `0` masks, `7` total shifts vs `15`
     shifts + `8` masks in `p64src`), while `2.73×` fewer distinct table entries (`1.039M` bands vs
     `2.832M` anchors) improve L1d/L2 locality on this 32 KiB L1d / 256 KiB L2 Haswell core.

| Arm (`part_a`, 116 held-out blocks) | Routing B (`×p`) | Full B | Base warm (VALID) | Base cold (VALID) | Nat cold r1 (VALID) |
|---|---:|---:|---:|---:|---:|
| `packed_edges` | `11,328,176` (`1.000×`) | `36,826,904` | `23.513` (`1.000×`) | `36.795` (`1.000×`) | `36.333` (`1.000×`) |
| `derived_select_rle_u8` | `5,847,585` (`0.516×`) | `31,346,313` | `27.733` (`1.180×`) | `38.040` (`1.034×`) | `36.296` (`0.999×`) |
| `move_d1_p64` (`ff ≤ 2`) | `7,937,304` (`0.701×`) | `33,436,032` | `26.004` (`1.106×`) | `38.968` (`1.059×`) | `36.332` (`1.000×`) |
| `move_d1_p64src` (`ff ≤ 2`) | `7,937,304` (`0.701×`) | `33,436,032` | `27.185` (`1.156×`) | `38.653` (`1.051×`) | `37.991` (`1.046×`) |
| `move_ff1_dst` (`ff ≤ 1`, `u64`) | `8,318,032` (`0.734×`) | `33,816,760` | `22.819` (`0.971×`) | `34.031` (`0.925×`) | `34.612` (`0.953×`) |
| `move_ff1_src` (`ff ≤ 1`, `u64`) | `8,318,032` (`0.734×`) | `33,816,760` | `23.754` (`1.010×`) | `35.903` (`0.976×`) | `34.528` (`0.950×`) |
| **`move_ff1_struct_src` (`u16×4`)** | **`8,318,032` (`0.734×`)** | **`33,816,760`** | **`21.205` (`0.902×`)** | **`30.057` (`0.817×`)** | **`30.363` (`0.836×`)** |

### Part B — Paid `v4e` balancing pricing: **B-PRICE `11.2–12.0×` speedup; B-NET FAIL (`4/4` VALID)**

- **Validity:** **4 / 4 cells VALID** (`ctrl_open_fwd_4lane` `C+E` spread: baseline warm `1.0929`,
  cold `1.0287`; native warm `1.0432`, cold `1.0266`).
- **Exact sub-phase pricing (`census_move`, idle VM):**
  - Replacing `BTreeMap` (`479–483 ms` balance + `53–56 ms` pack = `532–539 ms`, `~100%` of `v4e`
    `C`) with a reusable **flat two-level bitset worklist + `rank_1` packing** cuts `d = 1`
    balancing **`11.2–12.0×`** to **`44.3–48.4 ms`** (`30.2–31.9 ms` balance + `14.1–16.5 ms` pack,
    `~8.7%` of `v4e` `C`, `+1,361 KiB/blk` isolated scratch).
  - Two-phase `ff1_d1_then_slack` costs **`59.4–61.6 ms`** (`44.1–47.0 ms` balance + `14.6–15.3 ms`
    pack, `~11.0%` of `v4e` `C`, `+1,443 KiB/blk` isolated scratch).
- **Net one-shot `C + E` (`B-NET FAIL`, `B-OPEN FAIL`):** in all 4 valid cells, `v4e_move_d1_bitset`
  (`1.056–1.073× v4e_bands_rle_u8`) and `v4e_move_ff1_bitset` (`1.071–1.097×`) are slower on `C + E`
  than `v4e_bands_rle_u8` (`2.11–2.18×` Open): `move_ff1_struct_src` saves `2.5–6.2 ms` in `E`
  (matching `v4d`'s `24–25 ms`), which cannot repay `44–62 ms` of online balancing in a single pass.

| Arm (`part_b`, 4/4 VALID) | `bal+pack` (b/n) | Base Warm `C/E/CE` | Base Cold `C/E/CE` | Nat Warm `C/E/CE` | Nat Cold `C/E/CE` | `CE/v4e` |
|---|---:|---:|---:|---:|---:|---:|
| `ctrl_open_fwd_4lane` | — | `146.2/111.2/257.4` | `140.3/108.3/248.9` | `147.9/113.6/261.5` | `147.1/111.8/258.9` | — |
| `v4d_endpoint_direct7` | — | `509.7/25.0/534.2` | `495.6/24.4/520.3` | `517.1/24.8/542.0` | `504.8/24.2/529.2` | `0.95–0.98×` |
| `v4e_bands_rle_u8` | `0.0 / 0.0` | `530.5/30.9/561.3` | `510.0/29.6/539.6` | `524.9/28.6/553.4` | `516.7/28.3/545.1` | `1.000×` |
| `v4e_move_d1_btree` | `539.4 / 532.4` | `1096.1/33.5/1129.7` | `1040.3/31.0/1071.3` | `1089.0/32.5/1121.5` | `1045.1/30.1/1075.1` | `1.97–2.03×` |
| `v4e_move_d1_bitset` | `48.4 / 44.3` | `566.7/30.3/596.7` | `550.0/29.4/579.2` | `560.1/29.4/589.1` | `547.0/28.9/575.8` | `1.056–1.073×` |
| `v4e_move_ff1_bitset` | `61.6 / 59.4` | `576.7/24.7/601.4` | `561.9/24.5/586.0` | `581.0/26.0/607.3` | `567.9/24.7/592.6` | `1.071–1.097×` |

## Exactness, hardware, and corpus

- **Exactness:** Part A: `405/405` synthetic (15 fixtures × 27 arms, `0xA5` poison), `2,000/2,000`
  seeded random bijections, `116/116` bitset == `BTreeMap`, `812/812` held-out decodes + exhaustive
  per-row check. Part B: `15/15` routing fixtures, `14/14` crate synthetic, `24/24` guards
  (identical decline decisions), `233/233` Wikidata primary blocks × 3 move arms + exhaustive
  per-row check on `116/116` held-out blocks. Zero failures.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`), SHA-256
  `82f65ace…c29915` (`lbzip2` shimmed by `bzip2 -dc`; libbzip2 oracle and corpus hash bind).
- **Hardware:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB
  L3), `taskset -c 0`, 7 interleaved order-reversed repeats, warm + 64 MiB cold, `rustc 1.99.1`.
  Not the i9-10900K workstation.

## Strategic conclusion and smallest distinct next question

- **Prebuilt vs one-shot split is now sharp:** `move_ff1_struct_src` (`ff1_d1_then_slack`) is the
  new fastest prebuilt derived-column consumer (`0.734×` routing bytes, `0.90×` warm and
  `0.82–0.84×` cold vs `packed_edges`), closing the warm ALU gap on valid cells. Conversely, even
  an `O(1)`-per-split flat-bitset balancer adds `44–62 ms` (`~18–24%` of OpenCells' entire `C + E`)
  to save `3–6 ms` in `E`: **one-shot online constructors should target `derived_select_rle_u8`
  (zero balancing) rather than balanced move structures.**
- **Smallest distinct next question:** (1) confirm `move_ff1_struct_src`'s native warm margin on an
  uncontended 2-vCPU/i9 host (if valuation selects it for catalogue import); and (2) attack the
  remaining acquisition bottleneck directly — building the `741,399` base `F`-bands for
  `derived_select_rle_u8` without `v4d`'s `n − m` non-anchor elimination.
