# Protocol: Equivariant Interior MTF + Zero-Revisit OutQ16 Settlement & Early-Packet Pipelining

- **Investigation:** `decoder-composition--equivariant-interior-mtf-outq`
- **Base commit:** `e0a024fd5c41d76ceeba93619af1cecf7bfdaf2d` (`origin/master`)
- **Mechanisms:** `equivariant-mtf-zero-revisit-outq`, `chunked-early-packet-equivariant-pipeline`
- **Safety contract:** `#![forbid(unsafe_code)]` across all new probe/overlay modules; zero modifications to repository `src/`.
- **Draws on:**
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1634-independent-carry.md` (Persistent I's open question on equivariant effects surviving unknown incoming MTF permutation without revisiting occurrences)
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (early work-certificate availability in live vs supplied ordered decoding)
  - `research/composition-probes/tour-release`
  - `research/composition-probes/flat-spelling-tour-factorial`

## 1. Scientific Question

Suppose a bzip2 block's symbol (or move-word) stream is split into $P \ge 2$ contiguous interior segments $S_0, \dots, S_{P-1}$ available independently before preceding MTF states are known (carrying at most one pending RLE2 width word at each seam, as posed in Persistent I's 16:34 note):

1. **Exact Equivariant Algebra (Q1 — Constructive):** Which downstream OpenCells and RLE1/BWT objects survive unknown incoming MTF permutation $\sigma_k \in S_{256}$ and unknown left-seam RLE2 carry $(d_{k-1}, v_{k-1})$ with **zero per-occurrence revisit**? Specifically:
   - Exact RLE2 carry monoid $(d, v)$ at arbitrary mid-run cuts (including all-RUN segments and `LIMIT = 16` crossings at seams).
   - Zero-revisit `OutQ16` thin-run queue stitching via `d[i] = ((bcode << bits) + m_base_k + (ep_rel << 16)) + lo` (exact bit-for-bit identity under $m_{\text{base},k} + m_{\text{rel}} < 2^{\text{bits}}$), settling $\sigma_k$ in $O(256)$ by permuting only the 256 slot-queue heads and `thin[0..256]` counts.
   - Exact `orig_ptr` resolution (including interior thin rows, seam runs, and thick-strip splits with zero segment replay).
   - Exact $O(n_{\text{thick}})$ settlement for thick strips ($w > 16$, ~5–8% of runs) and exact `w >= 4` RLE1 count-site equivariance census.
2. **Paid Single-Thread & Memory Trade-off (Q2 — Chunk Fragmentation vs Zero-Revisit):** Across $P \in \{2, 4, 8\}$ and segment `OutQ16` chunk capacities $C \in \{64, 128, 256, 512, 1008\}$ (plus an adaptive two-tier small-inline + chunked queue variant if fragmentation dominates), what is the paid CPU, seam-settlement time, `OutQ16` memory/overflow fragmentation, and wiring cost of:
   - **`Seq-Stock`** — unmodified shipped `runs::front` + `OpenCells::try_run_with` (`OutQ16` `C=1008/1024`),
   - **`Seq-Fold`** — shipped `mtf-fold` (`FoldSink` direct MTF -> `OutQ16`, zero `runs` record materialisation),
   - **`EQ-Relabel`** — split equivariant MTF emitting local `(slot, w)` records, then revisiting every record to relabel `slot -> σ_k[slot]` before `OpenCells`,
   - **`EQ-ZeroRevisit`** — split equivariant MTF pushing thin runs directly into per-slot local `OutQ16` chunks with `O(256)` seam settlement and offset-added zero-revisit wiring into unchanged `OpenCells` (`endpoint::induced`, `bands`, `lanes::walk`, `rle1`, `crc32`),
   - **`EQ-Par(P)`** — executing the $P$ equivariant segments in parallel across $T=2$ threads on our 2-vCPU VM (and pricing $P$-way parallel CPU vs single-thread wall on large Open and non-Open blocks)?
3. **Live Early-Packet Streaming Composition (Q3 — Zero-Oracle End-to-End):** When a live Huffman scanner publishes fixed-size symbol packets (`K ∈ {8192, 16384, 32768}` symbols) immediately as they are decoded — **before the block's full symbol inventory completes** — so a second thread executes `EQ-ZeroRevisit` concurrently with the rest of the block's Huffman scan (overlapping Huffman with MTF + `OutQ16` construction), what is the fully paid end-to-end wall latency, total CPU (`CLOCK_THREAD_CPUTIME_ID`), seam cost, and peak RSS (`VmHWM`) compared to monolithic `Huff -> Seq-Stock` and `Huff -> Seq-Fold` on single/few-block streams (`wikidata` full blocks, `text`, `random`, `records`, `runs`)?

## 2. Exactness & Malformed-Input Contract (Mandatory, Zero Tolerance)

Every arm and every $(P, C)$ configuration must pass **100% byte-for-byte parity** (full output SHA-256 + per-block CRC32 + exact `OpenCells` admission decision `(n, r, m, ns)`) against unmodified `mibz2::decode` and Python `bz2`:
- **Primary corpus:** Pinned `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 decoded bytes; 233 Open blocks + 198 non-Open/runt blocks).
- **Guard corpora:** Deterministic `text.bz2`, `random.bz2`, `records.bz2`, `runs.bz2`.
- **Adversarial & malformed edge suite (`test_edge`):**
  1. Cuts landing mid-`RUNA`/`RUNB` sequence (1, 2, 5, 15 digits across seam).
  2. Entire segment consisting of `RUNA`/`RUNB` only (`all_run = true`, chained across 2+ consecutive segments).
  3. Seam run crossing `LIMIT = 16` (`w_left <= 16, w_right <= 16, w_seam > 16`, and `w_seam == 16`, `w_seam == 17`).
  4. Seam run crossing `w >= 4` RLE1 count threshold (`w_left < 4, w_seam >= 4`).
  5. `orig_ptr` landing on: (a) interior thin row, (b) seam thin run, (c) seam thick run, (d) interior thick strip in segment $k^* > 0$ (testing zero-replay split at `m_split`).
  6. Non-injective `seq_to_unseq` synthetic block (verifying clean fallback to exact sequential parity).
  7. Malformed inputs: invalid symbol `>= alpha`, RLE2 run overflow (`d >= 22` / `w > max_len`), total block overflow (`n > max_len`), `orig_ptr >= n`, premature `EOB` in interior segment, missing `EOB`, truncated stream, corrupted block CRC — verifying exact left-to-right error parity with stock `mibz2`.

