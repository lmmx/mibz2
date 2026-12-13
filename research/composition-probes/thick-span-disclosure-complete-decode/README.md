# Thick-Span Disclosure in the Complete BWT Decode

- **Investigation:** `decoder-composition--thick-span-disclosure-complete-decode`
- **Mechanism:** `thick-span-disclosure-exterior-composition`
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (frozen before data at `2a7752174`)
- **Draws on:**
  - `7f0f274ba071566975780c1eaa61e3af0d83e7ae:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md`
  - `aa2eacc94220aafe390de37b9636787ea7cb3898:research/synthesis/insert/README.md`
  - `aa2eacc94220aafe390de37b9636787ea7cb3898:research/synthesis/exterior/README.md`
  - `200186fd0234a0db12d90deb406c906b9c2b489a:docs/journal/2026-12-12-swarm-choices-after-persistent.md`
- **Verdicts under frozen decision rules:**
  - Stage-2b replacement (`LIMIT = 16`): **`NO-A6B-WIN` (SCOPED OBSTRUCTION)** — best rescue arm `TS-Fast-16` cuts faithful `TS-Ref-16` `A6b` by `-55.1%` (`556.85 -> 250.27 ms`), yet remains **`1.95×` slower** than shipped `Open-16` `A6b` (`128.03 ms`), **`1.32×` slower** on total `C+E` (`550.41 vs 417.50 ms`), and uses **`15.4×` more per-worker scratch memory** (`16.5 MiB` vs `1.07 MiB`).
  - Complete-decode replacement across thresholds (`LIMIT ∈ {4, 1, 0}`): **`EXTERIOR-OBSTRUCTION` (SCOPED OBSTRUCTION)** — `TS-Linked` loses to both `Open-16` (`2.22×`, `3.94×`, `6.47×–9.95×` on `C+E`) and matched `Open-L` at every threshold (`1.54×` at `L=4`, `1.49×` at `L=1`, `1.66×–2.56×` at `L=0`).
  - Physical i9 dispatch: **NOT WARRANTED** for single-insertion thick-span disclosure (the `Elim/Loop` alone is `2.51×` slower than `Open-16`'s `Elim/Loop` with `15.4×` larger working set, which worsens under 8–10 worker L3 contention).

## 1. Exactness, Guards, and `aa2eacc9` Count Replication

All probe code is `#![forbid(unsafe_code)]`, with zero changes to `src/` or shipped defaults. Every gate in [`PROTOCOL.md`](PROTOCOL.md) passed before timing ([`data/guards.txt`](data/guards.txt), [`data/audit.tsv`](data/audit.tsv)):

- **Pinned corpus:** `wikidata.bz2` reconstructed from `origin/bench-data` (`w00.bin..w11.bin`), verified exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks, 233 large Open blocks = 209,697,662 BWT rows).
- **431/431 exact BWT + CRC32 parity** across all 12 arms (`Open-{16,4,1,0}`, `TS-Ref-16`, `TS-Fast-16`, `TS-Linked-{16,4,1}`, `TS-BTree-16`, `TS-Linked-0-{DFS,Memo}`).
- **431/431 band-for-band structural identity** (`(f_end, l_dst, spelled_bytes)`): `Open-16 == TS-Ref-16 == TS-Fast-16 == TS-Linked-16 == TS-BTree-16`, `Open-4 == TS-Linked-4`, and `Open-1 == TS-Linked-1`.
- **Exact `aa2eacc9` count replication** on the 233 large blocks:
  - `LIMIT = 16` widest-first: `R = 755,021`, `m = 26,567,581`, `bands = 816,102`, `joins = 865,946`, `binary_products = 1,052,153`, `within_strip_feedback_strips = 4`, `TS-Ref prev_calls = 3,241,934` (`8,299,426` bitmap probes), `TS-Linked prev_calls = 1,510,042` (`3,909,308` probes), matched `Open-16` `steps = 2,668,970` / `rules = 1,647,746`.
  - `LIMIT = 0` widest-first: `R = 15,141,385` (15,141,602 maximal runs minus 233 primary singletons), `m = 233`, `bands = 233`, `joins = 15,886,785`, `binary_products = 19,387,720`, `within_strip_feedback_strips = 79`.
