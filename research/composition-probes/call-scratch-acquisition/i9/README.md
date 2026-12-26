# `bench-call-scratch-i9`: does supplying a call's scratch once shorten `decode_parallel` on the i9?

**Parked by Louis, 24 December 2026: do not queue.** See [the record](../README.md). A revised scope registers its own run.

Frozen before any i9 data, 24 December 2026. The direct route is public only from eight whole cores, so
no VM run can decide the default. What the VM showed is in [the record](../README.md).

| | |
|---|---|
| arms | `cand-whole` (the pin's `ab`) and `stock-whole` (master `8cc3954e`'s own `ab`, built by `child.sh`), both `mibz2-whole`: the public `decode_parallel` |
| deciding | four one-megabyte streams of `corpora/wikidata.bz2` (`small-*.stream`: offset, length, SHA-256), pooled |
| must not lose | Wikidata x1 and x4 |
| guards | text, random, records |
| cell | 10 threads, unpinned, a fresh process a run, 24 rounds, 1 warmup, at most 1500 s |
| figure | `api_s`, the call alone; peak RSS is reported |

**Rule** (`score.py`). ACCEPT: the pooled small-file interval is wholly below 1, neither x1 nor x4 is resolved
slower, and no guard is resolved slower by more than 1.5% (text) or 5% (random, records). NO GAIN: nothing
fails but the pooled interval reaches 1. GUARD: something fails. NO GAIN and GUARD do not merge the change.

**Predictions.** Small files pooled 0.95 (0.91 to 0.98): the saving is a fixed cost, and ten workers supply more
of it than the VM's four. x1 0.98 (0.96 to 1.00). x4 0.99 (0.98 to 1.00). text, random and records 1.00
(0.98 to 1.02): their blocks rarely take the changed path. Peak RSS on x4 0.98 to 1.00.

**Limits.** One layout of the code, one compressed-size class, and no repeated calls in a process.
