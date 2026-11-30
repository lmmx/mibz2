# Constructor receipt: `BandBipartite` `v3`, census-recorded interval replay (`f1a`)

- **Date:** 2026-11-30
- **Claim:** `permutation-constructor-golf`
- **Target product:** `f1a`, the same contract and the same product as the [`v1`/`v2` receipt](2026-11-30-band-bipartite-f1a.md). Visits, `edges`, dictionary, fused codes and one-use counts are identical to `v2`'s, arm for arm.
- **Kind:** `online`, unpriced. Not a price-linked `catalog.json` row.
- **Frozen protocol:** `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v3.md`, committed at `925813784d573e9eb368142c76a3a0ca5211043d` before any `v3` timing.
- **Implementation:** `8e3612c9f75e1ba13619886ca8f0ff4dbba64ae8` (`run_band_bipartite_v3` in `src/band_bipartite.rs`; `#![forbid(unsafe_code)]`, standalone crate, no `src/` or root `Cargo.toml` change).
- **Pin reachability:** both pins sit on branch `research/constructor-golf-v3-pins`, whose tip is `8e3612c9` and whose parent is `92581378`. The squash merge carries a byte-identical `src/` (`git diff --stat 8e3612c9 <merge> -- research/permutation-constructor-probes/band-bipartite-f1a/src` is empty).
- **Raw logs:** `data/heldout_v3_container.txt`, `data/exact_v3_container.txt` in the probe directory.

## What changed

`v2` runs the three-way merge of thin runs × `bands` × `bands_by_dst` twice: in the census, and again in the elimination pass. The previous receipt names this merge (about 62k intersection intervals a block, 1.88 rows each) as the root cost. `v3` runs it once. The census writes every interval to a sequential 8-byte record (`zp0: u32`, `key: u16`, `span: u8`, `kind: u8`; short-word pairs go to a side vector in interval order). The elimination pass replays the records and rebuilds `j` by summing spans. Cut, fused codes, `elim_v`/`elim_code`, `kept_bits`, wiring and consumer are unchanged. Measurement only: `rank+elim` now reports its `outq -> q_ranks` decode (`qdec`) separately, for `v2` and `v3`.

## Exactness

Before timing, on the implementation pin: `5,039/5,039` exhaustive `n = 1..=6` orbit checks and `5/5` invalid rejections (generic path, unchanged), `169/169` synthetic/multicycle (13 cases × 13 arms), guards `104/104` each, Wikidata admitted `3,029/3,029` (233 blocks × 13 arms, `0` one-use violations), forced non-admitted `2,574/2,574`. `cargo test --release`: 3/3.

## Held-out cell

`wikidata[117..233]`, 116 blocks, `104,398,845` rows; 7 interleaved repeats; baseline x86-64 build; one thread pinned (`taskset -c 2`). **Machine:** a 4-vCPU cloud container, Intel Xeon @ 2.10 GHz, L2 2 MiB per core, which is not the first receipt's Haswell VM. Absolute times are therefore not comparable with that receipt. The comparison is the matched in-harness `v2` arm. Repeat spread on this machine is wide (`ctrl_fwd` `C` `79..116 ms`).

COLD, median ms (`min..max` for `C`):