- **Synthetic, adversarial, and malformed-input guards:**
  - Exhaustive binary columns `n <= 8`: 69 valid single-cycle BWTs verified byte-exact at `LIMIT ∈ {0, 1}` (including `LIMIT = 0` DFS & Memo), 215 acyclic partial systems verified band-for-band across `TS-Ref == TS-Linked == TS-BTree`, and 293 cyclic partial systems refused identically with `Err(InternalCycle)`.
  - Feedback witnesses: `aa2eacc9` `n = 5` witness (`3` joins exact), width-100 single-strip shift-by-1 self-feedback (`100` joins exact), and 4-letter primitive `ladder` counterexample (`m = 20 -> 100`: `191 -> 4,462` joins, `23.4×` for `5×` `m`, confirming quadratic blowup and mandatory work guard).
  - **Periodic single-symbol finding:** Legal bzip2 all-`'A'` blocks (`n = 500`, 500 fixed points `f == l`) trigger `InternalCycle` (`i == j`) in thick-span disclosure (`3/3` cleanly refused at `p ∈ {0, 250, 499}`), whereas `Open`'s `endpoint.rs:434` drops self-loops and repeats the period. Any production disclosure constructor must either drop self-loops or fall back on periodic blocks.

## 2. Fully Paid Complete-Decode Timings (2-vCPU Xeon VM Diagnostic)

233 large Wikidata blocks (209,697,662 BWT rows), 1 warm-up + 5 interleaved repeats, single thread, Rust 1.99.1 (`data/bench.tsv`, `data/dissect.tsv`, `data/summary.txt`). Shared front-end `S0` (Huffman + MTF + RLE2 -> `Runs`) median = **128.25 ms** (Full `Open-16` `S0 + C + E + R` = **579.74 ms**).

