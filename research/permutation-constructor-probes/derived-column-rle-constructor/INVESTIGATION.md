# Investigation: v4d bands as derived-column runs, and a direct run-coded constructor

Append-only record for claim `derived-column-rle-constructor`. Registration frozen at
`67ae547594a884646056fa8f235edafeee2ec235`
([`registration.md`](registration.md), SHA-256
`4d7fa8ea3defbe416d1c911a62ad938356b06b7992c19c1a49ca26d61e2aec23`) before any implementation,
census or timing.

## Pins

- Base: `origin/master` `23148a226cd13c51be90c71c8ec79d27947e8be9`.
- Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`
  via `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`;
  held-out = last 116 of the 233 admitted primary blocks (`104,398,845` B).
- Crate: copy of `research/permutation-constructor-probes/top3gram-flat-c32/src/` (blob of
  `endpoint_v4b.rs` at base `f42b2dcf…`). `endpoint_ind.rs`, `endpoint_v4c.rs`, `open_core.rs`
  are byte-identical; `constructors.rs` differs only by `pub(crate)` on `repeat` and
  `copy_chunks_32` and one scratch field; `endpoint_v4b.rs` differs only by additions (an import,
  one scratch field, `run_v4e_with`, `construct_v4e_bands_rle_u8`), so the `v4d` path is the frozen
  code. New: `src/rle.rs` (layout and consumer copied from `derived-column-routing`'s
  `DerivedSelectRleU8` / `consume_derived_select_rle_u8`; builder new), `src/census.rs` (Stage 0;
  the 15 routing fixtures copied verbatim). `#![forbid(unsafe_code)]`; `cargo fmt --check` and
  `cargo clippy --release -- -D warnings` clean. Source and binary SHA-256 in `data/SHA256SUMS`
  and `data/binaries.sha256`.
