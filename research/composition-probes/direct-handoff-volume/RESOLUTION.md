# Will a small reduction clear a twelve-pair interval?

**The historical ×4 spreads would all leave the S price unresolved
on the primary upper-endpoint test.** A 0.88% reduction would have
needed paired log SD below 0.01391. The observed examples range
from 0.01654 to 0.03171. That is a risk to the physical test.
It does not change the [registered rule](i9/RULE.md) or justify
another attempt.

[Method and forecast](RESOLUTION-RULE.md) at `e9660612a` ·
[All 12 series](resolution.txt) · [Reader](resolution.py). The
calculation asks how small a point ratio would have to be with the
observed spread held fixed. Values are individual paired intervals.
The six-role test may have a different dispersion and order.

| Historical ×4 series | API log SD | Required drop | At that control | Upper endpoint at S price | Child drop needed |
|---|---:|---:|---:|---:|---:|
| Release, request 20 over 10 | 0.01654 | 1.045% | 1.324 ms | 1.00167 | 1.537% |
| #3940 default 10 | 0.01729 | 1.092% | 1.529 ms | 1.00215 | 1.266% |
| #3940 JCC32 10 | 0.03171 | 1.995% | 2.810 ms | 1.01138 | 1.266% |
| #3940 default 20 | 0.02338 | 1.474% | 2.053 ms | 1.00603 | 0.882% |

The same release executable at two requests gave 0.99695
[0.98653, 1.00748], compatible with no change. Both select ten.
Requests can differ in dispatch or order, so this cannot isolate
intrinsic machine noise. The other three are real comparisons of
different implementations. At all four spreads the required reduction
exceeds S's 0.88%, T's 0.37% and D's 0.31%, exceeding both forecast
counts. A smaller percentage on the child clock can also have a
narrower interval. Judge speed only on the requested boundary.

## Is the scatter about CPU work?

The proxy attributes 86.1%, 91.9%, 91.5% and 100.6% of paired log
variance to its CPU term. The last case has negative covariance from
the uncovered term. This is possible because larger charged work and
a smaller hole can occur together. The [clock limits](EXIT.md) give
nominal lower endpoints on that fraction of −23.1%, 12.1%, 40.4%
and 30.1%. No interval establishes a majority, even for charged CPU.
The proxy and uncertainty forecasts both held. Identifying most
of a mean gain with reduced charged CPU does not explain most of the
run-to-run variation.

The attribution uses signed contrasts of endpoints in all 12 series.
[The independent sign check](exit_cpu.txt) covers every row, including
the extra error case. A synthetic box is also checked by enumerating
all its corners. Reproduce after the [archive setup](BOUNDARY-RULE.md).

    python3 -B "$P/resolution.py" | diff -u "$P/resolution.txt" -