## 3. Measurement & Decision Rules (Frozen Before Data)

- **Host caveat:** All timing runs execute on a shared 2-vCPU cloud VM (`Intel Xeon @ 2.30 GHz`, `nproc = 2`). VM timings are **development diagnostics only**; never claim physical i9-10900K wall speedups from VM numbers. Report exact operation counts, chunk counts, overflow bytes, seam-settlement `ns`, `CLOCK_THREAD_CPUTIME_ID` CPU-ms, wall-ms, and `/proc/self/status` `VmHWM` KiB.
- **Paired protocol:** Interleaved round-robin across arms in one binary (`n = 5` balanced rounds after 1 warm-up pass, reporting medians and `[min, max]` / IQR ranges).
- **Pre-registered decision criteria:**
  - **D1 (Zero-Revisit Equivariance):** `EQ-ZeroRevisit` is **CONSTRUCTIVE PASS** iff 100% byte-/error-exact across all 431 Wikidata blocks + 4 guard corpora + all adversarial edge cases, seam settlement is `< 1.0%` of Open MTF+OutQ+Wire CPU, and `EQ-ZeroRevisit` beats `EQ-Relabel` on paid MTF+OutQ+Wire CPU at $P \in \{2, 4\}$.
  - **D2 (Fragmentation & Overhead Bound):** `EQ-ZeroRevisit` is **VIABLE FOR PARALLEL INTERIOR EXECUTION** iff at its best chunk size $C^*$, 1T total CPU overhead vs `Seq-Fold` is `<= 1.15x` (meaning $P \ge 2$ parallel interiors yield net wall speedup) and total `OutQ16` memory footprint stays `<= 1.25x` of monolithic `out` (`<= 0` or bounded overflow chunks). Otherwise record the exact fragmentation / wiring cost as a scoped obstruction.
  - **D3 (Live Early-Packet Pipelining):** `Live-Stream-EQ` (`Huff` thread + `EQ-ZeroRevisit` worker thread) is **LIVE OVERLAP PASS** iff it reduces end-to-end single-/few-block wall time by `>= 10%` vs monolithic `Huff -> Seq-Fold` while keeping total 2-thread CPU `<= 1.15x` and `VmHWM` within `+2 MiB`. Otherwise record the exact packet-granularity / synchronisation / fragmentation price.

## 4. Finite Budget

- Effort cap: `<= 2 hours` active wall time (respecting the swarm custody deadline `2026-12-12T18:39:52Z`).
- Zero workstation queue spend; zero edits to root `src/`.
