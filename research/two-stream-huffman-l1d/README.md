# Compact 16-bit B=10 Root LUT for Two-Stream Interleaved Huffman Decoding (`two-stream-huffman-l1d`)

**Status:** research-only, branch `research/two-stream-huffman-l1d` (cut from `origin/master`). Zero edits to `src/`, zero production merges, zero i9 dispatches, zero heavy CI.

**Note on scope & anti-duplication:** The preference `literal-visit-cost-decomposition` was already held live on `origin` by `decoder-composition--literal-visit-cost-dissection`. Rather than duplicating a live hold, this investigation took a distinct, unheld, non-W1 question explicitly left open in `e1a43808:research/explorations/compressed-front-end/CLOSED.md` & `CONTINUATION.md` (Candidate E) and `frontier/dead-ends.tsv:84` (`scanner-two-lane-interleave`): **can a compact 16-bit `B=10` root Huffman LUT (`2 KiB/group`, `12 tables = 24 KiB <= 32 KiB L1d`) break L84's 32 KiB L1d Pareto trap for two-block interleaved Huffman decoding without losing `K=2/K=3` packing or blowing up `> 9`-bit slow exits?**

## Verdict (two-regime law)

1. **Skewed / multi-symbol corpora (`multi = true`: `text-x8`, Wikidata regime):**
   - `u16_A2` (`B=10`, `24 KiB` pair) **breaks the L1d Pareto trap** — cutting 2-stream 32 KiB L1d table misses by **1,567×** on all 64 `text-x8` blocks (`651,799 -> 416` in the 8-way 32 KiB LRU simulator; `3.6-3.8×` fewer total L1d misses inside `cfe-sim`), keeping `2.140 sym/lk` vs shipped `2.154` (`+0.7%` lookups vs `+8.5%` for L84's `B=9`), keeping `2.25%` slow% (vs `3.90%` for L84's `B=9`), **beating shipped single-stream by `-7.3%` dev / `-4.8%` held-out**, and **beating L84's `B=9` by `-16.4%`**.
   - **However**, `u32_b10_2s_v4` (`B=10`, `48 KiB` pair, **zero unpack**) **beats `u16_a2_2s_v4` by `3.0-3.5%`** on skewed text (`-10.4%` dev / `-7.6%` held-out vs shipped), because Coffee Lake's 2-lane OoO latency hiding absorbs the extra `55.5k` L1d misses for `+252k` cycles while `u16_A2`'s `pdep` unpack adds `+2.40M` issue slots (`+529k` cycles).
   - **Standalone bar vs 9.80 ms x1:** **SUB-BAR on Wikidata.** On `e1a43808`'s block-73 profile (`601,624` cyc total, `483k` decode loop ≈ `30.2 ms x1`), `-10.4%` to `-18%` of the decode loop projects to **`~3.1-5.4 ms x1`** (matching `e1a43808`'s `-1.5 to -2.3 ms wall` estimate for Candidate E) — a real composition element, not a standalone 9.80 ms x1 body.
2. **Uniform / non-multi corpora (`!multi` / no `K>=2` entries: `records`, `random`, binaries/high-entropy):**
   - **`u16_k1_2s` (`B=10`, `24 KiB` pair, zero `pdep`, zero extra unpack, `SINGLE_STEPS = 5`) is a decisive WIN:**
     - **`records.bz2` (`0+1`):** `17,252,570 -> 10,815,964` cycles (**`0.627×`, `-37.3%`, `1.595×` faster**, **3.85 IPC** = 96.2% of 4-wide Coffee Lake!), slashing `u32_b10_2s`'s L1d miss penalty **19.5×** (`2.789M -> 0.143M` cycles, `620,957 -> 74,237` L1d misses), beating `u32_b10_2s_v4` by **`-32.4%`**.
     - **`random.bz2` (`0+1`):** `16,329,200 -> 12,658,641` cycles (**`0.775×`, `-22.5%`**), beating `u32_b10_2s_v4` (`12,865,059`, `0.788×`), cutting L1d miss penalty **3.2×** (`1.051M -> 0.328M` cycles) and mispredicts `41,575 -> 26,417`.

