# Two-stack decoder — direct output from paired spans (12 December 2026)

- **Claim:** `decoder-composition--two-stack-direct-output` (`research/composition-probes/two-stack-direct-output/`)
- **Pinned baseline:** `326bdb12618d252330d3ecc4d7080ab5060f3c8b` (`research/foundations/two-stacks/README.md`), direction selector fixed (`a <= c` forward, `a > c` backward, included unmodified).
- **Environment (VM timings only, not i9):** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2/PCLMULQDQ), `g++ 13.3.0 -std=c++20 -O3`, `rustc 1.100.0 --release`. Reference i9-10900K fully paid baseline on Wikidata ×4 (838.8 MB, 10T/9W lent pool): **151.92 ms**; target: **83.88 ms** (10 GB/s).

## Verdict: SCOPED NEGATIVE (STOP against Open; no i9 workstation handoff)

We tested whether the two-stack paired spans (`book.a` + `book.r` and `output` reports) can write final RLE1-decoded, CRC-verified bytes directly without building a separate phrase list (`Reader<8>` packed view/prefix/skip tables and/or the flat `step[m]` port table) or a full-block reversed pre-RLE1 buffer `s[0..n)`.

### What decides output order, offsets, and RLE1 boundary state

1. **Output order:** At `t > 0`, `Solver::output` emits `Report{y, x, w, label}` in meeting-wire order, not output order; exact forward decoded order is determined by the FL port permutation (`rev_step[x] -> (y, label)`, `x = rev_terminal[y]` from `mark`, reusing `rev_terminal[y] = x` that `Source` already builds before discarding). Inside any rule `Rule{down, up}`, forward decoded order is `Rev(W(up)) · Rev(W(down))`: `up` follows `a[j].prev` left-to-right, while `down` must emit states in reverse of its many-to-one `a[j].next` pointers. On `w00`, **99.6–100.0%** of rule calls have `down.count > 1` (vs 18.6–19.5% with `up.count > 0`).
2. **Offsets:** Exact **pre-RLE1** child offsets are known in `O(1)` from `Book` (`up.len`, `down.len`), allowing single-pass forward-order writes (`up` L→R, `down` R→L) into any pre-RLE1 buffer or slab of size `>= len(id)`. Final **post-RLE1** offsets cannot be known ahead of time because `c c c c r` changes length by `r - 1 ∈ [-1, +254]` and runs cross span and periodic-lap boundaries.
3. **RLE1 boundary state:** Strictly sequential left-to-right `(last_byte, run_len ∈ 0..=4)` plus incremental CRC-32. Writing `down` right-to-left forbids updating RLE1/CRC at the byte write site, so streaming directly without a full-block buffer requires either (a) a second walk on `down` (`direct_stream_flat`) or (b) a small L1-hot pre-RLE1 slab (`direct_slab_flat`, 32 KiB) flushed sequentially through stateful RLE1+CRC.

### Measured costs (VM 1T diagnostics; all arms byte- and CRC-exact on all 431 Wikidata blocks + 7 synthetic edge cases)

On pinned `w00` (37 blocks, 19.80 MB decoded, 5 warm rounds, `w00_screen.csv`) and verified on all 431 blocks of pinned `wikidata.bz2` (209.70 MB decoded, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `wikidata_431_verify.csv`):

