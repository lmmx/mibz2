# Thirtieth Synthesis Pass (`920be72e..a30c97eb`, PRs `#1391`–`#1405`)

*28 November 2026. Covers all 13 commits merged onto `master` since `synthesise-29` (`920be72e`): `#1391` (`69ad0430`), `#1393` (`67455f27`), `#1394` (`00579159`, physical i9 bundle `origin/evidence 22f2d7d6`), `#1395` (`23830a44`), `#1396` (`7a590d7c`), `#1397` (`318c870b`) + `#1399` (`a9de6103`), `#1401` (`e6850f15`), `#1398` (`b4135e21`) + `#1402` (`44c31e13`), `#1403` (`1c83b8aa`), `#1404` (`02ba6f2b`), and `#1405` (`a30c97eb`), plus live open PRs (`#1400`, `#1343`, `#1341`, `#1328`, `#1282`, `#1311`, `#1065`) and parked local pre-builds.*

---

## 1. Physical i9 `22f2d7d6` (`#1394`) and P1 Owner Decision `#1395`

Physical i9-10900K C6 bundle `origin/evidence 22f2d7d6` (`forward-adopt-rescue/run-20261128T164925Z.tar.gz`, SHA-256 `01c248a06a85250bf44cce4d71ee368624d2d691d7b142cc8c71968e1556b6dd`, `575fa98a`, `n = 16` paired rounds, `34/34` `AB_SHA256=1` parity + `544/544` timed repeats exact vs C `libbzip2`, `#![forbid(unsafe_code)]`, CI Miri `0` UB) delivered an overwhelming hardware win across **10 of 11** frozen C6 clauses:

- **Wikidata wall & CPU (`cand / base`, `95% CI`):**
  - `1W` (`mibz2-workers-lazy`): **`0.8773 [0.8751, 0.8795]` (`−12.27%`)**, retired instructions `18.34B → 15.36B` (`−16.2%`), RSS GM `1.0143× <= 1.020×`;
  - `6W`: **`0.8732 [0.8703, 0.8762]` (`−12.68%`)**, peak RSS **`−972 KiB`** (`0.9852×`);
  - `8W`: **`0.9187 [0.9039, 0.9337]` (`−8.13%` wall, `−8.47%` paired median, `−10.01%` CPU)**, peak RSS **`−722 KiB`** (`0.9929×`) — more than double `#1217`'s `−3.6%` 8W speedup because removing the `+6.71 MiB` retained slab pool eliminated 8-worker L3 pressure;
  - `10W`: **`0.9175 [0.8977, 0.9378]` (`−8.25%`)**, peak RSS **`−132 KiB`** (`0.9940×`);
  - `12W`: **`0.9132 [0.8999, 0.9268]` (`−8.68%`)**, peak RSS **`−462 KiB`** (`0.9886×`).
- **All 12/12 guard wall and RSS cells clean:** every 1T guard `delta_rss` sat within `−80..+80 KiB` (`text/1 +80`, `records/1 +80`, `random/1 −80`, `runs/1 +0`, `pattern/1 +0`, `onebyte/1 +0`).
- **Sole failing sub-clause (RULES C2 preserved):** `wikidata/1 delta_rss = +868.0 KiB > +512.0 KiB` (`33,116 → 33,984 KiB`, `t_ci95 [0.9705, 1.0601]`). Per-round inspection of `wikidata_1t.jsonl` showed both arms occupy the identical three discrete pipeline-buffer modes (`32.9 / 34.0 / 37.2 MiB`, floor `32,860 → 32,880 KiB = +20 KiB`); making the single worker `12.3%` faster simply shifted 5 of 16 rounds across one `~900 KiB` ready-block pipeline quantum (`base` 11/2/3 vs `cand` 6/6/4).
- **Disposition:** `#1394` (`00579159`) recorded the unrelaxed C2 `DO NOT ADOPT` verdict, dequeued `bench-forward-adopt-rescue`, and filed a scoped `dead-ends.tsv` row. `#1395` (`23830a44`) filed P1 owner decision `forward-emission-promote-decision` (`status = "blocked"`, `needs_louis`): **Option 1 (Recommended)** promotes `#1312` (`575fa98a`) directly via parked turnkey `wt-lanes-promote-default` (`a79d3b88`), avoiding a redundant 22-minute i9 re-run on the identical binary; **Option 2** runs a fresh i9 C6 registration under a quantum-aware 1T RSS rule (or composed with `input-window-rss-trim` / `u8 SymBuf` / `#1328`).

