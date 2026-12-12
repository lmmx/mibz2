# How much of an extra Huffman lookup reaches the reader?

The [frozen rule](../../../frontier/claims/scanner-root-arity.toml) on master predates the lab change. One standing C5 A/B on Wikidata ×1. Only its two commit slots change. Grouped is the reference at `6b31a07f0af87cdd2af86a308d07a8a891824e70`. The single-symbol arm at [#3116](https://github.com/lmmx/mibz2/pull/3116) is `1f5dd5236f10df18effff74220bad26d4a45be6b`. Its sole source difference is the pair-building threshold of 8,192 instead of 64. A guard in [Huff::build_into](../../../src/huff.rs) also withholds triples in the absence of pairs. No adoption is proposed.

## Verify what changed

From the repository root with both commits available and the pinned input in corpora, run

```sh
p=research/composition-probes/scanner-root-arity
python3 -B "$p/observe.py" > target/root-check
cmp "$p/lookups.txt" target/root-check
```

This requires a checkout matching the reference under src. [observe.py](observe.py) inserts the [existing counter](../prefix-cursor-debt/instrument.py) in private source copies. Check output byte for byte against Python bz2 and compare block boundaries, tables, coalesced selector runs and all decoded symbols. Both scanners consumed 24,979,299 symbols including ends, delivered 209,700,196 bytes and used no retried lookups. All 198 small blocks stayed unchanged. The other 233 changed. The count rises from 12,013,766 to 24,979,299. A special root counts as one even when it needs extra work. A tail lookup that consumes only one symbol counts once.

These are [local counts](lookups.txt). The observer is absent from the timed binaries. The treatment includes the table pass, the different batch and refill loops, instruction layout and downstream consequences. The decoder change is deliberately confined to a test branch.