- Machine: this session's 4-vCPU KVM container, Intel Xeon @ 2.10 GHz (AVX2, BMI2; 48 KiB L1d,
  2 MiB L2 per core, 260 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`; `data/environment.txt`.
  Not the Haswell VM of the earlier receipts and not the i9-10900K.

## Stage 0: band/run alignment (structural)

`census` (`data/census_stage0.tsv`, one row per block): `v4d`'s surviving Side-0 bands against an
independent reference built from `v0_fl_chase`'s per-anchor map on `A`, with the primary row undone
(the `orig_ptr` anchor removed; `r_split` restored to its full return word `s1 s2` and successor
`r_dest`). Every `v4d` band was first checked to expand to exactly the reference per-anchor
`(next, word)` on `A`.

Held-out totals: `k = 2,831,933`, `bands_v4d = 741,512`, maximal bands on `A` `= 741,512`,
`r_D = 741,399` — both receipts' numbers reproduced independently.

**The 113 differences, accounted for:**

| term | held-out total | where |
|---|---:|---|
| `Δ_orig` (the `orig_ptr` anchor is its own band) | 111 | every `OutsideMeeting` block, one each |
| `Δ_split` (`r_split`'s changed word splits its F-band) | 2 | block 108 only |
| `Δ_nonmax` (adjacent mergeable `v4d` bands) | 0 | — |
| `Δ_merge` (primary-row pieces joining a neighbour on `A`) | 0 | — |
| residue | 0 | — |

- Primary-row cases: `Inside = 5` (difference 0 each), `OutsideMeeting = 111`, `OutsideDisjoint = 0`,
  as in the routing receipt.
- In 110 of the 111 `OutsideMeeting` blocks the split excursion's full word `s1 s2` occurs once in
  `L_D`, so its F-band has width 1 and the change costs only the `orig_ptr` band (+1). In block 108
  (`n = 900,000`, `k = 23,582`) `s1 s2` is not unique: `r_split` sits strictly inside a reference
  F-band of width 3,113, so on `A` that band becomes three pieces (+2) and the block contributes +3.
- `v4d` never leaves a non-maximal band: its elimination produces exactly the maximal slope-1,
  equal-word pieces of the return map on `A`.
- Synthetic: all 15 routing fixtures (Inside 8, OutsideMeeting 6, OutsideDisjoint 1, including
  periodic and multi-cycle) have residue 0 and `Δ_nonmax = 0`; `json_rep` has `Δ_split = 1`.

**Canonical equality:** after taking the `orig_ptr` anchor out and resolving `r_split` to its
derived letter (merging with a neighbour only when that neighbour carries the same word bytes
`s1 s2` and the same delta), the pieces `v4e` writes equal the reference F-bands
`(start, width, delta, word)` on 116/116 held-out blocks and 15/15 fixtures; `v4e` writes 741,399
bands. Decode via `consume_rle_u8` byte-identical to `walk` on all of them.

**Verdict (registered rule):** every difference is accounted for and the canonical lists are
equal, so the priced arm is `v4e_bands_rle_u8`.

## Stage 1: exactness before timing

`exact4e` (`data/exact4e_{baseline,native}.txt`, both builds): `v4e` and `v4d` side by side, same
surviving band count and identical dictionary (`spans`, `spelling`), both byte-identical to `walk`:
15/15 routing fixtures, 14/14 crate synthetic suite, guard corpora with identical decline
decisions (`guard_runs` 8/8 declined, `guard_random` 8/8 declined, `guard_text` 8/8 exact), all
233 primary Wikidata blocks; held-out 116/116, `v4e` bands 741,399.

## Stage 2: timing

`bench4e`: `ctrl_open_fwd_4lane`, `v4d_endpoint_direct7`, `v4e_bands_rle_u8`, same run,
interleaved with rotating order, pinned (`taskset`, one core), 7 repeats, `WARM` and `EVICT64`,
baseline and native builds. Raw: `data/heldout_{baseline,native}_run{1,2}_void{.txt,_repeats.tsv}`;
summary recomputed from the raw TSVs by `paired_summary.py` into `data/paired_summary.txt`.

**Validity: 0 of 4 cells valid.** Run 1 control spreads 1.64 / 1.98 (baseline warm / evict),
1.68 / 1.73 (native); the registered single retry gave 1.40 / 1.43 and 1.39 / 1.38. Every cell is
`VOID`; the outliers are single slow repeats of a ~150 ms control on a shared host (load average
0.8–1.0, the process itself). Figures below are descriptive, not gated.

| run, build, cell | Open `C+E` | `v4d` `C+E` | `v4e` `C+E` | `v4e/v4d` (paired lower) | `v4e/Open` | `E` `v4e/v4d` |
|---|---:|---:|---:|---:|---:|---:|
| 1 base WARM | 155.30 | 424.11 | 438.51 | 1.034 (3/7) | 2.82 | 1.30× |
| 1 base EVICT64 | 180.84 | 465.67 | 460.37 | 0.989 (3/7) | 2.55 | 1.22× |
| 1 native WARM | 150.97 | 384.07 | 371.10 | 0.966 (5/7) | 2.46 | 1.30× |
| 1 native EVICT64 | 208.45 | 551.20 | 560.01 | 1.016 (4/7) | 2.69 | 1.22× |
| 2 base WARM | 163.60 | 401.95 | 418.18 | 1.040 (2/7) | 2.56 | 1.34× |
| 2 base EVICT64 | 165.21 | 444.96 | 421.66 | 0.948 (5/7) | 2.55 | 1.20× |
| 2 native WARM | 156.04 | 452.93 | 443.25 | 0.979 (3/7) | 2.84 | 1.26× |
| 2 native EVICT64 | 157.51 | 416.42 | 412.87 | 0.992 (4/7) | 2.62 | 1.25× |

(ms, medians over 7 repeats, summed over the 116 blocks.) Routing bytes `5,847,585` vs
`11,328,176` (full `31.35` vs `36.83 MB`, same `25,498,728 B` dictionary, built inside `C` by the
same interning); `v4e` peak scratch `2,539.5` vs `2,439.7 KiB/blk` (the piece list).

## Verdict (frozen rule): STOP

- PASS needed at least two valid cells; there are none. Independently of validity, condition (b)
  fails in every cell of both runs: `v4e` is `2.46–2.84×` four-lane Open's `C+E`, against `≤ 1.00×`.
  Condition (a) is not shown either: `v4e/v4d` ranges `0.948–1.040`, with 2–5 of 7 paired repeats
  lower.
- Mechanism: writing the run-coded column from the bands is cheap but saves almost nothing.
  `v4d`'s per-anchor edge writes were never the cost; `prop` (elimination plus interning, ~255–375
  ms here) is ~70% of `C` and is shared by both arms unchanged. What `v4e` removes (2.83 M edge
  stores) is roughly what it adds (one `off_run` byte per anchor, one piece per band, the
  `r_split` resolution), and its consumer is `1.20–1.34×` slower than `consume_flat_c32_1lane`
  (`E` ~22 vs ~17 ms), as the routing receipt found warm.

## What this settles and the next distinct question

- **Settled (structural, exact):** `v4d`'s surviving bands *are* the derived column's runs on `A`.
  `bands(v4d) = r_D + [orig_ptr ∉ I] + Δ_split`, with `Δ_split` the pieces created where the split
  excursion's full word recurs; no non-maximal bands. On the held-out set: `741,512 = 741,399 +
  111 + 2`. The derived-BWT run structure is therefore already computed by endpoint induction, and
  `derived_select_rle_u8` is a by-product of `v4d` at no measurable constructor cost.
- **Consequence:** the constructor gap to Open is not in emitting any routing representation; it
  is the elimination itself. A rescue must obtain the runs of `L_D` without eliminating
  `n − m` rows, e.g. by producing word codes in row order from a streaming pass that already
  touches every row once (as Open's own wiring does), and would be a new investigation with a
  changed mechanism.