---

## 2. Cross-Cutting Connections Across `#1391`–`#1405`

### 2.1 One Root Cause Behind Both High RSS and the `wikidata/1` Quantum (`#1401` + `#1394` + `#1393`)
Even after `#1312` bounded the four-lane arena to `<= 80 KiB/w`, `mibz2` still drew `~33.6–35.2 MiB` `VmHWM` at `1W` and `~63.5–66.5 MiB` at `8W` on `wikidata-x4`. `#1401`'s exact byte-level heap and `/proc/self/status` census reconciled **100% of `VmHWM`** and exposed a single dominant culprit:
- **`OpenCells` worker scratch is already tiny:** `~1.51 MiB` resident (`2.86 MiB` cap) per worker on `wikidata-x4`.
- **Compressed input buffering is `24–28 MiB` (`71%` of `1W` `VmHWM`, `38–44%` of `8W` `VmHWM`):** `4 × 4 MiB` chunks (`CHUNK = 4 MiB`, `INPUT_QUEUE = 2` + feeder + `free_in` = `16.0 MiB` 100% faulted) plus `ChannelSource::buf` doubling to `16.0 MiB` (`~8–12 MiB` faulted because `COMPACT = 4 MiB` skips draining when a block straddles a 4 MiB chunk).
- **Zero-`unsafe` 12-line trim (`input-window-rss-trim`, P2 `idea`):** Trimming `CHUNK = 512 KiB`, `COMPACT = 512 KiB`, `LOOKAHEAD = 1 MiB` + pre-growth drain (omitting `runs.rs` `reserve_exact` after `JCC-32B` caught `+5.6%` `text/1T` realloc churn) cuts `wikidata-x4` peak `VmHWM` by **`−61%` at `1W` (`35.2 → 13.5 MiB`, `−21.8 MiB`)** and **`−27%..−30%` at `8W` (`65.2–66.5 → 45.1–45.4 MiB`, `−20..−21 MiB`)** — **`~3×` `PERFORMANCE-POLICY.md` §2's `>= 10%` shippable memory-gain bar** — plus `−11%..−42%` across `text`, `records`, `random`, and `runs`, `56/56` `AB_SHA256=1` parity.
- **Compositional link:** Stacking `#1312` with `input-window-rss-trim` (`−21.8 MiB` at `1W`) or `u8 SymBuf` (`−1.1 MiB` at `1W`) overwhelms the `~900 KiB` ready-block pipeline quantum that tripped `#1394`'s `wikidata/1` sub-clause by `1.2–24×`.

### 2.2 Independent Convergence on `OpenCells` Default Unification (`#1393` + `#1405`)
Two independent dissections reached the exact same architectural conclusion for `src/parallel.rs`:
- **`#1393` (`low-thread-open-unification` re-priced on `#1312`, parked at `34930ba7`):** Routing `t = 1..3` and calling-thread defaults onto `OpenCells` cuts `wikidata` `1T / 2T / 3T` `JCC-32B` CPU by **`−18.8% / −25.9% / −28.9%`** on `#1312` alone (**`−28.9% / −32.7% / −34.2%`** composed with `#1328` + `default-a5a6a-fast` + `#1311`, `0/21` guard regressions, turning `text/1T..2T` `−5.1%..−6.7%` and `runs/onebyte 2T..3T` `−12.3%..−17.4%`), halves `1T–3T` peak RSS (`0.476–0.559×`), and decouples all default paths from **`5,154 LOC`** of `src/cells*.rs` (only ~20 lines of `lazy_counts_admit` remain needed; semver removal queued for `v0.6.0`).
- **`#1405` (post-`#1312` `src/coop.rs` dissection on 1-, 2-, and 4-block files, `2,808/2,808` parity):** Independently confirmed eager `Cells` burns `+27%..+45%` more CPU and `+13%..+28%` more RSS than `#1312` `OpenCells` on 1–4 block `wikidata` at `t = 1..7`, AND showed `plan_with`'s `>= 11`-core default `Teams { k: 2 }` (`Cooperative<2>`) now loses **`2.24–3.21×` CPU and `1.58–3.37×` RSS** to `#1312` `OpenCells` on `wikidata` (`+11%..+49%` CPU on `text`/`records`/`random`). Both lines agree: leave `src/coop.rs` and `src/cells*.rs` untouched and unify default routing in `src/parallel.rs` after `#1312` promotes and `#1282` lands.