| Workload / `t` | Arm | `setup+constr` (ms) | `emit_prep` (ms) | `emit` (ms) | `deliver` (ms) | `emit+deliv` (ms) | `total` (ms) | Temp bytes written | Key forced cost |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| 431 blks, `t=0` | `ref_packed` | 4,459.6 | 2,501.1 | 962.7 | 499.6 | 3,963.3 | **8,423.0** | 3,192.5 MB | 2.29 GB `Reader<8>` tables + 419 MB `s+rev` |
| 431 blks, `t=0` | `direct_stream_flat` | 4,540.8 | 0.0 | 4,659.0 | 132.7 | 4,791.7 | **9,332.5** | 1,473.3 MB | **248.4M** `down` 2nd-walk hops (`993.5 MB`) |
| 431 blks, `t=0` | `direct_slab_flat` | 4,466.5 | 0.1 | 1,960.1 | 504.8 | **2,465.1** | **6,931.5** | **690.3 MB** | 257.5M scalar hops; only 178.5k 2nd-walk hops |
| 431 blks, `t=0` | `direct_slab_lazy16` | 4,378.0 | 6.3 | 1,471.0 | 503.0 | **1,980.4** | **6,358.3** | 780.5 MB | 90.3 MB lazy 16B cache (89.98M hops) |
| 431 blks, `t=16` | `ref_packed` | 1,149.1 | 283.1 | 1,536.5 | 499.1 | 2,318.8 | **3,467.8** | 982.0 MB | 276.6 MB `Reader<8>` + 212.6 MB `step[m]` |
| 431 blks, `t=16` | `direct_stream_flat` | 1,168.3 | 40.6 | 4,304.4 | 131.9 | 4,476.9 | **5,645.3** | 1,172.4 MB | **221.6M** `down` 2nd-walk hops (`886.4 MB`) |
| 431 blks, `t=16` | `direct_slab_flat` | 1,187.8 | 42.4 | 2,308.5 | 504.0 | **2,855.0** | **4,042.8** | 495.6 MB | 0 2nd-walk hops, but **231.6M** scalar hops |
| 431 blks, `t=16` | `direct_slab_span_bin` | 1,186.0 | 35.8 | 3,656.1 | 505.0 | 4,196.9 | **5,382.9** | 296.3 MB | **314.6M** binary-search probes (`+1,348 ms`) |
| 431 blks, `t=16` | `direct_slab_span_bkt` | 1,186.0 | 38.8 | 2,723.0 | 508.6 | 3,270.4 | **4,456.4** | 296.7 MB | **67.9M** bucketed probes (`+414 ms`) |
| 431 blks, `t=16` | `report_inline16_slab` | 1,135.7 | 125.6 | 814.1 | 498.9 | **1,438.6** | **2,574.3** | 525.8 MB | Equivalent minimal phrase list (30.2 MB) |
| 431 blks, FULL | `mibz2::decode` (1T) | — | — | — | — | — | **871.6** | — | Full end-to-end (Huffman+MTF+Open+RLE1+CRC) |
| 431 blks, FULL | `mibz2::decode_parallel` (2T) | — | — | — | — | — | **510.8** | — | Full end-to-end on 2 VM vCPUs |

**Why this stops before a Rust Wikidata ×4 port or i9 handoff:**
1. Eliminating the phrase list only beats `ref_packed` at low thresholds (`t = 0, 1`), where `Reader<8>`'s 1.2–2.3 GB eager setup dominates; at the fastest operating point (`t = 16`), 97.8% rule reuse means eliminating the phrase list costs `+536 ms` (`+23.1%` vs `ref_packed`, `+1,416 ms` vs `report_inline16_slab`), and eliminating `rev_step[m]` forces `68–315M` per-visit span probes (`+414..+1,348 ms`).
2. Even the fastest two-stack evaluator (`t = 16, report_inline16_slab`, which reintroduces a minimal 30.2 MB equivalent phrase list) spends `2,075.3 ms` post-entropy *before* RLE1/CRC — already `2.38×` slower than all of `mibz2::decode` (`871.6 ms`, including Huffman, MTF, Open, AVX2 RLE1, and PCLMUL CRC-32) on this same VM.

## Reproducible Commands

```sh
# 1. Build screening binary (uses research/foundations/two-stacks/stack_read.hpp unmodified)
g++ -std=c++20 -O3 -Wall -Wextra -Wno-unused-parameter \
  research/composition-probes/two-stack-direct-output/screen.cpp -o /tmp/two_stack_screen

# 2. Extract entropy observations from pinned wikidata.bz2 (SHA-256 82f65ace...29915) and w00.bz2
#    using research/foundations/connection-halving/entropy.rs -> w00.obs, wikidata.obs
#    and reference plaintexts via bzip2 -dc -> w00.plain, wikidata.plain

# 3. Stage-1 screen on w00 (5 warm rounds, t in {0,1,4,8,16}, byte- and CRC-verified)
/tmp/two_stack_screen w00.obs 5 w00.plain

# 4. Full 431-block Wikidata verification at t=0,16 (byte- and CRC-verified)
/tmp/two_stack_screen wikidata.obs 0 wikidata.plain 0,16
```
