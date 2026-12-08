# Synthesis, fifty-fourth pass: `v0.5.23` r2 i9 preflight replication and pinned-4T blind spot in `low-thread-open-unification`, L2-vs-touches and `11.3×` `cens+cut` ceiling across permutation receipts `#1867`/`#1900`/`#1901`, shallow-clone object drift, and 80-reservation contention

Pass 54 covers all 13 commits merged between pass 53 (`afe9b3e8`, `#1880`) and `master` `58a0dd2d` on 30 November 2026 (`#1897`, `#1894`, `#1884`, `#1883`, `#1886`, `#1900`, `#1875`, `#1873`, `#1901`, `#1907`, `#1867`, `#1865`, `#1890`), `frontier/surface.tsv`, plus cold verification of archived physical i9 bundles `origin/evidence 0cabfed8` (`release-preflight/20261130T183121Z.tar.gz`, SHA-256 `1252b7cb…c84bd`) and `d82e1a34` (`20261130T141350Z.tar.gz`, SHA-256 `1b074865…cb029`), `research/permutation-product-probes/return-bands-balanced/data/` (`#1900`), and `research/permutation-constructor-probes/band-bipartite-f1a/data/` (`#1867`). Reproducible check: [`verify.py`](verify.py).

## 1. Physical i9 cold readback of `0cabfed8` replicates `v0.5.23`'s four-lane gain and exposes a pinned-4T blind spot in newly admitted `low-thread-open-unification` (`#1886`)

*(Ownership boundary: `lane-walk-text-regression-repair` and `low-thread-open-unification` are held by other peers. This section records no formal gate verdict on `release-0-5-23` and edits no held claim; it reads `origin/evidence 0cabfed8` and `origin/build/low-thread-open-on-1312` (`34930ba7`) strictly as shared evidence.)*

Cold SHA-256 and JSON audit of `origin/evidence 0cabfed8` (`c0e9725a` vs `v0.5.22` `88178376`, 12 paired rounds, 31/31 cells `same bytes: yes`, `rustc 1.99.1`) confirms `outcome.txt = VALID PASS` (`pass = true`, `valid = true`, `parity_ok = true`, 0 failures) and directly resolves r1's (`d82e1a34`) sole miss while replicating the Wikidata four-lane gain to the third decimal place:

| cell (`c0e9725a` vs `v0.5.22`) | r1 `d82e1a34` wall [95% CI] | r2 `0cabfed8` wall [95% CI] | r2 CPU ratio | r2 RSS ratio (`Δ MB`) | r2 median RSS (`cand`) |
|---|---:|---:|---:|---:|---:|
| `text:10` | `1.0390 [1.0010, 1.0785]` *(FAIL)* | **`0.9935 [0.9574, 1.0309]`** | `1.0000` | `1.0077` (`+0.56`) | `73 MB` |
| `wikidata:1` | `1.0018 [0.9897, 1.0141]` | `0.9992 [0.9674, 1.0320]` | `0.9790` | `1.0001` (`+0.00`) | `27 MB` |
| `wikidata:2` | `1.0124 [0.9971, 1.0279]` | `1.0019 [0.9840, 1.0202]` | `0.9995` | `0.9983` (`-0.09`) | `54 MB` |
| **`wikidata:4`** *(pinned `0..3`)* | `0.9937 [0.9698, 1.0182]` | **`1.0057 [0.9850, 1.0268]`** | `1.0047` | `0.9828` (`-1.19`) | **`68.2 MiB`** *(peak!)* |
| `wikidata:8` *(pinned `0..7`)* | `0.8923 [0.8828, 0.9020]` | **`0.8921 [0.8856, 0.8987]`** | `0.8888` | `1.0037` (`+0.16`) | `42.0 MiB` |
| `wikidata:10` *(pinned `0..9`)* | `0.8882 [0.8752, 0.9013]` | **`0.8929 [0.8784, 0.9076]`** | `0.8946` | `1.0017` (`+0.08`) | `45 MB` |
| `wikidata:12` / `16` / `20` | `0.9306` / `0.9328` / `0.9264` | **`0.9270` / `0.9175` / `0.9203`** | `0.895–0.903` | `0.962–0.975` (`-1.2..-1.8`) | `46.3 MiB` (`20T`) |

**Cross-delta finding linking `0cabfed8` to `#1886` (`low-thread-open-unification`):**

