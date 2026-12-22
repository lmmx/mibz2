# Handoff for independent review and integration

Everything here is exploratory (no `src/` change). What is ready to review, and how to reproduce it.

## Lean: literal-pair monotonicity
- File: `lean/LiteralMonotone.lean` (imports `LeanBwt.MathBridges`, `LeanBwt.TwoStepSelection`). Compile: `cd research/lean-bwt && lake env lean ../explorations/psi-closure-decay/lean/LiteralMonotone.lean` (Lean 4.37.1 as pinned there; `lake exe cache get` first).
- Axioms: `propext`, `Classical.choice`, `Quot.sound` only; no `sorry`.
- Statements (`lf L` is the backward map, Psi = `(lf L).symm`, `firstReturn (lf L) S : Perm S` is LF_m):
  - `psi_m_eq_psi_of_forward_literal`: Psi(k) in S implies Psi_m(k) = Psi(k).
  - `psi_m_strictMono_on_literal_bucket`: k < k' in S, Psi(k), Psi(k') in S, `FCol L k = FCol L k'` implies Psi_m(k) < Psi_m(k').
  - `no_descent_between_adjacent_literals`: the contrapositive.
- Hypotheses and what is not needed: S arbitrary; no primary row, thickness or `mark`; the alphabet needs a linear order.
- **Status: reviewed and integrated (journal §8.6).** The library copy is `research/lean-bwt/LeanBwt/LiteralMonotone.lean`; `lean/LiteralMonotone.lean` here is a frozen snapshot. The original note follows. Integration was one new module in the `LeanBwt` library plus an import; it is not done here because `research/lean-bwt` is shared. A reviewer should check the `FCol` convention against `first_emitted_byte_eq_F`.

## Exactness results
- `output-wikidata-233-open.txt`, `output-contract-wikidata-233-open.txt`: census and contraction (233 Open blocks, 3 start rows, partition learned on blocks 0-116, held-out 117-232 untouched; `partition-frozen.tsv`).
- `wirepatch-wikidata-x1.txt`, `wirepatch-distinct.txt`: fused construction byte-exact on 233/233 and 2,682/2,682 Open-shaped distinct blocks (8,046 tours, `hops + eliminated = m`).
- `wiring-ceiling-*.txt`: masked-tail wiring byte-equal to the replica's ground-truth edges on every block timed; band, skip and ceiling censuses.
- Corpora: `corpora/wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; distinct corpus rebuilt with `cut` to the SHA-256 pinned in `bench/wikidata-distinct.json` (`cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00`).
- Reproduce from the repository root: `cargo run --release --manifest-path research/explorations/psi-closure-decay/wirepatch/Cargo.toml -- CORPUS.bz2 (wikidata|distinct) [ROUNDS] [STRIDE]`; `CEILING=1` and `SKIP=1` add the wiring ceiling and skip census. The census harness is `harness/`.

## What a reviewer should not read into it
Prices are from a replica on a VM core, not the i9. The replica's queues are the research `split-flatq` flat layout, not the shipped chunked `OutQ16` path with `wire-branchless`; see journal section 7.
