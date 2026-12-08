# Verdict: multistream stream heads as split points, on the i9 (30 Nov)

Claim `multistream-head-split`. Registration `docs/notebook/2026-11-30-multistream-head-split-registration.md`
(frozen before data). Bundle `origin/evidence` 1ea67f8e, `stream-split/run-20261130T071447Z.tar.gz`,
SHA-256 `ea917c16…ec8` (checked against the archived `.sha256`). Run at e719be13 = `ready/bench-stream-split`.

## Validity

i9-10900K, 20 CPUs / 10 cores, `dirty` empty, all four corpus SHA-256s equal the registration's
(9e62a6d4…f5a7, 1b389828…9d69, 0b820d14…, f93fbd93…9568), 9 paired rounds per cell (180 + 180 paired
rows, 324 sweep rows), outputs asserted equal to `decode` (no abort). Not VOID.

## Frozen rule → STOP

Recomputed from `raw.jsonl` independently of `stream_split.py` (sorted nine ratios, r(2) / median / r(8)):

| file | c = 10 split / `decode_parallel(9)` | rule |
|---|---|---|
| textx4-ms400k | 1.074 / 1.153 / 1.272 | PASS needs r(8) ≤ 0.85: no |
| textx4-ms900k | 1.128 / 1.396 / 1.416 | STOP needs r(2) ≥ 0.95 on both: yes |

The split wins only at c = 2 (0.61-0.74 on every file: it removes the 1-worker plan's serial scan) and ties at
c = 4; from c = 6 it loses on every file, text and Wikidata alike. Against the best shipped plan (k = 5 on text,
k = 6 on Wikidata) split(c = 10) is 1.29x / 1.57x (text) and 1.55-1.56x (Wikidata).

## Where the split's time goes (attribution, not gated)

The oracle records `last_piece_ms` (all pieces decoded) and `copy_tail_ms` (in-order append after that), plus
the head search (6-18 ms) inside the split clock.

- **Text: the decode itself loses.** ms400k c = 10: head 6.9 + last piece 83.2 + tail 10.8. Head + decode alone
  is 90.1 ms against best shipped 77.9. Thread-ms of piece decoding go from ~344 (c = 2) to ~832 (c = 10), a
  2.4x work inflation; on ms900k (larger blocks) worse, 143 ms at c = 10 vs 122 at c = 8. That is the same
  text concurrency inflation `fallback-walk-footprint` is measuring (W 2.3x at 8/32): ten concurrent whole-
  stream decodes are ten concurrent fallback walks. Removing the scan does not escape it.
- **Wikidata: the decode wins, the copy loses.** ms400k c = 10: head 18.0 + last piece 206.3 + tail 137.4;
  native: 15.7 + 233.3 + 146.6. The serial append of 839 MB into an undersized `Vec` (capacity 4x input, so it
  reallocs) is the loss. Even a zero-copy assembly would leave head + decode at 224 / 249 ms against best
  shipped 234.0 / 254.6: 0.96 / 0.98, a tie, not a lever; at c = 8 it is 1.01.
- Traced attribution of the shipped path (text ms400k, t = 9): S 75.6, W/k 46.3, L 12.2 ms, so shipped text at
  ms400k *is* near scanner-bound here, which is why the claim looked promising; the split pays for scan removal
  with worker inflation.

## Consequence

STOP, per the registration: a `frontier/dead-ends.tsv` row scoped to whole-stream splitting of multistream
input on the i9 at 400-900 kB streams. Not ruled out: several scanners each feeding whole streams into the one
bounded worker pool (the registration's other production form), whose workers would stay at the shipped count
and so not multiply walks. Its price is set by the text inflation, not by the scan; `fallback-walk-footprint`'s read of 93df8c47 (same day) finds that inflation is not L3 capacity but a higher per-miss cost under ten concurrent text threads (NOT-L3);
no new claim is opened (consolidation pressure elevated; the residual on Wikidata is a tie).
