claim: decoder-composition--python-lent-reader
by: antigravity
outcome: done
verdict: not-adopted
evidence: origin/evidence:6dcd187b26a71f1bbbae3f5a9d08e6df40232a7c bench-python-lent-i9/20261215T135101Z-b526d66b75b4-batch-0001.tar.gz SHA-256 5540753b6a5220e74400c35ab37eb0551cb91a4de8fbd1321092be50a5097997, pin b526d66b75b45dac080792408825599f2682da1a, receipts/bench-python-lent-i9/20261215T135101Z-b526d66b75b4/

**REPAIR** on both routes (`py-blocks` and `py-exact`) under the [frozen physical rule](../../research/composition-probes/python-lent-reader/PHYSICAL.md). Verified all five receipts (`started`, `batch-0000`, `batch-0001`, `evidence`, `ended`, `exit: 0`, `overran: false`, `effort_seconds = 281.14 s` / 1,200 s), both archive SHA-256 sidecars (`441e6be11937…`, `5540753b6a52…`), roles (`49ca892e` over `a17830b7`), registration digest (`5692f67b…`), and complete 576-sample grid on the unrestricted 10-core/20-CPU i9-10900K by replaying the frozen `score.py` at pin `b526d66b75b4`. No rerun within this one-attempt budget.

| i9 (12 pairs) | Cell | Span ms (ctrl → cand) | GB/s | Span ratio [95% CI] | Wall ratio | CPU ratio | Peak MiB |
| --- | --- | --- | --- | --- | --- | ---: | --- |
| `py-blocks` vs `py-file` | wikidata 10T | 45.79 → 42.09 | 4.58 → 4.98 | 0.9096 [0.8656, 0.9559] | 0.8986 | 1.0457 | 89.1 → 87.3 |
| `py-blocks` vs `py-file` | wikidata 20T | 45.78 → 41.62 | 4.58 → 5.04 | 0.8998 [0.8687, 0.9320] | 0.8901 | 1.0372 | 88.4 → 88.4 |
| `py-blocks` vs `py-file` | text 10T | 14.46 → 15.73 | 0.55 → 0.50 | 1.0987 [1.0754, 1.1224] | 1.0946 | 1.3094 | 86.8 → 88.6 |
| `py-blocks` vs `py-file` | text 20T | 13.87 → 15.79 | 0.57 → 0.50 | 1.1311 [1.1026, 1.1604] | 1.1274 | 1.3244 | 86.8 → 88.6 |
| `py-exact` vs `py-decompress` | wikidata 1T | 359.67 → 307.54 | 0.58 → 0.68 | 0.8572 [0.8478, 0.8667] | 0.8637 | 0.8637 | 245.4 → 246.5 |
| `py-exact` vs `py-decompress` | wikidata 4T | 98.76 → 115.20 | 2.12 → 1.82 | 1.1729 [1.1570, 1.1890] | 1.1545 | 0.8361 | 288.0 → 270.8 |
| `py-exact` vs `py-decompress` | wikidata 10T | 82.44 → 97.14 | 2.54 → 2.16 | 1.1801 [1.1625, 1.1979] | 1.1517 | 0.8596 | 305.5 → 285.1 |
| `py-exact` vs `py-decompress` | wikidata 20T | 82.24 → 96.86 | 2.55 → 2.16 | 1.1879 [1.1694, 1.2067] | 1.1620 | 0.8602 | 308.0 → 285.9 |

1. **`py-exact` (serial `PyBytes::new_with` fill) — scoped STOP:** confirms the `PHYSICAL.md` serial first-touch hypothesis. Single-threaded zero-fill + serial block copy into a 209.7 MB Python `bytes` loses 17.3–18.8% at 4T/10T/20T against `#3405` multi-copier parallel fill in shipped `py-decompress`, masking 14–16% CPU and ~20 MiB RSS reductions (1.89x slower than Rust `mibz2-whole` 51.67 ms at 10T). Recorded in `frontier/dead-ends.tsv`.
2. **`py-blocks` (lent-block streaming) — actionable repair:** delivers +9.0% at 10T (4.983 GB/s) and +10.0% at 20T (5.039 GB/s, within 5.2–7.7% of Rust `mibz2-inmem-lent` 5.408 / 5.340 GB/s) with lower RSS. The sole regression (`text` 10T/20T, CPU +31–32%) is caused by `BzReader::parallel_in_memory` unconditionally dispatching the 9-worker pool on 1.14 MiB `text.bz2` (`py-blocks` actually beats `mibz2-inmem-lent` on `text` 10T/20T: 0.9539 / 0.9641). Next: a separate scoped rescue guarding `parallel_in_memory` pool dispatch on compressed input size. No production or queue edits here.

incidents: none
Utility: 3 | closes returned-unread i9 evidence for bench-python-lent-i9, confirms serial PyBytes::new_with fill is a multi-thread dead end, and isolates py-blocks's single small-file pool-dispatch blocker behind a 5.04 GB/s Python streaming win.
