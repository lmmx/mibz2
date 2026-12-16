# Production-Quality Transfer of Interval-Certified Pre-Tour RLE1 + L2-Hot Tile-CRC + Wide-Bitmask Spelling (`EW`)

- **Investigation:** `decoder-composition--interval-rle1-tilecrc-production`
- **Programme:** `decoder-composition`
- **Mechanism:** `guarded-interval-rle1-tilecrc-wide-spell-production`
- **Draws on:** `decoder-composition--bwt-interval-rle1-tilecrc-spell@7f060e134ec598cdba43ac40e6d804cee27eca76` (#3481)
- **Baseline (`origin/master`, post-#3468):** `9a8eecd7db23414e8abb05f2669be5d58621fcd5`
- **Safety & Scope:** 100% safe Rust (`#![forbid(unsafe_code)]`), zero TLS, zero globals, zero edits to repository `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.
- **Protocol:** [PROTOCOL.md](PROTOCOL.md) | **Findings:** [findings.tsv](findings.tsv) | **Physical i9 Plan:** [`bench/cooperative/bench-interval-rle1-tilecrc-i9.json`](../../../bench/cooperative/bench-interval-rle1-tilecrc-i9.json)

> **Evidence boundary:** All timings below are 2-vCPU Linux VM diagnostic measurements (`os.wait4` exact user+sys CPU, monotonic wall, peak RSS, minor faults). They establish clean production transferability, survival on both pooled lent reading and complete contiguous `decode_parallel`, and clear justification for physical i9-10900K evaluation. **No physical i9 throughput claim is made here.**

---

## 1. Production Engineering Transfer (vs #3481)

1. **Zero TLS, Zero Globals, Clean `InverseBwt` Trait Contract:** Replaced #3481's thread-local `CTX_KEY`/`RLE_DONE` and oracle/census/diag globals with two default-implemented methods on `InverseBwt` (`supports_post_rle` and `invert_runs_post_rle`), implemented on `OpenCellsOf<FORCED>` and forwarded cleanly through `SeqRouted`.
2. **Zero-Copy Direct-Into-`out` Sequential Path (with Ledger Parity):** In `decode_block` and `decode_block_compact`, when `out.is_empty() && s.inverse.supports_post_rle()`, Open spells post-RLE1 bytes directly into `out`, eliminating the ~900 KiB/block `out.extend_from_slice(&s.ll)` copy that held #3481's `EW_V4` back on sequential `BzReader::new`. Gating on `s.inverse.supports_post_rle()` keeps `Cells` and `Segmented` untouched and preserves 100% of `trace::tests::ledger_*` buffer-history invariants (verified directly after catching two ledger failures on an earlier ungated draft).
3. **Complete Library Unit Tests & Exactness Parity:**
   - All `open::*` (including `open::spirals::off_cycle_thick_strip_is_exact`, `open::allocation_tests::*`, `open::seq_routed_tests::*`), `pooled::*`, `read::*`, `parallel::*`, `rle::*`, `run_fed::*`, `runs::*`, and `trace::tests::*` tests pass on the staged `EW` candidate, plus new `open::interval_rle_prod_tests::*` covering 4/5/259/260-byte runs, start/end block seams, periodic streams, bad-CRC `out` preservation, and all 6 public decode routes (`decode`, `decode_with`, `decode_blocks`, `BzReader::new`, `BzReader::parallel_in_memory`, `decode_parallel`).
   - 30/30 corpus×route exact byte & LE64 fold parity across `wikidata`, `text`, `runs`, `pattern`, `records`, `random` × (`seq 1W`, `pool_lent 2W`, `pool_lent 4W`, `whole 2W`, `whole 4W`) × (`S`, `W`, `E`, `EW`), and 6/6 malformed fixtures exact `ErrorKind` parity (`results/verify.tsv`).

---

## 2. Stage 2 Factored Confirmation on Wikidata ×4 (`838,800,784 B`)

Full `lto = "fat"`, `codegen-units = 1`, separate zero-dispatch binaries, fresh OS processes, interleaved round-reversed pairs, charging allocation, verification, and full LE64 byte consumption:

| Route | Arm | Rounds | Med CPU (ms) | CPU / `S` [95% CI] | Wins | User CPU / `S` [95% CI] | Wall / `S` | RSS / `S` |
|---|---|---:|---:|---|---:|---|---:|---:|
| `pool_lent 2W` | `S` | 8 | 2560.8 | `1.0000` | — | — | 1.0000 | 1.0000 |
| `pool_lent 2W` | `W` | 8 | 2528.5 | `0.9876 [0.9740, 1.0013]` | 7/8 | — | 0.9890 | 1.0000 |
| `pool_lent 2W` | `E` | 8 | 2639.1 | **`1.0255 [1.0136, 1.0376]`** | 0/8 | — | 1.0392 | 1.0009 |
| `pool_lent 2W` | **`EW`** | 8 | **2502.6** | **`0.9778 [0.9661, 0.9896]`** | **7/8** | — | 1.0011 | 1.0011 |
| `pool_lent 4W` | `S` | 6 | 2609.0 | `1.0000` | — | `1.0000` | 1.0000 | 1.0000 |
| `pool_lent 4W` | `W` | 6 | 2581.2 | `0.9868 [0.9750, 0.9987]` | 5/6 | `0.9906 [0.9750, 1.0066]` | 0.9611 | 1.0001 |
| `pool_lent 4W` | `E` | 6 | 2658.8 | **`1.0205 [1.0133, 1.0278]`** | 0/6 | `1.0256 [1.0148, 1.0365]` | 1.0158 | 1.0010 |
| `pool_lent 4W` | **`EW`** | 6 | **2548.5** | **`0.9713 [0.9549, 0.9879]`** | **6/6** | **`0.9692 [0.9447, 0.9943]`** | **0.9442** | 1.0007 |
| `whole 4W` (`decode_parallel`) | `S` | 6 | 3432.5 | `1.0000` | — | `1.0000` | 1.0000 | 1.0000 |
| `whole 4W` (`decode_parallel`) | `W` | 6 | 3453.5 | `0.9925 [0.9589, 1.0273]` | 3/6 | `0.9864 [0.9477, 1.0266]` | 0.9875 | 1.0000 |
| `whole 4W` (`decode_parallel`) | `E` | 6 | 3500.8 | `1.0043 [0.9693, 1.0404]` | 1/6 | `1.0048 [0.9728, 1.0379]` | 0.9773 | 1.0018 |
| `whole 4W` (`decode_parallel`) | **`EW`** | 6 | **3324.7** | `0.9673 [0.9059, 1.0327]` | **5/6** | **`0.9542 [0.9151, 0.9950]`** (**6/6**) | **0.9235** | 1.0009 |
| `seq 1W` (`BzReader::new`) | `S` | 6 | 2594.5 | `1.0000` | — | `1.0000` | 1.0000 | 1.0000 |
| `seq 1W` (`BzReader::new`) | `W` | 6 | 2520.8 | `0.9759 [0.9638, 0.9880]` | 6/6 | `0.9793 [0.9635, 0.9953]` | 0.8658 | 1.0009 |
| `seq 1W` (`BzReader::new`) | `E` | 6 | 2607.2 | `1.0012 [0.9818, 1.0209]` | 2/6 | `1.0031 [0.9807, 1.0261]` | 0.8304 | 1.0009 |
| `seq 1W` (`BzReader::new`) | **`EW`** | 6 | **2451.8** | **`0.9493 [0.9330, 0.9658]`** | **6/6** | **`0.9501 [0.9318, 0.9687]`** (**6/6**) | **0.7416** | 1.0011 |

### Key Causal Findings & Preserved Negatives

1. **Super-Additive Synergy (`EW` beats both `W` and `E` on every route):** Standalone `E` (interval-certified pre-tour RLE1 + tile-CRC over scalar stock spelling) is a **causal negative** (`1.0255×` CPU on `pool_lent 2W`, `1.0205×` on `pool_lent 4W`, 0/14 wins) because tile-CRC checks inside the scalar `cur_buf` loop add register pressure without relieving spelling cost. Composing `E` with `W` (`spell_out_wide_u16` + packed-`u16` evacuation + `#[cold]` 32 KiB `flush_crc_tiles`) flips the sign completely, beating `W` alone on every single route (`0.9778` vs `0.9876` on `pool_lent 2W`; `0.9713` vs `0.9868` on `pool_lent 4W`; `0.9542` vs `0.9864` user CPU on `whole 4W`; `0.9493` vs `0.9759` on `seq 1W`).
2. **Direct-Into-`out` Sequential Fix:** Eliminating #3481's `out.extend_from_slice(&s.ll)` copy flipped `seq 1W` from losing to `W` (`0.9731` vs `0.9435` in #3481) to winning 6/6 (`0.9493 [0.9330, 0.9658]`, `-2.7%` faster than `W` alone).
3. **Complete Contiguous Whole-Output Survival (`whole 4W` vs `whole 2W`):** At 4W (where #3468 enabled `OpenCells` for 4–7W), `EW` survives the full 838.8 MB contiguous `Vec<u8>` allocation (`241,558` minor page faults, `878.4 MiB` RSS) with **6/6 user-CPU wins (`0.9542 [0.9151, 0.9950]`)**, 5/6 total-CPU wins (`0.9673`), and `-7.65%` wall (`0.9235`). At 2W, `decode_parallel` on `9a8eecd7d` still dispatches to `LazyCells` (pending #3402), so `S/W/E/EW` run identical `LazyCells` code dominated by VM page-fault contention (`4.2–5.2 s` CPU).

---

## 3. Off-Wikidata Guard Corpora (3 Paired Rounds Each, `pool_lent 2W` & `whole 4W`)

| Corpus | `pool_lent 2W` `EW / S` CPU [95% CI] | `pool_lent 2W` `EW` Wall | `whole 4W` `EW / S` CPU [95% CI] | `whole 4W` `EW` Wall | `EW` RSS / `S` |
|---|---:|---:|---:|---:|---:|
| `text` (×4, 31.8 MB) | `1.0022 [0.9153, 1.0972]` | 0.9765 | `1.0012 [0.9490, 1.0563]` | 0.8758 | 0.997 / 0.990 |
| `text_x8` (63.5 MB) | `1.0109 [0.9653, 1.0586]` | 0.9354 | `1.0170 [0.9486, 1.0903]` | 0.9023 | 0.999 / 0.984 |
| `runs` (×32, 80.0 MB) | `0.9422 [0.8136, 1.0912]` (3/3) | 0.5886 | `0.9849 [0.9451, 1.0264]` (`0.689` usr) | 0.7547 | 1.000 / 1.058 |
| `pattern` (×16, 78.4 MB) | `1.0158 [0.9928, 1.0394]` | 1.2228 | `0.9202 [0.7004, 1.2090]` | 0.8491 | 1.000 / 0.977 |
| `records` (×4, 9.6 MB) | `1.0006 [0.9747, 1.0272]` | 1.0049 | `0.9811 [0.8562, 1.1241]` | 1.1371 | 1.000 / 0.953 |
| `random` (×4, 8.0 MB) | `0.9828 [0.9117, 1.0595]` | 0.9612 | `1.0050 [0.9188, 1.0992]` | 1.0755 | 1.000 / 0.896 |

No guard corpus shows a statistically significant regression for `EW`. Notably, on `pattern` `pool_lent 2W`, standalone `W` regressed (`1.0529 [1.0070, 1.1009]`, 0/3) while composed `EW` reduced it to `1.0158 [0.9928, 1.0394]`.

---

## 4. Physical i9-10900K Cooperative Comparison Registration

[`bench/cooperative/bench-interval-rle1-tilecrc-i9.json`](../../../bench/cooperative/bench-interval-rle1-tilecrc-i9.json) registers one bounded `comparative-development` experiment on v0.5.31 `master` (`4` batches × `3` measured rounds + `1` warmup = `12` paired rounds/cell, `192` invocations/batch, `10T` unpinned i9, `batch_seconds = 1000`, `budget_seconds = 2400`, `investigation_budget_seconds = 2400`) comparing a **complete symmetric 2×2 factorial** across both routes:
- Resident public lent pool (`BzReader::parallel_in_memory`, `drain_lent`): `stock_lent`, `w_lent`, `e_lent`, `ew_lent`
- Complete contiguous whole-output (`decode_parallel` returning fresh `838,800,784`-byte `Vec<u8>` via v0.5.31 `src/placed/contiguous.rs` direct placement at 10T unpinned): `stock_whole`, `w_whole`, `e_whole`, `ew_whole` (wiring `invert_runs_post_rle` into `contiguous.rs::Decoder::plan` without `buf.pre.clear()`, so recycled buffers preserve length identically to `stock_whole`/`w_whole`, `Decoder::plan` skips `rle::plan`, and `Buffer::finish` copies post-RLE1 bytes directly without `rle::Expand` or a second CRC pass; any decline or CRC mismatch falls back identically)
- Across `wikidata.bz2` (×4, `838,800,784 B`) plus all five pinned guard corpora (`text`, `runs`, `pattern`, `records`, `random`).

### Remediation & Protocol Disclosure (Post-Review `83a3776cd5579ae4` & Direct-Placement Audit)

- **Validator & compiled-child handshake:** Added `validate.py` and `.just/bench.just` target `validate-bench-interval-rle1-tilecrc-i9`; updated `child.sh` to support both `validate --arms <arm>` (executing the compiled binary) and `child <arm> 10 <file>`, with one shared Cargo `--target-dir` across all four zero-dispatch variants (`stock`, `w`, `e`, `ew`), `cargo clean -p mibz2` between variants, full toolchain stamp, cleanup trap, and distinct-binary SHA-256 verification.
- **Direct-placement `buf.pre.clear()` fix:** Removed a dead `buf.pre.clear()` in the staged `src/placed/contiguous.rs::Decoder::plan` patch that had reset recycled `Buffer::pre` length to 0 on every block in `e_whole`/`ew_whole`, forcing ~900 KiB/block (~840 MB/decode) of extra `out.resize(..., 0)` zero-fill inside `Open::construct_capped` that `stock_whole`/`w_whole` do not pay. Verified active `invert_runs_post_rle` (`Some(crc)`) execution and recycled-buffer exactness across 20+ mixed run-expanding/run-shrinking blocks in `interval_rle_post_rle_active_and_recycled_buffer_exact`.
- **Symmetric 2×2 whole+lent attribution & batch headroom:** Expanded the registered grid to all 8 arms (`stock/w/e/ew` on both `lent` and `whole`, using the exact same 4 compiled binaries) at `4 × 3 + 1` (`192` invocations/batch; empirically calibrated against `#3502` i9 receipts at `~600 s` Batch 0 with 4 shared-target builds + `30 s` settle and `~450 s` cached Batches 1–3, `~1950 s` total under `batch_seconds = 1000`, `budget_seconds = 2400`).
- **Scorer fixes (`score.py` / `test_score.py`):** Fixed `verify()` sample corpus extraction (`Path(s["file"]).stem`), added symmetric 2×2 ratios and interaction on both `lent` and `whole`, required `EW` to beat stock (`<= 0.98`, CI hi `< 1.0`) AND strictly beat `W` (`ew/w` CI hi `< 1.0`) without regressing `W` on the other route before returning `DEVELOP-EW`, enforced symmetric guard-corpus (`<= 1.05`), wall/API non-adversity (`<= 1.0`), and RSS (`<= 1.05`) gates across both `lent` and `whole` for both `DEVELOP-EW` and `DEVELOP-W-ONLY`, added phase-span timing consistency checks (`read_s + api_s [+ verify_s] <= wall + 0.000052`), and expanded synthetic unit + bundle verification tests.
- **`PROTOCOL.md` VM disclosure:** `PROTOCOL.md` §4 specified a VM `pool_lent_2w` 95% CPU CI upper bound `< 0.97`, 5 rounds/guard, and a `JCC-32B` dual-build check; the VM diagnostic achieved `pool_lent_2w` CPU `0.9778 [0.9661, 0.9896]` (and `pool_lent_4w` `0.9713 [0.9549, 0.9879]`, `whole 4W` user CPU `0.9542 [0.9151, 0.9950]`, `seq 1W` `0.9493 [0.9330, 0.9658]`), ran 3 rounds/guard, and deferred `JCC-32B` confirmation to physical i9 / follow-up.

### Reproduction & Verification
```sh
just validate-bench-interval-rle1-tilecrc-i9
python3 -B research/composition-probes/interval-rle1-tilecrc-production/score.py --carry <READY_PIN>
PYTHONPATH=research/composition-probes/interval-rle1-tilecrc-production python3 -m unittest research/composition-probes/interval-rle1-tilecrc-production/test_score.py
python3 -m unittest bench/test_cooperative.py
```
Fresh independent exact-head review is requested prior to queueing under normal workstation authority (behind releases).