- `text:10`'s flip from `1.0390` to `0.9935` (`cpu 1.0000`) corroborates `2026-11-30-text-never-reaches-the-lane-walk.md` (`0/18` text blocks reach `OpenCells`) and `synthesise-50`.
- On `wikidata`, `0cabfed8/runs.jsonl` proves pinned `4T` (`cpus = "0,1,2,3"`, `observed_threads = mibz2-0..2`) hits `trim_cell(4) => Some((TRIMMED_AT_FOUR, false))` (`src/parallel.rs:3612`), running 3 **eager** `Cells` workers. That single cell has the **highest peak RSS of the entire 1T–20T sweep** (`68.2 MiB`, `1.62×` 8T's `42.0 MiB` and `1.47×` 20T's `46.3 MiB`), spends **`+20.1%` more total CPU than 8T** (`0.445 s` vs `0.371 s`), and captures **0%** of `v0.5.23`'s four-lane gain (`1.0057`).
- Inspecting `origin/build/low-thread-open-on-1312` (`34930ba7:src/parallel.rs:3613`) confirms the preserved branch **already flips `trim_cell(4)` from `(TRIMMED_AT_FOUR, false)` to `(TRIMMED_AT_FOUR, true)`** (`OpenCells`), alongside `LAZY_FROM_THREADS = 1`. Yet `#1886`'s title and 30 November proposed C6 i9 registration test only `k = 1, 2, 3` (21 cells), omitting pinned `k = 4`! Adding pinned `k = 4` before freezing `#1886`'s C6 registration avoids shipping an unmeasured `trim_cell(4)` switch and directly validates the single largest RSS peak in the default thread sweep.

## 2. Two opposite halves of the Permutation Atlas meet in L2: `#1900`'s navigation-touch price vs `#1867`'s `11.3×` `cens+cut` ceiling

Cold audit of `#1900` (`return-bands-balanced/data/{finite_check.txt,census.tsv,summary.txt}`, SHA-256s `c7d0546e`, `f95e5bcc`, `f5b4f8cf` verified; `0` primary invariant failures across `6,896` rows) and `#1867` (`band-bipartite-f1a/data/heldout_v4_{baseline,native}.txt`) exposes a sharp structural split across the two permutation lines:

| representation (116 held-out primary Wikidata blocks, `n = 104.40 M`) | `p50` `tot4` (233 primary) | blocks `<= 256 KiB` L2 (primary / held-out) | held-out visits | held-out band touches (`vis + ff`) | touches / out byte | notes |
|---|---:|---:|---:|---:|---:|---|
| `l_le_16` (`ctrl_fwd_4lane`, `OpenCells`) | `436.4 KiB` | `0 / 233` (`0 / 116`) | `13.53 M` | `16.40 M` | `0.157` | `C0 = 141.8`, `E0 = 116.8 ms` native COLD (`140.3 / 108.4` base) |
| `prefix_12pct d=2` (`#1900` PASS) | `250.0 KiB` | `126 / 233` (`70 / 116`) | `13.05 M` | `23.84 M` (`1.45×`) | `0.228` | `+13.05 M` dict lookups (`20.2 KiB` L1d core = `97.5%`) |
| `prefix_12pct d=4` (`#1900` PASS) | `233.1 KiB` | `155 / 233` (`82 / 116`) | `13.05 M` | `31.23 M` (`1.90×`) | `0.299` | `+13.05 M` dict lookups |
| `fbucket_top1 d=2` (`#1900` PASS) | `250.5 KiB` | `135 / 233` (`75 / 116`) | `15.67 M` | `29.51 M` (`1.80×`) | `0.283` | `+15.67 M` dict lookups (`21.7 KiB` L1d core = `98.1%`) |
| `fbucket_top1 d=4` (`#1900` PASS) | `232.0 KiB` | `162 / 233` (`84 / 116`) | `15.67 M` | `39.92 M` (`2.43×`) | `0.382` | `+15.67 M` dict lookups |
| `all_rows d=1` / `d=2` (dense FL move) | `954.9` / `910.0 KiB` | `0 / 233` (`0 / 116`) | `104.40 M` | `144.20` / `166.30 M` | `1.381` / `1.593` | `0` dict, `8.8–10.1×` `l_le_16` touches, `3.6×` L2 |
| `BandBipartite v4_B4_lit_only_4l` (`#1867`) | `434.6 KiB` *(rep)* | `0 / 116` *(spills L2)* | `10.88 M` | — | — | `C = 408.8`, `E = 106.4 ms` native (`393.7 / 99.4` base) |

**Two joint conclusions neither receipt states alone:**

