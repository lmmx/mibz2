claim: release-0-5-35
by: release-0-5-35
outcome: blocked
evidence: release-0535-apis/run-20261221T184508Z.tar.gz at ec1598a8b1a50b62d4d19b71a87f4b916118b5b0, SHA-256 8330290e442e43c449e217445c295e4804a47b260d519d24b1399ebe40adcbfa, attempt bench-release-0535-apis/20261221T184503Z-8f0c022435f1, pin 8f0c022435f10dd5c93a9cbbf4a3b33c62984cc3 (PR #3858; decoder tree identical to 34511bba)

# 0.5.35 gate (b): VALID FAIL, no release

`bench-release-0535-apis` judged every public decode API of the 0.5.35 candidate against v0.5.34 on the i9-10900K: 10 unrestricted threads, 12 paired rounds, exit 0, no validity problems, byte parity on every corpus. Under the frozen rule (`docs/journal/2026-12-21-release-0535-apis-registration.md`) the verdict is **FAIL**. The rule is not re-run to chase a pass. The release PR #3858 stays open, unmerged and unpublished. Gate (a) had passed (#3863).

## The owner's bar, per route (Wikidata x4, wall ratio candidate/base [95% CI])

| API | buffers | x4 | x1 | bar | result |
|---|---|---|---|---|---|
| `BzReader::parallel_in_memory`, lent | recycled | **0.9493** [0.9099, 0.9904], 139.05 to 134.15 ms | 0.9469 [0.9225, 0.9720] | gain | met |
| `BzReader::parallel` (streaming), read | recycled | 1.0027 [0.9779, 1.0281], 152.55 to 151.05 ms | 0.9669 [0.9249, 1.0108] | gain | **not met** (no gain beyond noise) |
| `decode_parallel` | fresh | **1.0533 [1.0344, 1.0726]**, 250.15 to 265.95 ms | **1.0474 [1.0220, 1.0734]** | no loss | **not met** (Wikidata loss beyond noise) |

The other APIs, for the record:
- `parallel_in_memory` read: x4 0.9462 [0.9257, 0.9672].
- Streaming lent: x4 0.9626 [0.9402, 0.9855].
- File to file through the streaming reader: x4 1.0059.
- File to file through the in-memory reader: x4 0.9975.
- File to file through `decode_parallel`: also fails, with a x4 loss of 1.0153 [1.0057, 1.0250].

No secondary-corpus or RSS failure appears anywhere.

## Reading

- **The pooled routes transfer the factorial's gain.** The in-memory reader, read and lent, gained about 5% on Wikidata x1 and x4. That is a little more than the factorial's −4.1% on the same engine.
- **`decode_parallel` lost about 5%.** This is the risk the registration named. With `retained-ranks` on, the direct contiguous route stopped capturing Open blocks as Programs (0.5.33's deferred interval tour) and builds them with retained ranks and settle-v6 instead, on fresh buffers. The tour was worth more on this route than R and S together. The loss is the route change, not the kernels: the same kernels gain on the pooled routes.
- **The streaming reader, read, is flat.** It runs R, B and S without M, behind the sequential scanner. Its lent form gained 3.7%, but `read` (Python's `mibz2.open`) did not.

## What remains open

- **`bench-recalibrate-0535`** (§5c) started at 19:46Z on the same pin and is left to finish. Its worker counts apply unchanged to a candidate that changes only `decode_parallel`'s routing.
- **The owner decision is in the claim's `needs_louis` field.**
