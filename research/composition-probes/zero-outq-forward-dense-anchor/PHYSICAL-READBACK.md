# Deferred OutQ physical readback: VOID, no adoption evidence

The one frozen attempt at `dd8d56c05b15498b3d8839e17af4b8cec16df496`
finished with **VOID**. Its identical-control A/A ratios leave [0.97,1.03] in
three cells. The result establishes neither a physical gain nor a regression for
`C2_defoutq`; production transfer remains unknown. Do not repeat this consumed attempt.

## Immutable evidence and independent verification

- Receipt: `receipts/bench-outq-init-transfer/20261203T113825Z-dd8d56c05b15/evidence.json`.
- Evidence commit: `09d735d17671ca68e07dfe4dec52b111aa729e1e`.
- Bundle: `zero-outq-transfer/20261203T113829Z.tar.gz` (66,497,832 bytes).
- SHA-256: `9bb6f913c6476e50713f5912bd57cbf04da06498141c5f228569d7cf11c01eb6`.
- The digest, 17 dependency pins, six source hashes, registration hash, all 72 full
  parity receipts and all seven archived compressed/decoded corpus digests and lengths
  independently verify. There are 648 unique timed rows: the full 18-cell, four-arm,
  nine-round grid. Source verification uses the exact ready commit, not current master.
- Physical i9-10900K: 10 cores, 20 allowed CPUs, explicit unlimited cgroup quota,
  Rust 1.99.1. The archived telemetry predates #2448; no missing counter is imputed.
- `physical.py --score`, extracted with its helpers from the exact ready commit,
  exits 1: `the attempt recorded VOID; preserve its disposition`. Its unchanged
  `analyse(rows)` separately reproduces the original A/A failure on the full raw grid.

## The frozen validity failure

These are `orig-b / orig-a` elapsed-time geometric-mean ratios and paired log-ratio
Student-t 95% intervals, exactly the statistic used by the frozen helper. The old
registration/error calls it a median; that historical wording is preserved.

| Corpus / budget | A/A wall ratio | 95% interval |
|---|---:|---:|
| text / 12 | 0.967794 | [0.919717, 1.018384] |
| runs / 8 | 1.100309 | [0.809291, 1.495976] |
| onebyte / 8 | 0.877800 | [0.681745, 1.130235] |

All raw primary, guard and RSS measurements remain in the immutable bundle. The
validity failure precedes candidate scoring: no candidate gain, primary no-loss,
secondary-cost or RSS admission conclusion can be drawn from this attempt. No rows
were removed, no threshold relaxed and no alternate candidate verdict calculated.

## Resource interpretation and disposition

A separate source audit also disproves the claim card's equal-total-thread wording.
The frozen adapter passes `budget` to `BzReader::parallel`; this requests decoding
workers and adds a scanner, input feeder (`src/read.rs::on`) and calling consumer.
The research pools use `budget - 2` workers plus scanner/consumer. At Wikidata budgets
4/8/12, archived shipped worker counts are 4/8/8, hence total threads 7/11/11;
research totals are 4/8/12. This does not change the frozen VOID, but the shipped
contrast cannot support an equal-total-budget claim even if A/A had passed.
The standalone release profile also omitted fat LTO used by the root release.

Defer production admission of this candidate: valid equal-resource target wall evidence
is absent. Preserve #2440's VM diagnostics and all transpose obstructions, without
promoting them to delivered speedups. A separately justified future comparison must
prospectively account for feeder/scanner/consumer threads and match the shipped build
profile; this readback authorises no retry. The smaller deferred-init idea remains
available to a later compatible production port under ordinary policy.

The consumed queue row is retired. Its ready tag remains an historical exact pin:
there is no guarded retire operation, and broad `clear` is not substituted.
The existing evidence continuation incorrectly remains waiting because its directory
lookup seeks `outq-init-transfer/`, while the receipt names `zero-outq-transfer/`.
This is the already recorded directory-index cause (incident
`2026-12-03T102100Z-64a36d`, packed-word completion delta). Direct exact-receipt readback
is complete; do not infer missing evidence or rerun from that stale projection.
