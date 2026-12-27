# Does lending scratch in 2 KiB frames shorten the x4 call, and by more than #3987's smaller change?

Registered as `bench-frame-pool-i9`, before any i9 number for these builds. One attempt. Research only: nothing in `src/` changes with this recipe, and no result here merges or releases anything.

The question, arms, gate, rule and forecast are those frozen on 27 December 2026 at `318deca9d66` in
[`PROPOSAL.md`](../fresh-output-pay-once/frames/PROPOSAL.md). The five changes since, all made before data, are under "Amendments".

## What is compared

One fresh public `decode_parallel(&data, 10)` in a fresh process on the i9-10900K, all 20 CPUs allowed, output freshly allocated by the call. The main file is Wikidata x4, 838,800,784 bytes.

| arm | source | what it does |
|---|---|---|
| `base` | master `b1ae85b5` (it has #4111's strip constructor) | |
| `lazy-pages` | + `lazy-pages.patch`, #3987 ported | the page tape and the rank queue come from demand-zero memory, so their unused pages are never touched |
| `frames` | + `frames.patch` | the workers lend each other the rank queue and page tape in 2 KiB frames, so later blocks reuse memory that earlier ones have finished with |

Each is an ordinary release build, in the default layout and with 32-byte branch alignment (`jcc32`), by rustc 1.99.1. `run.sh` holds the SHA-256 of both patches and of every arm's `src/`.

The frame pool also drops the tape's zero-fill, as A2 (#4104) did, and A2 read 160 MB *more* on the i9 and was 0.44% slower. That is why the memory controller is read first.

## Order of the run

1. **Checks.** Every arm, layout and file is decoded once by the public call and once by the direct attempt alone. Each output must be the registered one, the direct attempt must not fall back,
   and it must be given ten workers.
2. **The gate.** x4, default layout, 12 rounds of the three arms, two seconds' pause before each. `uncore_imc/data_reads/` and `data_writes/` between the call's start and its return, and its minor faults.
3. **Times**, only if the gate opens. One warm round, then x4 129 rounds in each layout, x1 and h06 48, and text, random, records, runs, pattern and onebyte 24. Before each process, one
   thread spins on every CPU for 100 ms.

The six orders of the three arms are taken in turn, so each arm has every place equally often in every cell. The guards are spread evenly between the x4 rounds.

## The gate

Go on only if `frames` less `base` has

- reads wholly below zero (95%, Student t on the paired rounds) and **90 MB or more lower** on average, and
- **3,300 or more fewer** minor faults on average.

Otherwise stop with nothing timed. The verdict is `STOP_AT_GATE` and the frame pool is closed. #3987 is then not timed either and stays parked. A counter that did not count is `INVALID`, not a closed gate. `score.py`'s `gate` is the only copy of this rule: the runner calls it, and the scorer applies it again.

## The rule

Times are the call alone (`api_ms`, `ab`'s `api_s`), as paired log ratios. "Pooled" averages the two layouts within a round, then takes a 95% Student t over rounds.

1. **`frames` passes** if x4 pooled is wholly below 1 with a mean of -0.5 ms or better, both layouts' x4 means are below 1, and no guard loses. x1 or h06 loses if its pooled interval lies above 1. Another file loses if it does and its mean is above 1.015. Median peak memory above 1.05 of the base's loses, on any file.
2. **`lazy-pages` passes** by the same rule.
3. **`frames` beats `lazy-pages`** if x4 pooled is wholly below 1 between them, both layouts' means are below 1, and it does not lose x1 or h06 to it.

| `frames` passes | and beats `lazy-pages` | `lazy-pages` passes | verdict |
|---|---|---|---|
| yes | yes | either | `FRAMES` |
| otherwise | | yes | `LAZY_PAGES`, the smaller change, returned to its owner |
| otherwise | | no | `STOP` |

A verdict for either arm is a candidate only. Adoption takes the ordinary production gates, including B5 for the frame pool's unsafe code.

**`INVALID`** if any output or fallback flag differs, a decode or a counted bracket fails, a counter was enabled for under 99% of a call, a cell has fewer than five sixths of its rounds, or any `AnonHugePages` is above zero. An invalid run is reported as one. It is not repeated without a new decision.

## Forecast

Less base, as frozen. `score.py` sets each range beside what was measured; none of them decides anything.

| | `frames` | `lazy-pages` |
|---|--:|--:|
| x4 reads | -180 MB (-290 to -90) | +50 MB (-60 to +160) |
| x4 faults | -4,800 (-5,500 to -3,300) | -4,200 (-5,000 to -2,800) |
| x4 time | **-1.4 ms (-3.2 to +0.3)** | -1.0 ms (-2.2 to +0.5) |
| x1 time | -1.2 ms (-2.5 to +0.2) | |

`frames` over `lazy-pages` is therefore expected to be about 0.4 ms, near what 129 rounds resolve (+-0.4 ms at #4111's spread). **The likeliest results are a closed gate or `LAZY_PAGES`.**

## Amendments to the frozen proposal, before data

1. **Base.** Master moved from `d7c4a073` to `b1ae85b5`. Its `src/` differs by one `cfg` that adds `target_arch = "x86_64"` to code already built only there. Both patches apply to it unchanged.
2. **#3987's patch** loses one constant its port left unused. No code changes.
3. **#3987 is also timed on the six small files.** Its rule asks that no guard lose, and the proposal had not given it those guards.
4. **`frames` over `lazy-pages` is stricter**: both layouts' means and x1 and h06 were added, and if `frames` passes, `lazy-pages` does not and nothing separates them, neither is taken. The owner asked that #3987 be preferred unless the pool earns a clearly resolved incremental gain.
5. **A failed counted bracket voids the run** instead of costing its round. None failed in #4104's run.

## Files

`run.sh` builds and runs. `plan.py` is the grid. `fp_probe.rs` makes one call. `fp_run.py` runs the cells. `score.py` is the gate and the rule. `test_score.py` and `test_run.py` try to pass bad runs through them. `inputs.py` makes and checks the inputs. `machine_code.py` compares the builds' hot loops.
Everything measured is in `runs.jsonl`, one line a process. `python3 score.py runs.jsonl` gives the verdict again.
