# Drop composition: census, paired VM price, Lean exactness

Investigation `explore--drop-composition-census` (21 December 2026). Journal:
[docs/journal/2026-12-21-drop-composition.md](../../../docs/journal/2026-12-21-drop-composition.md).
Verdict **STOP**: exact, but on the same machine the composition costs 4.9–9.5× the tour
time it saves.

## What is measured

Open's retained rows `R` (rows in L-runs of width ≤ 16, plus origPtr's row) each carry a
first-return link `psi_m(k)` and a return word `w(k)`. If `edges[k]` is written after
`edges[t]`, with `t = psi_m(k)`, then `k` can absorb `t` immediately:
`psi'(k) = psi'(t)` and `w'(k) = w(k) ++ w'(t)`, and `t` leaves the tour. `k` is `t`'s only
predecessor, so the result is the first-return structure on `R \ A`.

- `src/main.rs`: census over the 233 Open Wikidata blocks. It uses two write orders:
  - row order (M-17's Gauss–Seidel);
  - the order the shipped `wire_fwd_flatq_u16_avx2` writes rows, which is increasing F-row of the excursion's last row.

  It uses three caps:
  - L2: literal + literal only;
  - I16: the composed word stays inline, at most 16 bytes;
  - U: unlimited.

  Every variant's contracted tour is compared byte for byte with the uncontracted tour, and it must close after exactly `|R| - |A|` steps.
- `src/bin/price.rs`: a paired price screen on one pinned core, with cost and saving measured on the same machine. Words get codes and rows are written as bands in wiring order. Each arm wires and then runs an 8-lane chase that writes u16 codes, followed by spelling. All arms are checked byte-exact before timing. Arm order rotates every round. The arms are:
  - plain wiring;
  - L2, branchy;
  - L2b, branch-free with unconditional loads;
  - I16, with a hash on (code, code').
- `lean/DropComposition.lean`: `orbitOutput_absorb` proves one absorption exact. `orbitOutput_absorbAll` proves exactness for any admissible schedule. It is checked against `research/lean-bwt` and depends only on `propext`, `Classical.choice` and `Quot.sound`.

## Reproduce

```
python3 bench/wikidata.py build bench/wikidata.json <windows> target/release/examples/windows corpora/wikidata.bz2
(cd research/explorations/drop-composition-census && CARGO_TARGET_DIR=../../../target cargo build --release)
target/release/drop-composition-census corpora/wikidata.bz2      # census, ~7 s on 4 cores
taskset -c 2 target/release/price corpora/wikidata.bz2 9          # paired price, ~15 s
(cd research/lean-bwt && lake build LeanBwt.Observability.WiringChase && \
  lake env lean ../explorations/drop-composition-census/lean/DropComposition.lean)
```

Corpus SHA-256 `82f65ace…29915` was checked by `bench/wikidata.py`. This host had no
lbzip2, so a shim calling `bzip2 -dc` stood in for `examples/windows`' second decoder.
That decoder only cross-checks; the corpus hash is the identity check. Host: 4-vCPU
Xeon VM, Rust 1.99.1, Lean 4.37.1.

## Results

[results/census.txt](results/census.txt), [results/per-block.tsv](results/per-block.tsv)
and [results/price-vm.txt](results/price-vm.txt).

| variant | absorbed | share of m | new distinct words | code overflow | exact |
|---|---:|---:|---:|---:|---:|
| wire L2 | 7,128,713 | 26.83% | 138,260 (593/block) | 0 | 233/233 |
| wire I16 | 11,533,530 | 43.41% | 1,013,746 | 0 | 233/233 |
| wire U | 13,166,755 | 49.56% | 1,253,425 (46.6 MB) | 0 | 233/233 |

The paired VM screen used 9 rounds over all 233 blocks. Values are medians, as ms per Wikidata ×1 on one core:

| arm | wiring | tour (chase + spell) | total vs plain, min / median / max |
|---|---:|---:|---|
| plain | 21.50 | 88.39 | 1 |
| L2 | +76.05 | −15.40 | 1.35 / 1.58 / 1.70 |
| L2b (branch-free) | +110.97 | −12.53 | 1.17 / 1.92 / 2.36 |
| I16 | +212.74 | −22.35 | 2.12 / 2.56 / 2.85 |

This screen was not frozen before the data. Every round of every arm is above 1.17,
well clear of any decision boundary.
