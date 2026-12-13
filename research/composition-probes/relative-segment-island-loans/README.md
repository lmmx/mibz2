# Relative-Destination Multi-Anchor Segment Loans (`decoder-composition--relative-segment-island-loans`)

*Recovered and completed on `origin/master` (`878be5afb773`), building on preserved snapshot `5d5af65effea`. Zero edits to repository `src/`; all new modules are `#![forbid(unsafe_code)]`.*

## Question and context

PR #3053 / #3090 (`island-loans-i9`) established a low-traffic physical evaluation destination on the i9-10900K (44.18 ms preregistered P, 28.89 ms / 0.4515 GB DRAM exploratory C on 838.8 MB Wikidata ×4) by avoiding dense pre-RLE1 materialisation and dense `unrle`, while leaving dense acquisition unpaid (10.43 s for ×1 on this VM; 301.33 MB supplied programme for ×4). Subsequent #3178 (`deferred-placement`) established a physical i9 **SUPPORTED** strict reversal: coarse cuts (~193 pieces/block) make direct deferred placement free to the single reader (`W = 31.90 ms ≈ E = 31.75 ms`, `0.51 GB` IMC) and beat gathering (`J = 50.90 ms`) by 18.98 ms, whereas fine cuts (~9,000 pieces/block) cost the reader 184 ms — leaving open *"Whether an issuer can produce coarse cuts cheaply during acquisition."*

This investigation asks whether **constructively separating spelling, output extent, CRC-32, and final placement** directly inside paid 4-lane `OpenCells` inversion can bypass the 301 MB intermediate island programme and dense pre-RLE1 buffer altogether, delivering coarse zero-copy slice loans directly from acquisition without any separate construction pass.

## Verdict (frozen rules strictly applied)

