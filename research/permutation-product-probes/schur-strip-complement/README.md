# schur-strip-complement

Exact verification and constructor-cost probe for the Schur-complement strip-only factorization of Open's auxiliary `WordIET` (`Psi_S = Psi_SS ⊔ Psi_TS ∘ Psi_TT* ∘ Psi_ST`).

- `PREDICTIONS.md` — pre-registered predictions committed at `cf5f30ffb` before running on Wikidata or distinct corpora.
- `verify_tiny.py` — exhaustive/random/periodic Python verification (`895/895` + `1,071/1,071` + `167/167` exact).
- `harness/src/main.rs` — exact `RollWord`-verified `Open` vs `Schur-T` vs `Peel1` census on 233 Wikidata Open blocks (matching `block-costs.tsv` identically) and distinct chunks `c00`/`c03`/`c07`.
- `harness/src/bin/deep_probe.rs` — per-block conservation law checks (Theorems A–D), retained `[0, m)` `S_lit` run counts, `Peel1..4` idempotence check, and zero-alloc paired timing.
- `harness/src/bin/peel_and_price.rs` — true `k = 1..=4` excursion removal (`Rem<=step1..4`) and contiguous `O(s)` sweep timing (`sweep_contig`, no `img_idx` gather).
- `results/` — raw stdout logs from `deep_probe` and `peel_and_price` on both corpora.

Verdict: **STOP** (exact laws retained; see `docs/journal/2026-12-23-schur-strip-complement.md` and `frontier/atlas/products/2026-12-23-schur-strip-complement.md`).

[Terminal coordinates, 24 December](COORDINATES.md) adds a validated
per-block split identity, two rank-carrying alternatives without a
pre-sweep and a 0.5.35 cost-map replay. Both alternatives stopped at
the constructor test. The earlier rolling hashes check fingerprints.
The new direct row oracle compares every terminal byte in both layouts.

[Two terminal coordinates also certify a final join](terminal/README.md).
The one-bit implementation avoids 58,313 intermediate copies before seal.
It missed both the held-out constructor and whole-decode gates.
