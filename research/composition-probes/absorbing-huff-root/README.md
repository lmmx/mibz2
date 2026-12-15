# Stationary exceptions in the root table

Partial development checkpoint. The owner ended the session after the first
four-block comparisons. These are diagnostic timings only. No holdout, public
decoder, adversarial exception or malformed-stream gate was completed.

An exceptional entry has a count and shift of zero. Shift its old length
or ten-bit subtable address up by six bits when building the book. A
subsequent lookup sees the same key. Unconditional writes touch only
uncommitted bytes, so the last lookup suffices to choose the slow path
in a four-lookup batch. Single-symbol batches and ordinary tails use the
existing control flow. See [protocol](PROTOCOL.md) and [the loop](batch.rs.in).

At the repository root with the pinned sources available in git, a Haswell
or newer x86-64 CPU, Rust 1.99.1 and Python 3.11+, set INPUTS to a directory
of the same bzip2 files named random, records, text, wiki as in #3530.
Use an unused OUTPUT path for a new development run.

```sh
d=target/absorbing
python3 research/composition-probes/absorbing-huff-root/stage.py "$d" stock gated hold
python3 "$d/stock/compare.py" "$OUTPUT" --part train --inputs "$INPUTS" --base "$d" --roles stock gated hold
```

To rescore without timing, after staging use
`python3 "$d/stock/compare.py" research/composition-probes/absorbing-huff-root/data/initial.tsv`.
Compare the output to [the log](data/initial.log). Its first lines give
binary, input prefix and transcript hashes. The initial screen did
not meet either advancement condition. Wikidata CPU vs stock 1.080
[0.956,1.219], random 1.159 [0.927,1.450]. Intervals are wide.
An explanation for the cost remains unverified. No transfer.
