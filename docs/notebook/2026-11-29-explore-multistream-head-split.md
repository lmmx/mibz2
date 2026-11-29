# Explore: multistream stream heads as exact, scan-free split points (29 Nov)

Claim `explore`, master `67389e87`, 4-core Intel Xeon VM (2.1 GHz, 1 thread a core, 8 MiB L2 a core).
Oracle: `examples/stream_split_oracle.rs` (public API only, no `src/` change). Raw tables below.

## The phenomenon

Every bzip2 stream pads its end to a whole byte, so every stream after the first starts on a byte
boundary with `BZh[1-9]` and the 48-bit block magic (or the end-of-stream magic, for an empty
stream). A plain byte search finds every stream head without reading a Huffman symbol. The
decoder's scanner never uses this. It walks every block's symbols in order (`src/parallel.rs`
module doc; `src/stream.rs`), across stream boundaries as within a stream.

Multistream files are common in the wild, not a corner case. Wikipedia's
`pages-articles-multistream` dumps write one stream per 100 pages, mostly one block a stream,
so they can be read at random through their index. pbzip2 writes one stream per input chunk
(234 streams for 434 blocks in `2026-11-27-explore/encoder-dependence.md`). The earlier framing
dissection (`read-io-and-block-framing-dissection.md`) measured the multi-stream path's
allocation costs, not its parallel structure. No claim, surface row or dead end covers
stream heads as split points.

`pooled-scan-hybrid` designs its slack-only scanning around a speculative bit-level `Finder`,
which needs verification and seam handling. Stream heads need neither. A false candidate (the
10-byte pattern by chance inside compressed data, about 2^-76 a byte position) makes the piece
before it end mid-stream, and `decode` refuses that. The split is exact by construction, with a
fallback.

## The oracle

