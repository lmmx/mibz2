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

## Log

- Checkpoint 1: earlier evidence digested, block census, price list, closed list. No candidate built.

## Candidates (paper prices, not frozen)

| id | idea | paper estimate of wall |
|---|---|---:|
| A | structure first, labels late: widths and thick marks for 32 symbols at once, then one step a literal with nothing to branch on | -5 to -6 ms |
| B | compute the shuffle's address first (indexed VEX memory operands split at issue) | -1 ms, tuning |
| C | eliminate before the ranks are placed, then write each run straight into the link table; no queues, no wiring | -1.5 to -3.6 ms |
| D | do A's structure pass inside Huffman's latency | -0.9 ms |
| E | two blocks' Huffman streams in one loop, rolling, in the pool | -1.5 to -2.3 ms |
| F | end selector runs from a log of (count, bit position) per lookup | -1 ms |

## Next

1. Pricing model of the i9 core, calibrated on past wins and losses.
2. Build-free invention, pricing and red-team waves; freeze; build the survivors.

## Checkpoint 3 (26 December 2026)

Wave 1 is running: five inventors with separate lenses (chain, mtf, placement, runs, omit), a red team for `prices/A1-late-labels.draft.md`,
a check of the model against past failures, then two red teams for the inventors' candidates. If this session ended first, its
prompts are to be rebuilt from `FACTS.md` (all an inventor needs) and this list. Nothing of A1 is built. Next: write the
verdicts to `prices/`, freeze the survivors' forecasts, build in `kern/` and check with `check` before pricing with `price`.

Candidate B is dead: `vpshufb xmm,xmm,[m]` takes two slots with any address on this core, so there is nothing to win by addressing.
