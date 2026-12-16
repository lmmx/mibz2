# Flat OutQ, wide spelling and buffer lifetime through direct placement

**The proposed lent i9 comparison is withdrawn. Do not queue it.** The
[original report](DEC15.md) and [frozen protocol](PROTOCOL.md) concern the
December 15 decoder. The [repair log](RECOVERY.md) records a separate check
of what survives when the same overlay meets 0.5.31 direct placement.

## Why the original plan could not run

[Review #6360317725 and its addendum](../review-3503-flat-outq-wide-spell/README.md)
found a missing admission recipe, an external child that rejected the
compiled validation handshake and an incomplete description of changes
inside unsafe functions. The historical pin is
`c519ca1c3aec60fc5ab3337c70b696ffc122c8ff`.

Replaying necessary Tier 2 conditions also finds scientific blockers.
[The audit](admission.py) reads the supplied TSVs by exact cell, arm and
paired round. It uses the original CPU geometric mean of pair ratios and
ratio of median RSS. See the [full ledger](results/admission.txt).

| Required | Recorded |
|---|---|
| Six ×4 rounds on pool read 2W and whole 2T | Five at 4T on each, zero at 2 |
| Five rounds per guard on pool 2W and whole 2T | Three on pool and zero on whole |
| Guard CPU and RSS ratios at most 1.02 | full_wide random CPU 1.05239 and text RSS 1.03051, e_wide text RSS 1.03116 |
| Evidence for ber_wide | No Tier 2 rows. er_wide lacks buffer separation |

Those short guard records cannot establish population regressions. They
also cannot establish the frozen non-regression condition. The historical
driver compared error kinds between serial and whole for its six examples.
It checked only rejection on the two pools. Its examples do not cover all
specified malformed cases. This suffices to withhold admission without
assuming that any missing evidence would have been favourable.

The [exact registration](withdrawn.json) is preserved as a historical
fixture with canonical digest
`242ba8d385c5a3c279c0451508086e2e9be8ee7930b554fb11bd61ac40dc9cab`.
Its candidate and executable hashes refer to the pre-repair branch.
A digest or role update would define a new experiment. No active recipe
remains, so there is no Justfile admission target. The standalone
[validator](validate.py) checks both batch grids with a real compiled
`ab validate run`, requires all four compiled external replies and checks
rejection of malformed commands. It cannot authorize a run. Replay
`score.py --carry` only in the historical checkout. See the corrected
[B5 audit](B5.md) for all eight sites.

## What changed on 0.5.31

The original buffer separation operates in the lending pool. Its
in-place page settlement is armed from `decode_owned`. Direct placement
has another pool and calls plain `invert_runs`. The
[direct witness](results/direct-carried.txt) observes 932 OSF spells on
Wikidata ×4, zero arming calls and a complete late RLE1 scan and CRC.
The same whole API observed on an ordinary VM normally takes another
route. We substitute only the thread-local machine description for the
ten-thread cell and record the actual successful width. The native
four-thread cell uses the real machine description.

The [adapter](connect.py) applies to the isolated full stack only. It
keeps a small and a large raw vector in each pending buffer. It carries
one absolute edit list, the exact length and the CRC of the projected
prefix from spelling into placement. The [read-only cursor](project.rs)
leaves the raw buffer and every live code page untouched. The final
worker still owns disjoint destination bytes and runs the unchanged
block CRC check. Ordered stream validation still follows worker joins.
The extra vector, sparse records and hot CRC operations are paid.
