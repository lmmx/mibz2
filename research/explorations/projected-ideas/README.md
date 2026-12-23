# Projected ideas: screening decoder ideas with recorded distillates

*Investigation `explore--projected-ideas`, 18 December 2026, owner direction. Research only: no
`src/` changes, no production gates. The write-up for readers is
[docs/journal/2026-12-18-projected-ideas/](../../../docs/journal/2026-12-18-projected-ideas/README.md);
this directory holds the operative material.*

Twenty-one ideas in three lanes, each screened before anyone builds it: by projecting recorded
memory accesses through [research/projectors](../../projectors/README.md) ("run"), by the cheapest
measurement that would kill it ("measured"), or, where neither can see it, by argument from
counted facts ("considered"). [`findings.tsv`](findings.tsv) has one row an idea.

## What is here

| Path | What it is |
|---|---|
| [`xform/`](xform/src/main.rs) | Generic what-if transforms of `dstl 1` logs, log in and log out, so every projector reads the result: `drop`, `ring`, `move`, `scale` (part of a region), `lines` (store coalescing), `stage`, plus `cat` (logs one after another on a core), `zip` (two logs interleaved in one thread), `count` and `clusters` (address clusters of a log without regions). It depends on the projectors crate only to read logs; no mibz2 dependency. It lives here, not in research/projectors, because that path is held by the live `cache-distillate` claim. |
| [`scripts/screen_walk.py`](scripts/screen_walk.py) | Each walk variant on all 233 recorded Open walks, i9 model, warm (`--passes 2`), stream prefetch: [`results/walk-screen.tsv`](results/walk-screen.tsv), summarised by [`scripts/summarise.py`](scripts/summarise.py). |
| [`scripts/screen_zip.py`](scripts/screen_zip.py) | Two consecutive Open blocks' walks interleaved in one thread against the two in turn, 116 pairs: [`results/zip-screen.tsv`](results/zip-screen.tsv). |
| [`scripts/staged_census.py`](scripts/staged_census.py) | Whole-worker traces (Valgrind Lackey of the real binary, construction and walk staged by the recorder's markers): instructions, records, and string fills counted apart: [`results/staged-census.tsv`](results/staged-census.tsv). |
| [`scripts/out_range.py`](scripts/out_range.py), [`scripts/consumer_variant.py`](scripts/consumer_variant.py) | The output buffer located in a Lackey log; the fill-free consumer variant (b6). Multi-core runs: [`results/fresh-vs-reuse-raw.txt`](results/fresh-vs-reuse-raw.txt). |
| [`scripts/tape_census.py`](scripts/tape_census.py) | Program tape entries per output byte and the dictionary, 233 blocks: [`results/tape-census.tsv`](results/tape-census.tsv). |
| [`bwtsearch/`](bwtsearch/src/main.rs) | The one frozen measured screen ([`FROZEN.md`](FROZEN.md), committed before it ran): counting a pattern by backward search on the BWT string against `decode_block`, all 431 blocks: [`results/bwtsearch.tsv`](results/bwtsearch.tsv). [`bwtsearch/src/bin/settleprice.rs`](bwtsearch/src/bin/settleprice.rs) prices the settlement's filter and CRC: [`results/settleprice.tsv`](results/settleprice.tsv). |

## Reproduce

```sh
# corpus (SHA-256 82f65ace...): windows from the bench-data branch, lbzip2 installed
python3 bench/wikidata.py build bench/wikidata.json WINDOWS target/release/examples/windows corpora/wikidata.bz2
# recordings, as research/distillate/README.md: worktree at 9a5bb2f5, patch.py, distill_dump ... all
distillate walk DUMP/blockN.walk DUMP/blockN.out LOGS/blockN.dstl 9a5bb2f5     # each Open block
# whole-worker traces: distill_dump FILE OUT extract N; valgrind --tool=lackey --trace-mem=yes
#   distill_dump ONE.bz2 - one; distillate lackey LOG MARKS OUT  (staged); recorder/kernel_trace.sh (unstaged)
cd xform && cargo build --release && cd ..
TMPDIR=... python3 scripts/screen_walk.py LOGS xform/target/release/xform ../../projectors/target/release/projectors results/walk-screen.tsv base settle_fused ...
python3 scripts/screen_zip.py LOGS ... results/zip-screen.tsv
(cd bwtsearch && cargo build --release) && taskset -c 2 bwtsearch/target/release/bwtsearch corpora/wikidata.bz2 5 '"Q5"' enwiki '"P31"' '\n'
```

Logs are not committed (the 233 walks are 2.8 GB, the staged traces 100-140 MB each).

## Tool limits met on the way

- **Valgrind splits string instructions into bytes.** `rep stos`/`rep movs` appear as one access
  a byte. Construction's recorded stores are 67% such fills (1.34M of 2.25M on block 85); the
  real store share of its accesses is 38%, not 61%. A projector replaying the split fills
  charges them as a million stores; the hardware writes them a line at a time.
- **Removing a load removes its place in a dependence chain.** The latency projector retires
  loads in order, so the code tape's reads, which head the code-to-slot chain, cost 26% of the
  walk if they vanish but 5% if they merely hit L1. A transform that drops loads overstates
  any design in which the value still arrives by another load.
- **Projector cores share no lines** (each core's address space is apart), so hand-offs between
  cores (b3) cannot be projected.
- **A fresh page's first write is charged as a DRAM fill** (read for ownership). On Linux the
  kernel zeroes a fresh page first, so the real cost is the fault and the eventual write-back;
  the fresh-output figure is an upper bound on traffic and omits the faults' CPU.
- The cache-distillate limits stand: constant L3 latency, true LRU (spill an upper bound), 8.5%
  resolution.
