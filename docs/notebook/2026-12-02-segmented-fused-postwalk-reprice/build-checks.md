# Checks on the rebased head 36539bf2 (2 December 2026, exploratory)

These were run on `origin/build/segmented-fused-postwalk-powered` at `36539bf22bf57c0ca323f2a0eab2825ef946a40b` (df4f0bbd's commit diff on master `b7f148af`). They are not a substitute for the CI suite on the head that is finally rebased.

- `cargo miri test --lib -- miri_fused_postwalk miri_decode_chunk_scalar` (nightly Miri): `bwt::tests::miri_fused_postwalk_edges_and_parity` and `rle::tests::miri_decode_chunk_scalar_splits` pass, 2/2, no UB reported.
- Parity against libbzip2 through `examples/ab.rs` (`--arms mibz2,libbzip2 --threads 1,2,4 --rounds 1`) on the six generated corpora (`ab gen DIR 4`: onebyte, pattern, random, records, runs, text): 18/18 output hashes equal to libbzip2's, every run terminated successfully. Wikidata was not available on this machine, so the 21-cell sweep is three cells short.
- Earlier on the same head: `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings` (default, and `trace,moonshot,ideal-parts`); `cargo test --release`, 312 passed.

- Fuzz-smoke as `test.yml` runs it (`cargo build --profile fuzz --example fuzz`, 30 s each): classic seed 1, 61,926 cases, 0 failures (output agrees with libbzip2 or both fail with the same kind, apart from 4 `Randomised` blocks libbzip2 decodes and mibz2 refuses by design); pipeline seed 1, 588 cases, 0 failures; service seed 1, 563 cases, 0 failures; cells seed 42, exit 0.
- The implementer's B5 safety argument is in `b5-safety-argument.md`.

Not yet run: the Wikidata parity cells, mutation testing, and the independent B5 review.