**Recommended dispatch rule (if integrated as a composition element):**
- When **both** paired blocks have no `K >= 2` root entries: use **`u16_k1_2s`** (`24 KiB <= 32 KiB L1d`, `B=10`, zero `pdep`).
- When **either** block uses `K >= 2`/`K = 3`: use **`u32_b10_2s_v4`** (`48 KiB`, zero unpack, fast `rem >= 3` tail).

## Compact `U16_A2(16,8,8)` Bit Layout (2 KiB / group, 12 KiB / block, 24 KiB / pair)

```
bits 0..4  : total bits consumed (1..=10)
bits 14..16: kind
  00: slow (bits 12..14: 00=SYM256, 01=BAD, 10=EOB, 11=LONG)
  01: K=1  (sym = bits 4..12, 0..255)
  10: K=2  (s0 = bits 4..9 [0..31], s1 = bits 9..14 [0..31], s1 != eob)
  11: K=3  (s0 = bits 4..8 [0..15], s1 = bits 8..11 [0..7], s2 = bits 11..14 [0..7])
```

Branchless BMI2 unpack (`#[target_feature(enable = "bmi2")]`):
- `const MASK_PACK: u64 = 0x0000_00ff | (0x0000_1f1f << 20) | (0x0007_070f << 40);`
- `packed = _pdep_u32(e >> 4, (MASK_PACK >> (cnt * 20 - 20)) as u32)` (zero memory load, zero indexed operand).
- Branchless tail first-symbol extract: `const FIRST_MASK: u32 = 0x00_0f_1f_ff; ((e >> 4) & (FIRST_MASK >> ((c - 1) * 8))) as u8`.

## 1. Exact Static & L1d Table-Miss Census (`huff-u16-probe`, cross-checked vs `mibz2::block::read_item`)

### `text-x8.bz2` (all 64 blocks, 20.9M syms, `mean_alpha=132.5`, `mean_used_groups=6.00`, `single_sel_runs=67.5%`)

| scheme | lookups | `sym/lk` | `lk/ship` | `slow%` | `tblKiB/b` | 2-stream 32 KiB 8-way L1d miss |
|---|---:|---:|---:|---:|---:|---:|
| `u32_b10_k3` (shipped) | 9,774,864 | 2.154 | 1.000 | 2.27% | 24.0 | **10.67% (651,799 / 6,109,290)** |
| `u32_b9_k3` (L84) | 10,608,976 | 1.985 | 1.085 | 3.90% | 12.0 | 0.01% (416 / 6,630,610) |
| `u16_A(k2<32,k3<8)` | 9,875,048 | 2.132 | 1.010 | 2.25% | 12.0 | 0.01% (416 / 6,171,905) |
| `u16_A2(16,8,8)` | 9,843,408 | 2.139 | 1.007 | 2.25% | 12.0 | (24 KiB pair) |
| `u16_A2(8,8,16)` | 9,839,224 | 2.140 | 1.007 | 2.25% | 12.0 | (24 KiB pair) |
| `u16_B_noand(k2<16)` | 12,173,504 | 1.730 | 1.245 | 1.82% | 12.0 | 0.01% (416 / 7,608,440) |

### `records.bz2` (3 blocks, 2.40M syms) and `random.bz2` (3 blocks, 2.00M syms)

| corpus | scheme | `sym/lk` | `slow%` | `tblKiB/b` | 2-stream L1d miss |
|---|---|---:|---:|---:|---:|
| `records.bz2` | `u32_b10_k3` (ship) | 1.000 | 0.81% | 24.0 | **26.68% (480,285)** |
| `records.bz2` | `u32_b9_k3` (L84) | 1.000 | 0.96% | 12.0 | 0.02% (416) |
| `records.bz2` | `u16_A2` (`B=10`) | 1.000 | 0.81% | 12.0 | **0.02% (416 — 1,155× fewer)** |
| `random.bz2` | `u32_b10_k3` (ship) | 1.000 | 0.37% | 24.0 | **8.55% (153,897)** |
| `random.bz2` | `u32_b9_k3` (L84) | 1.000 | 0.58% | 12.0 | 0.02% (416) |
| `random.bz2` | `u16_A2` (`B=10`) | 1.000 | 0.37% | 12.0 | **0.02% (416 — 370× fewer)** |

## 2. Coffee Lake (i9-10900K) OoO Cycle Simulations (`e1a43808 cfe-sim`, Valgrind lackey traces)

