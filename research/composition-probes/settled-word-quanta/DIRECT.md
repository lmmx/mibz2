# F12. Can the initial dictionary produce a final code and a seed?

Apply [the F11 bounds](SEAL.md) directly during the seal. Keep the
ordinary slot for every code because the editor and fallback still
use it. Give each successful raw short an unbiased width in its
address, and install the packed payload in the same operation. Pay
the edit redirections later. There is no full intermediate numbering
and no second band walk unless recovery is needed.

These [44 prices](results/f12/rank.tsv) include a free ceiling, saved
work, charges and net effect for every proposal. The [components
by layout](results/f12/prices.json) use the [predetermined
ledger](seal_prices.py) at e2a6fe083. Reproduce with
`python3 "$p/seal_prices.py"` after F11a. Every estimate is for x4
on ten workers normalized from training counts. No speed tests here.

* O and F keep respectively the original tape and a fixed head slab.
* Z leaves CRC alone. C runs the earlier CRC update on each seed,
  W weights 16-byte chunks independently and I combines that with
  the interior-quartet scan. Charge the raw attempt even when a
  later edit or width invalidates the fast path. Edits use their
  own bytes.
* N checks the native code budget against the allocation. U checks
  u16 and handles a late overflow before wiring. D preserves dense
  codes through the chase and looks up a packed address at emission.
* C, W, P and K after the guard mean a clipped continuation, the
  whole dictionary maximum plus 4,096, that maximum plus remaining
  page room, and a constant 65,664. The last digits give group size.

| Design | Free D / J, ms | Paid D / J, ms | Stress D / J, ms |
|---|---:|---:|---:|
| FIUW8 | 6.40 / 6.39 | +0.743 / +0.494 | −0.672 / −1.038 |
| FWUW8 | 6.20 / 6.20 | +0.729 / +0.480 | −0.649 / −1.015 |
| OIUW8 | 5.74 / 5.73 | +0.732 / +0.449 | −0.631 / −1.048 |
| FCUW8 | 6.20 / 6.20 | +0.481 / +0.233 | −1.019 / −1.384 |
| FZUW8 | 3.22 / 3.22 | −0.130 / −0.385 | −0.855 / −1.174 |
| FIDW8 | 6.40 / 6.39 | −0.678 / −0.975 | −2.630 / −2.996 |

Build **FIUW8, FWUW8, OIUW8**. The first two isolate replacing the
flag scan. The first and third isolate the independently loaded head.
Two changes in preflight alone rank above OIUW8 but differ by under
0.03 ms and add no mechanism. The comparison is close enough that a
single extra instruction in a short recurrence matters. Every stressed
choice loses. The best weaker-layout projection is in range, k=8 is
first, and the shared scan is first and third. Removing the scalar
tails is worth substantially more in this model than combining scans.
