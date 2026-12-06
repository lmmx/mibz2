# Move-structure layouts of the derived run-coded column (`top_3gram_flat_c32_1lane` return map)

**Target / lever:** Nishimoto–Tabei move structures over the `F`-bands of `FL_D` (the derived
column's runs) on `A = I(top_3gram) ∪ {orig_ptr}`, with the band index carried in the walk state
and one 8-byte record per band (`end`, `delta`, `dst_band`, `code`), as a replacement for
`derived_select_rle_u8`'s two-load rank step: raw bands with a branchy fast-forward
(`move_br_raw`), `d = 2` balanced bands with a branchy fast-forward (`move_br_d2`), and `d = 1` /
`d = 2` balanced bands with a branchless `2d + 1`-record window select (`move_cmov_d1`,
`move_cmov_d2`).

**Verdict (frozen rule in [`registration.md`](../../../research/permutation-product-probes/derived-column-move-structure/registration.md)): FAIL — the warm gap is not closed; the IMPROVE criterion holds in the only valid build but cannot be certified (baseline warm cell VOID in the run and its retry).**

- In the native build (both cells valid), the branchless window arms run **`1.273×` / `1.274×`
  warm** and **`1.047×` / `1.031×` cold** against `packed_edges` at **`0.697×` / `0.614×` routing
  bytes**, against `derived_select_rle_u8`'s `1.413×` warm and `1.102×` cold in the same run
  (paired native repeats: `cmov_d1` faster than `u8` 9/9 warm and cold). The PASS bar was `≤ 1.05×`
  warm and `≤ 1.00×` cold.
- **The branchy fast-forward is what cost the earlier band arm its warm time.** At identical bands
  (`868,251`) and fast-forward counts (`0.671` per visit, max 4), the branchless select runs
  `1.55×` faster warm and `1.22×` faster cold than the branchy step (9/9 paired repeats in both
  cells). The earlier `16 B/band` `d = 2` arm on the same anchors
  ([return-band consumer witness](2026-12-01-return-band-consumer-witness.md)) lost `1.76–1.93×`
  warm to direct edges with a branchy step at `0.662` ff/visit.
- **Carrying the band index alone is not enough.** Unbalanced, the derived bands fast-forward
  **`47.7` bands per visit (max 838)**: wide bands map onto long runs of narrow ones. `move_br_raw`
  is `5.55×` warm.

This is a prebuilt consumer witness on one VM, not a constructor, decoder-adoption or production
claim. No `src/`, root `Cargo.*`, `bench/` or `frontier/atlas/catalog.json` edits.

## Contract, pins and manifest

- **Operation:** exact first-return map of `FL` on `A`, words and dictionary fixed, emitted with
  `copy_chunks_32`; byte-identical to `mibz2::bwt::walk`. Fixture, derived model, primary-row rule,
  `packed_edges` and `derived_select_rle_u8` copied verbatim from the
  [routing harness](../../../research/permutation-product-probes/derived-column-routing/)
  ([routing receipt](2026-12-06-derived-column-routing.md)).
- **Registration:** committed `94f25b65` before any code (SHA-256 `b8385293…1a8a01` at that
  commit); Addendum A committed `3a94fd0a` before its census.
- **Crate:** [`research/permutation-product-probes/derived-column-move-structure/`](../../../research/permutation-product-probes/derived-column-move-structure/),
  `#![forbid(unsafe_code)]`, clippy `-D warnings` clean; `src/main.rs` SHA-256 `17b87e70…d1d898` for
  all timed runs (`d499c6ab…f38625` after Addendum A's census-only mode and rustfmt);
  record, raw per-repeat TSVs (including both VOID baseline runs), census, disassembly counts,
  `env.txt` and `data/SHA256SUMS`.
- **Corpus:** `wikidata.bz2` from `origin/bench-data` `a0692452`, SHA-256 `82f65ace…c29915`,
  held-out last 116 primary blocks (`104,398,845` B).
- **Machine:** 4-vCPU Xeon @ 2.30 GHz KVM VM (AVX-512, 48 KiB L1d, 2 MiB L2 per core), pinned to
  one CPU, 9 interleaved order-reversed repeats, warm and 64 MiB-evict cold cells, baseline and
  `-C target-cpu=native`. Not the routing receipt's 2-vCPU Haswell: here `u8` is `1.41×` warm
  native against `1.17×` there, so cross-receipt ratios do not transfer.

## Exactness

Synthetic `105 / 105` (15 fixtures, all primary-row cases, periodic and multi-cycle) and a seeded
random balancing stress `900 / 900` (`d ∈ {1, 2, 4}`, static `ff_max ≤ 2d` asserted); held-out
`116 / 116` blocks model-exact (`Inside 5`, `OutsideMeeting 111`) and `696 / 696` decodes
byte-identical (6 arms).

## Bytes, fast-forward and acquisition (116 held-out blocks)

| arm | bands | routing B (× packed) | ff/visit (max) | build ms |
|---|---:|---:|---:|---:|
| `packed_edges` | — | 11,328,176 (1.000) | — | fixture |
| `derived_select_rle_u8` | 741,399 | 5,847,585 (0.516) | — | 17.0 |
| `move_br_raw` | 741,399 | 5,936,760 (0.524) | 47.69 (838) | 17.0 |
| `move_br_d2` | 868,251 | 6,951,576 (0.614) | 0.671 (4) | 54.5 |
| `move_cmov_d1` | 986,535 | 7,899,704 (0.697) | 0.392 (2) | 69.9 |
| `move_cmov_d2` | 868,251 | 6,955,288 (0.614) | 0.671 (4) | 51.5 |

Build ms is the incremental single-threaded cost from the in-memory derived model to each layout
(band extraction, balancing, `band_of_row`, `dst_band`, packing, dictionary clone), summed over
116 blocks; transient memory is under 0.4 MB per block. Balancing adds `35–53 ms` over the `u8`
build — `3–5` native warm `packed_edges` passes — which a constructor would have to pay on top of
the bands that [`v4d`](../constructors/2026-12-06-derived-column-rle-constructor.md) already
yields at a cost that STOPPED its gate. Nothing here reopens that STOP.

## Same-run timings (medians, ms; ratio to `packed_edges`)

| arm | native warm | native cold | baseline warm (VOID ×2) | baseline cold (run 1 VALID) |
|---|---:|---:|---:|---:|
| `packed_edges` | 10.878 (1.000) | 25.630 (1.000) | 10.064 / 10.417 | 22.993 (1.000) |
| `derived_select_rle_u8` | 15.372 (1.413) | 28.253 (1.102) | 1.513 / 1.488 | 26.798 (1.166) |
| `move_br_raw` | 60.361 (5.549) | 71.879 (2.804) | 6.185 / 6.415 | 72.450 (3.151) |
| `move_br_d2` | 21.527 (1.979) | 32.163 (1.255) | 2.229 / 2.197 | 33.079 (1.439) |
| `move_cmov_d1` | 13.843 (1.273) | 26.830 (1.047) | 1.383 / 1.416 | 27.663 (1.203) |
| `move_cmov_d2` | 13.863 (1.274) | 26.415 (1.031) | 1.377 / 1.346 | 25.996 (1.131) |

Validity (`packed_edges` max/min ≤ 1.25): native warm 1.165, cold 1.174; baseline run 1 warm
1.339 (VOID), cold 1.196; baseline retry warm 1.308, cold 1.590 (both VOID). Baseline warm
columns give ratios only, run 1 / retry.

## Caveats and the smallest distinct next question

- One VM with a large private L2, where every table fits; the cold cell evicts 64 MiB per pass. No
  i9-10900K evidence. The verdict rests on the native build only.
- After removing misprediction, the window arms' residual `~27%` warm gap is the critical-path
  select over `2d + 1` records that follows the one dependent load `packed_edges` also pays.
- **Zero fast-forward is closed (Addendum A, frozen before computing).** The image-aligned
  refinement of the derived bands collapses to one band per anchor on `116 / 116` blocks
  (`B_align = k = 2,831,933`, `2.00×` packed). This is forced: at the fixpoint every band is one
  image, so `FL_D` translates bands onto bands and preserves the offset within a band; on a
  single-cycle return map the orbit then reaches every row only if all widths are 1 (with `c`
  cycles, widths are at most `c`). Any sub-anchor move layout of these maps must pay some
  fast-forward, so the residual window cost is structural, not a layout accident.
- **No further arm is justified on this map.** A remaining lever would have to cut the critical
  path of the bounded select itself (for example a SIMD compare of the `2d + 1` ends), which is a
  micro-architectural question for decoder work, not a representation question.
