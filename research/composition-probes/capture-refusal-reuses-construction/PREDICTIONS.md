# A refused capture throws away a finished construction. Predictions, before any timing of the change

Claim: decoder-composition--capture-refusal-reuses-construction. Source: v0.5.35.

## Seen before this was written

From the admission-cap comparison (4 workers, VM): 24 full off-Wikidata blocks (JSON, Rust, Python, ELF)
inside Open's admission bounds are not captured as programs on the direct route, and plan in 1.9 to 6.2 ms
where captured neighbours of like density plan in 0.8 to 1.9 ms. Reading the source gives the cause:
`try_program` builds the block's whole Open construction, `Program::capture` refuses, and
`Decoder::plan` calls `invert_and_unrle_runs`, which builds it again. The reason for each refusal, and
any timing of a decoder without the rebuild, had not been seen.

The benchmark set cannot show it: Wikidata x4 and the distinct blocks are captured (or never open), and text,
records, random, runs and pattern never open.

## The change

When `interval_rle::edited_length` refuses, it has left the construction as it found it. Walk that
construction with the streaming workers' settle (`try_walk_settle`), as `try_run_with_settle` does after
building. Same bytes, same CRC check, one construction instead of two. Refusals after the
dictionary was edited, or before a construction exists, keep today's path.

## Predictions (4 workers, VM, fresh `decode_parallel` direct route, same binary)

| | quantity | prediction | interval |
|---|---|---|---|
| C1 | constructions per refused block, counted | 2 to 1 exactly | |
| C2 | plan instructions per refused block, new / old (callgrind, one worker) | 0.68 | 0.58 to 0.80 |
| C3 | plan time per refused block, new / old | 0.65 | 0.52 to 0.80 |
| C4 | whole call: rust | 0.85 | 0.75 to 0.95 |
| C5 | whole call: json | 0.88 | 0.80 to 0.96 |
| C6 | whole call: Wikidata x4, text | 1.00 | 0.98 to 1.02 (no block takes the path) |
| C7 | peak memory | unchanged | within 1% |

## Rule

Implement in `src/` if C3's median is at most 0.85 in the default and the branch-aligned build, every
output and every malformed-input result matches v0.5.35, and x4 and text show no loss (upper 95% bound
at most 1.01 for x4). Otherwise stop with the measured bound.

## Second arm, added after the first counts and timing of `reuse`, before any run of this arm

The counts showed that 15 of 18 refusals are the fixed limit of 4,096 hits; the other three are blocks whose
metadata is not valid (reason 7). `hits` raises the limit to 65,535 on top of `reuse`, so that the dictionary's
own code budget (`stop`) decides. Prediction: at least 10 of the 15 become programs, plan time
of those blocks 0.55 (0.45 to 0.75) of shipped, and the whole call gains at least 2 points over `reuse` on
rust. If the search and guards cost more than the settle they save, it loses to `reuse` and is dropped.