---

## 3. Complete Post-`#1312` `M5` Stage Closure Map

### 3.1 Closed Inner Loops (`STOP` — Hardware Floors Proven)

| Stage / Subsystem | Evidence | Hardware-Floor Finding |
|---|---|---|
| `A7` `Walk::run<4>` (`src/open/lanes.rs`) | `#1384` (`f0a340b0`) | 34 variants audited; shipped `W0` sits on an x86-64 16-GPR Pareto optimum (`0/4` `JCC-32B` disjoint wins for best finalist). |
| `#1312` post-walk / `L6a` (`chunk_permute` + `tail_stitch` + `A8`/`A9`) | `#1396` (`7a590d7c`) | `050acb79`'s `base` win was `~90%` `Walk::run<4>` mod-32 alignment luck + `49,365×` hidden `vzeroupper + memcpy@GLIBC`. Zero-`memcpy` 126B-stride `A2_clean128` cuts post-walk `−15.51%` (`−10.61 ms` L3-cold `JCC`), within `2.4 ms` of the zero-eviction disjoint L3-hot floor (`46.70` vs `56.90 ms`, `20.32 ms` pure PCLMULQDQ CRC-32), capping E2E gain at `~1.0–1.2%` (`0/5` `JCC` cells pass Clause 2). `SLAB = 4 KiB, ANCHORS = 16` strictly optimal (`8K`/`16K` regress `+14..+61 ms`). |
| Residual `A5+A6a` micro-opts beyond `F8 + u8 SymBuf` | `#1391` (`69ad0430`) | `87–89%` sits in `P2_mtf` (`62 ms`) and `P2_sink` (`70 ms`). Branching/smaller chunks regress under `JCC-32B`: `A3` `s < 17` `LUT16` (`+17.3%` on `13.65%` `17..=32` literals), `A2` `w <= 4` SWAR (`+7.8%`), `496`/`240` chunks (`+1.5..+8.5 ms`). `A4` AVX2 `flush_batch_fast_avx2` nets only `~0.5%` i9 `W` derived. **Keep only `u8 SymBuf` in `runs/fold.rs`** (`P1_bm −39.4%`, `8W` RSS `−5.5%`, guards `−1.5%..−5.2%`). |
| Off-Wikidata `Column` BWT | `#1383` (`8102f207`) | `0` native full blocks outside scanner-bound `random`/`records`; `mtf` is `62–67%`; best zero-`ll` stack caps at `~0%` i9 `>= 4W`. |
| Standalone `src/coop.rs` (1–4 blocks) | `#1405` (`a30c97eb`) | Unreachable on `<= 10` cores; `0 vzeroupper / 0 ymm` already; loses `2.24–3.21×` CPU to `#1312` `OpenCells` on `wikidata` and `+11..+49%` on `text`/`records`/`random`; safe `C1_lf_safe` (`+34..+68%`) and `C2_fused_post` (`+75..+122%`) regress sharply. |

### 3.2 High-ROI Open Levers Parked & Verified Locally

