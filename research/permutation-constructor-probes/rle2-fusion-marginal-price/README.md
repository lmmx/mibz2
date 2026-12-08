# Pricing fusion with the RLE2 pass (lead 0b)

Investigation `permutation-constructor-golf--rle2-fusion-marginal-price`, mechanism
`rle2-run-emission-marginal-price`. Registration frozen before data at `3c0e7077`
([`registration.md`](registration.md), SHA-256 `15d55765…a69d`). Standalone crate,
`#![forbid(unsafe_code)]`, depends on `mibz2` at the repository root with the `moonshot` feature,
which only makes `Runs::records` public. No `src/`, root `Cargo.*`, queue or catalogue edit.

## Reproduce

```bash
# corpus: bench/wikidata.py fetch + build from origin/bench-data a0692452 (needs lbzip2)
cargo build --release --manifest-path research/permutation-constructor-probes/rle2-fusion-marginal-price/Cargo.toml
taskset -c 0 research/permutation-constructor-probes/rle2-fusion-marginal-price/target/release/rle2-fusion-marginal-price target/corpora/wikidata.bz2 run.tsv
python3 research/permutation-constructor-probes/rle2-fusion-marginal-price/summarize.py run.tsv
```

Host: 4-vCPU KVM, Intel Xeon @ 2.30 GHz (AVX2), `rustc 1.99.1`, pinned to CPU 0. Not the i9.
Corpus `wikidata.bz2` SHA-256 `82f65ace…c29915`, all 431 blocks.

## Results ([`data/summary.txt`](data/summary.txt), raw per-block per-repeat rows in [`data/run.tsv`](data/run.tsv))

- **Exactness:** 431/431 blocks: `front`'s records expand to `mtf`'s `L` byte for byte, and the
  records merged across their 127-row cuts equal `L`'s maximal runs.
- **Run identity.** The registration's identity `literals + 1 = r` was misstated. The data give
  `r = literals` on 430 blocks and `r = literals + 1` on one (block 74, `n = 1`, coded by RUNA alone).
  The exact statement is `r = literals + [the block opens with RUNA/RUNB]`: a literal always changes
  the byte, so it always opens a run, and only a leading zero-run opens one without a literal. The
  rule is reported as it fell, not repaired.
- **Census (431 blocks):** `n = 209,706,557`, `r = 15,148,086` maximal `L`-runs (`n/r = 13.84`),
  16,327,418 records, 10,856,868 runs of length 1. 383 blocks take the run route (`takes_runs`);
  the other 48 hold 465 rows between them.
- **Timing (VALID; `mtf` corpus-total spread 1.0355 over 7 repeats):**

  | arm | ms (sum of per-block medians) | ns/row | ns/run |
  | --- | ---: | ---: | ---: |
  | `mtf` (scanner's column) | 86.43 | 0.412 | 5.71 |
  | `front` (run records from RLE2) | 32.22 | 0.154 | 2.13 |
  | `mtf_scan` (column, then a run scan) | 215.11 | 1.026 | 14.20 |

  `front/mtf = 0.3728` (per-repeat 0.3751–0.3845); `mtf_scan/mtf = 2.4889` (2.4645–2.4937).
- **Verdict under the frozen rule: FUSION-CHEAP.** Run data for `L` taken straight from the RLE2
  symbols costs 0.37× of writing `L`, and 0.15× of the post-hoc route that writes `L` and then scans
  it. This repeats the 10 November figure (0.409) on current code.
- **Unregistered context ([`data/context_decode.txt`](data/context_decode.txt)):** single-thread
  `mibz2::decode` of the whole corpus on the same host takes 440.9 ms (median of 7). The `front`
  stage is therefore about 7% of a 1-thread decode here, `mtf` about 20%, and `mtf_scan` about 49%.

## The paper pre-screen (lead 0's rule)

1. **The shipped decoder is already fused.** Open declares `reads_runs` (`src/open.rs`,
   `InverseBwt::reads_runs`), and `decode_block` sends every `takes_runs` block through
   `runs::front` instead of `mtf::mtf` (`src/lib.rs`). On Wikidata that covers 383 of 431 blocks
   and every block of any size. Open's input is the RLE2-fused run records, never `L`. Escape 1 is
   therefore not an untried lever at the level of `L`'s runs: it ships.
2. **What fusion can supply without traversal** is exactly what is a function of a run and its
   rank among the same byte's runs: the records, the byte counts, and from them `LF` at run
   granularity. `runs::fill` writes that `LF` table from the records with no sort or scatter, in at
   most `2r − 1` translation cells (`src/run_fed.rs`, Line A). This is depth zero: the band
   structure of `LF` itself, which is Open's own input.
3. **What it cannot supply is `L_D`.** For an anchor set `A` (for example `I(top_3gram) ∪
   {orig_ptr}`, `k = 2,831,933` anchors on the held-out 116 blocks), each derived letter is the
   anchor's return word: the `LF`-orbit segment up to the next anchor. Its code and its position in
   derived order depend on the orbit, not on any bounded window of the symbol stream, so they need
   a traversal over the bands the orbit crosses. The `v4e` receipt
   ([`2026-12-06-derived-column-rle-constructor.md`](../../../frontier/atlas/constructors/2026-12-06-derived-column-rle-constructor.md))
   puts that elimination at about 70% of its `C`. Output fragments have the same obstruction:
   placing a fragment needs its rows' output ranks, which are orbit positions. The one exception, a
   run of length `ℓ` mapping under `LF` to `ℓ` consecutive rows, is the band structure Open
   already uses.
4. **Consequence.** Fusion is symmetric. A derived-column constructor and Open would both start
   from the same records, at the same 0.154 ns a row. Fusion therefore cannot narrow the measured
   gap of the derived constructors against four-lane Open: 2.46–3.00× for the wavefront constructor
   on the i9 and 2.46–2.84× for `v4e` on a VM. The best it could do is remove a front stage that
   Open does not pay either. A constructor that built its runs post-hoc from `L` would pay
   `mtf_scan`, 6.7× `front` (about 49% of a 1-thread decode here). That is a cost to avoid, not a
   lever to find.
5. **What remains of lead 0b.** It is admissible only for a fused quantity beyond run records and
   `LF` bands that removes traversal: some orbit-dependent datum computable from the symbol stream.
   Under the census identity, a run boundary is exactly a literal, and `r` on held-out Wikidata is
   7,508,693 (`research/synthesis/open-residual-run-floor/`), against Open's 13.53M edges. Any such
   datum must say which of Open's edges it displaces (lead 0r's rule). None is proposed here.

## Source identity

The measured binary is `data/binaries.sha256` (`7313…433c`). The committed `src/main.rs` was
run through `rustfmt` after measurement (formatting only); it builds to `4085a7bc…ae0a`, which
differs only in panic-location metadata. `cargo clippy -D warnings` flags two `needless_range_loop`
style lints in the timing loop; they are left as measured.

## Budget

About 50 active minutes. One registered rule (the literal identity) was misstated and is reported
as it fell. No harness repair was needed.
