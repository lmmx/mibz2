# Frozen proposal: does lending scratch in 2 KiB frames shorten the x4 call?

**A proposal. Nothing is registered, queued or dispatched.** Frozen 27 December 2026, before any i9 number for these builds. A change after this commit makes a new proposal.

**Read first.** The pool drops the page tape's zero-fill, as A2 did, and A2 made x4 0.44% slower on the i9 with 160 MB more reads. Master's `dead-ends.tsv` asks that such a mechanism show lower
reads at the memory controller before anything else. That is the gate below. And most of the pages this saves (84%) are also saved by parked #3987, a far smaller change, so #3987 is
an arm. Louis parked it "unless a revised scope offers a separately justified material gain". Whether to open this comparison is therefore his to decide.

## Question

On the i9-10900K, one fresh public `decode_parallel` of Wikidata x4 (838,800,784 bytes), ten unrestricted workers: do frames read less memory than the shipped decoder, and then, are they faster? Are they
better than #3987?

## Arms

| arm | source |
|---|---|
| base | the decoder on master when this is registered. If a constructor of #4111 has landed, that |
| P | base and `compose/lazy-pages-3987-on-pin.patch` |
| F | base and `frames-with-pointers.patch`, `compose/frames-on-h81.patch` or `compose/frames-on-b2v9.patch` to match the base |

| patch | sha256 |
|---|---|
| `frames-with-pointers.patch` | `3bab7d85220082eb4d6c8935750df8285aeb60f2395b8debcc2481235f46b756` |
| `compose/frames-on-h81.patch` | `832f4a99d70cddb71fd959dc21099014a1b9a69e2a7093adc04b343f0707ae67` |
| `compose/frames-on-b2v9.patch` | `659df37622cfd53d9c7a387c74483885c65af091be5cf8f90ea01d21674ac3ab` |
| `compose/lazy-pages-3987-on-pin.patch` | `1b7fca9d9da237515cedb56e836cf7a2c667027e48fd59295ce877122f8016f2` |

Each patch applies to `29ce1ebc`, whose `src` equals master's at `280b71b94aa`. P exists on that base only. On another it has to be ported and checked first. Default release builds, in the default layout
(D) and with 32-byte branch alignment (J), by #4111's flags. No other arm: not v2, which nobody means to ship alone, and not the compact dictionary, worth less than the run can see.

## Counts first (D, about 2 minutes)

x4, 12 rounds of the three arms in fresh processes, order rotated so that each arm takes each place equally often. `uncore_imc/data_reads/` and `data_writes/` around the call, and the call's minor faults, as in
`research/composition-probes/ten-worker-memory-traffic/` at `b4c206f9`. Twelve rounds should give about +-27 MB.

**Gate.** Go on only if F less base has reads wholly below zero and at least 90 MB lower on average, and at least 3,300 fewer faults. Otherwise stop, record it, and close the frame pool, whatever any time says.

## Times

| file | rounds, each layout | arms |
|---|--:|---|
| x4 | 129 | base, P, F |
| Wikidata x1, h06 (distinct) | 48 | base, P, F |
| text, random, records, runs, pattern, onebyte | 24 | base, F |

Fresh process a call, one warm round thrown away, rotation as above. Scored on `api_s`: paired log ratios, D and J averaged by round for the pooled figure, 95% Student t.
At #4111's spread (2.3 ms for the average of the two) 129 rounds give +-0.4 ms, and a true 1.2 ms is found with more than 95% power.

## Rule

1. **F passes** if x4, pooled, is wholly below 1 with a mean of -0.5 ms or better, both layouts' means are below 1, and no guard loses. x1 or h06 loses if its interval lies above 1. Another file
   loses if it does and its mean is above 1.015. Peak memory loses above 1.05.
2. **P passes** by the same rule.
3. **F over P** only if F less P is wholly below 1 on x4, pooled. If both pass and this is not resolved, take P, the smaller change, and return it to its owner.
4. Anything else is STOP. Reads, faults and time are reported apart. One attempt, no second at the same source.

**Invalid** if any output hash or fallback flag differs, a cell lacks more than a sixth of its rounds, a counter was enabled for under 99% of a call, or `AnonHugePages` is above zero.

## Forecast

| x4 | F less base | P less base |
|---|--:|--:|
| reads | -180 MB (-290 to -90) | about +50 MB (-60 to +160) |
| faults beyond the output | -4,800 (-5,500 to -3,300) | -4,000 (-5,000 to -2,800) |
| time | **-1.4 ms (-3.2 to +0.3)** | about -1 ms (-2.2 to +0.5) |

x1 should gain about as many pages in a third of the time: F less base -1.2 ms (-2.5 to +0.2). On distinct text (h06) the replay saves three times the lines and this VM
fewer pages, 900 to 2,800 on a first call. No figure is given for it, only that it should not lose.

## Cost and what must come before

About 15 minutes of i9 time, builds included, or a few if the gate stops it. Before registering: P's port reviewed and tested as F was; an independent B5 review of the front's stores and of the tape's contents rule; the
recipe, probe and scorer made from #4104's and #4111's and tested on synthetic attempts; Louis's go-ahead.
