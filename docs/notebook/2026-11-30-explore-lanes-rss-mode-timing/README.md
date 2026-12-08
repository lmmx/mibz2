# The forward lanes' failed 1T RSS clause is a drain-timing mode, not lanes memory (explore, VM)

30 November 2026. Rule frozen before data in `rule.txt` (commit before the run on this branch);
cells `cells.jsonl`, judgement `verdict.txt` from `analyse.py`; the one smoke round run before
the 24 is kept apart in `smoke-discarded.jsonl` and not judged. 4-vCPU VM, every thread under
`taskset -c 1`; master da42397b built twice (default; `--features forward-anchor-lanes`);
`ab child mibz2-workers-lazy 1` on the registered Wikidata x4 (sha256 0b820d14...).

**Question.** `forward-emission-promote-decision` (needs Louis) rests on one premise: the sole
failed C6 sub-clause in i9 bundle 22f2d7d6, `wikidata/1` median peak RSS +868 KiB > +512 KiB,
is a ~900 KiB pipeline-buffer mode shift caused by the faster worker, not memory the lanes hold.
That premise was inferred from the mode histogram; nobody had moved the timing to test it.

**Method.** Change only main's drain speed. `AB_SHA256=1` makes the reader also SHA-256 every
byte (2.3 s -> 6.5 s wall), touching no decoder code and no allocation beyond a few bytes.

| cell | median rss KiB | floor | modes above floor (900 KiB bins) | wall |
|---|---:|---:|---|---:|
| base, fast drain  | 33,358 | 33,180 | 0:15 1:4 2:2 4:3 | 2.290 s |
| lanes, fast drain | 34,274 | 33,412 | 0:13 1:2 2:3 4:4 5:2 | 2.123 s |
| base, slow drain  | 39,096 | 35,072 | 0:8 1:1 4:15 | 6.495 s |
| lanes, slow drain | 36,150 | 35,164 | 0:11 1:2 4:11 | 6.454 s |

All 96 outputs exact (one 64-bit hash; one SHA-256 across the 48 slow cells).

**Verdict: CONFIRMED** (P3: base slow - fast = +5,738 KiB >= +512; P2: slow-drain lanes - base
= -2,946 KiB <= +128).
- The VM reproduces the i9 failure at fast drain: lanes +916 KiB on the median, about one
  quantum, from a 7% faster worker (as on the i9: +868 KiB, 12% faster).
- Slowing main alone moves *base* by +5.7 MiB, eleven times the clause's threshold, and with
  main the binding station the lanes-base sign flips (-2.9 MiB). The median sits on a
  bimodal distribution (bins 0 and 4 hold 17-23 of each cell's 24 runs) and lands on
  whichever mode has 13 of 24 runs: a coin flip of scheduling, not an allocation measure.
- Mechanism (src/parallel.rs): decoded buffers are recycled through `free_out`, so peak RSS
  is the *maximum* number of buffers ever simultaneously live in the run, an extreme value of
  how far the worker got ahead of the reader (cap `floor = threads + 2`, `slots = 4`). Any
  change that speeds the worker relative to main raises it.
- Floors (the run with the fewest buffers): +232 KiB fast, +92 KiB slow; the i9 bundle's
  floor was +20 KiB. The lanes' own scratch is bounded at 16 KiB slabs + <64 KiB tails a
  worker; the VM floor gap is above that and unexplained here (code size and allocator
  rounding are candidates, not measured).

**What this means for the decision.** Option 1's premise holds by intervention, not only by
inference. A median-RSS clause at 1T measures mode occupancy; a future C6 rule judging 1T RSS
would read the floor (minimum) or a fixed-drain-ratio cell. This does not relax the frozen
DO NOT ADOPT (C2); it is evidence for the owner's choice between the two options.

**Caveats.** VM, one CPU, 24 rounds; transfer to the i9 is for mechanism only. The +232 KiB
fast-drain floor gap is larger than the i9's +20 KiB and is not explained.
