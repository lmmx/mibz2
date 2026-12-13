# Diagonal-Run Sparse-Count Acquisition and Anchor-Rooted Literal-Island Contraction

**Investigation:** `decoder-composition--diag-counts-anchor-islands`
**Mechanisms:** `diagonal-run-quartet-count-acquisition`, `anchor-rooted-island-contraction`
**Base pin:** `origin/master` `ece864ec2f2e1cb136b04d94f495bb9ad0d90455`
**Safety & isolation:** `#![forbid(unsafe_code)]` across all new modules (`diag_counts.rs`, `anchor_islands.rs`, `test_exact.rs`, `driver.rs`); zero modifications to repository `src/`, public APIs, or defaults. All binaries build into `target/diag-counts-anchor-islands/` (`rustc 1.100.0`, `-Copt-level=3 -Ccodegen-units=1`).
**Host:** 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2, PCLMULQDQ), pinned single thread (`taskset -c 0`), exact nanosecond thread CPU time via `/proc/thread-self/schedstat`. No physical i9 claim or workstation queue entry is made from this VM diagnostic.

## Verdict Summary

1. **Q1 — Diagonal-run sparse-count & extent acquisition (`diagonal-run-quartet-count-acquisition`): EXACT OPERATION, `2.08×` FASTER THAN FULL RUN-INDEX, NEGATIVE AGAINST 1T AVX2 `rle::unrle`.**
   - **Exact diagonal theorem:** Every step of $I(aa), I(aaa), I(aaaa)$ and $\Psi^1, \Psi^2, \Psi^3$ from $I(aaaa)$ stays strictly inside diagonal runs ($L[r] = F[r]$). Across all 431 pinned Wikidata blocks (`15,148,086` maximal runs), only **`663,938` runs (`4.38%`, a `22.8×` reduction)** are diagonal; `235/431` blocks carry quartets (`233/233` Open + `2/198` non-Open) with a mean active quartet alphabet of `6.86` bytes (`max = 15`).
   - **Exactness:** `27,222` exhaustive binary (`n <= 13`), ternary (`n <= 8`), seeded overlapping, and adversarial words (`25,927` primitive, `4,632` with `aaaaa`/`aaaabbbb` overlap links, `1,010` malformed truncated-EOF tails) + all `431/431` Wikidata blocks (`209,700,196` exact output extent, `12,029` accepted counts, sum `5,668`) pass 100%.
   - **Cost vs baselines (all 431 blocks, 7 shuffled rounds, median thread CPU):**
     - `full_run_index` (T7/#3101 baseline from `Runs`): **`169.12 ms`** (`5.25×` `unrle`)
     - `diag_extent` (Pass A + B + C1, exact extent without `r5`): **`81.39 ms`** (**`2.08×` faster** than `full_run_index`, **`2.51×` `[2.35, 2.61]`** vs shipped AVX2 `rle::unrle` at `31.99 ms`)
     - `diag_full` (adding Pass C2 for `r5` count rows): **`94.65 ms`** (**`1.80×` faster** than `full_run_index`, **`2.96×` `[2.65, 2.98]`** vs `rle::unrle`).
   - **Rescue 1 (`construct_fused_pinned`) structural obstruction:** Fusing Pass A diagonal capture directly into Open's Pass 1 exposed a genuine structural property of Wikidata: even though `extra_gaps == 0` on all 431 blocks (no non-unit count shares an L-run with a *literal* of the same byte), **`72/233` Open blocks (`30.9%`)** have accepted count rows `r5` sitting inside a **thick strip (`width > 16`) of identical count bytes** (e.g., multiple adjacent `0` counts forming a wide `0`-run in `L`), forcing a pinned Pass-1 rebuild and leaving `R1_fused_direct` at `1.52× Stock` vs `1.48× Stock` for standalone `A_direct`.

2. **Q2 — Anchor-rooted K-lane literal-island contraction (`anchor-rooted-island-contraction`): `19.0×` FASTER `#3053` TAPE ORIGIN AND `5.6%` SMALLER PROGRAMME, BUT NEGATIVE ON TOTAL 1T PAID CPU VS STOCK `OpenCells` (`1.74×–1.84× Stock`).**
   - Pinning the `12,029` accepted count rows `r5` (`28/block`, `0.045%` of retained rows) as retained singletons in Open Pass 1 guarantees **zero thick strips ever span an accepted count byte**; every count lands as the final byte of an edge entering a count-tagged anchor.
   - At `LIMIT=8, L_min=8`, `20,397,506` retained rows contract to **`2,047,554` anchors (`9.96×` reduction, `252` dynamic continuations)** with `22.39 MB` literal islands (`<= 219.5 KiB/block`), exporting an exact `#3053`-compatible `Tape + Cursor` of **`71.04 MB` (`8,549,303` ops)** — **`5.6%` smaller and `5.2%` fewer ops** than `#3053`'s reference `75.27 MB` (`9,022,467` ops) programme.
   - **Acquisition speedup vs `#3053` reference dense builder:** `C_anchor_tape` acquires the tape in **`845.78 ms` CPU** (`R2_tagged_tape`: **`840.32 ms` CPU**) vs **`15,986.39 ms` CPU** for the `#3053` reference dense-LF + `HashMap` + `Cursor::classify` builder — **`18.90×–19.02×` faster**, while preserving `#3053`'s low-traffic `Cursor::direct_into` + CRC evaluation floor (`~45.5 ms` CPU vs `39.96 ms` CPU for `R_ref_tape_eval`, `0.086× Stock`).
   - **Rescue 2 (`contract_anchors_tagged`, `ANCHOR_BIT` packed in `edges[u]` + 1-byte literal fast path):** Eliminating the second random-access array (`anchor_id[nxt]`) inside the K-lane loop trimmed total Open CPU slightly (`B_anchor_k8` `1.763×` -> `R2_tagged_k8` `1.738× Stock`; `K=8` edged `K=4` `1.780×` and `K=12` `1.767×`), confirming MLP saturation near `K=8` — yet joint reduced-cycle direct emission still trails `Stock` by **`+73.8%` CPU (`838.6` vs `484.1 ms`)**.

3. **Q3 — Complete 431-block acquisition-to-delivery cost ledger & obligation conservation:**
   - **What actually disappeared:** dense `L`/`LF` (`~15.1 s` CPU), `HashMap<Vec<u8>, usize>` spell interning, `209.7 MB` `Cursor::classify` scan, the `301 MB` (`×4`) persistent intermediate programme (replaced by `<= 635 KiB/block` L2-hot scratch), and dense post-walk `rle::unrle` (`31.99 ms` CPU).
   - **What did NOT disappear (the irreducible obligation):** Constructing literal islands *by chasing Open's retained edges `edges[0..m]`* still traverses `24.08M` (`LIMIT=16`) or `18.35M` (`LIMIT=8`) random-access pointers in the `~905 KiB/block` `edges` array. Because `Stock`'s 4-lane `lanes::walk` (`~154 ms` CPU) already traverses those exact same edges once directly into `out`, any two-phase scheme that chases `edges[0..m]` to build literal islands (`R2_tagged_k8` contraction) and *then* traverses the `2.49M`-node reduced cycle pays strictly more pointer-chasing + control overhead than `lanes::walk + rle::unrle` on single-use total CPU (`838.6` vs `484.1 ms` on 233 Open blocks; `974.6` vs `622.0 ms` across all 431 blocks).
   - **Architectural implication:** Reaching `#3053`'s low-traffic `26–29 ms` i9 evaluation regime economically on total paid work requires either (a) constructing literal islands **without chasing per-row retained edges** (directly from strip/run algebra during induction or upstream MTF structure), or (b) keeping single-pass multi-lane emission over `edges` (`lanes::walk` / `Tour`) and fusing sparse count expansion *inline* without a separate island-contraction pass.

## Exactness & Safety Gate

All exactness gates passed 100% before timing (`test_exact` + `driver --rescue`):
- `PASS exhaustive_small_words: total=27222 primitive=25927 with_links=4632 malformed_eof=1010`
- `PASS synthetic_open_and_anchor: 9 cases x limits x arms exact` (periodic `abababab`/`aaaaaaaa`/`aaaa\0aaaa\0`, count at `orig_ptr`, `0`/`255` counts, count inside thick strip `extra_gaps > 0`, `LIMIT ∈ {8, 16}`, `L_min ∈ {4, 8, 16}`)
- `PASS wikidata_all_blocks: blocks=431 open=233 extent=209700196 cyclic=12029 accepted=12029 count_sum=5668 diag_runs=663938/15148086 (4.38%)` — full byte-for-byte parity across `A_direct`, `B_anchor16`, `B_anchor8`, `C_anchor_tape` vs `mibz2::decode` on pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; note the 12,030th cyclic quartet in #3101/T7 is on a 1-byte block skipped by `n < 4`).
- `PASS rescue exactness: open_blocks=233 fused_thick_fallbacks=72/233` — full byte-for-byte parity for `R1_fused_direct`, `R2_tagged_k8`, and `R2_tagged_tape`.

## Stage 1: Structural Census (All 431 Wikidata Blocks)

- **Open vs non-Open coverage:** `233` Open blocks hold `209,697,662` pre-RLE1 bytes (`209,691,304` decoded bytes = **`99.9958%`** of corpus); `198` non-Open blocks hold `8,895` pre-RLE1 bytes (`8,892` decoded bytes, mean `45 B/block`).
- **Diagonal runs:** `663,938 / 15,148,086` (`4.38%`) across all 431 blocks (`663,795 / 15,141,602 = 4.38%` on 233 Open blocks).

### Anchor-Contraction Sweep (`233` Open Blocks, `results/census_sweep.tsv`)

| `LIMIT` | `L_min` | Retained `m` | Anchors `|S|` | Dyn. cont. | `m / |S|` | Lit. pool MB | Dict MB | Peak anc KiB | Peak lit KiB | Exported `#3053` Tape MB | Tape ops |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 16 | 4 | 26,573,535 | 3,520,168 | 90 | 7.55× | 24.96 | 14.06 | 513.3 | 217.4 | 73.38 | 10,237,873 |
| 16 | 8 | 26,573,535 | 2,492,937 | 521 | 10.66× | 30.39 | 14.06 | 370.1 | 265.4 | 73.86 | 9,053,791 |
| 16 | 16 | 26,573,535 | 1,766,939 | 8,289 | 15.04× | 38.57 | 14.06 | 208.8 | 346.6 | 77.70 | 8,033,391 |
| 8 | 4 | 20,397,506 | 2,675,676 | 42 | 7.62× | 19.03 | 25.76 | 422.1 | 190.8 | 70.79 | 9,264,022 |
| **8** | **8** | **20,397,506** | **2,047,554** | **252** | **9.96×** | **22.39** | **25.76** | **320.3** | **219.5** | **71.04** | **8,549,303** |
| 8 | 16 | 20,397,506 | 1,523,318 | 2,709 | 13.39× | 28.56 | 25.76 | 197.8 | 286.2 | 74.05 | 7,848,255 |
| *Ref #3053* | *8* | — | — | — | — | *25.33* | *13.76* | — | — | *75.27* | *9,022,467* |

## Stage 2: Paired Timing & Complete Cost Ledger (7 Shuffled Rounds, `taskset -c 0`)

### Q1: Sparse-Count & Extent Acquisition from `Runs` (All 431 Blocks, `results/q1_rounds.tsv`)

| Arm | Median CPU ms | Median Wall ms | CPU / `unrle` `[2nd, 6th]` | Speedup vs `full_run_index` |
|---|---:|---:|---:|---:|
| `unrle_shipped` (AVX2) | 31.99 | 136.62 | 1.000 `[1.000, 1.000]` | 5.25× |
| `full_run_index` (T7/#3101) | 169.12 | 743.29 | 5.249 `[4.902, 5.330]` | 1.00× |
| `diag_extent` (no `r5`) | **81.39** | 354.48 | 2.506 `[2.349, 2.609]` | **2.08×** |
| `diag_full` (with `r5`) | **94.65** | 420.22 | 2.958 `[2.651, 2.975]` | **1.80×** |

### Q2: 233 Open Blocks — Initial Arms (`results/q2_rounds.tsv`) & Rescue Arms (`results/rescue_rounds.tsv`)

| Suite | Arm | Median CPU ms | CPU / `Stock` `[2nd, 6th]` | Wins | Notes |
|---|---|---:|---:|---:|---|
| Initial | `Stock` (`lanes::walk` + `unrle` + CRC) | **467.70** | 1.0000 | — | 233 Open blocks |
| Initial | `A_direct` (`diag_full` + 1-lane direct RLE1) | 696.33 | 1.4753 `[1.4539, 1.4883]` | 0/7 | +95 ms diag, 1-lane walk |
| Initial | `B_anchor_k8` (`LIMIT=16`, 8-lane contract) | 820.29 | 1.7625 `[1.7316, 1.8601]` | 0/7 | 2 random arrays/step |
| Initial | `B_anchor_k4` (`LIMIT=16`, 4-lane contract) | 835.71 | 1.7944 `[1.7720, 1.8041]` | 0/7 | |
| Initial | `B_anchor_k1` (`LIMIT=16`, 1-lane contract) | 865.72 | 1.8423 `[1.8259, 1.8610]` | 0/7 | |
| Initial | `B_anchor_l8` (`LIMIT=8`, 8-lane contract) | 828.80 | 1.7733 `[1.7631, 1.7942]` | 0/7 | fewer edges, more induce |
| Initial | `C_anchor_tape` (`LIMIT=8` -> `#3053` Tape + eval) | 891.29 | 1.9053 `[1.8850, 1.9280]` | 0/7 | **`18.90×` faster build** vs Ref |
| Initial | `R_ref_tape_eval` (`#3053` eval + CRC only) | 39.96 | 0.0856 `[0.0759, 0.0869]` | 7/7 | excludes `15,986.39 ms` build |
| Rescue | `Stock` (paired control in rescue grid) | **484.13** | 1.0000 | — | |
| Rescue | `R1_fused_direct` (fused Pass 1 + 1-lane direct) | 735.74 | 1.5197 `[1.4835, 1.5640]` | 0/7 | 72/233 thick-strip rebuilds |
| Rescue | `R2_tagged_k4` (fused + `ANCHOR_BIT` 4-lane) | 861.76 | 1.7797 `[1.7501, 1.8384]` | 0/7 | |
| Rescue | `R2_tagged_k8` (fused + `ANCHOR_BIT` 8-lane) | **838.59** | **1.7381** `[1.7118, 1.7731]` | 0/7 | best anchor arm; MLP knee K=8 |
| Rescue | `R2_tagged_k12` (fused + `ANCHOR_BIT` 12-lane) | 855.32 | 1.7667 `[1.7430, 1.7964]` | 0/7 | |
| Rescue | `R2_tagged_tape` (fused + `ANCHOR_BIT` -> Tape) | 886.58 | 1.8412 `[1.8139, 1.8592]` | 0/7 | **`19.02×` faster build** vs Ref |

### Stage-by-Stage Dissection (3-Rep Median Wall ms on 233 Open Blocks, `results/stage_dissection.tsv` & `results/rescue_stages.tsv`)

*(Wall ms includes ~4.4×–6.1× VM hypervisor throttling; within-suite stage shares explain where CPU is spent.)*

| Suite | Arm | Diag | Open (Construct / +Walk) | Contract (+Export) | Emit / RLE1 | CRC-32 | Sum |
|---|---|---:|---:|---:|---:|---:|---:|
| Initial | `Stock` | 0.00 | 1,946.61 *(incl. 4-lane walk)* | 0.00 | 76.93 *(unrle)* | 53.93 | 2,077.47 |
| Initial | `A_direct` | 451.42 | 1,376.83 *(construct)* | 0.00 | 1,240.17 *(1-lane)* | 67.84 | 3,148.98 |
| Initial | `B_anchor_k8` | 374.67 | 1,261.84 *(construct)* | 1,522.28 | 303.25 *(reduced)* | 64.24 | 3,670.09 |
| Initial | `B_anchor_l8` | 430.81 | 1,616.92 *(construct)* | 915.16 | 240.42 *(reduced)* | 54.42 | 3,257.73 |
| Initial | `C_anchor_tape` | 402.04 | 1,322.86 *(construct)* | 1,257.42 | 118.51 *(Cursor)* | 71.31 | 3,142.76 |
| Initial | `R_ref_tape_eval` | 0.00 | 0.00 | 0.00 | 112.62 *(Cursor)* | 46.65 | 170.55 |
| Rescue | `Stock` | — | 2,964.82 *(incl. 4-lane walk)* | 0.00 | 96.08 *(unrle)* | 115.13 | 3,205.44 |
| Rescue | `R2_tagged_k8` | — | 2,771.87 *(fused+diag+open)* | 2,037.08 | 452.01 *(reduced)* | 115.71 | 5,631.83 |
| Rescue | `R2_tagged_tape` | — | 2,959.38 *(fused+diag+open)* | 3,091.30 | 242.51 *(Cursor)* | 122.24 | 6,383.77 |

### Q3: Complete 431-Block Acquisition-to-Delivery Ledger (`results/ledger_rounds.tsv` + `results/q2_rounds.tsv`, Median Thread CPU)

Fixed upstream & non-Open costs across all 431 blocks:
- `upstream_scan` (Huffman/block decode, 431 blocks): **`66.54 ms`**
- `upstream_mtf` (`runs::front` + `mtf`, 431 blocks): **`87.79 ms`**
- `non_open_198` (`Segmented` + `unrle` + CRC, 198 tiny blocks = `8,892 B`): **`< 0.1 ms`** (`0.28 ms` median wall)

| Full 431-Block Pipeline | Total 1T CPU ms | vs `Stock` | 1T Effective MB/s |
|---|---:|---:|---:|
| **`Stock`** (`Scan + MTF + Non-Open + Stock Open`) | **622.03** | **1.000×** | **337.1 MB/s** |
| `A_direct` (`Scan + MTF + Non-Open + Diag + Pinned Open + Direct 1L`) | 850.66 | 1.368× | 246.5 MB/s |
| `B_anchor_k8` (`... + 8L Anchor Contract + Reduced Direct Emit`) | 974.61 | 1.567× | 215.2 MB/s |
| `B_anchor_l8` (`LIMIT=8 ... + 8L Anchor Contract + Reduced Direct Emit`) | 983.13 | 1.581× | 213.3 MB/s |
| `C_anchor_tape` (`... + Export #3053 Tape + Cursor Eval`) | 1,045.62 | 1.681× | 200.6 MB/s |
| `R_ref_tape_full` (`Scan + MTF + Non-Open + Ref #3053 Build + Cursor Eval`) | 16,180.68 | 26.013× | 13.0 MB/s |

## Reproduction

From repository root with pinned `wikidata.bz2` (built from `origin/bench-data` `windows/wikidata-20261019` via `bench/wikidata.py build`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):

```sh
P=research/composition-probes/diag-counts-anchor-islands
python3 "$P/build.py"
target/diag-counts-anchor-islands/bin/test_exact /path/to/wikidata.bz2
taskset -c 0 target/diag-counts-anchor-islands/bin/driver /path/to/wikidata.bz2 "$P/results" --census
taskset -c 0 target/diag-counts-anchor-islands/bin/driver /path/to/wikidata.bz2 "$P/results" --bench 7
taskset -c 0 target/diag-counts-anchor-islands/bin/driver /path/to/wikidata.bz2 "$P/results" --rescue 7
python3 "$P/analyze.py"
```

## Files

- `PROTOCOL.md`: frozen initial protocol and prospective rescue amendment
- `diag_counts.rs`: `#![forbid(unsafe_code)]` diagonal-run quartet, extent, and sparse-count acquirer
- `anchor_islands.rs`: `#![forbid(unsafe_code)]` count-pinned Open, Pass-1-fused diagonal capture, K-lane anchor contraction (initial & `ANCHOR_BIT`-tagged), reduced-cycle direct emitter, and `#3053` Tape+Cursor exporter
- `build.py`: isolated scratch-directory overlay builder
- `test_exact.rs`: exhaustive 27,222-word, synthetic, malformed, and 431-block Wikidata parity suite
- `driver.rs`, `analyze.py`: Stage 1 census, Stage 2 7-round benchmark, Rescue 1 & 2 benchmark, and analysis
- `results/{census_blocks.tsv,census_sweep.tsv,q1_rounds.tsv,q2_rounds.tsv,ledger_rounds.tsv,stage_dissection.tsv,ref_3053_build.tsv,rescue_rounds.tsv,rescue_stages.tsv}`: raw experimental receipts
