# Physical i9-10900K Qualification Handoff (`v0.5.41` → `C4`, 10 GB/s Investigation)

**Outcome, 31 December 2026: PASS.** The i9 run described below has been done, and C4 takes 0.9746 [0.9718, 0.9774] of the time on Wikidata x4 ([results/i9.md](results/i9.md)). The gain is smaller than the projection in section 1. What follows is the handoff as written before the run.

## 1. Adoption Recommendation (Proportionality & Evidence Boundary)

**Recommendation: QUALIFY `C4` ON PHYSICAL i9-10900K BEFORE ADOPTION (do not merge to `master` on VM evidence alone).**

- **What is proved locally (deterministic & verified)**:
  - **Working-set phase transition across the 2 MiB per-core L3 share**: In deterministic Valgrind Cachegrind (`2 MiB` L3-share vs `16 MiB` roomy L3), `C4` collapses the 2 MiB L3 write-allocate cliff by **`-60.8%` (`-545.5 MB/x4`)** on `wikidata.bz2` and **`-39.9%` (`-116.0 MB`)** on held-out `wikidata-h06.bz2`, cuts `2M` L3 read misses by **`-49.6%` to `-53.7%`**, cuts L1d read misses (`D1mr`) by **`-2.38%`** (`-920k` on `wikidata`), with near-zero compute/branch cost (`Ir +0.07%`, `Bcm +0.01%` on `wikidata`; `Bcm -0.16%` on `h06`).
  - **Multi-worker direct-claim hit rate**: With `State::ready_finish` frontier draining, `C4` achieves **`86.0%`** (`430/500`) direct-claim hit rate at 4 uncontended cores (up from `42.6%` before `ready_finish`), eliminating `~510–563` minor page faults and `~1.3–1.4 MiB` RSS at 4W (scaling to `~2,000` faults and `~8–10 MiB` RSS at 10W).
  - **4-core VM paired screen (`D` & `J`, 12 rounds)**: `wikidata-x4` `api_s` ratio `0.9719` (`D`) and `0.9655 [0.9350, 0.9926]` (`J`), with zero regressions across all 6 breadth guard corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`).
  - **Correctness & Safety**: All `407` unit tests, `20` integration tests, `1,700 / 1,700` differential `fresh_mutants` malformed-input parity checks, all 9 corpora × `[1, 2, 4, 10]` workers × `D`/`J`, feature-matrix builds, Clippy `-D warnings`, `rustfmt`, storage-effect quantale checks (`storage_check.py`), and B5 safety audit pass cleanly. Zero public API or fresh-output contract changes.
- **What requires physical i9-10900K verification**:
  - Cloud VM wall timings have a large shared L3 and hypervisor jitter; they cannot confirm the physical i9-10900K 10-core `uncore_imc` DRAM reduction or 10-worker direct-claim hit rate (`h ∈ [0.65, 0.86]` under 10 real physical cores).
- **Proportionality assessment**:
  - Code surface: `~310` net lines across `src/placed/contiguous.rs` (`#![forbid(unsafe_code)]`), `src/open.rs` (1 B5-audited `set_len` guarded by ownership-bound `(ptr, cap)` tag), `src/open/out_tail_tour.rs`, and `src/open/out_tail_tour/program.rs` (`#![forbid(unsafe_code)]`).
  - Projected physical i9 10T gain: **`-7.2 ms` (`108.05 → 100.82 ms`, `7.76 → 8.32 GB/s`, 95% CI `[97.55, 104.25 ms]`, `-3.5%` to `-9.7%`)**, closing **`~30%` of the `24.17 ms` gap to 10 GB/s**.
  - **Proportionality rule**: If the cooperative i9 run confirms `PASS` with pooled gain `>= 2.0%` (`<= 0.980`, `>= 2.2 ms`) and zero guard/RSS losses, `C4` is strongly proportional and ready for production PR. If pooled gain lands `< 1.0%` or fails either layout, archive `C4` cleanly as `STOP`.

---

## 2. How to Run the Physical i9 Qualification

Everything in `research/v0541-10gbs/i9/` is self-contained, SHA-256 pinned to exact `v0.5.41` (`d2afe93ac314b7350304925b22dec60a4200f924`) + `patches/c4-overlay-direct512-crc16k.patch`, and dry-validated (`validate.py --dry`). `bench/workstation-queue.txt` has **not** been modified.

1. **Dry-validate on any machine**:
   ```bash
   python3 research/v0541-10gbs/i9/validate.py --dry
   ```