The oracle reads the input and finds the heads with a naive byte loop, its time included in the
split's wall. It groups whole streams into `P` pieces a thread of about equal compressed size. On
`k` threads it decodes the pieces with `decode_with::<OpenCells>` (`--open`, the workers' kernel)
or with `decode` (`Cells`). The calling thread appends the pieces in order as they complete, into
an output reserved as `decode_parallel` reserves it. The reference is `decode_parallel(data, k)`,
interleaved round by round. Both outputs are asserted equal to `decode`'s. Medians of 9 rounds.

Corpora come from `ab gen` at scale 1. Text is repeated 4× (125.1 MB) and random 2× (32 MB);
records is used once (19.2 MB). Each is compressed with libbzip2 -9 three ways:
- whole, as one stream;
- `ms400k`: 400,000-byte pieces, one stream each, Wikipedia-like;
- `ms900k`: 900,000-byte pieces, one stream each, pbzip2-like.

The SHA-256 prefixes are text 5c658d55 / 9e62a6d4 / 1b389828 and records 78bc91db / 09d407b3 / 54b9fe6a.

The head search found exactly the true stream count in every file (1, 313, 140; 48, 22), with no
false heads. A naive loop costs 11.5–15.9 ms for 19–21 MB (about 1.5 GB/s). The search is
embarrassingly parallel and memchr-shaped, so this cost is an implementation detail.

## Results

Matched by thread count, with OpenCells pieces at 8 a thread (ratio = split / `decode_parallel`):

| file | k=1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|
| text ms400k | 1.284 | 1.322 | 1.264 | 0.956 |
| text ms900k | 1.201 | 1.189 | 1.126 | 1.123 |
| records ms400k | 1.352 | 1.409 | 1.328 | 1.144 |

With `decode`'s Cells and 4 pieces a thread, every ratio is 0.04–0.15 higher on text. The
single-stream control runs at 1.43–3.6×: one piece, so the split is serial, as it should be.

Matched by thread count, the split loses. It must: `decode_parallel(k)` runs `k` workers *plus*
a scanner. Matched by **compute threads** `c` (split on `c` threads against
`decode_parallel(c − 1)`), on text `ms400k` with OpenCells:

| c | split ms | shipped ms | ratio |
|---:|---:|---:|---:|
| 2 | 277.3 | 439.4 | **0.631** |
| 3 | 203.9 | 209.7 | 0.972 |
| 4 | 178.5 | 161.3 | 1.107 |

Single-pass station demands (`station_balance`, best of 5 a block) are as follows:
- text single: S 76.8, W 422.4 ms, k* = 5.50;
- text `ms400k`: S 90.6, W 351.4, k* = 3.88;
- records `ms400k`: S 57.8, W 183.6, k* = 3.18;
- random×2: k* = 3.55–3.93.

The smaller blocks of `ms400k` make the worker 17% cheaper per byte, and the scanner 10% dearer
per symbol (more tables per byte).

## Reading it

The split does not remove the scan. It moves the scan onto the threads that also invert, as the
pooled scan did (dead end 8). Its wall is the work bound, about (S + W)/c, against the shipped
max(S, W/(c − 1)). The average is never above the max, so the model says the split never loses at
a matched core budget, and wins most where one station leaves cores idle. Measured, it wins
clearly at c = 2 (0.63), ties at c = 3 and loses 11% at c = 4. This VM's 4 cores sit at or
below every corpus's balance point 1 + k* ≈ 4.2–6.5, where the model predicts the least gain.

The losses come from overheads the model leaves out:
- **Thread scaling:** the split's own scaling from c = 1 to 4 is 3.16×.
- **Serial head search:** 12.6 ms, inside the split's wall.
- **The tail:** idle threads behind the last pieces.
- **Per-thread cost:** at c = 1 the split costs 564 ms against the stations' best-of-5 sum of
  442 ms. Scanning and inverting on one core evict each other.

Call the combined overhead ε. Across c = 2..4 it is about 0 to +27%.

**The regime it is for exists on the i9, not here.** On the i9, typical text balances at
k* ≈ 3.4–5.1 and the shipped decoder is scanner-bound and flat from k = 5 to 10 (DECODER.md,
`text-knee-i9`). With c = 10, the work bound against the scanner bound is (1 + k*)(1 + ε)/c. That
gives **0.49–0.79 (derived, not measured)** for ε of 0.1–0.3: a 1.3–2.0× faster multistream text
decode at 10 threads. On Wikidata (k* ≈ 9.5 default, 7.2–7.9 with the lanes) the same formula
gives 0.94–1.36, so the split would lose or tie. A production form must choose per input:
- **Stream-split only where the scanner binds:** decide from measured station rates, or
  idle-triggered as in slack-only scanning.
- **Several scanners feeding the one worker pool:** each scanner takes a range of whole streams.
  This keeps the stations specialised and reaches max(S/m, W/n), with m + n = c.

Neither speculates, and neither needs a `Finder` or seam handling.

## What this does not show

- No measurement on the i9 or on any machine with more than 4 cores: the prediction is derived.
- ε at c = 10 is unknown, and the VM's ε grows with c. A real form must not pay for the copy, the
  tail or the serial search the oracle pays for.
- The corpora are synthetic multistream re-encodings of `ab gen` text, not a real Wikipedia
  dump. Stream size matters through block size (W per byte falls 17% from 900k to 400k).
- `decode_parallel`'s plan is the shipped `StreamDecoder::new` trim, not a hand-chosen count.

## Raw (medians of 9; ms)

```
file	threads	streams	segments	head_search_ms	parallel_ms	split_ms	last_piece_ms	copy_tail_ms	split/parallel
(--open --per-thread 8)
textx4-ms400k.bz2	1	313	8	12.56	439.4	564.3	542.6	7.3	1.284
textx4-ms400k.bz2	2	313	16	12.56	209.7	277.3	256.1	7.2	1.322
textx4-ms400k.bz2	3	313	23	12.56	161.3	203.9	188.4	2.9	1.264
textx4-ms400k.bz2	4	313	31	12.56	186.6	178.5	164.5	3.9	0.956
textx4-ms900k.bz2	1	140	8	11.51	524.0	629.1	607.0	7.8	1.201
textx4-ms900k.bz2	2	140	16	11.51	267.4	318.0	299.5	6.4	1.189
textx4-ms900k.bz2	3	140	22	11.51	199.0	224.1	202.8	4.2	1.126
textx4-ms900k.bz2	4	140	30	11.51	175.8	197.3	181.2	3.5	1.123
records-ms400k.bz2	1	48	8	11.97	202.1	273.2	260.9	0.6	1.352
records-ms400k.bz2	2	48	14	11.97	103.3	145.5	132.1	0.7	1.409
records-ms400k.bz2	3	48	19	11.97	80.1	106.3	92.1	1.1	1.328
records-ms400k.bz2	4	48	24	11.97	74.7	85.5	72.7	0.5	1.144
(decode/Cells, --per-thread 4)
textx4-single.bz2	1	1	1	12.03	521.5	743.4	644.1	81.3	1.425
textx4-single.bz2	4	1	1	12.03	203.1	725.5	627.8	78.1	3.572
textx4-ms400k.bz2	1	313	4	12.74	424.1	617.6	589.5	17.0	1.456
textx4-ms400k.bz2	2	313	8	12.74	204.6	293.1	273.2	11.7	1.432
textx4-ms400k.bz2	3	313	12	12.74	167.6	196.7	173.3	10.3	1.173
textx4-ms400k.bz2	4	313	16	12.74	182.8	179.6	149.9	14.5	0.982
textx4-ms900k.bz2	4	140	16	12.04	189.8	204.5	185.5	13.9	1.077
records-ms400k.bz2	4	48	14	12.58	84.8	91.1	78.2	0.8	1.073
records-ms900k.bz2	4	22	11	11.56	91.8	95.8	81.7	1.8	1.043
```

The corpora are rebuilt with `ab gen DIR`. A ten-line Python script, `bz2.compress(raw[i:i+P], 9)`
concatenated, writes the multistream variants.
