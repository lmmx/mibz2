# Investigation: depth-one columns plus the interval tree as a stored representation

Append-only. Investigation `permutation-product-discovery--depth-one-interval-tree-storage`,
mechanism `depth-one-plus-interval-tree-representation`, campaign lead 5. Frozen contract:
[registration.md](registration.md) (commit `799ab983`, SHA-256 `cca34d07…6131ba`), frozen before
any implementation or data.

## 2026-12-06 — census, decisions, verdict

**Setup.** Corpus `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with
`bench/wikidata.py` (needs `lbzip2` installed for `examples/windows.rs`), SHA-256 `82f65ace…9915`.
Standalone probe crate `src/main.rs` (`#![forbid(unsafe_code)]`, public `mibz2` API only; Open
admission copied unchanged from `depth-one-routing-acquisition`). `cargo fmt --check` and
`cargo clippy --release -- -D warnings` clean. Run:

```
cargo build --release
./target/release/depth-one-interval-tree-storage run wikidata.bz2 data   # about 7 s on 4 vCPU
python3 -I analyse.py > data/analysis.txt
```

The lint fix (`clippy::type_complexity` allowance) was made after the first full run; a second run
produced byte-identical `heldout_blocks.tsv`, `heldout_contexts.tsv` and `heldout_summary.txt`.

**E0: PASS.** `sum n = 104,398,845`, `sum r(L) = 7,508,693`; 1,392 per-block values (`n`, `r(L)`,
`sigma`, `w0`, `|C|`, `|W|`, `r(L_W)`, `r(L_C)`, `sigma_C`, `sum_c r(L_c)`, `sum_c sigma_c`, trigram
count in `C`) equal the prior probe's `heldout_blocks.tsv` with 0 mismatches. Every computed
section passed contiguity (row-order changes `= sigma_W - 1` against a hash-set distinct count) and
the derived-BWT identity `LF(L_W) = rho_W`. The theorem's reconstruction of `L_W` from `L_C` and the
interval alone matched direct spelling on all **1,856** (block, trigram) targets, and its forward
excursions tiled `C` exactly (`|C|` steps per target). As a byte-formula cross-check, the top trigram
gives `T = 5,845,729` and `D = 25,494,142` against the derived-column-routing receipt's
`derived_select_rle_u8` `5,847,585` (on `A = I(w) ∪ {orig_ptr}`) and fixture dictionary `25,498,728`
(padded layout): within 0.03%.

**Q1: census by depth (sums over 116 blocks, fractions of `n`).**

| section | k/n | sigma | r / k | H0 b/row | routing T | dict D | T + D | packed 4k |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `C = I(w0)` | 0.1501 | 375,160 | 0.0590 | 5.54 | 0.2056 | 0.1465 | 0.3521 | 0.6003 |
| `B = I(w0 w1)` | 0.0455 | 436,850 | 0.1683 | 7.18 | 0.0769 | 0.2086 | **0.2855** | 0.1820 |
| `W = I(w)` | 0.0271 | 422,571 | 0.2618 | 7.71 | 0.0560 | 0.2442 | 0.3002 | 0.1085 |

All-letter depth-one layer: `S_1 = sum_c T(I(c)) = 214,500,177` B (`2.055 n`); its dictionaries
`6.74 GB` (`64.6 n`: each rare letter's return words spell almost the whole text). Full ordered
interval tree: `58,565,920` internal intervals (`0.561 n`), `2 (n + m)` bits `= 0.390 n` bytes.

**D2 (all-letter storage): dominated by `L`.** `S_1 + tree / 8 = 255,241,368` B `= 2.445 n`
against `n` for `L`, which determines the whole family.

**D1 (single-letter storage against per-context tables) and D3 (on-demand).** Over all 116
blocks (each has at least 16 trigrams inside `C`):

| K | R_K routing-only | R'_K decode-capable | literal ops / context / n | imported labelled `C -> W` sub / context / n |
|---:|---:|---:|---:|---:|
| 1 | 3.6723 | 1.1730 | 0.3142 | 0.0225 |
| 2 | 2.1469 | **0.5565** | 0.3093 | 0.0217 |
| 4 | 1.4472 | 0.2174 | 0.2877 | 0.0268 |
| 8 | 0.9480 | 0.0911 | 0.2710 | 0.0300 |
| 16 | **0.6750** | 0.0350 | 0.2434 | 0.0329 |

Per-block `R_16` ranges `0.458–0.731` (all 116 blocks `<= 0.75`); per-block `R_1` ranges
`3.13–3.98`. `K* = 16` (routing-only), `K'* = 2` (decode-capable). The imported labelled band counts
are `fact_lab_sub(K) - sum L_to_C_sub` from the prior probe; the identity
`sum L_to_C_sub + sum C_to_W_lab_sub = fact_lab_sub(K = 1) = 12,791,713` holds, and
`L -> C` costs `10,443,926` steps (`0.100 n`). D3 holds at every `K` through band elimination
and fails at every `K` through the literal row walk.

**Verdict (frozen rule): PASS**, `K* = 16`, D3 at `K*` via labelled band elimination
(`0.033 n` per context). Narrow, and with D2 dominated:

1. Routing-only depth-one storage is 3.7× one trigram table and breaks even only when 16 contexts
   inside one first-letter section are wanted at once. No current consumer wants more than one.
2. The decode-capable crossover at `K = 2` comes from per-context dictionaries: a lower-ranked
   trigram's return words spell most of the block, so its dictionary approaches `n`, while depth-one
   words of the shared letter are short and factor every deeper word. For decoding alone one
   decode-capable table already suffices, so this crossover has no decoding use either.
3. The literal construction (walk every excursion) costs `|C| + comparisons ≈ 0.24–0.31 n` per
   context and is not the cheap route; band elimination on the stored bands is.
4. The cost of holding `L_C` at all is `L -> C` at `0.100 n` labelled sub steps on top, already
   priced by the prior probe; this investigation adds no acquisition evidence.
5. Descriptively, the bigram section has the smallest decode-capable footprint of the chain
   (`0.2855 n` against `0.3002 n` for the trigram and `0.3521 n` for the letter): dictionary bytes
   rise with depth faster than routing bytes fall. Its anchor count is `1.68×` the trigram's, so
   this is not a consumer claim.

**Open (not taken):** a consumer that genuinely needs many contexts inside one first-letter
section, such as several lanes started from distinct contexts or the composition-tree context
choice of lead 6, is the only place the stored pair can pay; it must still carry `L -> C`.