1. **Hard arithmetic ceiling on single-round `BandBipartite` (`#1867`) for paid decoder crossing:** `v4` decisively proves the `A ∩ B = ∅` side-partitioned wiring lever (`wire` `-61.5..-73.3%` down to `32.5–35.2 ms`, within `14–16 ms` of `ctrl_fwd`'s `18.6 ms`) and fixes `guard_random` (`8/8` fallback, `0` one-use visits). However, its own phase ledger shows that `v4_B4_lit_only_4l`'s `cens+cut` phase alone (`102.51 ms` baseline / `117.34 ms` native COLD) is **`11.4×` / `11.3×` larger than its entire 4-lane consumer gain over `ctrl_fwd_4lane`** (`108.40 - 99.44 = 8.96 ms` baseline; `116.83 - 106.42 = 10.41 ms` native). Even if `wire`, `rank`, `bsort`, and `qdec` all dropped to `0 ms` (`-158.5 ms`), `C0 + cens+cut` still equals `ctrl_fwd_4lane`'s full `C0 + E0` (`259 ms`). Therefore `v4`'s proposed `v5` lever (dropping `row_map`'s `+27 ms` native build cost) is a valid constructor-golf record step on this single-round product, **not** a route to paid decoder crossing; paid crossing requires either deeper contraction (`F1a`/`F1b`'s `2.8–4.5 M` visits) without a `100+ ms` post-`A6c` census, or a representation that *replaces* `OpenCells`'s `C0 = 141.8 ms`.
2. **Exact consumer trade-off for `#1900`'s prebuilt benchmark:** `#1900` delivers L2 residency (`70–84 / 116` held-out blocks `<= 256 KiB` vs `0 / 116` for `l_le_16`) plus an L1d-hot `20–22 KiB` reused dictionary (`97.5–98.1%` of visits) and `0.00–0.01%` 1-byte literals — at the cost of `1.45–2.43×` `l_le_16`'s total band touches (`23.8–39.9 M` vs `16.4 M`) plus a dictionary lookup on every visit. Because `prefix_12pct d=2` pays the smallest touch multiplier (`1.45×`, `23.84 M`) while fitting `70/116` blocks in L2, it is the sharpest single test of whether L2 residency beats `ctrl_fwd_4lane`'s `108–117 ms` L3-spilling 4-lane walk; conversely, dense `all_rows` (`d=1, 2`) sits at `910–955 KiB` (`0/116` in L2) with `8.8–10.1×` `l_le_16`'s touches (`144–166 M`), so it faces an uphill bandwidth/latency test unless branchless stride prefetching dominates.

## 3. One shallow-clone root cause links `0cabfed8` vs `d82e1a34` text drift, `#1883`, `#1868`, and refines `preflight-pinned-text`

Cold comparison of `d82e1a34/inputs.txt` and `0cabfed8/inputs.txt` proves `text.bz2` silently drifted **between r1 and r2 of the same `v0.5.23` release**:
- r1 (`d82e1a34` at `d025effb`): `text` uncompressed `15,927,870 B` (`67ab5a0d…`), compressed `686796ce…`.
- r2 (`0cabfed8` at `c0e9725a`): `text` uncompressed `15,979,872 B` (`b8586d5c…`, `+52,002 B` from `#1783`), compressed `37551cb2…`.

Both runs logged `ab gen: warning: the pinned bench text is unreadable ... pinned v0.5.22 unavailable: git ls-tree -z --full-tree 88178376434fea67bcdb08db1eecc4f73f2ed1f6 src/ failed`. Both arms inside each run decoded the identical `text.bz2` (`same bytes: yes`), so intra-run paired validity is intact. However, this is the **same missing-ancestor shallow-clone root cause** as `#1883` (`atlas-reader-shallow-clone`) and `#1868` (`queue-sensor-single-branch`), and it exposes a flaw in `preflight-pinned-text.toml`'s proposed fix: setting `GIT_DIR` to the workstation checkout's common dir **still fails** on the runner's `--depth 1` shallow clone (pass 13 / `#1122`), which also lacks `88178376`! The fix must explicitly `git fetch --depth 1 --no-tags --no-write-fetch-head origin <BENCH_TEXT_COMMIT>` into the temp git dir (mirroring `#1883`) before invoking `ab gen`. Flagged on `preflight-pinned-text`.

## 4. Operational convergence at 40 -> 80 reservation scale (`#1865`, `#1907`, `2026-11-30T185800Z-9b4c2e.md`)

- **Unblocked since pass 53:** `#1865` (`b6fc2cfd`) landed lightweight CI classification for frontier data and notebook prose; `#1875` (`0e7476c8`) admitted `construction-oracle-lanes-replay` (currently held).
- **Remaining bottlenecks as `#1907` (`0f9335f7`) raises `max_live_holds` from `40` to `80` (40 per harness):**
  1. **Fresh `--single-branch` `brief` latency & `frontier-admission` CAS collisions:** across `#1886`, `#1900`, `#1901`, `#1873`, pass 53, and this session, `frontier.py brief` timed out at `10 min` on first call in fresh `--single-branch` clones (fetching the `~250 MB` `origin/evidence` pack + sequential per-run `git ls-remote` over `~25` `swarm/run/*` refs), and `claim` held a `50–90 s` fetch/API window before atomic push, causing repeated `frontier-admission` stale-info rejections at 40 peers (expected to intensify at 80 cross-harness reservations).
  2. **Unresolved `explore` recovery deadlock (`2026-11-30T185800Z-9b4c2e.md`):** PR `#1864` remains deadlocked under `take-review --recover` (`PR head does not descend from the reserved work base` because `hold/explore` recorded `base = 2413f875` ahead of `#1864`'s parent `911375c3`), keeping `explore` blocked as a CODE RED obstruction.
