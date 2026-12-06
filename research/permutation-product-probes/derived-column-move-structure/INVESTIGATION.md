# Investigation record: `derived-column-move-structure`

Investigation `permutation-product-discovery--derived-column-move-structure` (draws on
`derived-column-routing@7620a4da`). Frozen registration: [`registration.md`](registration.md),
committed at `94f25b65` before any code, SHA-256
`b8385293a16bf50d41982d04599b3457029746074602d57075b7234e1b4a8a01`. Product receipt:
[`frontier/atlas/products/2026-12-06-derived-column-move-structure.md`](../../../frontier/atlas/products/2026-12-06-derived-column-move-structure.md).

## Attempt 1 (the only attempt): four move arms against `packed_edges` and `derived_select_rle_u8`

**Code pin.** `src/main.rs` SHA-256 `17b87e707f584dda93a1457b28d3c561a16f55210ecc36f4ae41a63006d1d898` for every
timed run (Addendum A later added only the `--align-census` mode; final file
`d499c6aba842aa7fce545918f53201abef6c49220e6d25884b64511ee2f38625`, consumers unchanged; rustfmt applied after the runs),
`#![forbid(unsafe_code)]`, `cargo clippy --release -- -D warnings` clean. The fixture, derived
model, primary-row rule, `packed_edges` and `derived_select_rle_u8` are copied verbatim from
`../derived-column-routing/src/main.rs` (Wavelet Matrix, reverse, bit-packed and Open arms
removed; dead fields kept under `#[allow(dead_code)]` rather than edited).

