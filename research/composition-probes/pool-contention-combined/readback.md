# Readback: bench-pool-contention-combined (9 December 2026)

Receipt `receipts/bench-pool-contention-combined/20261209T113637Z-298f8ee8c664` on `origin/evidence`
(evidence commit `f146a9fd0b5adcf5ce347ed920ac7b57f668ef7e`, bundle
`pool-contention-combined/run-20261209T113641Z.tar.gz`, 399,129 bytes, sha256
`16585355776c2f44840d3fd977e6366475f5be2ac92cfefa823974200a247d66` verified), ready/build pin
`298f8ee8c664c2653cb5a77dcd30815408debff1`, exit 0 (`624.9 s` against `5,400 s` cap, i9-10900K,
Rust 1.99.1). All 180/180 raw runs exited `rc = 0` (`timed_out = false`, `termination = success`,
1,724 blocks, 838,800,784 bytes) with a single byte-exact output SHA-256
(`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`, matching `#2888`). The bundle
was independently rescored with the frozen `physical.py score` (byte-identical between pin
`298f8ee8c664` and current master, sha256 `45bc74ae…d3304a0`): both `score.json` and `outcome.txt`
reproduce the workstation's outputs byte-identically.

Numbers below are medians or paired means with 95% t-intervals over 12 rounds. Core-ms convert
cycles at 4.905 GHz to match `pool-thread-counters` and `pool-contention-competitor` (`#2888`); H1
worker invert effective frequency (`cycles / running_ns`) was 4.900 GHz across all five arms. Full
per-arm and contrast tables are in `metrics.tsv`; circulating findings are in `findings.tsv`; the
post-hoc arithmetic is reproducible via `readback_posthoc.py`.

## Frozen verdict: VALID, COMBINED-COMPETITOR: READ+WRITE (largest; also CAP6+WRITE) (H1, H2, H3 scheduled 100%)

The default's excess `E` (workers' summed invert `STALLS_L3_MISS`, default window 36 `PCa0nL` minus
window 9 `PW9Ca0nL`) is **+435.8M [+410.0, +461.5] cycles = +88.8 [+83.6, +94.1] core-ms**, wholly
above zero (`ABOVE`), so all three aggressor arms are scored. The baseline and default invert DRAM
stalls reproduce `#2888` closely (window 9: 19.8 vs 18.8 core-ms; default: 106.6 vs 101.4 core-ms;
`pool-thread-counters` put `E` at +92.6 core-ms).

| arm (window 9 + paced aggressors, unless reference) | DRAM stall over base | share of E | outcome | flags | `cap` LLC miss | walk demand L3 misses / block | L2 prefetch ratio | signatures |
|---|---|---|---|---|---|---|---|---|
| `PCa0nL` (default window 36, reference `E`) | +88.8 [+83.6, +94.1] core-ms | 100.0% | reference | — | — | 127.8 vs 18.9 KB (x6.81 [6.58, 7.05]) | x0.793 [0.782, 0.806] | reference |
| `PW9Ca0nL+cap6` (6 MiB reused, 12.0 GB/s) | +13.6 [+12.7, +14.5] core-ms | 15.3% | **PARTIAL** | none | 6.9% (resident) | 43.2 KB (x2.24; 22.3% exc) | x0.978 [0.958, 0.998] | **NEITHER** |
| `PW9Ca0nL+read+write` (9.3 R + 8.7 W GB/s) | +92.3 [+89.9, +94.8] core-ms | 103.9% | **REPRODUCES** | none | — | 50.7 KB (x2.65; 29.2% exc) | x0.571 [0.557, 0.586] | **PREFETCH-ONLY** |
| `PW9Ca0nL+cap6+write` (6 MiB + 8.7 W GB/s) | +80.5 [+76.5, +84.5] core-ms | 90.6% | **REPRODUCES** | none | 8.4% (resident) | 89.4 KB (x4.71; 64.7% exc) | x0.691 [0.669, 0.714] | **BOTH-SIGNATURES** |

Every cleanliness check passed with **zero flags on all three arms**:

- **Dose:** every aggressor component reached 100.0% of its paced rate (`realised_rate_share`
  `1.0000` on `cap`, `read`, and `write`; no `DOSE-SHORT`).
- **Concurrency:** median active decoders were `3.59`, `3.49`, and `3.60` against `PW9Ca0nL`'s
  `3.67` (within 5%, well inside the 10% `CONCURRENCY-SHIFTED` bar).
- **L2 cleanliness:** the walk's invert L2 non-silent evictions (`x0.987`, `x1.003`, `x0.973`) and
  offcore all-data reads (`x1.027`, `x1.027`, `x1.040`) all stayed within 5% (no `L2-POLLUTED`).
- **Capacity residency:** sizing `cap` down from `#2888`'s 12 MiB (46.4% own LLC misses,
  `NOT-RESIDENT`) to 2 × 3 MiB = 6 MiB kept `aggr-cap-*` strictly resident both alone (**6.9%**
  own LLC misses) and alongside `+write` (**8.4%** own LLC misses), well under the 10%
  `CAP-NOT-RESIDENT` threshold.

