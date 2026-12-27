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

## The outside proofs and audits (26 December)

Five branches of proofs and audits made from 7b5b542af were read and put to the present code: `prices/J-reconciliation.md` has each finding, its state in the kernels and in the join, and the forecast's corrections. The frozen files were not touched.
Two changes came of them and are in the kernels and the join since 27 December: tables of 2,294 cells without `limit`/`base`/`perm`, and `strips` in one register less, without which nothing compiled in Cargo's `dev` profile or with
frame pointers kept.

`counterexamples/`: `cargo test`, `mutants.py` (each repair taken out must fail its test), and `join/tests/made_files.py` (whole decoders side by side on the made blocks, with right checksums; builds of `join/tests/compare`).

## Next

1. **Stopped, by rules frozen before the code:** two lanes (`join/`, memory above +5% after three designs) and one lane in four forms, the last in `one-lane/` (memory +16.5% on made files, and 583 thousand cycles saved a block where 600 were asked). Nothing was found wrong with what they decode.
2. **Live: the fifth candidate, `fused/`** (forecast `prices/P-fused.md`, frozen; what was built otherwise, and how memory is measured: `prices/Q-fused-build.md`). One lane whose lookups share a loop with the block's own front, and a worker's memory bounded for every input.
   `fused/README.md` says what it is and how to lay it out. Frozen on 27 December, 12:15 UTC, as tree `1fa05e28` (`fused/patches/digests.json`), with the repairs of the loop's two checks (`target/cfe-fused/check`: no memory fault, no wrong output; tests and one claim repaired).
   The tree before those repairs, by the model: 758 thousand cycles saved a full Wikidata block (line 600, forecast 755), 1,270 on h06 (1,260), the loop 172 at the file's mean block (line 140), no later stage above +5. Memory at one worker at most +3.4% over 666 files.
   Running on the frozen tree: meter (`target/cfe-fused/meter{,3}/FIN*`), and `target/cfe-fused/final-out/` (exactness: 0 of 11,500 differ; memory, closed pages, builds, faults to come); and the independent review, four readers and a sceptic (`target/cfe-fused/review`). **Not final until those have ended.**
   Then: `fused/results`, a whole-call page in `prices/`, and `fused/i9`, a proposal that nothing registers. A finding of the review that needs code changes its digest: then everything above runs again.
3. **No CI, no registration and no i9 dispatch from here.** `join/i9/` and `one-lane/i9/` describe stopped versions.
   Closed: planning a pair's blocks apart (`prices/A-apart.md`). Rust 1.80 (`join/tests/oldest.sh`): the join, `one-lane/`, `fused/`, `windows/` and `ordinary/` build, dev and release; LB64 does not, on its own account.
4. Text and binaries stay a separate change with separate prices: `ordinary/` (S, L and, apart, R) and `windows/` (W), all built, attacked and repaired: `prices/*.result.md`, `prices/R-run-finder.md`. All four in one decoder (`ordinary/decoder/four.sh`): `prices/T-in-one-decoder.md`, 0.71 to 0.77 of shipped on text and 0.53 to 0.68 on binaries, as forecast. Open there: memory, integration tests, and a patch against the base.

b2v9 and LB64 are the strip constructor and the page speller of another branch (`research/composition-probes/strip-constructor-lb64-i9` at e332590763d, not yet run on the i9). Their base is this branch's base and neither touches
`src/runs/ranks.rs`. To lay the sources out again: `git archive` that directory, `i9/arms.py`'s `source(KIND, DIR)` into a directory **outside** this checkout (inside it `git apply` does nothing and says nothing), and `window()` for h06.

## Capturing traces again

`kern/README.md` (front, Huffman stage), `sim/README.md` (whole decoder). Blocks: 71 warms, 73 is measured (bits 17354504 and 17723888); the list of blocks comes from `cfe`'s `blocks`.

## Log

- Checkpoint 13: four forms stopped by memory or the 600 line; wave 3 found the fused loop (`prices/wave3-verdicts.md`); the fifth candidate built, joined and priced for the first time.
- Checkpoint 12: the independent check of the join is in (`prices/J-result.md`, [audit]): exact and memory-safe; to be mended: two copies in one program do not build, claims can be far too long, the memory rule has fired outside the corpora. Repair running.
- Checkpoint 11: the audit of the prices: figures reproduce; ten workers read 1,350 more lines a block from memory with pairs, LB64's interaction does not hold as frozen, J1 is under the 600 line. The windows front repaired (0.26 and 0.46 of shipped).
- Checkpoint 10: the join finished and priced: 736 k a block on Wikidata, 1,214 k on held-out h06, both inside the frozen ranges; candidate frozen for the independent check.
- Checkpoint 1: earlier evidence digested, block census, price list, closed list. No candidate built.
- Checkpoint 2: trace-driven core model, shipped stages traced and priced, joint statistics.
- Checkpoint 3: facts pack, harness, secondary censuses; wave 1 launched.
- Checkpoint 4: wave 1's results, model corrected, forecasts frozen, builds launched.
- Checkpoint 9: outside proofs and audits reconciled, their counterexamples made permanent tests, two changes ready.
- Checkpoint 8: join, protocol and held-out set frozen; join and meter in build.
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