All kernels verified symbol-exact against `mibz2::block::read_item`. `flat=1` zeroes L1/L2 miss latency; `oracle=1` zeroes branch mispredicts.

### `text-x8.bz2` dev `0+1` (819,656 syms, 8,891 runs, `multi=true`)

| mark | kernel | real cycles | vs ship | insts | slots | IPC | misp | L1d miss | `flat=1` (L1 cost) | `oracle=1` (misp cost) | `flat+oracle` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `u32_b10_1s` (ship) | 4,738,965 | 1.000× | 8.89M | 8.65M | 1.88 | 41,098 | 16,156 | 4.576M (0.163M) | 3.700M (1.039M) | 3.539M |
| 17 | `u32_b10_2s_v4` (48 KiB) | **4,244,720** | **0.896× (-10.4%)** | 10.15M | 9.92M | 2.39 | 42,099 | 75,447 | **3.930M (0.314M)** | **3.039M (1.206M)** | **2.721M (3.73 IPC)** |
| 18 | `u16_a2_2s_v4` (24 KiB) | **4,393,622** | **0.927× (-7.3%)** | 12.49M | 12.32M | **2.84** | 41,984 | **19,902** | 4.331M (**0.062M**) | 3.304M (1.090M) | 3.250M (**3.84 IPC**) |
| 16 | `u32_b9_2s_v3` (L84, 24 KiB) | 5,257,534 | 1.109× (+10.9%) | 12.39M | 12.12M | 2.36 | 52,155 | 27,749 | 5.151M (0.107M) | 3.884M (1.373M) | 3.751M |
| 10 | `u16_a2_2s_v2` (branchy tail) | 5,995,303 | 1.265× (+26.5%) | 14.10M | 13.81M | 2.35 | 70,587 | 20,960 | 5.928M (0.067M) | 3.967M (2.028M) | 3.900M |
| 4 | `u16_a2_1s` (12 KiB) | 5,714,022 | 1.206× (+20.6%) | 9.99M | 10.07M | 1.75 | 63,206 | **4,056** | 5.667M (0.047M) | 4.101M (1.613M) | 4.055M |
| 8 | `u16_a2_build` (no tpl-clone) | 190,088 | 1.665× | 0.44M | 0.41M | 2.33 | 3,255 | 310 | — | — | — |
| 9 | `u32_b10_build` (with tpl-clone) | 114,146 | 1.000× | 0.25M | 0.23M | 2.20 | 2,241 | 332 | — | — | — |

### `text-x8.bz2` held-out `4+5` (708,770 syms, 8,265 runs, `multi=true`)

| mark | kernel | real cycles | vs ship | insts | slots | IPC | misp | L1d miss |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | `u32_b10_1s` (ship) | 4,176,776 | 1.000× | 7.73M | 7.52M | 1.85 | 38,110 | 16,283 |
| 17 | `u32_b10_2s_v4` (48 KiB) | **3,858,317** | **0.924× (-7.6%)** | 8.85M | 8.59M | 2.29 | 40,122 | 77,436 |
| 18 | `u16_a2_2s_v4` (24 KiB) | **3,976,082** | **0.952× (-4.8%)** | 10.97M | 10.78M | **2.76** | 40,308 | **21,326** |

### `records.bz2` `0+1` (1,799,945 syms, 27,687 runs, `!multi`)

| mark | kernel | real cycles | vs ship | insts | slots | IPC | misp | L1d miss | `flat=1` (L1 cost) | RS stall |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `u32_b10_1s` (ship) | 17,252,570 | 1.000× | 38.40M | 37.23M | 2.23 | 40,540 | 66,888 | — | 21.33M |
| 17 | `u32_b10_2s_v4` (48 KiB) | 15,988,306 | 0.927× (-7.3%) | 43.22M | 42.09M | 2.70 | 54,997 | 620,957 | 13.199M (**2.789M**) | 5.70M |
| 7 | **`u16_k1_2s` (24 KiB, zero `pdep`)** | **10,815,964** | **0.627× (-37.3%)** | 41.61M | **38.75M** | **3.85** | **31,246** | **74,237** | 10.673M (**0.143M**) | **0.53M** |

### `random.bz2` `0+1` (1,799,851 syms, 17,926 runs, 0.0% `K>=2` entries)

