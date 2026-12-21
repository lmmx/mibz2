claim: release-0-5-34
by: claude-code
outcome: partial
verdict: owner-accepted
evidence: origin/evidence 54c137e3; release-0534-apis/run-20261220T205027Z.tar.gz (sha256 b3abc0040d69f116b230e5870513524262754acbc326e67a7a0b8fadc9ab754c); receipts/bench-release-0534-apis/20261220T205022Z-36ead93edb57/

# 0.5.34: the per-API comparison fails on two APIs; the owner accepts both trade-offs

`bench-release-0534-apis` ran on the i9 from 20:50Z to 21:51Z on 20 December, at master `36ead93e`, comparing candidate `7adb4a0d` against v0.5.33 (`3271d52f`) at 10 threads unrestricted, 12 paired rounds. It is complete: 1,536 runs, none in error, every API on every registered corpus. The bundle's SHA-256 matches its receipt. `bench/release_apis.py judge` replayed on the archived `runs.jsonl` gives `verdict.txt` and `verdict.json` byte for byte. The frozen verdict is **FAIL**: six APIs pass and two fail.

| API (arm) | verdict | Wikidata x1 ms, base -> candidate | Wikidata x4 ms, base -> candidate |
|---|---|---|---|
| `decode_parallel` (mibz2-whole) | PASS | 74.60 -> 72.80 (0.9700) | 267.25 -> 265.20 (0.9937, inconclusive) |
| `BzReader::parallel_in_memory`, read (mibz2-inmem) | PASS | 44.25 -> 40.20 (0.9151) | 148.35 -> 148.05 (0.9843, inconclusive) |
| `BzReader::parallel_in_memory`, lent (mibz2-inmem-lent) | **FAIL** | 42.05 -> 38.60 (0.9171) | 146.10 -> 140.95 (0.9843, inconclusive) |
| `BzReader::parallel`, read (mibz2) | PASS | 43.45 -> 42.75 (0.9615, inconclusive) | 152.80 -> 152.50 (1.0266, inconclusive) |
| `BzReader::parallel`, lent (mibz2-mem-lent) | PASS | 47.70 -> 46.40 (0.9825, inconclusive) | 169.00 -> 166.95 (0.9867, inconclusive) |
| file to file, streaming reader (mibz2-file) | PASS | 299.75 -> 290.50 (0.9866, inconclusive) | 1128.45 -> 1159.25 (1.0112, inconclusive) |
| file to file, in-memory reader (mibz2-file-inmem) | **FAIL** | 300.95 -> 296.60 (0.9832) | 1149.95 -> 1147.20 (0.9961, inconclusive) |
| file to file, `decode_parallel` (mibz2-file-whole) | PASS | 327.35 -> 323.15 (0.9863, inconclusive) | 1242.75 -> 1239.50 (0.9967, inconclusive) |

Ratios are the paired geometric-mean wall ratio, candidate over base (`verdict.txt` gives the 95% intervals and the six breadth corpora).

**The two failures**, both on the in-memory reader at 10 threads unrestricted, where #3801 made `par_fused` the default:
- `parallel_in_memory` lent: text 1.0250 [1.0025, 1.0480], a primary loss outside the delegated envelope. Its 5.7% conservative Wikidata gain is under three times the 2.5% loss. The same candidate's streaming reader, which `par_fused` does not touch, is 0.9643 on text, so the loss is specific to the `par_fused` route.
- file to file through the in-memory reader: peak RSS +10.5 MiB (11.5%) on pattern, with no primary corpus 5% faster. That is outside §2 rule 4's accepted-by-rule envelope, and the gate leaves it to the integrating author's weighing. The non-file in-memory reader shows the same growth (pattern +12.4 MiB), accepted there because Wikidata x1 gains 8.5%.

**Owner decision** (docs/journal/decisions.md, 20 December 2026, verbatim there): both trade-offs are accepted for this release. Publication follows if the §3.5 streaming preflight passes. The release notes must report each API's before and after from this run, say that the Wikidata x4 gains are small and the larger in-memory gain is at x1, and name both trade-offs. The frozen FAIL is unchanged; this delta records the acceptance and does not re-score the run.

Next: read back `bench-release-preflight` (started 21:51Z). If it is a VALID PASS, Deploy Release `candidate=7adb4a0d…`, `bump=patch`, then the per-API CHANGELOG and release notes.