| Arm | `A6a` (ms) | `A6b` (ms) | `A6c` (ms) | `A7` (ms) | `A8` (ms) | `C+E` (ms) | `C+E+R` (ms) | `A6b / O16` | `CE / O16` | Spread | Scratch (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`Open-16`** (control) | **72.74** | **128.03** | **23.25** | **192.81** | **34.00** | **417.50** | **451.49** | **1.00×** | **1.00×** | 1.051 | **1,094.4** |
| `TS-Ref-16` (faithful `aa2eacc9`) | 76.47 | 556.85 | 26.47 | 209.63 | 41.96 | 870.93 | 912.35 | 4.35× | 2.09× | 1.134 | 16,524.0 |
| **`TS-Fast-16`** (rescue) | 74.68 | **250.27** | 25.28 | 199.33 | 36.03 | **550.41** | **586.44** | **1.95×** | **1.32×** | 1.043 | 16,869.3 |
| `TS-Linked-16` (linked F/L) | 74.21 | 279.75 | 25.34 | 200.59 | 35.79 | 579.34 | 615.04 | 2.19× | 1.39× | 1.067 | 16,714.7 |
| `TS-BTree-16` (compact dir) | 74.96 | 751.26 | 26.77 | 203.25 | 39.88 | 1056.24 | 1096.12 | 5.87× | 2.53× | 1.260 | 2,763.9 |
| `Open-4` | 118.75 | 309.79 | 31.41 | 144.84 | 36.36 | 602.57 | 638.92 | 2.42× | 1.44× | 1.187 | 2,135.2 |
| `TS-Linked-4` | 137.78 | 600.44 | 33.02 | 154.15 | 41.70 | 925.81 | 968.44 | 4.69× | 2.22× | 1.244 | 17,756.0 |
| `Open-1` | 140.66 | 788.15 | 47.07 | 126.09 | 41.30 | 1105.25 | 1146.55 | 6.16× | 2.65× | 1.280 | 6,774.6 |
| `TS-Linked-1` | 156.41 | 1304.97 | 48.61 | 135.50 | 47.94 | 1646.27 | 1694.78 | 10.19× | 3.94× | 1.298 | 23,039.2 |
| `Open-0` | 117.92 | 1480.15 | 0.36 | 26.78 | 50.28 | 1624.97 | 1675.71 | 11.56× | 3.89× | 1.072 | 25,468.3 |
| `TS-Linked-0-DFS` | 137.33 | 1906.76 | **0.00** | 2110.09 | 54.43 | 4153.05 | 4207.48 | 14.89× | 9.95× | 1.179 | 31,884.6 |
| `TS-Linked-0-Memo` | 132.82 | 1785.48 | **0.00** | 780.54 | 47.49 | 2700.11 | 2747.60 | 13.95× | 6.47× | 1.044 | 33,921.6 |

### `A6b` Sub-Stage Dissection (Medians in ms, `data/dissect.tsv`)

| Arm | Prep / Width Sort | Dir Reset | Elim / Disclose Loop | `table()` Sort | Band Emit | Total `A6b` |
|---|---:|---:|---:|---:|---:|---:|
| **`Open-16`** | 22.85 | 0.00 | **61.23** | 0.00 | **41.87** | **128.03** |
| `TS-Ref-16` | 19.47 | 214.99 | 149.15 | 55.76 | 116.52 | 556.85 |
| **`TS-Fast-16`** | **8.28** | **8.69** | **153.55** | 28.22 | 51.88 | **250.27** |
| `TS-Linked-16` | 8.16 | 8.10 | 211.93 | **0.00** | 51.89 | 279.75 |
| `TS-BTree-16` | 12.22 | 29.31 | 659.47 | **0.00** | 51.71 | 751.26 |
| `Open-4` | 57.12 | 0.00 | 143.27 | 0.00 | 104.64 | 309.79 |
| `TS-Linked-4` | 14.06 | 10.02 | 433.01 | 0.00 | 140.05 | 600.44 |
| `Open-1` | 126.30 | 0.00 | 335.39 | 0.00 | 315.05 | 788.15 |
| `TS-Linked-1` | 27.80 | 11.27 | 865.82 | 0.00 | 398.68 | 1304.97 |
| `Open-0` | 252.92 | 0.00 | 822.46 | 0.00 | 364.50 | 1480.15 |

**Key micro-architectural insights from the dissection:**
1. **Why `TS-Fast-16` beats `TS-Linked-16` (`250.27` vs `279.75 ms`), yet still loses `1.95×` to `Open-16` (`128.03 ms`):**
   - `TS-Ref-16` spent `214.99 ms` in full `O(n)` directory clearing, `55.76 ms` in comparison `table()` sorts, and `116.52 ms` in unmemoized band spelling. Sparse-dirty reset (`8.69 ms`), O(R) bucket width sort (`8.28 ms`), 10-bit radix `table()` sort (`28.22 ms`), and memoized spelling (`51.88 ms`) cut `306.6 ms` (`-55.1%`).
   - Maintaining doubly-linked F/L lists (`TS-Linked-16`) eliminates `table()` sort (`28.22 -> 0.00 ms`) and eliminates all inner-loop `prev()` calls (`3.24M -> 1.51M`), **but** doubles vertex size (`16 -> 32 B`) and adds 4–6 random neighbor touches per split/join, costing `+58.4 ms` in `Elim/Loop` (`153.55 -> 211.93 ms`). Because `87.6%` of strips (`661,661 / 755,021`) finish in a single join, `TS-Fast-16` avoids linked lists entirely and reuses `trim`'s `(i, j)` for join 1.
   - **The irreducible bottleneck:** `TS-Fast-16`'s `Elim/Loop` alone (**`153.55 ms`**, `177.3 ns/join`, `203.4 ns/strip`) is **`2.51×` slower** than `Open-16`'s `Elim/Loop` (**`61.23 ms`**, `22.9 ns/step`, `81.1 ns/strip`) and exceeds `Open-16`'s **entire `A6b`** (`128.03 ms`). Trading `Open-16`'s `2.67M` O(1) tail-only linked-list hops inside an L2-resident arena (~100 KiB) for `1.73M` random-coordinate hierarchical bitmap queries + `1.68M` random `id[x]` splits across two `3.6 MiB` dense arrays loses by `2.5×`. Shrinking the directory into L2/L3 with `BTreeMap` (`TS-BTree-16`, `2.76 MiB`) worsens `Elim/Loop` to `659.47 ms` (`10.8×` `Open-16`).

## 3. What Thick-Span Disclosure Hands an Evaluator Without Expanding (`data/audit.tsv`)

| Metric (233 large Wikidata blocks, `n = 209,697,662`) | `LIMIT = 16` | `LIMIT = 4` | `LIMIT = 1` | `LIMIT = 0` |
|---|---:|---:|---:|---:|
| Thick strips `R` | 755,021 | 1,814,297 | 4,289,869 | 15,141,385 |
| Retained exterior rows `m` | 26,567,581 | 17,059,348 | 10,851,749 | 233 |
| Surviving response bands `B` (`empty` / `non-empty`) | 816,102 (447k / 369k) | 1,638,977 (898k / 741k) | 3,736,256 (1.94M / 1.79M) | 233 (0 / 233) |
| Widest-first joins `J` | 865,946 | 2,101,913 | 5,035,269 | 15,886,785 |
| Binary SLP rules (**100.0% live** at all thresholds!) | **1,052,153** | **2,574,230** | **5,665,936** | **19,387,720** |
| Shared binary rules (`in-degree >= 2`) | **183,794 (17.5%)** | **392,083 (15.2%)** | **755,265 (13.3%)** | **1,026,456 (5.3%)** |
| Distinct spelled band bytes | **11.24 MB** (48 KiB/blk) | 39.48 MB | 124.97 MB | 209.70 MB |
| Total expanded thick bytes in output | **183.13 MB** (87.3% `n`) | 192.64 MB (91.9%) | 198.85 MB (94.8%) | 209.70 MB (100%) |
| **Band-level reuse** (`expanded / distinct`) | **16.29×** | 4.88× | 1.59× | 1.00× |
| **SLP compression at band layer** (`distinct / rules`) | **10.69 B/rule** | 15.34 B/rule | 22.06 B/rule | 10.82 B/rule |
| **Total SLP compression at output** (`expanded / rules`) | **174.1 B/rule** | 74.8 B/rule | 35.1 B/rule | 10.82 B/rule |
| Naive DFS rule visits (per band once / full output) | 10.88M / 178.24M | 38.74M / 189.58M | 123.18M / 195.98M | 209.70M / 209.70M |
| Inline (`<16 B`) / Long (`>=16 B`) non-empty bands | 261,851 / 106,865 | 462,276 / 279,024 | 1,135,032 / 656,832 | 0 / 233 |

### Exact Unexpanded Interface & Accounting: Eliminated vs Moved vs Deferred vs Shared

1. **Exact object handed to an evaluator without expanding:**
   - **At `LIMIT > 0` (`16, 4, 1`):** `B` response bands `(l_rank, f_rank, width, word_id)` (ordered on F and L) + a binary SLP `Book` of `100%`-live rules (`1.05M` rules at `LIMIT = 16`, or `866k` ternary `(left, c, right)` joins) + the `m` exterior transitions in `outq`.
   - **At `LIMIT = 0`:** **1 SLP root per block** over `19.39M` binary rules (`15.89M` ternary joins) + `mark_byte`. Zero exterior queues, zero band table, zero `edges[0..m]`, zero exterior walk.
2. **Input-coordinate availability (structural constraint):**
   - Each thick strip `(l, f, w, c)` requires `f = first[c] + within_bucket_offset`, which depends on the block-wide histogram `all[0..256]` (unavailable until Pass 1 scans all runs). Widest-first ordering further requires all thick strips before the first disclosure. Thus **Pass 1 (`A6a`, 72.7 ms) cannot be eliminated or fused ahead of `first[c]`**.
3. **Classification of every cost:**
   - **Eliminated:** At `LIMIT = 16`, `1,803,024` interval-exchange steps (`-67.6%`) and `595,593` binary rules (`-36.1%`) relative to `Open-16`; zero passes or representations outside `A6b` disappear (`A6a`, `outq`, `A6c`, `edges`, `A7`, `A8` = `78%` of full decode are untouched). At `LIMIT = 0`, `outq`, `A6c` (`23.3 ms`), `edges[0..m]`, `table()` sorting, and `lanes::walk` (`192.8 ms`) are all genuinely eliminated.
   - **Moved:** At `LIMIT = 16`, eliminating `1.80M` O(1) linked-list steps moves work into `1.51M–1.73M` dynamic predecessor queries + `1.68M` random `id[x]` splits across `7.2 MiB` (`153.6 ms` vs `61.2 ms`, `2.51×` slower). At `LIMIT = 0`, eliminating `216.1 ms` of `A6c + A7` moves work into `30.28M` predecessor queries + `15.89M` splits (`1,785 ms` `A6b`).
   - **Deferred:** Deferring SLP spelling into evaluation hurts bytewise evaluators (`TS-Linked-0-DFS` `A7 = 2,110 ms` on `209.7M` DFS visits; `TS-Linked-0-Memo` `A7 = 781 ms` on `19.39M` rules + memo table). At `LIMIT = 16`, expanding the SLP once into flat `inline16` + `spelling` (`11.24 MB` = `48 KiB/block`, L2-resident!) is already cheap (`41.9 ms` in `Open-16`) and preserves the full `16.29×` band reuse without per-visit DAG traversal.
   - **Shared (quantified opportunity & boundary for next work):**
     - At `LIMIT = 16`, `1,052,153` rules represent `183.13 MB` of output (`174.1 B/rule`: `10.69×` DAG compression × `16.29×` band reuse).
     - At `LIMIT = 0`, `5.3%` shared rules (`1.03M` of `19.39M`) account for `90.8%` of DFS visits (`190.3M` of `209.7M`), which is why memoization cuts `A7` by `2.70×` (`2,110 -> 781 ms`), though construction (`1,785 ms`) alone already exceeds `Open-16`'s entire `C+E` by `4.28×`.
     - **Quantitative target for batched disclosure (next opportunity):** Batched simultaneous disclosure can beat `Open-16`'s `A6b` (`128.0 ms`) only if sequential scans eliminate BOTH the `7.2 MiB` random-access directory (`153.6 ms` `Elim/Loop`) AND the `28.2 ms` radix `table()` sort so `Sort + Elim/Loop < 80 ms` (`>= 2.0×` faster than `TS-Fast-16`), while keeping per-worker scratch near `Open`'s `~1 MiB`. Even then, `LIMIT = 16` leaves the `26.57M`-step exterior walk (`A6c + A7 = 216 ms`, `52%` of `C+E`) intact; substantial end-to-end wins require eliminating exterior walk work rather than only swapping `A6b`.

## 4. Reproduction

```bash
# 1. Extract pinned wikidata windows from origin/bench-data (from repo root):
mkdir -p target/wikidata-windows
git fetch origin bench-data && git archive FETCH_HEAD -- windows/wikidata-20261019 | tar -x -C target/wikidata-windows --strip-components=2

# 2. Build and run verification, unexpanded-interface audit, and 5-repeat benchmark:
cd research/composition-probes/thick-span-disclosure-complete-decode
cargo build --release
./target/release/thick-span-disclosure-complete-decode all
```

Raw outputs: [`data/guards.txt`](data/guards.txt), [`data/audit.tsv`](data/audit.tsv), [`data/bench.tsv`](data/bench.tsv), [`data/dissect.tsv`](data/dissect.tsv), [`data/summary.txt`](data/summary.txt), [`data/env.txt`](data/env.txt), [`data/SHA256SUMS`](data/SHA256SUMS).
