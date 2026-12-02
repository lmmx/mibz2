# Investigation log: explore--open-buffer-zero-fill

Append-only. Code pin: origin/master 7c32a375bc. VM: 4 vCPU Xeon (AVX-512), no PMU.
Corpus: corpora/wikidata.bz2 sha256 82f65ace… (431 blocks, 209,700,196 B decoded;
built from bench-data windows with bench/wikidata.py; lbzip2 cross-check replaced by a
`bzip2 -dc` shim because lbzip2 is not installed here).

## 1. Attribution (2026-12-02, gdb, exact)

gdb breakpoints on glibc `__memset_avx512_unaligned_erms` with `$rdx > 65536`, first `src/`
frame aggregated (`memset_attr.py`, `memset.gdb`).

| driver | path | memset >64 KiB | site |
|---|---|---:|---|
| `block_costs.rs` (notebook 2026-12-02-explore-machine-capacity), 1 pass | `decode_block` | 189 calls, 170.1 MB | `src/open.rs:394` `out.resize(n + INLINE, 0)` in `construct_capped` |
| same | `decode_block` | 4 calls, 0.8 MB | `src/open.rs:481` `edges.resize` |
| `bzcat` with `StreamDecoder::workers(t, 4t, k, lazy=true)` (shipped lazy OpenCells workers), t=1 | `decode_owned` | 1 call, 0.9 MB | `src/open.rs:394` |
| same, t=4 | `decode_owned` | 6 calls, 5.4 MB | `src/open.rs:394` |
| `StreamDecoder::new` at 2T on this VM (plan not lazy here) | eager Cells | 196 calls, 25.4 MB | `src/cells_owned.rs:75` (`positions_table`) |

Mechanism (logged `out.len()` at the site): on `decode_block` the walk buffer is the shared
scratch `s.ll`; Wikidata interleaves 197 sub-1 kB blocks whose column route `ll.clear()`s it
(`src/mtf.rs`), so the next ~900 kB Open block zero-fills all of `n + 16` again. On the
parallel workers `decode_owned` takes `out` from the recycled pool, used only for blocks of
`POOLED_FROM` rows or more (`src/parallel.rs:1391-1401`), whose length is retained (no
`clear` anywhere on that route), so `resize` zeroes only the growth: once per pool buffer.

Exactness side check: with the buffer filled with 0xA5 instead of 0 (temporary local edit,
not committed), lazy workers at 2T and 4T still produce sha256 3f075e30… = `bzip2 -dc`.
The zeros are not read; only the pool's warm-up pays them.

**Consequence:** the 4.7% `memset` instruction share in the capacity note is a property of
the single-thread driver, not of the shipped workers. No production lever here (≤ 5.4 MB of
209.7 MB, warm-up only). The open question becomes whether `station_balance` (which also uses
`decode_block` with one shared scratch, `examples/station_balance.rs:27-42`) overstates W.

## 2. Frozen comparison: does the shared-scratch zero-fill inflate a station_balance-style W?

Frozen before data.
- A: `zz_wcost` with one `Scratch<OpenCells>` for every block (station_balance's shape).
- B: same, but blocks with `syms.len() < SMALL` (=1,000 symbols, below any Open admission)
  use a second scratch, so the large-block scratch keeps its length as the pooled workers do.
- Metric: sum over blocks of best-of-5 `decode_block` ns (station_balance's W statistic),
  one process per arm, pinned to CPU 1, arms alternated A,B ×6.
- Exactness: hash of all blocks' output must match between A and B and `bzip2 -dc`.
- Rule: report B/A per pair. "Material W overstatement" iff all 6 paired ratios < 1 and the
  median saving ≥ 0.5% of W; "not material" iff the median saving < 0.5%; otherwise
  inconclusive. Budget: 30 min VM compute; no further arms without a new frozen rule.

### 2a. Result (raw: `ab_raw.tsv`)

Paired B/A (W sum, best-of-5 per block): 0.9367, 0.9889, 0.9940, 1.0532, 0.9294, 0.9918;
median **0.9904**. All 12 runs hash `7e03818a3b10adaa` = FNV-1a of `bzip2 -dc` output.
Frozen verdict: **INCONCLUSIVE** (median saving 0.96% ≥ 0.5%, but pair 4 > 1). VM run-to-run
noise (±5%) exceeds the effect. Not re-run unchanged.

### 3. Deterministic follow-up (counts, not a timing comparison)

gdb memset >64 KiB, one pass (`memset_attr.py`): A 189 fills, 170,092,763 B at
`src/open.rs:394`; B **1 fill, 899,946 B**. Splitting the scratch removes 169.2 MB of
zero-fill per Wikidata x1 pass, exactly the 1T-only fill.

Price of the fill alone (`zerofill.rs`, 189 × `clear` + `resize(900_016, 0)` on a retained
buffer, best of 20, pinned, 3 runs): 2.71–2.74 ms (≈62 GB/s, L2-warm). That is ≈1.0% of the
≈275–295 ms W sum, consistent with the inconclusive ≈1% median above.

Derived, not measured: on the i9 (256 KiB L2, so a 900 kB fill streams through L3 at a
lower rate) the same 4 × 169 MB per Wikidata x4 pass would be of order 20–35 ms of
station_balance's ≈1,175 ms W (≈2–3%), or ≈3–4 ms on W/8. The 1 December readback's pinned
10T/8W margin `W/8 − S = +6.9 ms` is the same order, so that margin carries this
instrument bias and should not be read as a robust worker-bound verdict.

## 4. Conclusion

- No production lever: shipped lazy workers already avoid the fill (retained-length pooled
  buffers); ≤ 5.4 MB of warm-up at 4T. Independently consistent with the same-day
  `explore-open-work-anatomy` finding (synthetic fixtures), now confirmed on the real corpus
  and the shipped `workers(.., lazy=true)` route with byte-exact poison and gdb byte counts.
- Instrument caveat: `examples/station_balance.rs` (one shared scratch) charges W with a fill
  the workers do not pay, about 1% on this VM and plausibly 2–3% on the i9 (derived).
  A faithful W would route sub-`POOLED_FROM` blocks through a second scratch, as `wcost.rs`
  arm B does (exact, 1 fill per pass). Changing the instrument would break the series'
  comparability, so it is left as an opening for whoever next owns a station readback.
- Next lever in this area (the parallel `unrle_in_place` up-shift copy) is held by
  `decoder-composition--rle1-inplace-shift`; not duplicated.
