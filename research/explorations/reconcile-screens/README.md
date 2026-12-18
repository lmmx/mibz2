# Reconciling the two 18 December ideation screens

*Claim `reconcile-screens` (owner direction, 18 December 2026, tier 3: reconcile, do not build).
The write-up is [docs/journal/2026-12-18-reconcile-screens.md](../../../docs/journal/2026-12-18-reconcile-screens.md).
Predictions were frozen in [FROZEN.md](FROZEN.md) (`c12abef6`) before anything here was measured.*

Two sessions screened decoder ideas on the same recordings and reached opposite figures on three
questions. One is Neon, rounds 1 and 2: [round 1](../../../docs/journal/2026-12-18-neon-projected-ideas.md)
and [round 2](../../../docs/journal/2026-12-18-neon-projected-ideas-round2.md). The other is #3661:
[journal](../../../docs/journal/2026-12-18-projected-ideas/README.md) and
[material](../projected-ideas/README.md). Each question is rerun here at one pin with both methods
side by side. The decoder is pinned at master `e1f06c29`, the walk recordings at `9a5bb2f5`, and
the corpus is `corpora/wikidata.bz2` (SHA-256 `82f65ace…`). Everything ran on one pinned thread
of the 4-vCPU research VM.

## What is here

| Path | What it is |
|---|---|
| [`bench/`](bench/src/main.rs) | `reconcile`, one binary. `blocks` runs #3661's backward-search arm verbatim (move-to-front column, a full-length bit vector for each distinct pattern byte) beside a reconstruction of Neon's run-level arm (`runs::front`, then a checkpoint table every 64 run records for one query's alphabet). Both are timed against `decode_block` on every block, with counts checked against each other and against the decoded output. `whole` times candidate whole-file denominators. `settle` is #3661's `settleprice` plus a variant timed in one interval a block. `route` runs one route for Cachegrind. |
| [`zipq/`](zipq/src/main.rs) | #3661's `xform`, copied unchanged, plus `zipq`: two logs merged into one log in turns of Q records. `zipq … 1` is byte-identical to `xform zip`, which was checked. |
| [`results/blocks-*.tsv`](results/), `whole-*.tsv`, `settle-*.tsv` | Raw per-block and per-rep tables, for the default build and the 32-byte-aligned build (`jcc`). |
| [`results/cg/`](results/cg/) | Cachegrind instruction counts for each route over all 431 blocks. |
| [`results/interleave.tsv`](results/interleave.tsv), [`results/interleave/`](results/interleave/) | The latency projector's output for every interleave arm, warm (`--passes 2`), with and without the stream prefetcher. |
| [`summarise.py`](summarise.py) | Pools the tables into the figures that the journal cites. |

## Reproduce

```sh
python3 bench/wikidata.py build bench/wikidata.json WINDOWS target/release/examples/windows corpora/wikidata.bz2
d=research/explorations/reconcile-screens
(cd $d/bench && cargo build --release &&
 CARGO_TARGET_DIR=target/jcc RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release)
P=('"Q5"' enwiki '"P31"' '\n' '"Q42"')
taskset -c 2 $d/bench/target/release/reconcile blocks corpora/wikidata.bz2 5 "${P[@]}" > $d/results/blocks-default.tsv
taskset -c 2 $d/bench/target/release/reconcile whole  corpora/wikidata.bz2 7 > $d/results/whole-default.tsv
taskset -c 2 $d/bench/target/release/reconcile settle corpora/wikidata.bz2 5 > $d/results/settle-default.tsv
valgrind --tool=cachegrind --cache-sim=no $d/bench/target/release/reconcile route corpora/wikidata.bz2 ROUTE 431 '"Q5"'
# (2): record blocks 85 and 87 as research/distillate/README.md does (worktree at 9a5bb2f5), then
xform cat CAT 85.dstl 87.dstl; zipq zipq ZIP 85.dstl 87.dstl Q
projectors latency --machine i9 --passes 2 [--prefetch stream] CAT | ZIP
projectors latency --machine i9 --passes 2 [--prefetch stream] --cores 1 --interleave Q 85.dstl 87.dstl
(cd $d && python3 summarise.py)
```

Logs are not committed (each walk log is about 11 MB).
