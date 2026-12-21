# Reproduce the constructor gates

**STOP.** The consumer screen supersedes dispatch of the frozen grid.
The constructor-only code is from #3853. Run the audit from this tree.
Use Rust 1.99.1 and Lean 4.37.1. The [journal](../../../docs/journal/2026-12-21-representation-programme.md)
contains the comparisons and decision rules. No build modifies src/.
The exactness-only run takes a pinned corpora/wikidata.bz2 built with
bench/wikidata.py and the windows from bench-data.

```bash
set -euo pipefail
p=research/explorations/representation-programme
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
sha256sum -c <<<"82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2"
bash "$p/stage.sh" "$tmp/tree"
for flags in '' '-C llvm-args=-x86-branches-within-32B-boundaries'; do
    RUSTFLAGS="$flags" CARGO_TARGET_DIR="$tmp/target" cargo build --release --locked \
      --manifest-path "$tmp/tree/Cargo.toml" --bin constructor \
      --features par-fused,worker-kernel-stack,retained-ranks
    "$tmp/target/release/constructor" corpora/wikidata.bz2 research/cost-map/results/block-costs.tsv check
done
cat "$p/boundaries.rs" >> "$tmp/tree/src/programme.rs"
WIKIDATA_BZ2="$PWD/corpora/wikidata.bz2" CARGO_TARGET_DIR="$tmp/target" \
    cargo test --locked --manifest-path "$tmp/tree/Cargo.toml" \
    --features par-fused,worker-kernel-stack,retained-ranks --lib constructor_boundaries
lean "$p/Affine.lean"
bash "$p/trace.sh" corpora/wikidata.bz2 > "$tmp/access.tsv"
diff -u "$p/access.tsv" "$tmp/access.tsv"
python3 "$p/consumer.py" | diff -u "$p/consumer.json" -
python3 "$p/audit.py" | diff -u research/composition-probes/decoder-algebra/constructor-inputs.json -
(cd "$p" && python3 -m unittest)
```

The offline tests run after the two checks. They compare the compact
scanner to the wide scanner, test symbol 256, exercise all nonempty
ternary columns through length eight and check repeated buffer use at
the width and row limits. The reference for those columns is a stable
sort of labelled row numbers. The test module is absent from both
measured builds.

The trace replays the checked permutations without timing. It counts
table probes under a 32-lane segment schedule. The model uses the
pinned price books, simulated cache hits and a hot four-lane service
proxy. M depends on this last assumption. See the journal for the
sensitivity with that term removed.

## Archived grid (do not dispatch)

The standalone research recipe is bench-representation-constructors-i9.
The official timing path is the reviewed workstation queue. The stage
script exposes private methods only in a scratch tree. The timed dense
arm links the same catalogue implementation as the recorded scatter.
Elapsed costs include reusing the output vectors, changing their lengths,
and any consequent fills. Validate the parent and real inputs before
timing. No timing is accepted from the above check command.

After fetching origin/evidence, use `python3 "$p/receipts.py" parent`
for the default confirmation and `python3 "$p/receipts.py" "$pin"`
for the exact ready SHA. Verify machine, branch and queue identity against
the actual receipt. Missing, ambiguous, failed or incomplete attempts
are errors. The reader verifies the bundle digest, commit and successful
end, recomputes the price laws from raw rounds and compares them with the
archived laws. Keep the full returned record with the journal, including
losses. No constructor price was obtained for this family.
