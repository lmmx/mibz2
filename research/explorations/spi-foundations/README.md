# `research/explorations/spi-foundations`

Mathematical, formal (Lean 4.37.1), empirical (E0 census on `x1` TRAIN 117 & `distinct` DEV 60),
and E1 Cachegrind primitive-floor investigation of Separator-Parse Inverse BWT (SPI).

Start with [SYNTHESIS.md](SYNTHESIS.md).

## Layout

- `lean/SpiFoundations.lean` — standalone zero-Mathlib Lean 4.37.1 formalization (13 theorems, zero `sorryAx`, 16/16 executable checks + `CE1`–`CE4`). See `lean/README.md`.
- `scripts/spi_structural_census.py` — exact mixed-cover (`P_L ∪ P_F`), minimal acyclic DAFSA, Patricia trie, unique-interior bytes, LZ77 token UB, chain-contraction, and domain-vs-image gap census.
- `scripts/run_word_mult.py` — distinct-word multiplicity per `L`-run and unique `(run, word)` pairs.
- `scripts/adversarial_census.py` — synthetic/non-JSON/binary/absent-sep/all-sep/malformed verification suite.
- `scripts/cg_parse.py` — Cachegrind per-function parser and frozen `MODEL.md` pricer.
- `scripts/summarize_and_price.py` — census aggregator and break-even budget table.
- `floor-probe/` — isolated Rust crate measuring E1 Cachegrind floors (`read`, `lfst_seq`, packed `u64` `F`-scatter, split `2× u32` scatter, 2-pointer `seq_psi_row`, `n/16` sample lookup).
- `out/` — raw JSONL census outputs, summaries, adversarial results, and E1 tables.

## Reproduction

```sh
# 1. Verify Lean 4 formalization (zero sorry, zero warnings)
(cd research/explorations/spi-foundations/lean && lean SpiFoundations.lean)

# 2. Adversarial & non-JSON semantics suite (no corpus needed)
python3 research/explorations/spi-foundations/scripts/adversarial_census.py

# 3. Structural census (requires UC_DATA captures from research/uc-intermediate/README.md)
UC_DATA=/path/to/data python3 research/explorations/spi-foundations/scripts/spi_structural_census.py x1 $(seq 0 116) --out out/census-x1-train.jsonl
UC_DATA=/path/to/data python3 research/explorations/spi-foundations/scripts/spi_structural_census.py distinct $(seq 0 50 2950) --out out/census-distinct-dev.jsonl
python3 research/explorations/spi-foundations/scripts/summarize_and_price.py out/census-x1-train.jsonl out/census-distinct-dev.jsonl
```
