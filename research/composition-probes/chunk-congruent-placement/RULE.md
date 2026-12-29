# Rule and predictions, written before any arm is built or timed

24 December 2026. Base: `src/` of #3940 (`c92ce3b1`, front-queued ranks) merged with master `8cc3954e`
(#3628). It is the base so that nothing those changes already remove is counted again.

## Question

`decode_parallel` may place a block only when its exact length is known. The inverse BWT gives the
length before run-length expansion, so the direct route collects run metadata while it builds, edits
the counts into the dictionary (`edited_length`), and leaves the spelling to a later job. The
in-memory reader does none of that: it lends a buffer of whatever length comes out.

lbzip2 and pbzip2 cut their input every 900,000 bytes. A chunk that expands past the block limit
becomes a full block and a runt, and the two together are 900,000 again. So the start of a chunk's
first block is known from the count of chunks before it. Can a block be spelled there at once,
checking the length and the CRC afterwards?

## Steps

1. **Price.** Stage times on real blocks, fresh output, with and without the metadata, and with the
   run-aware CRC in place of the plain one. Same binary, rotated.
2. **Oracle.** The whole call with every block's place given, nothing charged for prediction.
3. **Candidate.** Prediction, check and fallback, only if step 2 passes.

## Rule

- After step 1: stop if metadata, edit and hand-over, less what the run-aware settlement adds, are
  under 3% of the blocks' summed time on either `wikidata.bz2` or a held-out chunk.
- After step 2 (4 workers, fresh output, at least 24 rotated pairs): build the candidate only if the
  95% interval of oracle over base is wholly below 0.97 on both.
- Output must equal libbzip2-checked bytes in every timed call.

## Predictions

| | predicted |
|---|---|
| metadata and edit, share of block time | 4.5% (3 to 6) |
| run-aware CRC over the plain one | +1.2% (0.5 to 2) |
| oracle over base, whole call | 0.96 (0.94 to 0.99) |

Prior evidence against: an oracle with every length given, but still collecting metadata, read 0.969
[0.938, 1.001] and 1.004 [0.971, 1.038] (`local-finish-schedule`).

Budget: this VM, half a day. No i9 run.

## Added after steps 1 and 2 and the rescue, before the tape arm is timed

The byte count shows `Program::record` zero-filling its page tape on 186 of 233 full blocks of
`wikidata.bz2` (40 MB): a runt decoded into the same buffer truncates it, and the next full block
grows it again. Arm 5 gives the tape its own vector, so its length survives a runt.

- Go on only if the summed block time falls with a 95% interval wholly below 1 on `wikidata.bz2`,
  and the held-out chunks, which have few runts, show no resolved loss. 4 workers, 60 rotated pairs.
- Predicted: 0.992 on `wikidata.bz2` (0.985 to 0.998), 1.000 on held-out chunks.
