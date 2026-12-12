# Two-Stack Decoder — Direct Output Evaluation

- **Investigation:** `decoder-composition--two-stack-direct-output`
- **Mechanism:** `two-stack-span-direct-output`
- **Pinned starting point:** `326bdb12618d252330d3ecc4d7080ab5060f3c8b` (`research/foundations/two-stacks/README.md`)
- **Fixed invariant:** The two-stack direction selector (`a <= c` forward, `a > c` backward in `stacks::Round`) is completely unmodified (`#include "../../../research/foundations/two-stacks/stack_read.hpp"`), keeping output evaluation independent of any companion construction-selector experiment.
- **Hardware / build (all timings below are VM diagnostics, not i9 measurements):** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2/PCLMULQDQ), Linux, `g++ 13.3.0 -std=c++20 -O3`, `rustc 1.100.0 --release`. Reference i9-10900K fully paid baseline on Wikidata ×4 (838,800,784 decoded bytes, 10T/9W lent pool): **151.92 ms** (`v0.5.24`); research target: **83.88 ms** (10 GB/s).

## Verdict: SCOPED NEGATIVE (STOP against Open; no i9 candidate)

1. **Direct paired-span evaluation without a phrase list beats the unchanged `Reader<8>` two-stack writer at low thresholds (`t = 0, 1`) when batched in a 32 KiB L1-hot slab, cutting temporary bytes written by 71–78% and emission+delivery wall by 12–38%.**
2. **Pure streaming (`direct_stream_flat`) fails at every threshold (`+21%` to `+103%` slower on emission+delivery)** because `down` pointers run backwards relative to forward decoded text order and 99.6–100.0% of rule calls have `down.count > 1`, forcing **21.3–23.5M second-walk `down` hops** on `w00` (**221.6–248.4M** on full Wikidata, writing `886–993 MB` to `down_stack`).
3. **At the fastest two-stack operating point (`t = 16`, Open-style ports), eliminating the phrase list loses badly:**
   - Dropping `Reader<8>` while keeping the flat port table `rev_step[m]` (`direct_slab_flat`) cuts temporary bytes `-49.5%` (`495.6 MB` vs `982.0 MB` on 431 blocks) and eliminates all second-walk hops (`0` hops), yet is **`+23.1%` slower** on emission+delivery (`2,855.0 ms` vs `2,318.8 ms`) because 97.8% of rule visits are repeats of short rules (`len <= 16`) that scalar traversal re-walks across **231.62M wire hops** and **70.17M rule calls**.
   - Dropping `rev_step[m]` (`212.6 MB`) in favour of sorted `Report` spans (`13.3 MB`) forces a **per-visit span lookup** across 26.58M external visits: **314.65M binary-search probes** (`+1,348 ms` emission penalty) or **67.91M probes** even with a 256-slot bucket directory (`+414 ms` emission penalty).
   - Restoring a **minimal equivalent phrase list** (`report_inline16_slab`: expanding only the unique `Report` words once in forward order into `30.2 MB` of `inline16 + spelling`, plus `212.6 MB` `rev_step[m]`) cuts `emit_prep + emit` in half vs `direct_slab_flat` (`939.6 ms` vs `2,350.9 ms` on 431 blocks) and beats `ref_packed` by `-38.0%` on emission+delivery (`1,438.6 ms` vs `2,318.8 ms`).
