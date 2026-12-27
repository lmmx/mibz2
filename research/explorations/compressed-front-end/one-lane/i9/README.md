# Proposed i9 comparison: does the one-lane front end shorten the call?

**A proposal. It is not registered, not queued, and nothing here starts it.**

**The candidate is under one of our own frozen lines.** `../../prices/J-join.md` stops a front end that saves less than 600 thousand model cycles a block over the sample. This one saves **583**. The line was written for two lanes, which saved 738 and were stopped for their memory; it has not been moved. So this
may be registered only if Louis lets it past that line, and only after the independent review (`../README.md`) has ended, on the source whose digest that review names.

One number is at stake: one fresh public `decode_parallel` of Wikidata x4 (838,800,784 bytes) at ten unrestricted workers on the i9-10900K, 125.77 ms for 0.5.38 and 83.88 ms at 10 GB/s. **This change cannot reach the second by itself**: with all of its saving it is at 115.

## Two sources

Both from master at `29ce1ebc82`, built as shipped: default features, no target flags. `arms.py` makes each from git and refuses any other digest.

| arm | change |
|---|---|
| `stock` | none |
| `one` | `../patches/one.patch`: a new Huffman loop, table builder and literal front, one block at a time, in the shipped pool |

Each in the default code layout (D) and with branches kept off 32-byte boundaries (J). The flags of J reach the hand-written loop too, where they add 4 no-ops.

## Forecast, frozen with the plan

| x4, new over old | all carried | **three quarters** | half |
|---|---:|---:|---:|
| `one` / stock | 0.916 (-10.5 ms) | **0.937 (-7.9 ms)** | 0.958 (-5.3 ms) |

From a processor model with one worker: no other cores, no shared third level, no memory. Three quarters is a planning figure and no measurement supports it. The pool's order of work is the shipped one, so what made two lanes doubtful at ten workers (twice as many finished blocks waiting) is not here.

## Rounds

One batch of 36 rounds, four arms: 72 pairs. At a paired spread of 3.0% a round the pooled 95% interval is about +-0.8%, at 4.3% about +-1.1%; half of the forecast is 4.2%. About 8 s a round, so 5 minutes, and builds.

## Rule (`score.py`; `validate.py` tries it on made attempts)

1. **STOP** unless the x4 mean is below 1 in both layouts and the pooled interval lies below 1.
2. A guard **loses** if its pooled interval lies above 1 (Wikidata x1, h06), or that and a mean above 1.015 (text, runs, pattern, records, random, onebyte). Peak memory loses above 1.05 on any input, by the largest of all rounds and both layouts.
3. Faster and no loss is **PASS**; faster with a loss is **LOSS**, for Louis.
4. At 0.958 or more, less than half of the modelled saving arrived. The verdict stands as it is, but the model then ranks no further front end until the gap is explained.

One attempt. A PASS opens a production pull request, which has the normal gates and its own unsafe review. It merges nothing.

## Not covered

No binaries: `cargo` and `librustc_driver` are not among the pinned inputs of the bench. No other number of workers. No processor without the features: there the shipped code runs. The strip constructor and the page speller (b2v9, LB64) wait for a run of their own; if one of them ships first, the
candidate is made again on it (`make.py --on`), checked again and frozen again.

## Commands

```sh
python3 -B freeze.py            # plan.json from what lies here
python3 -B validate.py          # digests, plan and rule, no build
python3 -B validate.py --dry    # also builds every arm and decodes every input once; no timing
```
To register: copy `plan.json` to `bench/cooperative/bench-one-lane-front-i9.json`, point `PLAN` in `score.py` at it, add the recipe and its queue row (OPERATIONS.md).