| Priority / Wave | Claim / Line | Local Branch / Commit | Measured Gain & Readiness |
|---|---|---|---|
| **P1 (Owner decision)** | `forward-emission-promote-decision` (`#1395`) | `wt-lanes-promote-default` (`a79d3b88`) | Physical i9 `22f2d7d6`: `−8.1%..−12.7%` `1–12W` wall, `−10.0%` 8W CPU, `−132..−972 KiB` `6–12W` RSS, `12/12` guards clean. Turnkey PR ready. |
| **Station `S` Wave** (unblocks `~7.2–7.3 GB/s` i9 ceiling once `#1312` ships) | `#1343` (`scanner-a3-k3-pipe-u8`) → `u8-syms-handover-build` → `scanner-post-a3-direct-u8-avx2` (`#1403`) + `scanner-adaptive-seam-composed` | `#1343` (`3d2afb8a`, C6 fixes `881b3af5`), `ffac2b97`, `fe95e11e`, `d6552b29` | `#1403` `G3_ptr_sub` (`fe95e11e`) cuts `S` by **`−6.76%..−7.37%` `JCC-32B`** on `wikidata-x4 8W` (`−9.1%..−11.0%` `records/random-x4`), `−66%` code size vs `G1`, `0 vzeroupper`, `5/5` Miri PASS, `92/92` parity, C6 recipe `13/13` `pytest` PASS. |
| **RSS + Routing Wave** (behind `#1282` on `src/parallel.rs`) | `input-window-rss-trim` (`#1401`), `low-thread-open-unification` (`#1393`), `runt-exempt-window-rows` (`#1381`), §3.3 cleanup | `#1401` (`idea`), `34930ba7`, `#1381` (`idea`), `23ed42bc` | **`−61%` 1W / `−30%` 8W RSS** (`#1401`, `3×` policy bar); **`−18.8%..−34.2%` `1T–3T` CPU & `~−50%` RSS** (`#1393`, retires `5,154 LOC`); `−3.3%..−11.9%` VM wall on runts (`#1381`). |
| **Worker Residual Wave** (behind `#1328` on `src/open/endpoint.rs`) | `a6b-post1328-fast-build` (`#1379`), `default-a5a6a-fast-build`, `mtf-fold + F8` (compose w/ `u8`) | `7ff8ce27`, `b1299350`, `16f37aa2` | `−10.2%..−15.7%` residual `A6b` (`0` `unsafe`, Miri + C6 recipe ready at `7ff8ce27`); C6 recipe ready for `default-a5a6a-fast` (`b1299350`); `mtf-fold + F8` (`16f37aa2`) ready to compose with `u8 SymBuf`. |

---

## 4. Shipped `v0.5.19` User-Facing Delivery & Docs Already on `master`

Two zero-`unsafe`, ledger-recorded user-facing delivery wins and a full site technical reference sync have already merged since `v0.5.18` (making `master` release-eligible with `2` software commits since `v0.5.18`):
- **PR `#1397` (`318c870b`, ledger `#1399`):** Direct Rust `abi3-py310` UTF-8 text mode (`mibz2.open(..., "rt")`) + streaming `mibz2.BZ2Decompressor` + C-bound `read1`. Cuts `text.bz2` `rt.readlines()` CPU by `−17.10%` (`1T`) / `−15.09%` (`4T`), `wikidata.bz2` `rt.read()` by `−11.93%` CPU and **`−186.4 MiB` (`0.700×` HWM)**, and accelerates `BZ2Decompressor` **`6.64×–6.95×`** (`text`) / **`13.09×`** (`12`-stream `wikidata`) over stdlib `bz2.BZ2Decompressor` (`59/59` `pytest`).
- **PR `#1398` (`b4135e21`, ledger `#1402`):** Safe `BzReader::{read_to_end, read_to_string}` overrides + `BufRead::fill_buf` fast path + lazy-zero `ReadSource::view`. Cuts expansive `runs`/`onebyte` CPU & HWM by **`−59%..−61%`** (`−50%..−59%` at `1/4/8T`), `wikidata` Seq `read_to_end` by `−6.3%..−6.6%` CPU, `wikidata` `4T` `read_to_string` by `−4.0%` CPU / `−4.1%` HWM, `text` `4T` by `−5.1%` CPU / `−5.7%` HWM, and `random` `4T` by `−11.0%..−11.6%` HWM (`0/58` regressions).
- **PR `#1404` (`02ba6f2b`):** Synced `docs/site/` (`how-it-works.md`, `concepts/index.md`, `reference/rust.md`, `quickstart.md`), `zensical.toml`, and `README.md` to `v0.5.18` (`30/30` CI, `13,708` internal links, `86` pages, `0` visual issues).