| arm | `C` | `C` min..max | `E` | `C+E` | census+cut | rank+elim | of which `qdec` | wire | peak scratch KiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 81.83 | 79.26..116.10 | 79.18 | 161.05 | – | – | – | 11.29 | 798.0 |
| `ctrl_fwd_4lane` | 84.44 | 82.14..98.74 | 59.99 | 145.67 | – | – | – | 11.77 | 798.0 |
| `v2_B2_compact` | 352.78 | 327.93..411.89 | 63.53 | 416.03 | 84.17 | 103.43 | 4.13 | 73.40 | 1997.5 |
| `v3_B2_compact` | 309.13 | 299.54..330.95 | 63.57 | 372.70 | 86.95 | **61.88** | 4.33 | 70.69 | 3340.8 |
| `v2_B4_lit_only` | 308.96 | 282.74..339.64 | 69.75 | 378.82 | 59.32 | 91.21 | 3.91 | 70.60 | 1619.8 |
| `v3_B4_lit_only` | **263.44** | 248.87..293.11 | 66.47 | **329.91** | 61.47 | **50.03** | 4.01 | 66.43 | 3016.4 |
| `v2_B4_lit_only_4l` | 302.78 | 287.47..319.45 | 54.38 | 357.56 | 58.31 | 89.25 | 3.75 | 67.77 | 1619.8 |
| `v3_B4_lit_only_4l` | 271.15 | 262.52..285.76 | 55.58 | 326.26 | 62.86 | 51.52 | 4.15 | 67.39 | 3016.4 |

WARM agrees in direction: `rank+elim` `101.49 -> 62.43` (B2) and `87.91 -> 53.10` (B4), `C` `336.28 -> 308.17` and `294.37 -> 275.42`.

**Where the time was.** Of `v2`'s ~90–103 ms `rank+elim`, the `outq` decode is only ~4 ms. Nearly all of the rest was the second merge. Replaying the records costs ~9–12 ms, and writing them adds ~2–3 ms to the census.

## Guards

Product and fallback behaviour are unchanged. `guard_runs`: `v3_B4` `C` `5.40` vs `ctrl_fwd` `5.31 ms` WARM (`+1.7%`, within the 5% bound). `guard_text`: `v3_B4` falls back on 8/8 as before. The recorded `guard_random` failure reproduces identically (`fb_blk = 0`, `18,949` one-use marked-cycle visits, `C+E` `45.8` vs `11.3 ms`). This lever does not touch the gate; the previous receipt's proposed reuse-per-code guard is still the remedy.

## Disposition against the frozen rule

- **Falsifier: not triggered.** COLD median `rank+elim` falls by `41.6 ms` (B2) and `41.2 ms` (B4), against a required 20 ms on both. The second merge was a real, removable cost. One merge is enough.
- **New record: not established.** `v3_B4_lit_only` cuts median `C` by `45.5 ms` (`-14.7%`) and `C+E` by `48.9 ms`, but its `C` range (`248.87..293.11`) overlaps `v2`'s (`282.74..339.64`). For `v3_B2_compact` the ranges overlap too (`299.54..330.95` vs `327.93..411.89`). The 4-lane arm runs the same constructor, and its `C` ranges do not overlap (`262.52..285.76` vs `287.47..319.45`). That arm was not named in the rule, so this is reported as an observation, not a record. As registered, there is no repeat to turn this into a pass. A later attempt can claim the record only from a fresh frozen cell.
- **Memory cost:** peak scratch rises by `1,397 KiB` (B4) and `1,343 KiB` (B2). This is the record buffer for the largest block. A u8 span and a u16 key cannot get it under 8 bytes per interval without dropping `zp0`, which can be recomputed from the `bands_by_dst` cursor at the price of one more sequential stream.
- **H1/H2: still fail.** `v3_B4` `ΔC = +181.6 ms` against `ctrl_fwd`; paid `C+E` is `329.9` against `161.1` / `145.7 ms`. Prior STOPs (`#992`, `#1013`, `#1038`, O1/O2) stand. No decoder claim.

## What is left in the constructor's cost

On this machine, `v3_B4`'s `C` of ~263 ms is roughly `a6a` 38 + `a6b` 43 + census 61 + replay/elim 46 + `qdec` 4 + wire 66. Against `ctrl_fwd`'s `a6a + a6b + wire` (~82 ms), the contraction-specific excess is census (~61), replay (~46) and the extra wire cost of the compacted `rank1` wiring (~55). Census is now the single largest removable phase. It is bounded below by the interval count, unless the `(w_in, w_out)` step functions can be intersected at band granularity, which the first receipt's obstruction says they cannot on this product.