### Frozen paired contrasts

- **`cap6+write` vs `read+write`:**
  - Invert DRAM stall: **-58.0M [-80.1, -35.9] cycles = -11.8 [-16.3, -7.3] core-ms** (`BELOW`:
    `read+write` produces more total stall cycles, which is why the frozen magnitude-first answer
    names `READ+WRITE` first).
  - Walk demand L3 misses per block: **`x1.780 [1.666, 1.901]`** (`cap6+write` generates 78% more
    walk demand L3 misses than `read+write`, reaching 64.7% of the default's excess vs 29.2%).
  - Walk L2 prefetch requests per block: **`x1.209 [1.181, 1.238]`** (`cap6+write` keeps 21% more
    prefetches alive than `read+write`, sitting much closer to the default's `x0.793`).
- **`cap6+write` vs `cap6`:**
  - Invert DRAM stall: **+328.3M [+308.5, +348.0] cycles = +66.9 [+62.9, +71.0] core-ms** (`ABOVE`:
    adding `+write` on top of resident `+cap6` adds 75.3% of `E`).

## Post-hoc reading (one run; leads, not verdicts; reproducible in `readback_posthoc.py`)

1. **`cap6+write` matches the default's mechanism at the default's IMC bandwidth; `read+write`
   overshoots bandwidth to match stall via prefetch collapse and queueing latency.**
   Memory-controller rates over each arm's H1 wall:
   - `PW9Ca0nL` (base): `5.98 GB/s` (`4.85 R + 1.12 W`, `0.783 R / 0.181 W GB`).
   - `PCa0nL` (default): **`26.49 GB/s`** (`16.46 R + 10.03 W`, `1.667 R / 1.016 W GB`), `4.00M`
     stall cycles per extra demand-miss KB/block.
   - `PW9Ca0nL+cap6+write`: **`27.75 GB/s`** (`15.87 R + 11.88 W`, `3.673 R / 2.749 W GB` — within
     5% of the default's total IMC rate and 4% of its read rate), `5.60M` cycles per extra KB, and
     the **only** arm reproducing **`BOTH-SIGNATURES`** (`DEMAND-MISS-MATCH` + `PREFETCH-LOST`).
   - `PW9Ca0nL+read+write`: **`32.67 GB/s`** (`22.41 R + 10.26 W`, `5.585 R / 2.557 W GB` — 23%
     *above* the default's total IMC bandwidth and 36% above its read rate), `14.25M` cycles per
     extra KB (**3.6x** the default's per-miss stall) with prefetches crushed to `x0.571`
     (`PREFETCH-ONLY`) and less than one-third of the default's demand-miss excess (`29.2%`).
   Thus `read+write` clears 100% of `E` by driving the dual-channel DDR4 memory controller past the
   default's operating bandwidth so that far fewer extra demand misses each pay a 3.6x latency
   penalty. `cap6+write` sits at the default's actual IMC rate and reproduces both its demand-miss
   shape and its prefetch loss.

2. **Eviction and streaming writes compound super-additively (nearly 2x the sum of parts).**
   Within this run, resident `+cap6` alone adds only `+13.6` core-ms (`15.3%` of `E`, `10.43 GB/s`,
   `2.75M` cycles/extra-KB, `NEITHER`), while adding `+write` on top of `+cap6` adds **+66.9 core-ms**
   (`cap6+write_vs_cap6`, `ABOVE`) to reach `+80.5` core-ms (`90.6%` of `E`). Across runs (post-hoc
   comparison to `#2888`, where standalone `+write` at 8.7 GB/s added `+34.0` core-ms and `+read`
   at 9.3 GB/s added `+11.6` core-ms):
   - `+cap6` (`+13.6`) + standalone `+write` (`+34.0`) sums to `47.6` core-ms, yet `+cap6+write`
     reaches **`+80.5` core-ms** (`+32.9` core-ms super-additive; `+write`'s marginal impact nearly
     doubles in the presence of a resident 6 MiB L3 occupant), and extra walk demand L3 misses jump
     nearly 3x (`+24.2` to `+70.5 KB/block`).
   - Standalone `+read` (`+11.6`) + standalone `+write` (`+34.0`) sums to `45.6` core-ms, yet
     `+read+write` reaches **`+92.3` core-ms** (`2.0x` super-additive).
   Mechanistically, once combined L3 occupancy and streaming writes push total IMC traffic past
   ~25 GB/s, two nonlinearities lock together: (a) write-allocate lines competing with a smaller
   remaining L3 slice (~14 MiB outside `cap6`) evict far more walk lines (`+24.2 -> +70.5 KB/block`),
   and (b) the resulting ~27–33 GB/s DRAM load doubles per-miss latency (`2.75M -> 5.60M` cycles/KB)
   and throttles L2 hardware prefetching (`x0.978 -> x0.691`).

3. **Resident capacity alone still forces dirty output to DRAM (confirming `#2888` item 3 without
   the `NOT-RESIDENT` confound).**
   `PW9Ca0nL+cap6` only reads, stays 93.1% L3-resident (`6.9%` own LLC misses), and still raises
   IMC writes from `0.181` to `0.546 GB` (`+0.365 GB`, **44%** of the default's `+0.835 GB` write
   excess). Occupying 30% of L3 (6 MiB) is already enough to spill almost half of window 9's
   recycled dirty output buffers to DRAM.

4. **Remaining gap between synthetic aggressors and the real default window (`PCa0nL`).**
   In `PCa0nL`, invert DRAM stall accounts for 74% (`+86.8` of `+117.9` core-ms median) of total
   invert cycle growth over `PW9Ca0nL`, and `front` stays flat (`142.6` vs `142.3` core-ms). In
   `+cap6+write` (`46%`, `+80.8` of `+177.4` core-ms; `front` `187.6`) and `+read+write` (`45%`,
   `+92.8` of `+205.7` core-ms; `front` `206.8`), the synthetic write streams add ~95–113 core-ms
   of non-L3-miss invert overhead and slow `front` as well, while the real default pushes demand L3
   misses even higher (`127.8` vs `89.4 KB/block`) at slightly *lower* total IMC rate (`26.5` vs
   `27.8 GB/s`) and better prefetch retention (`x0.793` vs `x0.691`).

## What the readback must name (owner, 8 December 09:37Z)

- **The operation:** the default window's invert DRAM stall is a **super-additive compound of L3
  capacity eviction and write-allocate streaming pressure**, not either factor alone. Resident
  6 MiB capacity alone (`+cap6`) explains only `15.3%` of `E` (`NEITHER`), and `#2888` showed no
  single class reached half. Combining resident 6 MiB capacity with the 8.7 GB/s output write
  stream (`+cap6+write`) reproduces **90.6% of `E`** at the default's IMC bandwidth (`27.8` vs
  `26.5 GB/s`) and is the **only** arm reproducing **`BOTH-SIGNATURES`** (`DEMAND-MISS-MATCH` at
  `64.7%` of excess + `PREFETCH-LOST` at `x0.691`). Combining cold reads and writes
  (`+read+write`) reproduces **103.9% of `E`** as **`PREFETCH-ONLY`** (`29.2%` of demand-miss
  excess, prefetches `x0.571`) by overshooting IMC bandwidth to `32.7 GB/s`.
- **Its cost:** `E = +88.8 [+83.6, +94.1]` summed core-ms of invert DRAM stall (`+435.8M` cycles);
  `+read+write` reproduces `+92.3 [+89.9, +94.8]` core-ms (`103.9%` of `E`), `+cap6+write`
  reproduces `+80.5 [+76.5, +84.5]` core-ms (`90.6%` of `E`, with `+write` adding `+66.9` core-ms
  on top of `+cap6`), and resident `+cap6` alone is `+13.6 [+12.7, +14.5]` core-ms (`15.3%` of
  `E`). `cap6` stayed strictly L3-resident both alone (**6.9%** own LLC misses) and alongside
  `+write` (**8.4%** own LLC misses; threshold `<= 10%`). **Milliseconds of the 16 moved: 0**
  (diagnostic).
- **Next paired test:** because `CAP6+WRITE` reproduced with `DEMAND-MISS-MATCH` and
  `BOTH-SIGNATURES` while `+write` nearly doubled its marginal stall in the presence of `cap6` (and
  `READ+WRITE` showed the bandwidth/prefetch-loss knee), both halves of the compound are confirmed
  remedy targets, and breaking *either* side drops total IMC traffic off the super-additive knee:
  1. **Walk working-set / demand-miss reduction (confirmed by `CAP6+WRITE` `DEMAND-MISS-MATCH`):**
     run lead 0's representation-under-contention paired i9 test at the default concurrency (smaller
     reused walk working set vs Open's table, measuring wall, invert `STALLS_L3_MISS`, demand L3
     misses, L2 prefetches, and IMC bytes).
  2. **Output write-allocate / dirty-eviction traffic suppression in the fully real pool cell:**
     once separated from the construction-oracle cell (where borrowed stores sit cold), run a paired
     i9 test in the **fully real pool cell** (tables built in cache) comparing shipped output
     write-out against non-temporal / reduced-L3-occupancy output emission (or direct placement when
     licensed), measuring whether suppressing the write-allocate stream breaks the super-additive
     eviction-plus-prefetch-loss compound on wall time and IMC traffic.

## What is not claimed

Aggressor threads are controlled analogues, not extra decoder workers; their synthetic write streams
impose extra non-DRAM-stall overhead (`front` and non-L3-miss invert cycles) that `PCa0nL` does not
show. The test runs in the construction-oracle lending cell (`5ba9b1e5`), whose borrowed stores may
be more sensitive to stream pressure than tables freshly built in cache. Carry-over of either remedy
lever to wall-time gains requires a paired run in the fully real pool cell.