4. **No two-stack direct-output arm approaches `mibz2` Open on this VM, so Stage-2 does not advance to a Wikidata ×4 Rust port or an i9 workstation queue handoff.** On all 431 blocks of `wikidata.bz2` (209,700,196 decoded bytes, 1T on this VM), full end-to-end `mibz2::decode` (including Huffman scanning, MTF, Open construction, 4-lane emission, AVX2 RLE1, PCLMUL CRC-32, and output allocation) takes **871.58 ms** (2T: **510.82 ms**). By contrast, post-entropy two-stack work alone (excluding Huffman and MTF) takes:
   - `t = 0, direct_slab_flat`: **6,931.5 ms** (`1,960.1 ms` emit alone = `2.25×` all of `mibz2::decode`; `4,079.7 ms` construct alone = `4.68×`).
   - `t = 16, direct_slab_flat`: **4,042.8 ms** (`2,308.5 ms` emit alone = `2.65×` all of `mibz2::decode`).
   - `t = 16, report_inline16_slab` (best overall, using an equivalent phrase list): **2,574.3 ms** (`2,075.3 ms` even before RLE1+CRC = `2.38×` all of `mibz2::decode`).

## Structural Analysis: Output Order, Offsets, and RLE1 Boundary State

1. **What decides output order:**
   - **Across external ports (`t > 0`, `m > 1`):** `Solver::output` emits `Report{y, x, w, label}` in meeting-wire order, not output order. Decoded output order is decided by the external port permutation on `[0, m)` starting at `mark`:
     - LF order (`x -> y = terminal[x] -> (x_next, label) = step[y]`) visits phrases in **reverse** decoded order (requiring full-block buffering and `reverse(s)`).
     - FL order (`x -> (y_prev, label) = rev_step[x] -> x_prev = rev_terminal[y_prev]`, starting at `x = mark`) visits phrases in **exact forward decoded order**. Notably, `Source` already computes `rev_terminal[y] = x` while scanning `list[0..255]` and previously discarded it via `terminal = move(rank)`.
     - At `t = 0` (`m = 1`), the single top-level report `output[0].label` contains the entire marked lap (`k` bytes; periodic blocks with `k < n` repeat the lap `n / k` times pre-RLE1).
   - **Inside a paired span `Rule{down, up}`:** In LF order, `W(id) = W(down) · Rev_states(W(up))`. Therefore in **forward decoded order** (`Rev(W(id))`):
     - `up` follows `a[j].prev` pointers **left-to-right** (natural pointer order).
     - `down` must emit states `f_{c-1}, ..., f_0` in **reverse** of its many-to-one `a[j].next` pointers. Because `next` is a functional graph (in-trees into sinks/cycles), there is no unique backward pointer on `down`.
     - Census on `w00`: **99.6–100.0%** of all rule calls have `down.count > 1`, while only **18.6–19.5%** have `up.count > 0`.
2. **What decides output offsets:**
   - **Pre-RLE1 offsets:** Already known in `O(1)` from `Book` (`up.len`, `down.len`, computed from tree potentials in `Round`). Inside any pre-RLE1 random-access buffer or slab of size `S >= len(id)`, `up` writes left-to-right from `dst` and `down` writes right-to-left from `dst + up.len + down.len` in **one pass** with zero reversal stack.
   - **Post-RLE1 (final) offsets:** Cannot be known from `Book` before evaluating all preceding pre-RLE1 bytes, because bzip2 RLE1 turns every 4-identical-byte run `c c c c r` into `4 + r` bytes (`-1` to `+254` bytes delta) and runs can straddle arbitrary span and lap boundaries.
3. **What decides RLE1 boundary state:**
   - Strictly sequential left-to-right state `(last_byte, run_len ∈ {0, 1, 2, 3, 4})` plus incremental `crc32`.
   - Writing `down` right-to-left prevents updating RLE1/CRC at the byte write site.
   - **Resolution via batched L1-hot 32 KiB slab (`direct_slab_flat`):** Every rule with `len <= 32 KiB` fills `slab[pos .. pos+len]` in one pass in forward decoded order (zero second walk), and slab flushes run sequential RLE1+CRC carrying only `(last_byte, run_len, crc32)` across slab boundaries. Only spine rules with `len > 32 KiB` (`52` rules on `w00` at `t=0`; `0` rules at `t >= 1`) ever touch `down_stack`.
