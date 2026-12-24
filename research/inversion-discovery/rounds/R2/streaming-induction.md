# R2 streaming-induction: induction fused into the Pass-1 stream

Status: IN PROGRESS (checkpoint 2: exactness and counts done; pricing next).

## Results so far (8 blocks: fit 47,194,5,41; held-out 359,305,399,387; raw files in streaming-induction/)
- deps.py (right-end replay, provenance per node; steps == block-costs.tsv on 8/8): FORWARD stream: 0.0000
  of steps executable before the stream ends. REVERSE-fed stream (itself needs full buffering): 0.0123 of steps
  before rows within the first 0.1% of the block are needed; 99% of the stream needed after 85-222 steps/block.
  First step: x = last D-item (row n-1), y = trailing I-gap / last strip of the top byte '}' (sources from row
  ~890K back to the first '}' at ~140K; block 41: cross-byte gap -> whole stream).
- fronts.py (256 bucket-parallel LEFT fronts, per-byte arena, C from MTF counts): final nodes == Open's sealed
  bands (I-start, D-start, width, node word) on 8/8 blocks, all 5 schedules. Steps vs Open right-end 89,130:
  online 1.1158x, online_closed 1.1162x, online_fifo 1.2512x, offline-256 1.0517x, single-left 1.0747x.
  Online: 99.38% of steps run before the stream ends; peak pending nodes 0.310 of the arena; puts 1.2349x,
  put_bytes 1.3230x; cross-segment moves 0.574/step. Per block online 1.040-1.171x (all > 1).
- completion.py: per-bucket completion (segment rows read AND last L-row of the byte read): share of coordinates
  complete at stream 0.5 / 0.9 / 0.99 = 0.0052 / 0.1273 / 0.8164 (the '"' bucket, 15% of rows, completes at row n-1).
- synth.py: 3,600 random columns (LIMIT 1..16, 1-4 symbols, 2,273 multi-cycle -> selfClose): Open's bands ==
  brute-force first return, and all 5 front schedules == Open's bands: 0 mismatches.
