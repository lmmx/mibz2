# Where does Open stop beating Segmented on the 0.5.35 kernels? Predictions, before any timing

Claim: decoder-composition--open-admission-recrossover. Source: v0.5.35 decoder (`de62367f`; `src/` as on
master when this was written).

## What is already known

- `Cap::dense` refuses a run-route block when its retained rows m exceed 0.27 n. The cap was set on
  27 November against the 233 full blocks of the benchmark Wikidata file (largest m/n 0.257) and the
  kernels of that day, on which Segmented was *faster* than Open from about m/n 0.20.
- Block counts taken today on the first 1,200 distinct Wikidata blocks (exact, no timing): 948 full
  blocks, 927 opened, 21 refused, all with r/n 0.156 to 0.177. Mean m/n of the opened blocks is 0.223
  against 0.127 on the benchmark file.
- Stage prices fitted on the benchmark file predict every Open stage on the distinct blocks within
  15% on the VM (3 rounds). That was seen before this file was written. Segmented's own time on the
  21 refused blocks was **not** seen: the stage probe does not time it.

## Controlled comparison

Same block, same process, same buffers policy: inverse through RLE1 and CRC, Open forced against
Segmented, on every full distinct block with m/n >= 0.18, the 21 refused ones, and the text guardrail
blocks; one pinned thread, then four workers at once (so that Segmented's 3.6 MB vectors contend).
Then whole fresh `decode_parallel` calls with only the cap changed, in one binary.

## Predictions

| | quantity | prediction | interval |
|---|---|---|---|
| P1 | Open/Segmented, refused blocks, one thread | 0.85 | 0.65 to 1.10 |
| P2 | the same, four workers | 0.72 | 0.55 to 0.95 |
| P3 | ratio at m/n 0.40 to 0.50 (text), four workers | 1.25 | 1.00 to 1.60 |
| P4 | crossover m/n, four workers | 0.36 | 0.30 to 0.45 |
| P5 | L3-reaching data references (cachegrind LL, 20 MB / 10 share = 2 MB), Open / Segmented on a refused block | 0.35 | 0.15 to 0.60 |
| P6 | fresh `decode_parallel`, distinct 1,200, 4 workers, cap raised past the 21 blocks | 0.985 | 0.97 to 1.00 |
| P7 | text and Wikidata x4 routes | no block changes route on either |

## Rule

- **Carry on to an implementation** if P2's median is at most 0.90 on the refused blocks in the default
  and the branch-aligned build, and the new cap leaves every guardrail block's route as it is or
  makes that block faster.
- **Stop** if the four-worker median on the refused blocks is above 0.97.
- Between the two: report, no change nominated.
- If Open *loses* below 0.27 at four workers, the finding is the opposite one (the cap is too high for
  distinct data) and the same rule applies with the arms exchanged.

## Composed arm, added after the crossover was read, before it was run

Read at four workers: Open beats Segmented on 21 of 21 refused Wikidata blocks (median 0.62 to 0.71 by run).
Off Wikidata the first table put the crossover near m/n 0.27, but there Open was paying for two
constructions on most blocks (decoder-composition--capture-refusal-reuses-construction); with one, it wins to about 0.36.
`both` = reuse plus a cap of min(297,000, 0.33 n), the r/n < 0.21 band unchanged. Predictions for a fresh
direct call at four workers: distinct 1,200 at 0.965 (0.94 to 0.985); Wikidata x4 and text 1.00 with no
block changing route; rust, json, py at or below `reuse`; prose and elf 0.97 to 1.01.