4. **Why `book.r` itself cannot be removed without an equivalent structure:**
   - At `t = 0`, `book.a` has `23.35M` wire states (`15.14M` round-0 + `8.20M` higher-round) and `book.r` has `8.20M` paired-span rules — 1:1 with the higher-round wires. Round `r`'s `Round` workspace is freed before round `r+1`, and multiple round `r+1` paths traverse the same round `r` wire, so each higher-round wire must retain its `(down, up)` span descriptor (or expand eagerly to `O(n)` per round).

## Stage-1 Screening Results (`w00`: 37 blocks, 19,800,013 decoded bytes, median of 5 warm rounds, VM 1T)

All timings are **VM 1T diagnostics** (`w00_screen.csv`); matched `mibz2::decode` (1T, full end-to-end including Huffman + MTF + Open + AVX2 RLE1 + PCLMUL CRC) on the same `w00.bz2` is **62.56 ms** (2T: **41.21 ms**). All 7 arms match `bzip2 -dc w00.bz2` byte-for-byte and pass all 37 block CRCs.

| `t` | Arm | `setup` | `constr` | `prep` | `emit` | `deliv` | `emit+deliv` | `total` | `temp_MB` | `wire_hops` | `down_2nd_hops` | `span_probes` |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | `ref_packed` | 29.2 | 311.4 | 190.4 | 82.2 | 47.1 | **319.5** | **659.9** | 264.3 | 4.56M | 0 | 0 |
| 0 | `direct_stream_flat` | 30.5 | 323.9 | 0.0 | 420.8 | 12.6 | **433.4** | **786.3** | 133.1 | 24.38M | 23.50M | 0 |
| 0 | `direct_slab_flat` | 29.4 | 316.6 | 0.0 | 174.3 | 47.0 | **221.6** | **567.5** | 59.0 | 24.38M | 11,546 | 0 |
| 0 | `direct_slab_lazy16` | 29.1 | 316.1 | 0.7 | 124.5 | 47.4 | **172.5** | **517.8** | 66.3 | 8.16M | 11,546 | 0 |
| 1 | `ref_packed` | 43.9 | 237.2 | 124.2 | 113.6 | 46.9 | **284.6** | **565.4** | 199.6 | 4.31M | 0 | 0 |
| 1 | `direct_slab_flat` | 43.1 | 240.7 | 3.8 | 200.0 | 46.9 | **250.7** | **534.9** | 57.5 | 23.74M | 0 | 0 |
| 1 | `direct_slab_span_bin` | 43.5 | 242.3 | 12.6 | 292.1 | 47.1 | **351.8** | **637.2** | 55.7 | 23.74M | 0 | 11.04M |
| 1 | `direct_slab_lazy16` | 43.4 | 236.6 | 4.3 | 144.2 | 48.2 | **198.4** | **477.7** | 63.5 | 6.74M | 0 | 0 |
| 1 | `report_inline16_slab` | 42.3 | 237.9 | 104.7 | 25.8 | 46.9 | **177.5** | **458.8** | 76.6 | 15.33M | 0 | 0 |
| 4 | `ref_packed` | 48.9 | 105.6 | 57.5 | 113.6 | 47.3 | **218.2** | **373.5** | 122.6 | 4.17M | 0 | 0 |
| 4 | `direct_slab_flat` | 48.2 | 107.6 | 3.5 | 191.3 | 46.9 | **241.6** | **398.5** | 45.3 | 23.11M | 0 | 0 |
| 4 | `direct_slab_lazy16` | 47.8 | 106.2 | 3.9 | 128.1 | 46.9 | **178.9** | **332.6** | 48.1 | 5.85M | 0 | 0 |
| 4 | `report_inline16_slab` | 47.7 | 105.5 | 34.4 | 38.0 | 46.9 | **119.5** | **272.1** | 52.9 | 5.26M | 0 | 0 |
| 8 | `ref_packed` | 51.4 | 78.2 | 42.8 | 120.9 | 47.4 | **210.7** | **340.8** | 105.5 | 4.06M | 0 | 0 |
| 8 | `direct_slab_flat` | 51.1 | 78.0 | 3.6 | 191.5 | 47.7 | **242.8** | **372.0** | 43.7 | 22.81M | 0 | 0 |
| 8 | `direct_slab_lazy16` | 49.4 | 75.5 | 3.7 | 125.0 | 46.6 | **175.3** | **300.2** | 45.8 | 5.50M | 0 | 0 |
| 8 | `report_inline16_slab` | 49.5 | 75.6 | 20.6 | 44.9 | 47.1 | **112.2** | **237.2** | 48.7 | 2.91M | 0 | 0 |
| 16 | `ref_packed` | 53.6 | 48.8 | 28.8 | 129.4 | 46.9 | **204.8** | **306.9** | 91.1 | 3.87M | 0 | 0 |
| 16 | `direct_stream_flat` | 53.6 | 49.4 | 3.6 | 400.6 | 12.3 | **416.5** | **519.0** | 109.7 | 22.26M | 21.29M | 0 |
| 16 | `direct_slab_flat` | 55.1 | 49.6 | 3.5 | 201.1 | 47.0 | **251.4** | **356.1** | 44.3 | 22.26M | 0 | 0 |
| 16 | `direct_slab_span_bin` | 53.4 | 49.4 | 3.1 | 343.7 | 47.0 | **393.7** | **496.0** | 28.2 | 22.26M | 0 | 25.80M |
| 16 | `direct_slab_span_bkt` | 52.9 | 48.8 | 3.4 | 242.3 | 46.8 | **292.4** | **394.5** | 28.2 | 22.26M | 0 | 6.20M |
| 16 | `direct_slab_lazy16` | 52.8 | 49.1 | 3.6 | 132.2 | 46.7 | **182.4** | **283.5** | 45.7 | 4.99M | 0 | 0 |
| 16 | `report_inline16_slab` | 52.2 | 49.5 | 11.8 | 61.4 | 46.9 | **119.6** | **223.3** | 47.2 | 1.41M | 0 | 0 |