**Input pin.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` via
`bench/wikidata.py build` (needed `lbzip2`, installed with apt), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; 431 blocks, 233 primary,
held-out last 116 (`104,398,845` B).

**Machine.** 4-vCPU Intel Xeon @ 2.30 GHz KVM VM with AVX-512, 48 KiB L1d and 2 MiB L2 per
core ([`data/env.txt`](data/env.txt)); this is **not** the 2-vCPU Haswell of the routing receipt,
and the cross-machine ratios differ (below). Every run pinned with `taskset -c 1`, 9 interleaved
order-reversed repeats.

### Exactness (before timing)

- Synthetic: `105 / 105` (15 routing fixtures × 7 checks: the 6 arms plus a branchy `d = 1`
  stress), `0xA5` poison prefill; primary-row cases `Inside 8 / OutsideMeeting 6 / OutsideDisjoint 1`.
- Random balancing stress: `900 / 900` (300 seeded random texts, alphabet 2–6, length 64–1,563,
  `d ∈ {1, 2, 4}`), each asserting static `ff_max ≤ 2d`, the record/row invariant on every visited
  row and a byte-exact decode.
- Held-out Wikidata: derived model exact against the fixture on `116 / 116` blocks
  (`Inside 5 / OutsideMeeting 111 / OutsideDisjoint 0`); full decode `696 / 696` byte-identical
  (116 blocks × 6 arms). Census in [`data/census_blocks.tsv`](data/census_blocks.tsv).

### Census (identical across builds)

| arm | bands | splits | routing B (× packed) | ff/visit | ff max / visit | build ms (116 blocks) |
|---|---:|---:|---:|---:|---:|---:|
| `packed_edges` | — | — | 11,328,176 (1.000) | — | — | (fixture) |
| `derived_select_rle_u8` | 741,399 | — | 5,847,585 (0.516) | — | — | 17.0 |
| `move_br_raw` | 741,399 | 0 | 5,936,760 (0.524) | **47.69** | **838** | 17.0 |
| `move_br_d2` | 868,251 | 126,852 | 6,951,576 (0.614) | 0.671 | 4 | 54.5 |
| `move_cmov_d1` | 986,535 | 245,136 | 7,899,704 (0.697) | 0.392 | 2 | 69.9 |
| `move_cmov_d2` | 868,251 | 126,852 | 6,955,288 (0.614) | 0.671 | 4 | 51.5 |

Visits: `2,831,822` walk steps for every move arm; `packed_edges` counts `2,832,044` because it
also counts the two halves of each of the 111 split excursions (`2 × 111 = 222`), which the
derived arms emit from the primary-row exception. Balancing reached its fixpoint in at most 5
(`d = 2`) and 8 (`d = 1`) passes. Build times include cloning the shared dictionary, equally for
`u8` and every move arm; transient memory per block is `k + 1` bytes (`is_start`), `2k` bytes
(`band_of_row`) and `16 · B_bal` bytes (band list), under 0.4 MB at the largest block
(`k = 29,655`, `B_d1 = 15,428`).

### Timing runs (all retained)

| run | `packed_edges` warm / cold spread | cells |
|---|---|---|
| baseline run 1 ([`data/baseline_run1_void_*`](data/)) | 1.339 / 1.196 | warm VOID, cold VALID |
| baseline retry ([`data/baseline_*`](data/)) | 1.308 / 1.590 | warm VOID, cold VOID |
| native ([`data/native_*`](data/)) | 1.165 / 1.174 | both VALID |

Native, medians in ms (ratio to `packed_edges`):

| arm | warm | cold |
|---|---:|---:|
| `packed_edges` | 10.878 (1.000) | 25.630 (1.000) |
| `derived_select_rle_u8` | 15.372 (1.413) | 28.253 (1.102) |
| `move_br_raw` | 60.361 (5.549) | 71.879 (2.804) |
| `move_br_d2` | 21.527 (1.979) | 32.163 (1.255) |
| `move_cmov_d1` | 13.843 (1.273) | 26.830 (1.047) |
| `move_cmov_d2` | 13.863 (1.274) | 26.415 (1.031) |

Paired native repeats: `move_cmov_d1` faster than `u8` warm 9/9 and cold 9/9; `move_cmov_d2`
8/9 and 8/9; `move_cmov_d2` faster than `move_br_d2` 9/9 in both cells. No repeat of any move arm
came within `1.05×` of the same repeat's `packed_edges` warm.

Baseline (descriptive only, VOID cells): warm `u8` 1.513 / 1.488, `cmov_d2` 1.377 / 1.346,
`cmov_d1` 1.383 / 1.416, `br_d2` 2.229 / 2.197, `br_raw` 6.18 / 6.42 across the two runs — the
same ordering as native.

Disassembly ([`data/disasm_counts.txt`](data/disasm_counts.txt)): the window consumers carry
`+2` (`d = 1`) and `+6` (`d = 2`) `cmov` over the branchy consumer and no fast-forward loop
branch (`jcc` 68 against 70).

### Verdict under the frozen rule

- **Byte gate:** all four move arms pass (`0.524–0.697×`).
- **PASS: not met.** In the only build with valid warm cells, the best move arm is `1.273×`
  warm (`> 1.05`) and `1.031×` cold (`> 1.00`). PASS fails whatever the baseline build would show.
- **IMPROVE: met in the valid build, not certifiable.** Native warm `1.273 / 1.274` against
  `u8`'s `1.413` (`−0.14`, beyond the `−0.05` margin), but the rule needs both warm cells valid
  and the baseline warm cell was VOID in the run and its retry. Recorded as **FAIL (gap not
  closed); IMPROVE uncertified (baseline INCONCLUSIVE)**.
- **Misprediction hypothesis: supported.** At identical bands and fast-forward counts, the
  branchless window beats the branchy step by `1.55×` warm and `1.22×` cold (9/9 paired repeats
  in both). This explains most of the earlier `16 B/band` arm's warm loss.
- **Single-load hypothesis: falsified.** Without balancing, the move structure fast-forwards 47.7
  bands per visit (max 838): wide derived bands map onto long runs of narrow ones, so carrying the
  band index alone is `5.5×` slower than packed edges, not faster than `u8`.

### What the result leaves

The residual native warm gap (`~27%`) of the window arms is the cost of reading `2d + 1`
records and selecting among them on the critical path, after one dependent load that matches
`packed_edges`. It is not misprediction and not a second cache miss (the whole block's table
fits in L2 on this machine). Closing it would need fast-forward to vanish without the window —
an image-aligned band refinement (no input-band start strictly inside any image), whose size is
unmeasured here; `d = 1` balancing already adds 33% bands and reaches `0.697×` routing bytes,
near the `0.75×` cap, so such a refinement has little byte room. No
further arm is justified inside this registration; the timing budget (two runs per build) is
spent.

## Addendum A: image-aligned refinement census (frozen at `3a94fd0a` before computing)

Splitting at every band start strictly inside an image until none remains (the `d = 0` limit)
terminates on every held-out block at **`B_align = k`**: `116 / 116` blocks collapse to one band
per anchor (`2,831,933` bands, `3.82×` `B_0`, up to 211 passes), decodes byte-exact with zero
fast-forward, routing `22,661,032 B` = **`2.00×` packed**. **Decision: EXCEEDS the `0.75×` gate;
the zero-fast-forward move layout is closed on this map.** Raw census:
[`data/align_census.tsv`](data/align_census.tsv).

**Why it must collapse (proof).** At the fixpoint no input-band start lies strictly inside any
image `J_j`, so each image lies inside one band. Images and bands both partition `A` and are equal
in number, so every band is exactly one image: `FL_D` maps each band onto a band by translation,
preserving the offset within the band. If `FL_D` is a single cycle on `A` (every primitive
single-cycle block; the first-return map of one cycle to a subset is one cycle), the orbit of a
row at offset 0 visits only rows at offset 0, so it covers `A` only if every band has width 1.
More generally, a zero-fast-forward band partition of a return map with `c` cycles has every band
width at most `c`. Zero fast-forward and sub-anchor routing bytes are therefore incompatible on
these blocks; some fast-forward (or another navigation step) is intrinsic, which is what the window
select pays for.
