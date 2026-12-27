# Proposed i9 comparison: does the fused front end shorten the call?

**Withdrawn before it was ever made: the candidate is stopped by its memory rule (`../../prices/P-fused.md`, verdict). Kept so that a successor need not write it again.** It is not registered, not queued, and nothing here starts it.

It may be registered only if Louis asks for it, on the source whose digest the independent review names (`../README.md`).

One number is at stake: one fresh public `decode_parallel` of Wikidata x4 (838,800,784 bytes) at ten unrestricted workers on the i9-10900K, 125.77 ms for 0.5.38 and 83.88 ms at 10 GB/s. **This change cannot reach the second by itself**: with all of its modelled saving it is at 112.

## Two sources

Both from master at `29ce1ebc82`, built as shipped: default features, no target flags. `arms.py` makes each from git and refuses any other digest.

| arm | change |
|---|---|
| `stock` | none |
| `fused` | `../patches/fused.patch`: a new Huffman loop, whose turns also do the block's own literal front, and a new table builder, one block at a time, in the shipped pool |

Each in the default code layout (D) and with branches kept off 32-byte boundaries (J). The flags of J reach the hand-written loop too, where they add 4 no-ops to the lookup loop, 9 to the one that stops at a goal, and 22 to the shared one's rare ways, none in its turn.

## Forecast, frozen with the plan

| x4, new over old | all carried | **three quarters** | half |
|---|---:|---:|---:|
| `fused` / stock | 0.894 (-13.3 ms) | **0.920 (-10.0 ms)** | 0.947 (-6.7 ms) |

From a processor model with one worker: no other cores, no shared third level, no memory. Three quarters is a planning figure and no measurement supports it. The pool's order of work is the shipped one, so what made two lanes doubtful at ten workers (twice as many finished blocks waiting) is not here.

## Rounds

One batch of 36 rounds, four arms: 72 pairs. At a paired spread of 3.0% a round the pooled 95% interval is about +-0.8%, at 4.3% about +-1.1%; half of the whole saving is 5.3%. About 8 s a round, so 5 minutes, and builds.

## Rule (`score.py`; `validate.py` tries it on made attempts)

1. **STOP** unless the x4 mean is below 1 in both layouts and the pooled interval lies below 1.
2. A guard **loses** if its pooled interval lies above 1 (Wikidata x1, h06), or that and a mean above 1.015 (text, runs, pattern, records, random, onebyte). Peak resident memory loses above 1.05 on any of these inputs, by the largest of all rounds and both layouts: a coarse guard, with the output in it. The rule on allocated bytes is settled before a run.
3. Faster and no loss is **PASS**; faster with a loss is **LOSS**, for Louis.
4. At 0.947 or more, less than half of the modelled saving arrived. The verdict stands as it is, but the model then ranks no further front end until the gap is explained.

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
To register: copy `plan.json` to `bench/cooperative/bench-fused-front-i9.json`, point `PLAN` in `score.py` at it, add the recipe and its queue row (OPERATIONS.md).