2. **Admit to workstation queue (when owner approves queue slot)**:
   - The plan is `bench/cooperative/bench-v0541-c4-i9.json` (or run directly with `bench/coop_measure.py`) and add one line to `bench/workstation-queue.txt`.
   - Total budget: `4` batches × `32` rounds (`128` paired rounds = `16` balanced 8-round cycles across `stock-D`, `c4-D`, `stock-J`, `c4-J`) at `10` unrestricted threads on all 9 corpora (`3,000 s` total budget).
   - Recommended companion telemetry (optional follow-up): `12`-round `uncore_imc` DRAM read/write counter check on `wikidata-x4` to directly reconcile our `-0.45 GB` DRAM model prediction against hardware counters.
3. **Score the completed evidence directory**:
   ```bash
   python3 research/v0541-10gbs/i9/score.py <EVIDENCE_DIR> <PIN>
   ```

---

## 3. Honest Gap Accounting: What Remains After `C4` to Reach 10 GB/s (`83.88 ms`)

Even if `C4` hits its central i9 projection (`100.82 ms` / `8.32 GB/s`), **`16.94 ms` remain** to reach `10.0 GB/s` (`83.88 ms`). The reconciled v2 ledger (`ledger.py`) and post-`C2` Cachegrind attribution pin down **exactly** where those remaining milliseconds live:

| Post-`C4` Residual Bucket | Est. Wall (10T) | Dominant Mechanism | Plausible Next Structural Wave |
|---|---:|---|---|
| **4 KiB OS output first-touch (`sys` + user TLB/fault)** | `~21.6 ms` | `204,786` 4 KiB minor faults + `clear_page_erms` (`THP=[madvise]`) | Unreachable in user-space under current OS THP policy and fresh `Vec<u8>` contract (`owned-huge-first-touch` already STOPped `#274/#275`); only host THP=`always` or caller-reused buffer changes this |
| **`joined::Front` (`1.424 MiB` contiguous `shelf.queues` + `532M Ir`)** | `~16.0 ms` | Still `+69.0 MB` of `h06` `2M` L3 write cliff (`~470 MB/x4`!) because `256 × 2 KiB` stride queues overflow `2 MiB` alongside `edges` + `dst` | **Wave 2A**: Compact/smaller-stride chunked queues (`STRIDE=512` / `1 KiB` chunks in `joined::Dense`, cutting `shelf.queues` from `1.424 MiB` to `~0.75 MiB` so `queues + edges + dst < 1.7 MiB` fits completely inside 2 MiB L3!) |
| **`wire_fwd_edges` (`+78.4 MB` of `h06` `2M` L3 write cliff)** | `~4.2 ms` | Writes `442 KiB` `edges[..m]` after `induction`, evicting `queues` | Shrinks automatically with Wave 2A (`queues` fitting in L3) + fused seal-and-wire if `edges` write-back drops |
| **`induction` (`443M Ir`, `3.20M Bcm`)** | `~14.2 ms` | `FlatSliceElim` (`1.29M Bcm` on `h06`) + `position_nodes` / `project_gaps` (`949k Bcm` on `h06`) | **Wave 2B**: Branchless / predicate-flattened gap projection & BM8 elimination to attack the `3.20M` mispredict bottleneck |
| **`chase` (`9.47M` L2 read misses on `442 KiB` `edges`)** | `~12.5 ms` | Random 4-byte link chasing across `442 KiB > 256 KiB` L2 (`43.5%` of all L2 misses!) | **Wave 2C**: Compressed 24-bit/relative or tiled-bucket link layout that shrinks `edges` closer to 256 KiB L2 (note: `wired-link-encoding` `#278` and `wide-lane-chase` 12/16 `#187` are STOP; must be structurally distinct) |
| **`spelling` (`392.5M Ir`, `3.01M Bcm`)** | `~16.5 ms` | 1-code/iter `LONG` branch mispredicts + `839 MB` `dst` writes | `C3a` and `C3b` proved extra branches hurt severely; only branchless/masked SIMD spelling without new mispredicts can help |
| **Dependency span + host + `magic_scan` + `other`** | `~15.8 ms` | `candidates` join, `valid()`, `shrink_to_fit`, `magic_scan`, tiny blocks | Incremental (`~1–2 ms` ceiling without `#4113` parked lifecycle changes) |

**Bottom line**: Under the unchanged fresh-output `Vec<u8>` contract and 4 KiB OS pages, closing the full `24.17 ms` to `10.0 GB/s` requires stacking **three** distinct structural wins: `C4` (`~7 ms`), a `joined::Dense` queue-residency cut (`Wave 2A`, `~4–6 ms`), and major mispredict / L2-miss cuts in `induction` + `chase` (`Waves 2B/2C`, `~6–10 ms`). `C4` is the clean, verified, low-risk first pillar ready for physical i9 qualification today.
