# What `BzReader::parallel` pays before its first input

Investigation `decoder-composition--input-arrival-window`, 24 December 2026.

## Rule for the confirming VM comparison (written before it ran)

Arms, both on the in-place input window (`claude/project-thread-2cx2br` at 53908716): `window`, and `both`, which adds this
investigation's `src/read.rs` (256 KiB first chunk, then 1 MiB, then 4 MiB; reading started before the decoder is planned).
Wikidata x1, 4 threads, 500 interleaved pairs of fresh processes, `compare.py`.

- **Go on to the i9** if the median paired wall ratio is at most 0.99 and its bootstrap 95% interval is below 1.
- **Otherwise stop**: the earlier first byte is recorded, and nothing is put forward for production.