*(In `direct_stream_flat`, streaming RLE1 is fused inside `emit`, so `deliver` covers CRC-32 + fold only; `emit+deliv` is directly comparable across all arms.)*

## Full Pinned Corpus Verification (`wikidata.bz2`: 431 blocks, 209,700,196 decoded bytes, VM 1T)

All arms verified **byte-exact** against `bzip2 -dc wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and **CRC-32 exact** on all 431 blocks (`wikidata_431_verify.csv`, single verified pass, VM 1T), plus a 7-block synthetic edge-case suite (`periodic_ab`, `periodic_rle1`, exact 32 KiB slab-boundary RLE1 runs at offsets `-5..+1` with lengths `4, 5, 10, 259`, `single_byte`, `all_same_100k`, `rle_zero_extra`) passing byte-exact and CRC-exact across all arms and `t ∈ {0, 1, 4, 8, 16}`.

| `t` | Arm | `setup` | `constr` | `prep` | `emit` | `deliv` | `emit+deliv` | `total` | `temp_MB` | `reader_MB` | `port_MB` | `down_MB` |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | `ref_packed` | 397.5 | 4062.1 | 2501.1 | 962.7 | 499.6 | **3963.3** | **8423.0** | 3192.5 | 2293.2 | 0.0 | 0.0 |
| 0 | `direct_stream_flat` | 403.3 | 4137.5 | 0.0 | 4659.0 | 132.7 | **4791.7** | **9332.5** | 1473.3 | 0.0 | 0.0 | 993.5 |
| 0 | `direct_slab_flat` | 386.8 | 4079.7 | 0.1 | 1960.1 | 504.8 | **2465.1** | **6931.5** | 690.3 | 0.0 | 0.0 | 0.7 |
| 0 | `direct_slab_lazy16` | 378.8 | 3999.2 | 6.3 | 1471.0 | 503.0 | **1980.4** | **6358.3** | 780.5 | 90.3 | 0.0 | 0.7 |
| 16 | `ref_packed` | 661.0 | 488.0 | 283.1 | 1536.5 | 499.1 | **2318.8** | **3467.8** | 982.0 | 276.6 | 212.6 | 0.0 |
| 16 | `direct_stream_flat` | 675.5 | 492.8 | 40.6 | 4304.4 | 131.9 | **4476.9** | **5645.3** | 1172.4 | 0.0 | 212.6 | 886.4 |
| 16 | `direct_slab_flat` | 685.8 | 502.1 | 42.4 | 2308.5 | 504.0 | **2855.0** | **4042.8** | 495.6 | 0.0 | 212.6 | 0.0 |
| 16 | `direct_slab_span_bin` | 686.5 | 499.5 | 35.8 | 3656.1 | 505.0 | **4196.9** | **5382.9** | 296.3 | 0.0 | 13.3 | 0.0 |
| 16 | `direct_slab_span_bkt` | 684.0 | 502.0 | 38.8 | 2723.0 | 508.6 | **3270.4** | **4456.4** | 296.7 | 0.0 | 13.7 | 0.0 |
| 16 | `direct_slab_lazy16` | 682.8 | 498.8 | 40.8 | 1607.1 | 507.0 | **2155.0** | **3336.6** | 510.1 | 14.5 | 212.6 | 0.0 |
| 16 | `report_inline16_slab` | 641.4 | 494.3 | 125.6 | 814.1 | 498.9 | **1438.6** | **2574.3** | 525.8 | 30.2 | 212.6 | 0.0 |
| — | `mibz2::decode` (1T FULL) | — | — | — | — | — | — | **871.6** | — | — | — | — |
| — | `mibz2::decode_parallel` (2T FULL) | — | — | — | — | — | — | **510.8** | — | — | — | — |

## Reproducible Commands

```sh
# 1. Materialize pinned wikidata.bz2 (SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915)
#    and window w00.bz2 (SHA-256 010e1c5f1099537ae7b989fd2d73280fb21b2f6d443ea909dd699c6eda809b24)
#    from origin bench-data via bench/wikidata.py + examples/windows.rs.

