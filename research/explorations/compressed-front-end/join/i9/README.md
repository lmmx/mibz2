# Proposed i9 comparison: does the joined front end shorten the call, and does the second lane?

**A proposal. It is not registered, not queued, and nothing here starts it.** It may be registered only after the independent check (`../README.md`) has ended, on the sources whose digests that check names.

One number is at stake: one fresh public `decode_parallel` of Wikidata x4 (838,800,784 bytes) at ten unrestricted workers on the i9-10900K, 125.77 ms for 0.5.38 and 83.88 ms at 10 GB/s.

## Three sources

All from master at `29ce1ebc82`, built as shipped: default features, no target flags. `arms.py` makes each from git and one patch and refuses any other digest.

| arm | change |
|---|---|
| `stock` | none |
| `j1` | the joined front end, one block at a time: the shipped order of work, a new Huffman loop, table builder and literal front |
| `j` | the same, two blocks in one Huffman loop, and the claim of blocks in pairs that this needs |

`j1` is there because it is the smaller change: no pairing, less assembly. If the second lane does not earn its place, `j1` is what should ship. **By the frozen line it would have been stopped before a run**: `../../prices/J-join.md` stops below 600 thousand model
cycles saved a block over the sample, and `j1` saves 584 (`j` 736). The line was written for the join of two lanes and is not moved for this. One lane reads slower (476 for the Huffman stage and not 320), and that is all of the difference. On the held-out file `j1` saves 941.

**What the run must have is `stock` and `j`.** They decide whether the join is worth shipping, and one batch would settle it. `j1` answers another question, whether the second lane pays, and is what makes the second batch necessary. It is kept because of what ten workers may do to
the second lane (below); without that question it can be left out. The strip constructor and the page speller (b2v9, LB64) are not here. They wait for a run of
their own; if one of them ships first, both arms are made again on it (`make.py --on`), checked again and frozen again.

Each arm runs in the default code layout (D) and with branches kept off 32-byte boundaries (J). The flags of J reach the hand-written loops too (this page first said that they do not): the assembler adds 4 no-ops to the loop of one lane and 8 to that of two. As laid out by hand, 4 and 8 jumps at the ends of runs still cross or end at a 32-byte line; with the flags 1 and 2 do.

## Forecast, frozen with the plan

| x4, new over old | all carried | **three quarters** | half |
|---|---:|---:|---:|
| `j` / stock | 0.895 (-13.3 ms) | **0.921 (-9.9 ms)** | 0.947 (-6.6 ms) |
| `j1` / stock | 0.916 | **0.937** | 0.958 |
| `j` / `j1` | 0.978 | **0.983** | 0.989 |

It comes from a processor model with one worker. The model has no other cores, no shared third-level cache and no memory. Three quarters is a planning figure and no measurement supports it.
What could make it smaller at ten workers: the second block's symbols are read back from further away, and a pair's first block is published one Huffman stage later.

**One such cost was counted after the forecast was frozen.** With pairs about twice as many planned full blocks wait to be written out (32 for 16 on x4 in `../tests/order.py`), and their pages have left the shared third level when they are read again. With ten threads and one last level of
20 MiB, Cachegrind counts 5,122 lines read from memory a full block for `j`, 3,528 for `j1` and 3,773 for `stock` on x4. By what such a line costs over one from the third level:

| x4, three quarters carried | `j` / stock | `j` / `j1` |
|---|---:|---:|
| nothing (the frozen forecast) | 0.921 | 0.983 |
| 100 cycles | 0.924 | 0.987 |
| 250 cycles | 0.931 | 0.996 |

The frozen forecast is not changed for it. But at the last line two batches do not tell `j` from `j1`, and rule 4 then takes `j1`.

## Rounds

Two batches of 36 rounds, six arms: 144 pairs against stock. At a paired spread of 3.0% a round the pooled 95% interval is +-0.55%; at 4.3%, +-0.79%. That settles `j` and `j1` against stock many times over, and `j` against `j1` (1.7%) by a
factor of two. One batch would not settle the last (+-0.9 to 1.3%). About 12 s a round, so 15 minutes, and builds.

## Rule (`score.py`; `validate.py` tries it on made attempts)

1. An arm is **faster** if its x4 mean is below 1 in both layouts and the pooled interval lies below 1.
2. A guard **loses** if its pooled interval lies above 1 (Wikidata x1, h06), or that and a mean above 1.015 (text, runs, pattern, records, random, onebyte). Peak memory loses above 1.05 on any input, by the largest of all rounds and both layouts and not by medians.
3. Faster and no loss is **PASS**; faster with a loss is **LOSS**, for Louis; anything else **STOP**.
4. If both pass, `j` is taken only if it is faster than `j1` by rule 1. Otherwise `j1`.
5. If `j` against stock is 0.947 or more, less than half of the modelled saving arrived. The verdict stands as it is, but the model then ranks no further front end until the gap is explained.

**Rule 2 may well decide it.** On `text` at ten workers the memory held by the process was 7% above shipped for `j` and 1% for `j1` (medians of five runs on another machine; the peak of live bytes: 2.5% above and 0.2% below). The limit stays where it is.

One attempt. A PASS opens a production pull request, which has the normal gates and its own unsafe review. It merges nothing.

## Not covered

No binaries: `cargo` and `librustc_driver` are not among the pinned inputs of the bench; by counts neither loses. No other number of workers. No processor without the features: there the shipped code runs.

## Commands

```sh
python3 -B freeze.py            # plan.json from what lies here
python3 -B validate.py          # digests, plan and rule, no build
python3 -B validate.py --dry    # also builds every arm and decodes every input once; no timing
```
To register: copy `plan.json` to `bench/cooperative/bench-joined-front-i9.json`, point `PLAN` in `score.py` at it, add the recipe and its queue row (OPERATIONS.md).
