# A historical disposal allowance is too large for some calls

[Rule](CONTROL-RULE.md) at `7644a9035` · [All results](disposal.txt)
· [Reader](disposal.py) · [Counter check](OBSERVER.md)

The cost map's **44.129 ms** is a median-based allowance on
instrumented 0.5.33. Applying it unchanged to every uninstrumented
direct process of the same layout would leave **negative unused
capacity on three of seven**. Even allowing the specified variation,
two are negative. The cost map does not require per-call equality.
This test limits what we can infer from that calibration about
unmeasured API calls.

## Compare clocks before transferring a price

The [cost map](../../cost-map/calibrate_release.py) takes the
difference in median caller other time between later repetitions
and the first, pooling three counter passes. The output lives
past the timer only on the first call. Replacing elapsed by enabled
in the same calculation gives a second estimate. Neither isolates
a destructor, and each estimates a change in several costs at once.

| Layout | Driver | Caller elapsed difference, ms | Enabled difference, ms |
|---|---|---:|---:|
| Default | serial | 29.112 | 29.144 |
| Default | direct | 44.129 | 42.967 |
| JCC32 | serial | 27.319 | 27.171 |
| JCC32 | direct | 41.029 | 41.267 |

Both original default allowances reproduce. The one-ms agreement
forecast **missed** in default direct by 0.161 ms beyond that limit.
Using enabled time for elapsed disposal would also discard time off
CPU. There is no reason to assume it gives the actual elapsed price.

## Test on separate fresh processes

Let W be the whole driver's decode wall, which includes disposal,
and P the process's perf run time less the mean of seven separate
file controls. Subtract D ms of caller activity in the wrapper and
disposal, with U of that time off CPU. Let E be any excess in P
over CPU inside the API plus D − U. It may include exit, differences
in file costs or worker cleanup after return. In worker-ms, at n
places,

    capacity left inside API = nW − P − (n − 1)D + E − U

At one place D cancels. The serial W − P medians were −1.050
and −0.860 ms. All fourteen are negative. A small residual was
forecast. A result below zero shows the limits of treating the
difference of process readings as exact. The serial result puts
no hard bound on E for direct calls.

For direct use n = 10. Every row below uses its own W and P.
At E − U = 0, the largest D leaving nonnegative capacity is
(10W − P)/9. Then impose the layout's elapsed allowance from
the table above. A five-ms shift in that allowance changes the
implied unused capacity by 45 worker-ms, or 4.5 ms per place.

| Layout | Largest D allowed, min / median / max, ms | Implied unused, min / median / max, worker-ms | Negative |
|---|---:|---:|---:|
| Default | 42.725 / 46.280 / 61.234 | −12.63 / 19.36 / 153.95 | 3/7 |
| JCC32 | 41.070 / 48.062 / 55.789 | 0.37 / 63.29 / 132.84 | 0/7 |

The **aligned negative forecast missed**. In the sensitivity test
take all seven individual read controls, 0.5 µs of wall rounding,
50 ppm independent run-time variations, and ±5 worker-ms for E − U.
The minimum over calls ranges from −18.13 to −6.78 in default
and −5.11 to +6.12 in JCC32. None of these scenarios identifies
how much disposal actually took on a given call. No row is
dropped, clipped, or used to recalibrate a candidate.

The third JCC32 process used 1,728.36 worker-ms by the proxy,
against a maximum 1,523.89 among its six neighbors. An unusually
high process charge also affects the outside cycle comparison.
A slow sample is part of the evidence.

    python3 -B "$P/disposal.py" | diff -u "$P/disposal.txt" -