| mark | kernel | real cycles | vs ship | insts | slots | IPC | misp | L1d miss | `flat=1` (L1 cost) | ROB stall | RS stall |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `u32_b10_1s` (ship) | 16,329,200 | 1.000× | 36.91M | 35.97M | 2.26 | 35,271 | 60,122 | — | 0.00M | 21.22M |
| 17 | `u32_b10_2s_v4` (48 KiB) | 12,865,059 | 0.788× (-21.2%) | 40.50M | 39.56M | 3.15 | 41,575 | 220,966 | 11.814M (1.051M) | 2.43M | 1.94M |
| 7 | **`u16_k1_2s` (24 KiB, zero `pdep`)** | **12,658,641** | **0.775× (-22.5%)** | 40.05M | **37.16M** | **3.16** | **26,417** | **67,257** | 12.331M (**0.328M**) | 9.78M | **0.36M** |

### Bugs caught during verification

1. **Exhaustive small-tree verifier (`probe/src/bin/verify.rs`):** caught `s2 == eob` getting packed into a `K=2` fast entry when `alpha <= 32` (masked by real corpora having `alpha >= 65`). Fixed with `s2 < 32 && s2 != eob`.
2. **`random.bz2` replay:** caught `decode_slow` failing to refill `r` back to `>= 56` live bits before returning into a 5-step batch (`138,854` vs `899,927`). Fixed by refilling after `decode_slow`.
3. **Two-stream tail & branchy unpack diagnostics:** switching the `rem < 12` tail from 1-symbol `sym_len` loads (`v3`) to `rem >= 3` `K=2/K=3` (`v4`, matching `src/huff.rs:865-882`) and making `u16_first_sym` branchless cut `u16_a2_2s` mispredicts `70,587 -> 41,984` and cycles `5.995M -> 4.394M` (`-26.7%`).

## 3. Exhaustive Verification & Limitations

- `probe/src/bin/verify.rs` (`#![forbid(unsafe_code)]`): **20 Kraft-exact small trees (`alpha 3..=7, len 1..=6`) × all 1,024 windows × 3 modes (61,440 window checks)** + boundary `alpha=258` (`7,8,15,16,31,32,255,256,257`) + uniform 8/9-bit + degenerate max-len-20 + undersubscribed `BAD` + `min_len=1..=20` + `FIRST_MASK`/`MASK_PACK` — **all PASS**.
- `probe/` (`#![forbid(unsafe_code)]`) and `simbench/` cross-check every replayed block symbol-exact against `mibz2::block::read_item`.
- **Limitations / not measured here:**
  - `origin/bench-data` timed out under concurrent peer downloads on this VM, so **Wikidata (`wikidata.bz2`, `wikidata-distinct.bz2`) was NOT replayed locally** — Wikidata projections use `e1a43808 FACTS.md` (`601k` total / `483k` decode loop) scaled from measured `text-x8` dev & held-out.
  - `u16_a2_build` in `simbench` lacks the template-clone optimization shipped in `src/huff.rs`; building `u16` tables should be equal or faster than `u32` (half the writes) once template-cloning is added.
  - No physical i9-10900K timing was run; `cfe-sim` omits cross-core shared-L3 contention, wrong-path fetches, and page first-touch.
  - `frontier.py claim` timed out on remote lease contention (`hold/decoder-composition--two-stream-huffman-l1d` is HTTP 404, unheld).

## 4. Reproduce

```sh
cargo run --release --manifest-path research/two-stream-huffman-l1d/probe/Cargo.toml --bin verify
cargo run --release --manifest-path research/two-stream-huffman-l1d/probe/Cargo.toml --bin huff-u16-probe -- research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 100
cargo build --release --manifest-path research/two-stream-huffman-l1d/simbench/Cargo.toml
research/two-stream-huffman-l1d/simbench/target/release/huff-simbench research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 0 1 check
# Coffee Lake OoO trace (requires Valgrind and e1a43808 research/explorations/compressed-front-end/sim built):
# $SIM/trace out.t research/two-stream-huffman-l1d/simbench/target/release/huff-simbench research/composition-probes/whole-pool-parallel-copy/text-x8.bz2 0 1 17,18
# $SIM/sim out.t
```
