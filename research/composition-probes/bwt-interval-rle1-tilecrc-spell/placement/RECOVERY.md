# #3481 recovery on 16 December

The first PR head was 7f060e134ec598cdba43ac40e6d804cee27eca76.
Test job 152655351361, ab-recipe-validation, failed at step 6,
“Validate the workstation recipe plans”. The log reads
`python3: can't open file '/home/runner/work/mibz2/mibz2/bench/ab_recipe_ci.py': [Errno 2] No such file or directory`.
Class A, the validation command ran against an older checkout and
could not start the Python validator. The workflow pulled the PR head
from before b37700172 introduced this file. Rust, fuzz-smoke, submit,
typing, Python, Linux, Windows, sdist, moonshot, scope, pre-commit,
changelog, frontier, attribution and commit checks succeeded. Both
macOS jobs were cancelled. Publication, Release and mirror were
skipped. No job rerun requested.

A full-history merge of 36f630fede3cc69cb7c5995becd1f69a59a372b8
in 41ad2b68033b23e9c052844ca914028a91414313 supplies the validator
unchanged from master. This also brings the 0.5.31 placement code into
scope for the unfinished-tour experiment. The original protocol,
timings and findings remain under their original pin.

The old README deferred Open tests. To reproduce the missing check on
either pin, start from the repository root and use a fresh scratch path.

```sh
p=research/composition-probes/bwt-interval-rle1-tilecrc-spell
PYTHONPATH="$p" python3 - <<'PY'
import build
from pathlib import Path
o = Path("target/check-3481")
assert not o.exists()
build.copy_base_crate(o)
build.apply_overlay(o)
PY
RUSTFLAGS="--cfg arm_ew_full --cap-lints=allow" cargo test \
  --manifest-path target/check-3481/Cargo.toml --offline --locked \
  --release --lib --features pooled-division open::
```

On the previous head this ran 55 tests with five ignored and no
failures. On the merge it ran 56, also five ignored and no failures.
These test kernel and fallback semantics. The ordinary Open tests do
not enable the experimental pre-tour context.

## Original frozen gates

Keep the useful VM observations distinct from the original decision
rules. In particular, D1 did not clear its edge and dictionary work
limits. Even J2 and J3 alone cost 288,706 edge reads in the EW census,
and LONG checks covered 6,853,183 bytes. E_TILE_V3 had a 1.0046 pooled
CPU ratio, so D2's standalone improvement was not confirmed. D3's
standalone spelling results used five final sequential rounds, not the
registered seven. EW_V4's sequential 0.9731 ratio and four wins in
five do not meet D4's 0.96 and six wins requirement. D5 had incomplete
original pre-timing evidence. Later tests cannot retroactively satisfy
a pre-timing requirement. The README's description of candidate
strength does not certify the missing gates.

There are 194 raw timing rows across the non-verification TSV files.
The extension retains the cumulative bound and asks a different
question about the same earned edits. It does not change any of the
original verdicts or the separate qualification of #3497.

## Readback of the activation

At 41ad2b68033b23e9c052844ca914028a91414313, Test job 153482753244
ran ab-recipe-validation successfully. Both macOS jobs passed, as
did Linux, Windows, sdist, fuzz-smoke and the complete Python matrix.
The next research checkpoint superseded a running Rust job. At
185bfc0a6541ee8a06e490ce146cda1a00f6adcc the validator passed again
in job 153496137883. Test workflow 49819002929 at this second head
also passed Rust (153498862354), typing, submit, fuzz and the complete
Python matrix. The cause of the original validation failure is
resolved. These observations concern the jobs named here. Integration
uses a separate check of the final head.
