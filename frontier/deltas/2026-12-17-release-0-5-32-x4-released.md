claim: release-0-5-32
by: claude
outcome: completed
verdict: positive
evidence: [bundle](https://github.com/lmmx/mibz2/blob/b683db360b9bc8e5aba853da0bb60c7966f299c9/release-scaling/decode-parallel-20261217T022902Z.tar.gz), [integrated candidate comparison](2026-12-16-direct-spell-port-x4-readback.md), [recalibration and CI bench](2026-12-16-release-0-5-32-recalibration.md), [preflight](2026-12-17-release-0-5-32-preflight-receipt.md)

# 0.5.32 released against 0.5.31 on Wikidata x4

The released tags, not the candidate, on the i9-10900K: attempt `bench-release-decode-parallel-x4/20261217T022854Z-8815e1c89bed` (ready pin 8815e1c8, started 02:28:54Z, ended 02:33:32Z, exit 0). `v0.5.32` (5d90372e) against `v0.5.31` (020a96d3), both built from their tags, the complete public `decode_parallel` call returning one contiguous `Vec<u8>`, unrestricted on all 20 CPUs, twelve rounds with the order alternating. The archive's SHA-256 (b0ec1829760d962ea2c79bf9a7fadab139a9d89146f0599d45837122348eb700), recomputed from the file read back from origin/evidence, equals its sidecar and the evidence receipt (evidence commit b683db36). 96 rows, no error or failed termination, one output hash on every x4 row (0bb184f44d120804), and the route census reports the direct placement route for both releases in every cell (no pool threads).

Newer over older, the paired rounds' geometric mean with a t interval on the log ratios (95%); API is `api_s`, the call itself, wall the whole process:

| cell | API | wall | CPU | peak RSS |
|---|--:|--:|--:|--:|
| x4, 10 threads | 0.9486 [0.9351, 0.9622] | 0.9658 [0.9535, 0.9783] | 0.9483 | 0.9998 |
| x4, 20 threads | 0.9540 [0.9329, 0.9755] | 0.9720 [0.9510, 0.9935] | 0.9528 | 1.0007 |
| x1, 10 threads | 0.9499 [0.9212, 0.9796] | 0.9607 | 0.9474 | 0.9984 |
| x1, 20 threads | 0.9386 [0.9190, 0.9585] | 0.9575 | 0.9342 | 0.9967 |

Medians at x4 on 10 threads: 170.8 to 160.6 ms API, 4.912 to 5.222 GB/s for 838,800,784 output bytes; at 20 threads 170.5 to 160.5 ms, 4.920 to 5.227 GB/s. The released 0.5.32 is the first shipped whole-output `decode_parallel` above 5 GB/s on Wikidata x4. It reproduces the candidate comparison's medians (160.7 ms) with a slightly smaller ratio (0.9486 against 0.9363) because 0.5.31's median was 0.1 ms off and the intervals overlap. Against 0.5.30's 184.5 ms on the same call the two releases together are 12.9% faster at ten workers.

Boundary: whole-output API, Wikidata x4 and x1, 10 and 20 unrestricted threads; not the streaming reader and not the lent reader. No threshold toward 10 GB/s is claimed.