- **Original frozen screen (`PROTOCOL.md` baseline on `878be5afb773`, `raw_run4_master_baseline.txt`):** **PARTIAL / NEGATIVE on the -15% post-construction / -5% full-decode bar.** `S1A` tied/edged shipped `B0` on 1W paid CPU (`0.9890x [0.9630, 1.0021]`) and beat `B0` on 2W wall (`475.16` vs `521.54 ms` x1; `1,884.07` vs `2,188.73 ms` x4), while `S1B` (`7,174 KiB` loan) and `S2` (gather) regressed (`1.0459x` and `1.0442x` CPU).
- **Frozen Appendix A rescue (`PROTOCOL.md` Appendix A pinned at `31d40522b` before code/timing, `raw_run5_rescue.txt`):** **PARTIAL (Verified Paid Capability + Quantified Obligation Ceiling).**
  - **`S1C_16K`** (4-byte clean-cut direct AVX2 `rle::unrle` + L1/L2-hot `crc::update_with` + zero-`memset` shared `loan.flat_arena` reuse + `16 KiB` coarse slabs + adjacent-chunk merging, zero new `unsafe`) beats shipped `B0` on **7/7 paired rounds** across all three exact thread-CPU metrics:
    - **Full 431-block 1W MTF-to-delivery CPU:** **`0.9524x [0.9397, 0.9694]`** (`515.36` vs `543.16 ms`, `-4.76%`, 7/7 wins; frozen PASS bar was `<= 0.9500`).
    - **233-Open-block 1W MTF-to-delivery CPU:** **`0.9681x [0.9457, 0.9794]`** (`507.82` vs `530.04 ms`, `-3.19%`, 7/7 wins).
    - **Zero-syscall isolated 233-Open post-construction CPU (`walk + RLE1 + CRC + fold`):** **`0.9607x [0.9540, 0.9710]`** (`290.70` vs `302.60 ms`, `-3.93%`, 7/7 wins; frozen PASS bar was `<= 0.8500`).
  - **Coarse deferred placement confirmed on paid decoding (answering #3178's open question):** `S1C_16K` delivers **`71.1` slices/Open-block** (`S1C_8K`: **`120.0` slices/Open-block**) — 2.7× coarser than #3178's `~193` free-reader threshold — at **`0 ms` extra acquisition** and **`0 MB` intermediate programme**, with **identical loan footprint to `B0`** (`1,762.0` vs `1,760.8 KiB`) and **`-63.5%` worker scratch** (`966.4` vs `2,645.4 KiB`, saving `1.68 MiB`/worker).
  - **Paid confirmation of #3178's `W` vs `J` gather reversal:** Gathering the exact same `S1C_8K` coarse pieces into a contiguous `Vec<u8>` (`S1C_8K_GATHER`) costs **`+19.19 ms` (+6.6%)** post-construction (`1.0268x` vs `B0`, `0/7`) and **`+28.51 ms` (+5.5%)** full 1W CPU (`1.0030x` vs `B0`), completely erasing `S1C_8K`'s paid win (`0.9623x`).
  - **Why post-construction did not reach `0.85x` (obligation ceiling):** Eliminating slab permute, backward tail-shift, separate `scratch_raw`, and cold dense `unrle` + `crc32` cuts post-walk off-core traffic by **`3.50×`** (`1,468 MB -> 419 MB` per ×1; `5.87 GB -> 1.68 GB` per ×4) and saves `11.9 ms` post-construction (`+16 ms` extra construction/cache-residency savings on full decode), but leaves the `~185 ms` 4-lane random pointer-chasing walk over `20.4M` retained Open edges intact.

## Exactness verification (`#![forbid(unsafe_code)]`)

All checks pass with zero warnings on `origin/master` (`878be5afb773`):

1. **Universal 5-state RLE1 coalescence (`coalesce.rs`):** Exhaustively verified across all ternary strings `n <= 8` (`9,540` coalesced prefixes, `973,080` full `(prev_in, run_in) × suffix` state checks). On real Wikidata (`3,728` Open segments across `233` blocks), **`0` non-coalescing segments**, `7,292` raw prefix bytes total (`0.0035%` of text), max prefix `5` bytes, `168` seam interactions resolved exactly.
2. **4-Byte clean-tail-cut direct-`unrle` lemma (`coalesce.rs::find_clean_tail_cut`):** Exhaustively verified across all ternary strings `n ∈ 5..=9` (`27,768` cuts, `194,376` suffix checks) plus `81` adversarial streaming checks (`aaaa`, `aaaaa`, `ccccaa`, `aaaabbbb`, `count=0/255`, `RunUnfinished`) across chunk sizes `5..16,384`. On real Wikidata: **`99.96%–99.98%` direct-`unrle` hit rate** (`14,753 / 14,759` on `S1C_16K`, `27,511 / 27,518` on `S1C_8K`, `53,085 / 53,098` on `S1C_4K`).
3. **Algebraic GF(2) `crc32_combine` & `CarryFold` (`crc_combine.rs`):** `10,000` random multi-split trials + zero-shift checks up to `70,000` bytes.
4. **Synthetic BWT differential suite (`test_exact.rs`):** `400` engaged runs exact against `Plain` BWT + `rle::unrle_scalar` + `crc32`, including periodic multi-cycle blocks, seam-heavy columns, and malformed `RunUnfinished` blocks across `S1A`, `S1B`, `S2`, `S1C_4K`, `S1C_8K`, `S1C_16K`, and `S1C_8K_GATHER`.
5. **Pinned Wikidata corpus (`target/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):**
   - ×1 (`431` blocks, `209,700,196` B): byte-for-byte match to Python `bz2.decompress` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), every block CRC-32, and every stream combined CRC-32 across all arms.
   - ×4 (`1,724` blocks, `838,800,784` B): exact fold `2207528678264994632` matching PR #3053 across all arms.

## Complete acquisition-to-delivery cost ledger (2-vCPU Xeon VM, Wikidata ×1 = 431 blocks, 209.7 MB)

*Common Huffman `scan_ms`: `103.08 ms` (rescue run) / `127.45 ms` (baseline run). All thread-CPU figures use Linux `/proc/thread-self/schedstat` (nanosecond on-CPU time, immune to host scheduling contention). Paired ratios are median `[Q1, Q3]` over 7 shuffled rounds after 1 warm round.*

### Appendix A rescue comparison (`raw_run5_rescue.txt`)

| Arm | 1W All-431 CPU (ms) | Ratio vs `B0` (wins) | 1W Open-233 CPU (ms) | Isolated Post-Const CPU (ms) | Post Ratio vs `B0` | 2W x1 Wall (ms) | 2W x4 Wall (ms) | Slices / Open Blk | Loan (KiB) | Worker Scratch (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`B0` (shipped)** | `543.16 [529.17, 549.43]` | `1.0000` | `530.04` | `302.60 [299.89, 303.94]` | `1.0000` | `903.02` | `2,173.51` | `1.0` (dense) | `1,760.8` | `2,645.4` |
| `S1A` (4K baseline) | `542.48 [525.40, 563.68]` | `0.9988` (4/7) | `532.71` | `303.86 [303.09, 306.67]` | `1.0107` (2/7) | `637.54` | `2,152.82` | `242.9` | `1,762.0` | `2,672.6` |
| `S1C_4K` (direct, 4K) | `529.48 [526.44, 532.73]` | `0.9756` (5/7) | `522.79` | `303.94 [303.81, 307.93]` | `1.0127` (1/7) | `789.82` | `2,174.39` | `217.1` | `1,762.0` | **`908.9`** |
| `S1C_8K` (direct, 8K) | `516.26 [507.92, 540.25]` | `0.9623 [0.9499, 0.9833]` (6/7) | `512.91` (`0.9695`, 7/7) | `291.87 [291.72, 299.56]` | `0.9733 [0.9638, 0.9871]` (7/7) | `586.79` | `2,118.89` | **`120.0`** | `1,762.0` | **`925.9`** |
| **`S1C_16K` (direct, 16K)** | **`515.36 [510.26, 516.56]`** | **`0.9524 [0.9397, 0.9694]` (7/7)** | **`507.82` (`0.9681`, 7/7)** | **`290.70 [287.88, 294.05]`** | **`0.9607 [0.9540, 0.9710]` (7/7)** | **`564.66`** (`0.8028`, 5/7) | **`2,108.41`** | **`71.1`** | **`1,762.0`** | **`966.4`** |
| `S1C_8K_GATHER` | `544.77 [531.25, 552.98]` | `1.0030` (3/7) | `537.97` | `311.06 [307.91, 311.61]` | `1.0268` (0/7) | `760.38` | `2,235.64` | `1.0` (gather) | `2,639.7` | `925.9` |

### Baseline & `island-loans-i9` reference context (`raw_run4_master_baseline.txt`)

| Arm | 1W All-431 CPU / Wall | Paid Acquisition | Eval + CRC + Fold | Programme / Loan Memory |
|---|---:|---:|---:|---:|
| `B0` (shipped Open + `unrle` + `crc32`) | `516.49 ms` CPU (`+127.45` scan) | `0 ms` extra | `~256–303 ms` post-const | `0 MB` prog; `1.76 MiB` loan + `2.65 MiB` scratch |
| `S1B` (16 per-seg `Vec`s, 16 slices/blk) | `533.94 ms` CPU (`1.0459x B0`) | `0 ms` extra | — | `7.17 MiB` loan (4.1× `B0` — L2/L3 blowup) |
| `S2` (`S1B` + gather) | `538.53 ms` CPU (`1.0442x B0`) | `0 ms` extra | — | `8.05 MiB` loan + `2.66 MiB` scratch |
| `I9_C` (`island-loans-i9` Arm C, same VM) | **`10,481.28 ms`** wall paid | **`10,434.50 ms`** (`Lap 9,361.5 + Tape 549.3 + Classify 470.7 + Attach 53.1`) | **`46.78 ms`** (1W) / `48.59 ms` (2W) | **`75.29 MB`** x1 (`301.33 MB` x4) logical programme |

### Which computational obligations disappeared vs remained?

| Obligation | `B0` (shipped) | `S1C_16K` (relative coarse slice loan) | Net effect |
|---|---|---|---|
| Dense pre-RLE1 block buffer (`scratch_raw`) | `~900 KiB` + `outq` `~900 KiB` (`2,645 KiB` total scratch) | Eliminated (`966 KiB` total scratch; shared warm `flat_arena`) | **`-63.5%` worker scratch** (`-15.1 MiB` across 9 i9 workers!) |
| In-place slab permutation + backward tail-shift | Full-block R+W (`~419 MB` per ×1) | **Disappeared** (`0 B`) | Eliminated |
| Separate dense `rle::unrle` & `crc32` cold passes | `~629 MB` R+W (`33.5 ms` CPU) | Fused in-walk L1/L2-hot (`0.14 ms` non-Open only) | **`3.50×` less off-core post-walk traffic** (`1,468 -> 419 MB` x1) |
| 301 MB supplied island programme & 10.4 s acquisition | Not used | **Bypassed** (`0 MB`, `0 ms`) | Eliminated |
| MTF/Runs + `OpenCells` construction | `~290–317 ms` | `~291–293 ms` (warmer cache saves `~15–18 ms`) | **Remains (~56% of paid CPU)** |
| 4-lane random pointer-chasing walk (`20.4M` Open edges) | `~185–210 ms` | `~185–205 ms` | **Remains (~36% of paid CPU)** |
| Ordered reader fold across coarse pieces | `1` slice/blk (`~6.7–7.9 ms`) | `71.1` slices/blk (`~6.6–8.6 ms`, zero gather) | **Zero reader penalty** (confirms #3178 on paid decode) |

## Next step / physical i9 handoff

No workstation queue run was dispatched here (within the VM exploration budget and zero-`src/` isolation contract). Because `S1C_16K` is **100% safe Rust (`#![forbid(unsafe_code)]`, zero B5 unsafe surface)**, already delivers a **7/7 `-4.76%` 1W paid CPU win on a 2-vCPU VM**, cuts per-worker scratch by **63.5%** (`23.8 MiB -> 8.7 MiB` at 9 workers — directly inside the i9-10900K's 20 MiB L3!), eliminates `~4.2 GB` of off-core post-walk traffic per ×4 call, and delivers **`71.1` coarse slices/block** (well inside #3178's free-reader regime), the natural bounded next step is:

1. Port `coalesce.rs` (`Coalescer` + `find_clean_tail_cut` + `process_clean_slab_direct`), `crc_combine.rs`, and `walk_rel_direct<16384>` behind a slice-loan reader path in a dedicated implementation/i9-screen claim,
2. Run one bounded paired i9-10900K comparison (`S1C_16K` slice-loan vs shipped `B0` at 1T and 9–10T unpinned on Wikidata ×4 + text/records guards) to measure how much the `15.1 MiB` L3 scratch reduction and `3.50×` off-core traffic drop amplify under 9-worker shared-L3 contention.

## Reproduction

```sh
python3 research/composition-probes/relative-segment-island-loans/build.py --test-only
python3 research/composition-probes/relative-segment-island-loans/build.py --rescue
python3 research/composition-probes/relative-segment-island-loans/build.py
```

Raw archived logs: `raw_run1.txt`, `raw_run2.txt`, `raw_run3_cpu.txt` (preserved prior run `5d5af65effea`), `raw_run4_master_baseline.txt` (master `878be5afb773` baseline + `I9_C`), `raw_run5_rescue.txt` (Appendix A rescue frozen at `31d40522b`).
