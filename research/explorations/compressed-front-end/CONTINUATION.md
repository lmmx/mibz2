# Continuation manifest

Branch `claude/quirky-hopper-j5ap9r`, from `origin/master` 29ce1ebc. Read `README.md`, `BUDGET.md`,
`CLOSED.md`, then this. Rules for this campaign: no pull requests, CI requests, physical runs or
master changes; no PGO, GPU, stored indexes or CPU-model dispatch; VM times are not i9 claims;
forecasts are frozen in `prices/` before a build.

## Reproduce

```sh
git fetch --depth 1 origin bench-data:refs/remotes/origin/bench-data
git archive origin/bench-data windows/wikidata-20261019 | tar -x
python3 bench/wikidata.py fetch bench/wikidata.json windows/wikidata-20261019
cargo build --release --features trace --example windows
python3 bench/wikidata.py build bench/wikidata.json windows/wikidata-20261019 \
  target/release/examples/windows corpora/wikidata.bz2     # needs lbzip2
sha256sum corpora/wikidata.bz2                             # 82f65ace...29915
cd research/explorations/compressed-front-end/cfe
CARGO_TARGET_DIR=../../../../target/cfe cargo build --release
../../../../target/cfe/release/census ../../../../corpora/wikidata.bz2
```

## State

- Wave 1 (build-free) is done: `prices/wave1-verdicts.md` ranks everything, `waves/wave1.json` holds the full texts,
  `waves/wave1-src/` the programs behind them (paths in them were rewritten to `/tmp/cfe`).
- The core model is checked against past successes and failures: `sim/README.md`. Its default rules changed after wave 1;
  `first=1` gives the rules wave 1 was priced with.
- Forecasts frozen before any code, at commit 02aa7023a: `prices/F-dense-front.md`, `prices/H-lean-lanes.md`, `prices/T-suffix-tables.md`.
- Build wave 1 is running: F in `kern/` (kernel `dense`), H in `lanes/`, T in `tables/`; each is built, attacked by a second reader and repaired.
  If a directory is missing or half done, start that candidate again from its forecast and `waves/`.
  T and H are built, cheaper than forecast, attacked (both "stand after repair", no wrong output) and in repair; what must be
  repaired is listed in `prices/T-suffix-tables.result.md` and `prices/H-lean-lanes.result.md`. F is built and cheaper than its
  forecast (`prices/F-dense-front.result.md`); its attack says it stands; small repairs are under way.
- The join's forecast is frozen, no code yet: `prices/J-join.md`. Means over the file: H with T 7.0 ms, F 6.6 ms by the model, 13.6 together, about 10 to be expected. Not a timing.
- Trace with `VALGRIND_OPTS=--vex-guest-chase=no` from here on.

- Wave 2 (build-free, text and binaries; facts in `ORDINARY.md`) is done: `prices/wave2-verdicts.md` has the ranking and the forecasts, **frozen**; two builds launched from them, `ordinary/` (admission and fill by rows) and `windows/` (R1, then R2). Texts: `waves/wave2.json`; programs: `waves/wave2-src/`.
- An outside result on compact 16-bit root tables for two streams was replayed on equal terms (`prices/compact-tables-reconciled.md`): an alternative to H, slower than it on every real corpus. One piece
  is new, its one-symbol table inside the lean loop, and no real block qualifies for it. Reserve; nothing added to any total.
- Read in the source, not timed: for a block that Open refuses by its cap, `placed/contiguous.rs` calls `try_program` and then `invert_and_unrle_runs`, and each runs
  `open.rs`'s `within_cap` over the same records. Passing the first answer on needs no kernel. The model puts the two scans at 1.17 M cycles on text block 11; the
  inventors count 24 of 52 text blocks refused this way and none on the traced `cargo` block.

## How two blocks fit the public decoder

`placed::contiguous::Pool::take` hands out `Work::Plan(i)` in order. For two lanes a worker claims on to the next full block (the runts
between full blocks are a few dozen literals), decodes both symbol streams in one loop, then plans and publishes the first and then the second. The cost: the
second is published one constructor later; at the end of a file two blocks sit on one worker, so stop pairing when fewer than about two full blocks a worker remain; and
a second 107 KB symbol array waits in L2 or L3. Nothing else in `Pool`, `State` or `valid` changes. A block whose lane fails is decoded again by the shipped reader,
which reports its error or refuses the attempt as now.

The partner must be the next *full* block: 277 k a block over the file, against 393 k with the neighbour and 430 k with one lane (`waves/pairing/pairing.py`). The end of the file costs about 0.1 ms.

## Next

1. Join F, H and T: the whole front end for two blocks, priced from the first bit to the constructor's input, on a sample of full blocks.
2. Against `prices/J-join.md`: put the join into a copy of the decoder (never `src/` on this branch without a reason); run its test-suite there.
3. Finish build wave 2, text and binaries, in the frozen order (`prices/wave2-verdicts.md`): `ordinary/` and `windows/`, each built, attacked, repaired.
4. A build-free wave from the new baseline: the constructor's side of the interface and whatever has become the largest cost.

## Capturing traces again

`kern/README.md` (front, Huffman stage), `sim/README.md` (whole decoder). Blocks: 71 warms, 73 is measured (bits 17354504 and 17723888); the list of blocks comes from `cfe`'s `blocks`.

## Log

- Checkpoint 1: earlier evidence digested, block census, price list, closed list. No candidate built.
- Checkpoint 2: trace-driven core model, shipped stages traced and priced, joint statistics.
- Checkpoint 3: facts pack, harness, secondary censuses; wave 1 launched.
- Checkpoint 4: wave 1's results, model corrected, forecasts frozen, builds launched.
- Checkpoint 7: F built; T and H attacked; pairing priced over the whole file.
- Checkpoint 6: T and H built, both cheaper than forecast, under attack; wave 2 checked and frozen; compact tables reconciled.
- Checkpoint 5: text and binaries measured (`ORDINARY.md`), wave 2's inventions saved unchecked, snapshots of the kernels in build.

## First candidates (before wave 1; kept for the record, superseded by `prices/wave1-verdicts.md`)

| id | idea | paper estimate of wall |
|---|---|---:|
| A | structure first, labels late: widths and thick marks for 32 symbols at once, then one step a literal with nothing to branch on | -5 to -6 ms |
| B | compute the shuffle's address first (indexed VEX memory operands split at issue) | -1 ms, tuning |
| C | eliminate before the ranks are placed, then write each run straight into the link table; no queues, no wiring | -1.5 to -3.6 ms |
| D | do A's structure pass inside Huffman's latency | -0.9 ms |
| E | two blocks' Huffman streams in one loop, rolling, in the pool | -1.5 to -2.3 ms |
| F | end selector runs from a log of (count, bit position) per lookup | -1 ms |
