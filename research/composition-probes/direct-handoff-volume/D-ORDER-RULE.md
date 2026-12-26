# How much admission work returns on the next fallback?

26 December, after [the D forecast](D-RULE.md). The original default
×4 filesystem witness observed `214, 49, 41, 139` file reads for
requests `10, 20, 1, 8` and `90, 8, 42, 180` with D. The last two
calls alone are more expensive. No proposed timing or decision
change. Searches through `a60552acc` also included `warm affinity`,
`MachineCache::target`, `trimmed_read`, `priming` and
`sysfs discovery` in the stop register.

## Predicted obligations

Reuse the existing real public, synthetic-Fs binaries, one child
per sequence. Use the short two-block `onebyte` stream whose cold
10 control is already known. As in the full witness, require every
output byte in every call, a complete successful process and exactly
the requested rows in order, both builds and both roles. At each
direct success require all plan and finish records to match the
block certificates. Keep every miss. A changed decision or byte
blocks D. No times here.

For this all-online fixture only, P = 41 reads for physical count,
L = 1 read for global L3 once, T = 83 on a cold allowed set or 1
on a hit, M = 82 for machine topology once, Q = 7 quota files and
four directory checks. A full discovery pays P,L,T,M,Q. D pays
T,Q for direct admission. Request 1 skips direct and pays P,L.
Request 8 has both the direct check and fallback, with P,L for
its plan and full discovery for its trim cell. Requests 10 and 20
take direct on success. This predicts all counts without a timer.

| Fresh sequence | Control reads by call | D reads by call | Total saved |
|---|---|---|---:|
| 10,8,8,20 | 214,139,139,49 | 90,181,98,8 | 164 |
| 8,10,1,20 | 304,49,41,49 | 263,8,41,8 | 123 |
| 1,8,10,20 | 42,303,49,49 | 42,262,8,8 | 123 |
| 20,1,10,1 | 214,41,49,41 | 90,42,8,41 | 164 |

For the last sequence the sums
are 345 and 181, difference 164. This includes a machine topology
read of 82 not yet requested in D. Expect differences of 41 per
attempted direct admission, plus only the cost of L and M still
deferred. Assert this after **each prefix**, not only on the totals.
The probe driver expects warm target state at every non-initial
10 or 20. All sequences above satisfy this. A full or partial
quota walk or a change in affinity can have a different cost.
