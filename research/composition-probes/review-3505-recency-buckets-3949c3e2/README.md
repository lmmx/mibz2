# Independent review of #3505 at 3949c3e2

PR #3505 review 6410075009, reviewer instance `5bfc186b7f4f0379`. Verdict: NOT FIT TO QUEUE.
B5 for `recency.rs` passed. The single blocker is the frozen TRANSFER.md precondition: master
has shipped a new decoder since the carried base `93229941`.

`review_differential.rs` holds the extra test. Append it to `src/mtf/recency/checks.rs` in a
crate staged by `research/composition-probes/recency-buckets/transfer.py` (role `recency`). It
compares `fill` with a plain list-MTF reference that mirrors `mtf_scalar_compact_with_syms`:
result, error kind, delivered prefix and counts, plus refusal of malformed `pos256`.

Staged onto a local merge of `3949c3e2` with master `c3e05c85`:

```sh
REVIEW_ITERS=200000 taskset -c 0-3 cargo test --release --locked --lib -- mtf::recency::checks::review
RUSTFLAGS="-Cdebug-assertions=yes -Coverflow-checks=yes" REVIEW_ITERS=60000 \
  cargo test --release --locked --lib -- mtf::recency                  # 4 passed
MIRIFLAGS="-Zmiri-strict-provenance -Zmiri-env-forward=REVIEW_ITERS" \
  RUSTFLAGS='-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt,+sse4.2,+pclmulqdq' \
  REVIEW_ITERS=3 cargo +nightly-2026-12-15 miri test --locked --lib -- \
  mtf::recency::checks::small mtf::recency::checks::review_differential  # 2 passed
taskset -c 0-3 cargo test --release --locked --lib                      # 300 passed, 7 ignored
```

Results:

- `validate.py` on the merged tree passed, as did `test_physical.py` (4/4).
- `physical.py --carry 3949c3e2…` passed at the clean head with digest `c4f1941d…cb8c`.
- The carry fails at any master pin by design.
