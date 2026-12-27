# Does lending scratch in 2 KiB frames shorten the x4 call, and by more than #3987's smaller change?

Registered as `bench-frame-pool-i9`, before any i9 number for these builds. One attempt, and no second at the same source, whatever the verdict. Research only: nothing in `src/` changes with this recipe, and no result here merges or releases anything.

The question, arms, gate, rule and forecast are those frozen on 27 December 2026 at `318deca9d66` in
[`PROPOSAL.md`](../fresh-output-pay-once/frames/PROPOSAL.md). Every difference from it, all made before data, is under "Amendments". Neither the compact dictionary nor `lb64` is an arm: both stay closed, and nothing here reopens them.

## What is compared

One fresh public `decode_parallel(&data, 10)` in a fresh process on the i9-10900K, all 20 CPUs allowed, output freshly allocated by the call. The main file is Wikidata x4, 838,800,784 bytes.

| arm | source | what it does |
|---|---|---|
| `base` | master `b1ae85b5` (it has #4111's strip constructor) | |
| `lazy-pages` | + `lazy-pages.patch`, #3987 ported | the page tape and the rank queue come from demand-zero memory, so their unused pages are never touched. Blocks under 64 Ki rows are queued in small buffers of their own |
| `frames` | + `frames.patch` | two things, measured together: the workers share pools of the symbol, strip, link and word buffers, last returned first lent; and they lend each other the rank queue and page tape in 2 KiB frames. Later blocks reuse memory that earlier ones have finished with |

Each is an ordinary release build, in the default layout and with 32-byte branch alignment (`jcc32`), by rustc 1.99.1. `run.sh` holds the SHA-256 of both patches and of every arm's `src/`.

No verdict separates the two parts of `frames`. In the replay the shared pools give most of the read saving, and the frames about 490 lines a block of it.

**Both arms share A2's stopped mechanism.** A2 (#4104) dropped 134 MB of zero-fill over a call, read 160 MB *more* on the i9 and was 0.44% slower; `frontier/dead-ends.tsv` reopens it only for a mechanism shown to lower reads at the memory controller first. `frames` drops about 171 MB of that fill and must pass that test, which is the gate. `lazy-pages` drops about 158 MB and is
*not* put to it: it is timed at the owner's direction, as the simpler alternative, on the premise that it avoids about 4,200 page faults where A2 avoided about 950. A `LAZY_PAGES` verdict is therefore reported with its measured reads, and does not by itself meet that row's condition.

## Order of the run

Before every process below, one thread spins on every CPU for 100 ms. Each record carries the SHA-256 of the executable that ran.

1. **Checks.** Every arm, layout and file is decoded once by the public call and once by the direct attempt alone. Each output must be the registered one, the direct attempt must not fall back,
   and it must be given ten workers.
2. **The gate.** x4, default layout, 12 rounds of the three arms, two seconds' pause before each. `uncore_imc/data_reads/` and `data_writes/` between the call's start and its return, and its minor faults.
3. **Times**, only if the gate opens. One warm round, then x4 129 rounds in each layout, x1 and h06 48, and text, random, records, runs, pattern and onebyte 24.

The six orders of the three arms are taken in turn, so each arm has every place equally often in every cell. The guards are spread evenly between the x4 rounds.

**If master moves.** If a change to `src/` that alters the x86-64 code merges before the run starts, the row is withdrawn, and both patches are ported, checked, registered and reviewed again. (#4113, ahead in the queue, may lead to one.)

## The gate

Go on only if `frames` less `base` has

- reads wholly below zero (95%, Student t on the paired rounds) and **90 MB or more lower** on average, and
- **3,300 or more fewer** minor faults on average.

Otherwise stop with nothing timed. The verdict is `STOP_AT_GATE` and the frame pool is closed. #3987 is then not timed either and stays parked. A counter that did not count is `INVALID`, not a closed gate. `score.py`'s `gate` is the only copy of this rule: the runner calls it, and the scorer applies it again.

## The rule

Times are the call alone (`api_ms`, `ab`'s `api_s`), as paired log ratios. "Pooled" averages the two layouts within a round, then takes a 95% Student t over rounds. A mean in milliseconds is the mean of the paired differences, the layouts averaged by round. Peak memory is the process's own `VmHWM`.

1. **`frames` passes** if x4 pooled is wholly below 1 with a mean of -0.5 ms or better, both layouts' x4 means are below 1, and no guard loses. x1 or h06 loses if its pooled interval lies above 1. Another file loses if it does and its mean is above 1.015. Median peak memory above 1.05 of the base's loses, on any file.
2. **`lazy-pages` passes** by the same rule.
3. **`frames` beats `lazy-pages`** if x4 pooled is wholly below 1 between them, both layouts' means are below 1, and it does not lose x1 or h06 to it.

| `frames` passes | and beats `lazy-pages` | `lazy-pages` passes | verdict |
|---|---|---|---|
| yes | yes | either | `FRAMES` |
| otherwise | | yes | `LAZY_PAGES`, the smaller change, returned to its owner |
| otherwise | | no | `STOP` |

Any other file on which `frames` loses to `lazy-pages` by the guard rule is reported beside the verdict and does not decide it.

**What this rule can see.** Resampling #4111's rounds, x4 alone finds a true -1.2 ms practically always, but an arm that is neutral on all eight guards still fails one of them by chance in about 12 to 15% of runs. At the forecast's centre `FRAMES` came out in 39% of trials, `LAZY_PAGES` in 52% and `STOP` in 9%, once the gate is open.

A verdict for either arm is a candidate only. Adoption takes the ordinary production gates, and what the reviews below left for them.

**`INVALID`** if any output or fallback flag differs, a decode or a counted bracket fails, a counter was enabled for under 99% of a call, a cell has fewer than five sixths of its rounds, any `AnonHugePages` is above zero, a record is not of its arm's own build, or the run did not reach its end. A round counts only if all three arms completed it in both layouts. An invalid run is reported as one. It is not repeated at this source.

## Forecast

Less base, as frozen. `score.py` sets each range beside what was measured; none of them decides anything.

| | `frames` | `lazy-pages` |
|---|--:|--:|
| x4 reads | -180 MB (-290 to -90) | +50 MB (-60 to +160) |
| x4 faults | -4,800 (-5,500 to -3,300) | -4,200 (-5,000 to -2,800) |
| x4 time | **-1.4 ms (-3.2 to +0.3)** | -1.0 ms (-2.2 to +0.5) |
| x1 time | -1.2 ms (-2.5 to +0.2) | |

`frames` over `lazy-pages` is therefore expected to be about 0.4 ms, near what 129 rounds resolve (+-0.4 ms at #4111's spread). h06 has no forecast, only that it should not lose.

Two readings of these numbers, made after they were frozen, which change nothing. The two read forecasts are not on one footing: A2's unexplained extra reads (about 1,250 lines a block) were taken off the saving of `frames` and not added to `lazy-pages`, whose reads may then lie nearer +130 MB and its time nearer zero. And the lines were replayed on the decoder before #4111.

## Conditions the proposal set, and where each was met

| condition | met by |
|---|---|
| #3987's port reviewed as the frame pool was | [`REVIEWS.md`](REVIEWS.md), part `lazy`: damaged and truncated streams, allocation failure, poisoned buffers, the library tests, and Miri end to end |
| independent B5 review of the front's stores and the tape's contents rule | `REVIEWS.md`, part `unsafe` |
| recipe, probe and scorer tested on synthetic attempts | `test_score.py`, `test_run.py`; `REVIEWS.md`, part `machine` |
| the owner's go-ahead | 27 December 2026: "Prepare the three-way i9 comparison on current H81 master", then "Once the three-way comparison has passed independent exact-head review [...] register and signal one attempt behind the already approved i9 work [...] no repeat to chase a pass, no production merge or release without the usual gates." For this comparison only, it lifts #3987's parking |

## Amendments to the frozen proposal, before data

1. **Base.** Master moved from `d7c4a073` to `b1ae85b5`. Its `src/` differs by one `cfg` that adds `target_arch = "x86_64"` to code already built only there. Both patches apply to it unchanged.
2. **The patch files were made again.** `frames.patch` is `99861413...` where the proposal's was `cbc98c45...`; the resulting `src/` is identical. #3987's lost one constant its port left unused.
3. **#3987's port has one repair,** found in review. It gave a block's buffer back by its capacity and lent one by the block's rows. Blocks of about 32 to 64 Ki rows therefore returned buffers they had never taken, and the free list grew by one for each: 8,000 such blocks doubled peak memory. It now gives back only what it would lend.
   No registered input has enough such blocks to show it. The fault is in #3987 itself. On blocks the rank front declines, the port keeps the base's zero-filled work area, where #3987 changed that too; no block of x4, x1 or h06 needs it filled.
4. **#3987 is also timed on the six small files.** Its rule asks that no guard lose, and the proposal had not given it those guards.
5. **`frames` over `lazy-pages` is stricter**: both layouts' means and x1 and h06 were added, and if `frames` passes, `lazy-pages` does not and nothing separates them, neither is taken. The owner asked that #3987 be preferred unless the pool earns a clearly resolved incremental gain.
6. **More makes a run `INVALID`**: a failed counted bracket (the proposal cost it its round), fewer than ten workers or a fallback in the check before the gate, a record of another build, and a run cut short. A timed round needs all three arms in both layouts.
7. **The 100 ms spin** precedes every process, timed ones too. The proposal took it from #4104 for the counts only.
8. **Duration.** About 20 minutes, builds included, or 5 if the gate stops it; `expect=30m`. The proposal said 15.

## Files

`run.sh` builds and runs. `plan.py` is the grid. `fp_probe.rs` makes one call. `fp_run.py` runs the cells. `score.py` is the gate and the rule. `test_score.py` and `test_run.py` try to pass bad runs through them. `inputs.py` makes and checks the inputs. `machine_code.py` checks that each hot function is present in every build, with 256-bit code wherever the base has it, and shows the sizes.
(`ranks::front` has 713 256-bit instructions in the base and 123 in `frames`. The difference is one unrolled loop over the 256 queues, run once for each 65,536 rows, so at most 13 times a block; the loops over ranks are the same.)
Everything measured is in `runs.jsonl`, one line a process. `python3 score.py runs.jsonl` gives the verdict again.
