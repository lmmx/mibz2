# Does a returned slot amplify a worker saving?

Mechanism diagnostic for decoder-composition--release-envelope.
Frozen before physical observations. The [model](README.md) predicts
a change in exposure when eight workers go from 32 credits to eight.
This tests the paid route without symbol replay. [#3078](https://github.com/lmmx/mibz2/pull/3078)
changes scanning at fixed credits. No adoption or revision to the original
STOP. Do not run if an equivalent paid window interaction has returned.

Use one private build of the 6c65738016f4 sentinel overlay, flags from
sentinel-tour-paid/build.py, generic x86-64 Rust 1.99.1 opt3, fat LTO.
Force BzReader::parallel_workers with 8 lazy workers and 8 or 32 slots,
real scanning, construction, walk C or unchanged tour T, RLE, CRC,
ordered full u64 sum with per-block byte remainder and teardown. All
cores allowed on the 20 logical CPU i9-10900K. Each sample is a fresh
process with one untimed warmup on the same arm. Pinned Wikidata
82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 ×4
resident, exact fold 2207528678264994632 on 838800784 bytes, 1724
blocks, 932 admissions, T 932 tours and 106270324 visits. Compare every
byte with Python bz2 before timing each cell on both builds. No change
to input acceptance or production. Invalid host, pin, engagement, order,
digest, sample, parity or untraced package median range >5 C voids
the comparison. Record elapsed, tick CPU, VmHWM, tape capacity.

One atomic custom recipe (cooperative A/B lacks the four-way contrast
and trace ledger), expect 5 minutes, hard timeout 10 minutes, no repeat.
12 untraced rounds then 4 separate level-2 trace rounds, each four-round
group a freshly shuffled mapping of C32,T32,C8,T8 to Williams orders
0132,1203,2310,3021, Python Random(121243). Do not pool builds.
Local preparation two hours, no VM timing inference.

Let g(w) = Cw−Tw ms within round. Report median and order statistics
3 and 10 for g, CPU differences and g(8)−g(32). Support exposure if
median interaction ≥5 ms, third >0 and third g(8)>0. If tenth
interaction <5, a 5 ms effect is unsupported here. Else unresolved.
Require median 32-slot CPU saving ≥60 core-ms and g(32) median <5 ms
to discuss transfer to the original discrepancy. Otherwise describe
only the new regime. Also report absolute times vs 83.8801 ms.
A larger effect in a slower system is not an improvement.

Test the mechanism with scanner SlotWait to SlotGot before each issue.
Split at the take returning the needed credit. Sum only time strictly
before that take as forced wait. Credit mediation is consistent if the
interaction passes, the median paired reduction in forced wait at eight
credits exceeds half the median traced g(8)>0 and median C8 forced wait
exceeds C32 by ≥10 ms. No attribution if the traced/untraced median
wall ratio differs from one by >10% in any cell or endpoints fail.
Report decode spans, reader turnaround, scanner active spans, scheduler
wait and fixed-price bounds separately. Differences in worker service,
buffer reuse, locking and traffic remain possible. No DRAM inference
from RSS. The old verdict remains binding irrespective of this test.

## Reproduce

From the repository root with the pinned corpus installed, set
`p=research/composition-probes/release-envelope`. Run
`(cd "$p" && python3 -B -m unittest)`, then
`python3 -B "$p/physical.py" smoke target/credit-smoke` in a fresh
output directory. Smoke uses the same worker counts, checks both
binaries and the four ledgers once and has no verdict. After building,
`python3 -B research/composition-probes/sentinel-tour-paid/guards.py corpora/wikidata.bz2`
checks the unmodified stock and overlay libraries. The separately
authorised workstation run uses `just bench-release-envelope` through
the queue. Compare `python3 -B "$p/physical.py" score EXTRACTED` with
outcome.txt and verify the head against the receipt. A missing or
invalid trace cannot establish mediation. The worker wait fields
are summed schedstat runnable waits, not time blocked on a receive.