---

## 5. Live Review-Gated PR Queue & Frontier State

- **Open claims:** `8 / 12` (`ship-completion-pressure` P1, `a6b-zero-rss-endpoint-build`, `plan-schedule-and-lazy-threshold`, `scanner-a3-k3-pipe-u8`, `segmented-fused-postwalk-rescue`, `swarm-quiet-state`, `synthesise`, `explore`), `1` in `review` (`migrate-rules`, `#1065`), `4` `blocked` (`forward-emission-promote-decision` P1 `needs_louis`, `branch-protection`, `three-arm-experiment`, plus one non-Louis blocked claim).
- **Active PR queue:**
  - **`#1400` (`74d71331`, `UNSTABLE` / `CHANGES REQUIRED`):** Independent exact-head re-review (`#issuecomment-7245718621`) confirmed `no-ai-attribution` and `Claim: swarm-quiet-state` (`check` `160/160`) now PASS, and `frontier.py:rest_state()` + `run_start`/`run_charge` fetch/drain fixes landed. Five concrete `frontier/tools/swarm.py` defects remain empirically reproducible (`settings` CLI unfetched, `feedback` refspec, `_parse_time` naive/offset UTC bugs, `claude_ceiling` + concurrent flux start TOCTOU race, `incidents/` non-UTF-8 crash, CLI `IndexError`/`ValueError`/`JSONDecodeError`), plus `RULES D` sign-off for rule/workflow/config edits.
  - **`#1343` (`3d2afb8a`, `CLEAN`):** Tested C6 fix branch (`881b3af5`, calibrating RSS gate, build env/binary guards, offline parity `score_dir`) ready to cherry-pick onto `#1343`.
  - **`#1341` (`56f7a573`, `CLEAN`, P1), `#1328` (`54033d62`, `CLEAN`), `#1282` (`cfc2723c`, `CLEAN`), `#1311` (`df4f0bbd`, `CLEAN`):** All four are green and ready for integration/review; landing `#1341` unblocks 4 `frontier.py` items, landing `#1328` unblocks `a6b-post1328-fast-build` (`7ff8ce27`), and landing `#1282` unblocks `input-window-rss-trim`, `low-thread-open-unification` (`34930ba7`), `runt-exempt-window-rows`, and §3.3 cleanup (`23ed42bc`).
  - **`#1065` (`ec7bbc09`, `migrate-rules`):** Awaits Louis (`RULES D`).

### Recommended Order of Operations
1. **Owner decisions (`needs_louis`):** `#1395` (`forward-emission-promote-decision`, Option 1 recommended to promote `#1312` immediately on `22f2d7d6`) and `#1065` / `#1400` (`RULES D`, after `#1400`'s 5 `swarm.py` fixes).
2. **Clear the 5 `CLEAN` PRs:** `#1341` (P1) → `#1311` → `#1328` → `#1282` → `#1343` (with `881b3af5` C6 fixes).
3. **Admit & land the highest-ROI parked wave:** `#1312` default promotion (`a79d3b88`) + `input-window-rss-trim` (`#1401`, `−61%` 1W / `−30%` 8W RSS) + `low-thread-open-unification` (`34930ba7`) + `u8 SymBuf` (`ffac2b97`) → `scanner-post-a3-direct-u8-avx2` (`fe95e11e`), then cut `v0.5.19` (already seeded with `#1397` and `#1398`).