# 2. Extract entropy observations using research/foundations/connection-halving/entropy.rs
cargo run --release --manifest-path "$SCRATCH/obs/Cargo.toml" -- "$SCRATCH/corpora/w00.bz2" > "$SCRATCH/corpora/w00.obs"
cargo run --release --manifest-path "$SCRATCH/obs/Cargo.toml" -- "$SCRATCH/corpora/wikidata.bz2" > "$SCRATCH/corpora/wikidata.obs"
bzip2 -dc "$SCRATCH/corpora/w00.bz2" > "$SCRATCH/corpora/w00.plain"
bzip2 -dc "$SCRATCH/corpora/wikidata.bz2" > "$SCRATCH/corpora/wikidata.plain"

# 3. Compile and run Stage-1 screen on w00 (5 warm rounds, byte- and CRC-verified)
g++ -std=c++20 -O3 -Wall -Wextra -Wno-unused-parameter \
  research/composition-probes/two-stack-direct-output/screen.cpp -o "$SCRATCH/screen"
"$SCRATCH/screen" "$SCRATCH/corpora/w00.obs" 5 "$SCRATCH/corpora/w00.plain" \
  > research/composition-probes/two-stack-direct-output/w00_screen.csv

# 4. Run full 431-block Wikidata verification at t=0,16 (byte- and CRC-verified)
"$SCRATCH/screen" "$SCRATCH/corpora/wikidata.obs" 0 "$SCRATCH/corpora/wikidata.plain" "0,16" \
  > research/composition-probes/two-stack-direct-output/wikidata_431_verify.csv
```
