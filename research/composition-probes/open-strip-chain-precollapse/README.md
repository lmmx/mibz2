# Pre-Build Strip-to-Strip Chain Collapse on Qbase (`open-strip-chain-precollapse`)

- **Investigation:** `decoder-composition--open-strip-chain-precollapse`
- **Mechanisms:** `strip-to-strip-exact-chain-precollapse`, `strip-endpoint-aligned-peel-precollapse`
- **Pinned baseline (`origin/master`):** `457d32c0b932e34f2824e72a2a30acda38edf4fe` (identical decoder source to `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b`, Qbase merged in #3612)
- **Frozen pre-data registration:** [`REGISTER.md`](REGISTER.md) at commit `94cf658e6f130e62eb7f1d35ddb9a98ae2622dd4`
- **Primary corpus:** Canonical `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) ×4 (`838,800,784` output bytes, `932` deferred-tour Open programs) through the direct contiguous Qbase `decode_parallel` route (`attempt_budget`, matching `#3622`).
- **Scope:** Staged VM copies only (`/tmp/oscp-stage/*`, `/tmp/oscp-diag/*`); zero edits to production `src/`, `Cargo.*`, workstation queue, or 0.5.33 release. All heavy builds and complete matched timing batches held `/tmp/mibz2-antigravity-1001-heavy.lock`.

## Executive Verdict

- **Primary mechanism `M1` (`strip-to-strip-exact-chain-precollapse`) & `M1_L12` (`M1` + `LIMIT=12`):** **DECISIVE STOP.**
  - **What work disappeared (`M1`, 233 Wikidata Open blocks, `raw/census_strip_chain.txt`):** One $O(ns)$ linear two-pointer scan over already-sorted `strips` and `image_order` finds `272,487 / 755,021` (`36.09%`) exact strip-to-strip matches (`to_y == from_x && w_y == w_x`). Collapsing exact chains into super-strips before node build (deleting closed cycles and merging adjacent domain/image gaps across deleted strips) eliminates **`-36.1%` strips**, **`-37.1%` total endpoint nodes (`7.21M -> 4.54M` on ×4)**, **`-20.4%` Rauzy steps (`10.68M -> 8.49M` on ×4)**, and **`-22.0%` `FlatSlice::put` calls**, saving **`-71.6 ms`** on 1-worker Wikidata ×4 (`elim -40.6 ms`, `seal -11.7 ms`, `wire -19.0 ms`).
  - **What it cost to remove it:** Discovery + chain pre-build cost **`+85.3 ms`** (`+0.102 ns/B`) on 1-worker Wikidata ×4 (clearing `3*ns` scratch words in `edges` tail, random `strips_raw[3*y]` reads in `image_order`, two-pass chain walk + scalar byte-by-byte `FlatSlice` copy), while `node_build` stayed flat (`102.4 -> 102.1 ms`) because dead strips still branch inside the `0..ns` pass. Net discovery cost (`+85.3 ms`) exceeded downstream savings (`-71.6 ms`).
  - **Complete decoder (`W=4`, `N=9` alternating fresh-subprocess matched rounds, `raw/matched_w4.jsonl`):** `M1` is neutral (`api 0.9967 [0.9645, 1.1382]`, `5/9` wins; `cpu 0.9941 [0.9847, 1.1476]`, `5/9` wins). `M1_L12` (skipping `-9.6%` retained links at `-25.4%` fewer nodes and `-3.7%` fewer steps than `Q`) regresses (`api 1.0528 [0.9871, 1.0866]`, `2/9`; `cpu 1.0392 [1.0031, 1.0577]`, `1/9`) because `FlatSlice` tape grows `+32%` (`32.91 -> 43.46 MB`) and `+23%` strips increase discovery/sealing/LONG-copy cost more than `-9.6%` links save.
  - **Why iterated endpoint-aligned peeling (`M2_FULL`) was not staged:** In the census (`raw/census_strip_chain.txt`), up to 64 rounds of re-sorting only lowered nodes from `62.9%` (`M1`) to `57.4%` (`M2_FULL`) — `M1` already captured `87%` of the node reduction in one zero-sort pass, and even its single pass cost `+85.3 ms`.
- **Ablation arm `P0` (`#3449` paired-gap with hoisted `v = a[y][1] >> 16` load inside `wx >= wy`, zero precollapse, on Qbase):** **WORKING PROTOTYPE (VM PASS under Rule 1, with explicit VM-ceiling caveat).**
  - Exact on `932/932` Wikidata ×4 programs (`838,800,784` B, `hash=7c8f9ec6c34a311e`, `malformed=11/11`) and `20,908/20,908` exhaustive binary/ternary arrow checks.
  - On 1-worker stage attribution (`raw/diag_w1.txt`): `0.00 ms` discovery cost, `build -25.1 ms` (`-24.5%`), `elim -13.2 ms` (`-5.0%`), `seal +9.5 ms` -> **`-28.7 ms` net induction (`-6.2%`, `-0.034 ns/B`)**.
  - On `W=4` `N=9` uninstrumented matched Qbase direct `decode_parallel` (`raw/matched_w4.jsonl`): **`717.20 vs 757.67 ms` (`0.9483 [0.9337, 0.9839]`, `8/9` wins)**, CPU `2812.27 vs 2978.37 ms` (`0.9532 [0.9338, 1.0063]`, `7/9` wins), `VmHWM 1.0000x`.
  - **Honest `#3622` falsifier caveat:** The `W=4` `-166 ms` CPU (`-5.2%` API) drop exceeds the `W=1` `-28.7 ms` pure induction delta (~`1%` of total call), reflecting VM cache/TLB or codegen layout sensitivity rather than `-5%` pure work removal. Do not claim `-5%` transfers to i9 without a physical i9 paired screen (and do not add gains across mechanisms).

## 1. Pre-Timing Structural Census (233 Wikidata Open Blocks, `raw/census_strip_chain.txt`)

| Variant | `m` (links) | Strips `ns` | Dom gaps | Img gaps | Total nodes | Rauzy steps | `FlatSlice::put` | `FlatSlice` MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `Q` (`L=16` stock) | `26,567,581` (100%) | `755,021` (100%) | `544,612` | `503,341` | `1,802,974` (100%) | `2,668,970` (100%) | `1,647,746` (100%) | `32.91` |
| **`M1` (`L=16` exact chains)** | `26,567,581` (100%) | **`482,534` (63.9%)** | `350,079` | `301,330` | **`1,133,943` (62.9%)** | **`2,123,725` (79.6%)** | **`1,285,185` (78.0%)** | `31.87` |
| `M2_FULL` (`L=16` 64-round peel) | `26,567,581` (100%) | `455,744` (60.4%) | `329,636` | `249,020` | `1,034,400` (57.4%) | `1,808,018` (67.7%) | `926,775` (56.2%) | `32.43` |
| `L=12` stock | `24,023,630` (90.4%) | `931,753` (123.4%) | — | — | `2,180,287` (120.9%) | `3,255,677` (122.0%) | — | `45.03` |
| **`M1_L12` (`L=12` + M1)** | **`24,023,630` (90.4%)** | — | — | — | **`1,345,507` (74.6%)** | **`2,570,140` (96.3%)** | — | `43.46` |
| `M1_L8` (`L=8` + M1) | `20,390,399` (76.7%) | — | — | — | `1,714,362` (95.1%) | `3,368,669` (126.2%) | — | `67.43` |

## 2. Exactness & Safety Verification (Rule 0 — 100% PASS)

- **Zero new `unsafe`:** All overlays (`M1`, `P0`, `M1P`, `M1_L12`) are 100% safe Rust and use zero extra heap allocation (reusing the dead `RULE * most` tail of `edges`).
- **Exhaustive small-column arrow oracle:** `20,908 / 20,908` binary ($n \le 8$) and ternary ($n \le 5$) column/mark/limit cases passed with `0` mismatches for exact chain collapse, iterated endpoint-aligned peeling, and `M1` composed with `#3449` paired-gap.
- **Full-corpus Wikidata ×4 & malformed parity:** All 5 staged Qbase direct binaries (`Q`, `M1`, `P0`, `M1P`, `M1_L12`) verified `VERIFY_OK` on `838,800,784` output bytes (`hash=7c8f9ec6c34a311e`, exact byte match against serial `mibz2::decode`) at both `W=4` (`used=4`) and `W=1` (`used=1`), plus `11/11` malformed-input `ErrorKind` parity cases.

## 3. Matched Full-Buffer Qbase Direct Results (`W=4`, `N=9`, `raw/matched_w4.jsonl`)

Uninstrumented separate release binaries, alternating order per round, fresh subprocess per measurement, locked under `/tmp/mibz2-antigravity-1001-heavy.lock` (binary digests in `raw/manifest_w4.json`):

| Arm | API median (ms) | API ratio [95% CI] (wins) | CPU median (ms) | CPU ratio [95% CI] (wins) | `VmHWM` ratio | Verdict |
|---|---:|---|---:|---|---:|---|
| **`Q` (CTRL)** | `757.67` | `1.0000` | `2978.37` | `1.0000` | `1.0000x` | control |
| **`M1`** | `769.88` | `0.9967 [0.9645, 1.1382]` (5/9) | `2988.33` | `0.9941 [0.9847, 1.1476]` (5/9) | `0.9984x` | **STOP (neutral)** |
| **`P0`** | **`717.20`** | **`0.9483 [0.9337, 0.9839]` (8/9)** | **`2812.27`** | **`0.9532 [0.9338, 1.0063]` (7/9)** | **`1.0000x`** | **VM PASS (caveated)** |
| **`M1P`** | `727.76` | `0.9740 [0.9109, 1.0647]` (6/9) | `2878.36` | `0.9786 [0.9463, 1.0230]` (6/9) | `0.9987x` | slower than `P0` |
| **`M1_L12`** | `787.04` | `1.0528 [0.9871, 1.0866]` (2/9) | `3079.16` | `1.0392 [1.0031, 1.0577]` (1/9) | `1.0002x` | **STOP (regresses)** |

(Three partial `W=1` rounds before command timeout in `raw/matched_w1.jsonl` agree directionally: `P0` beats `Q` `3/3` rounds, `2750/2709/2753` vs `2767/3302/2792 ms`.)

## 4. Stage-by-Stage Attribution (`W=1`, 932 Deferred-Tour Programs, `raw/diag_w1.txt`)

Medians across 3 reps after warmup on Wikidata ×4 (`838,800,784` B):

| Stage (ms) | `Q` | `M1` | `M1 - Q` | `P0` | `P0 - Q` |
|---|---:|---:|---:|---:|---:|
| `nodes` | `7,211,896` | `4,535,772` | `-37.1%` | `7,211,896` | `0%` |
| `steps` | `10,675,880` | `8,494,900` | `-20.4%` | `10,675,880` | `0%` |
| `disc` (discovery + chain write) | `0.00` | `+85.28` | `+85.28` | `0.00` | `0.00` |
| `build` (node arena build) | `102.38` | `102.09` | `-0.29` | `77.31` | `-25.07` |
| `elim` (Rauzy elimination) | `262.15` | `221.58` | `-40.57` | `248.96` | `-13.19` |
| `seal` (bottom + sealing) | `102.43` | `90.70` | `-11.73` | `111.96` | `+9.53` |
| **Induction total** | **`466.96`** | **`499.65`** | **`+32.69`** | **`438.23`** | **`-28.73`** |
| `wire` | `115.77` | `96.79` | `-18.98` | `117.37` | `+1.60` |
| `edlen` | `26.42` | `25.79` | `-0.63` | `25.40` | `-1.02` |
| `chase` | `213.80` | `212.92` | `-0.88` | `216.70` | `+2.90` |
| `spell_crc` | `1087.29` | `1078.52` | `-8.77` | `1086.23` | `-1.06` |

## 5. Smallest Justified Next Experiment

1. **For pre-build strip-chain collapse:** **Do not pursue standalone post-Pass-1 strip-chain discovery.** The two-pointer discovery pass over `strips_raw` and `image_order` costs `~28 ns/strip` (`+85.3 ms` on ×4), exceeding the `-71.6 ms` downstream saving even though it removes `37.1%` of nodes and `20.4%` of Rauzy steps. Only a **zero-extra-pass** mechanism (e.g. skipping nodes during `hole_form` without random `strips_raw[3*y]` lookups or scratch arrays) could beat `0` discovery overhead.
2. **For `P0` (#3449 paired-gap with hoisted `v` load on Qbase):** Re-test `P0` (with `#3449`'s paired-gap `hole_form`/`hole_reduce`/`hole_release` plus our hoisted `v = a[y][1] >> 16` load inside `wx >= wy`) directly on the physical i9-10900K (after 0.5.33 ships) at 10 threads against Qbase, checking whether the `-28.7 ms` (`-6.2%` induction, `~1%` whole-call) work cut transfers cleanly without VM cache/codegen inflation.

## Reproduction

```sh
python3 research/composition-probes/open-strip-chain-precollapse/stage.py 457d32c0b932e34f2824e72a2a30acda38edf4fe P0 /tmp/oscp-stage/P0
(cd /tmp/oscp-stage/P0 && cargo build --release --example oscp)
/tmp/oscp-stage/P0/target/release/examples/oscp verify corpora/wikidata.bz2 4 4
python3 research/composition-probes/open-strip-chain-precollapse/run_matched.py \
  --stage-dir /tmp/oscp-stage --corpus corpora/wikidata.bz2 --copies 4 --workers 4 --rounds 9 \
  --arms Q,M1,P0,M1P,M1_L12 --out raw/matched_w4.jsonl --manifest raw/manifest_w4.json
python3 research/composition-probes/open-strip-chain-precollapse/analyse.py raw/matched_w4.jsonl Q
```
