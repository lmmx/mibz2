# F9. Price the whole visit again after losing the grouped result

Run `python3 "$p/ordinals.py"` after F8a. The immutable [46 rows
in order](results/f9/rank.tsv) show the zero-cost ceiling, removed
and added x1 CPU-ms, expected and stressed x4 wall-ms in both layouts,
support and eligible CRC work. [All components](results/f9/prices.json)
are from the training trace and the [frozen rates](prices.py).
No measurements of machine performance in this comparison.

## What changes

All entries use the exact length code `w << 9 | ordinal` and real
post-edit admission. The emitter sees ordinary shorts until
it encounters a token at least 8,704. Its first eight short stores
fit a clamped view into the full block. The code selects a width
and an address, the exception proves LONG, the LONG continuation
controls the CRC omission. A failed representation pays for the
attempt and retains every ordinary entry. No reuse of the final
output between calls. No speed credit for the first-touch policy.

The 13 source families vary how the first head and exact extent
become available. O keeps the original descriptor. T, P, Q use
u16 starts in one-, two- and four-byte units. F copies each head
into a contiguous index at the same ordinal as its suffix slot.
A–E take the source address from a scaled wire token with different
cell sizes and address limits. H spends a fixed number of such
cells per LONG. M and N class all medium widths with 32 or 64
ordinals, so the width itself tells the consumer whether a CRC
action is needed. All still pay their own missing addresses,
oversized slot vectors and extra copies.

The comparison keeps the same four-lane accumulator and 32 KiB
flush. X uses a 4 KiB vector shuffle table to combine reversal
and masking, V uses a separate mask, S retains the scalar byte
swaps observed in F7. Z prices spelling alone with ordinary CRC.
The conditions for building an arm exclude Z by design.

## Prices and selection

Savings are relative to the 125.76 ms working anchor. Each free
ceiling grants the removed work at zero implementation cost. It
does not represent achievable wall time. Stress combines 90% of
the central credit with 125% of the charges.

| Choice | Free D / J, ms | Paid D / J, ms | Stress D / J, ms |
|---|---:|---:|---:|
| O128k8s4X | 5.55 / 5.54 | +0.464 / +0.338 | −0.987 / −1.170 |
| F128k8s4X | 6.21 / 6.20 | +0.448 / +0.322 | −1.069 / −1.252 |
| A128k8s8X | 5.94 / 5.94 | +0.434 / +0.312 | −1.017 / −1.194 |
| O128k8s8X | 5.60 / 5.59 | +0.405 / +0.278 | −1.092 / −1.277 |
| T128k8s8X | 5.36 / 5.35 | +0.385 / +0.263 | −1.049 / −1.227 |
| O64k8s8X | 6.22 / 6.21 | −0.174 / −0.247 | −2.081 / −2.193 |
| O128k8s8Z | 2.59 / 2.59 | −0.272 / −0.416 | −0.983 / −1.163 |
| O128k8s8S | 5.60 / 5.59 | −0.750 / −0.902 | −2.636 / −2.820 |

**Build O128k8s4X and F128k8s4X only.** They have the top margins
and distinct representations. A's direct slab costs more live
space than either, so proximity to the top two cannot displace
them under the footprint preference. Both selected choices are
within the 0.30–1.25 ms forecast. Every 64-byte choice loses.
The first-place representation forecast missed. Keeping the
original address, with a smaller short cell size, beats hiding the
first load. T loses to the corresponding O with the same short
cell size, as forecast. The swap control and the ordinary CRC
control both lose. No stressed value clears zero.

The margin is narrow. Conditional issue, additional producer
instructions or damaged jump lowering can easily exceed it.
Even a win of the central size would recover less than one percent
of the gap to the 10 GB/s target. This is a test of a joint
representation with an explicit exact fallback.
