# Constructor receipt: `wf1`'s baseline-build penalty is its software popcount; a popcount-free rank does not remove it (STOP)

- **Date:** 2026-12-08. **Claim:** `permutation-constructor-golf--wavefront-rank-popcnt-dispatch`
  (mechanism `wavefront-rank-popcnt-dispatch`). **Disposition:** attribution confirmed in
  instructions; popcount-free rank **STOP**; no valid timing cell.
- **Target:** `wf1_wavefront_fused`, the derived-column constructor of
  [`2026-12-07-wavefront-factored-column-constructor.md`](2026-12-07-wavefront-factored-column-constructor.md)
  (i9 STOP: `wf1/v4d` 1.143 baseline, 0.970 native). Its record named popcount-free rank as the
  residual lever and attributed the build gap to the rank's software popcount without measuring it.
- **Prior attempt:** production solved the same problem in the 16 November stop walk by dispatching
  the CPU's popcount at run time (`docs/journal/2026-11-16-lazy-stop-walk.md`, item 6). That needs
  `unsafe` (B5); this probe forbids `unsafe`.
- **Kind:** offline mechanism diagnostic; unpriced (no `frontier/atlas/catalog.json` row).
- **Registration:** [`registration.md`](../../../research/permutation-constructor-probes/wavefront-rank-popcnt-dispatch/registration.md),
  frozen at `7b9619475d`. Two amendments, each frozen before its data:
  [`INVESTIGATION.md`](../../../research/permutation-constructor-probes/wavefront-rank-popcnt-dispatch/INVESTIGATION.md)
  §4 (`efa159b29e`, instruction counts) and §5 (`4f41b80130`, skylake stand-ins and one repair).
- **Input:** `wikidata.bz2` SHA-256 `82f65ace…c29915`; 116 held-out blocks, 104,398,845 output bytes.
- **Machine:** cloud VM, Intel Xeon @ 2.10 GHz, `rustc 1.99.1`, valgrind callgrind.

## Method

The crate is `wf1`'s frozen code at `bdd9a455`, with one added Cargo feature and one probe command.
`bytecum` replaces `Rank::idx`'s popcount with per-byte cumulative counts (one `u64` per 64-row
word) plus a 2 KiB in-byte table. `swarcum` adds the repair: it builds those bytes with a SWAR byte
count and one prefix multiply. Builds: baseline (A), baseline plus `popcnt` (B), skylake (C_skl),
`bytecum` baseline (D), `bytecum` skylake (E_skl) and `swarcum` baseline (F). `irwf` runs `wf1`
construction plus `consume_rle_u8` over the held-out blocks once inside one non-inlined function,
and callgrind collects only that function.

## Results

- **Exact:** every binary, byte-exact on 15/15 routing fixtures, the 14-case suite and 233/233
  Wikidata blocks, with identical guard decisions. The rank layouts also pass a unit test that
  checks every row.
- **Timing, attempt 1: INVALID.** The control spread was 1.44–1.62 against the 1.25 bound in every
  cell, and single `wf1` repeats varied by ±25–35%. No timing verdict.
- **Instructions (collected `Ir`, fraction of A):**

| A base | B +popcnt | C_skl | D bytecum | E_skl bytecum | F swarcum |
|---:|---:|---:|---:|---:|---:|
| 4,660.2M | 3,944.3M (0.846) | 3,912.1M (0.840) | 4,693.1M (1.007) | 4,361.6M (0.936) | 4,468.0M (0.959) |

- **Attribution: confirmed.** Adding `popcnt` alone removes 715.9M of the 748.1M instructions
  between the baseline and skylake builds (95.7%). Every difference lies inside `construct_wf`.
- **Popcount-free rank: STOP.** It recovers −4.6% (D) and +26.9% (F) of the popcount excess,
  against the frozen 75%. Under skylake it costs 11.5% more than `popcnt`.

## What it means

- The i9 receipt's baseline penalty is a codegen fact about one instruction, not a property of the
  wavefront route. Measured in instructions, it is 15.4% of `wf1`'s pass.
- A rank that avoids popcount pays about six more instructions per lookup than one `popcnt`, and
  `wf1` makes enough lookups for that to stay large. So the only instruction-level remedy is runtime
  dispatch of `POPCNT`, which needs `unsafe` (B5).
- Dispatch is worth building only if this constructor becomes a production candidate. It is not one
  now: construction alone is about 2× four-lane Open.
- For future constructors in this programme, give a rank-heavy design a `+popcnt` build or runtime
  dispatch before its baseline cell is read as a verdict on the method.
- **Gap moved:** 0 ms of decoder-composition lead 0's 16 ms. No catalogue row, queue entry or
  `src/` change.
