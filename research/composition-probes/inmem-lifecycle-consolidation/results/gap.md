# `bench-inmem-lent-gap-i9`: the 13.58 ms comes back, and three quarters of it is hashing

One attempt at 6db96b4c, 27 December 2026, 10:35 to 10:54 UTC, i9-10900K, Wikidata x4, ten threads,
46 paired rounds of 23 arms. Attempt `20261227T103517Z-6db96b4c9d55`, final bundle SHA-256
`ba8b83dc16a19a87b7457186121250bfa13b8517bbfddd5da716c8b82d2f839c`. Every output was right.
`score.py gap` is unchanged; its full output is `gap-score.json`.

**Measured side by side, the gap is 13.62 ms [13.09, 14.15]**, against 13.578 ms between the two old
sessions. History's harness gave 108.18 ms by median (108.07 then) and #3789's gave 94.36 ms (94.49 then).
Nothing is left unreproduced. These are intervals for a mean of paired differences, at 95%.

| part | ms | forecast |
|---|--:|--:|
| consumer: ab's hash of every byte on the calling thread, not block ends | **+10.05** [9.64, 10.46] | +7.0 |
| #3789's own harness against the matched cell | +2.60 [1.67, 3.53] | +0.2 |
| decoder source: 0.5.38 against #3789 | +2.08 [0.82, 3.34] | +4.1 |
| History's idle start | +0.55 [0.08, 1.02] | +0.5 |
| API: public lent reader, not the internal pool | +0.53 [0.11, 0.96] | +0.2 |
| History's own harness against the matched cell | +0.10 [-0.30, 0.49] | +0.8 |
| CPUs: one a core, not all | -1.09 [-1.54, -0.64] | +0.3 |
| process: first decode, not second | -1.20 [-1.61, -0.79] | +0.4 |

## What it says

- **The old gap is mostly the measurement.** Hashing costs 9.5 to 10.7 ms in each of the eight pairs of
  cells that differ only in it. History's in-memory figure includes that work; #3789's does not. A
  History figure must not be compared with a decoder-only one.
- **The public reader costs little.** Over the internal pool it adds 0.94 ms [0.60, 1.27] decoder-only
  and 0.82 ms [0.59, 1.06] with the hash, both in a first decode on one CPU a core. In a second decode
  no difference is resolved. The internal function frees its scratch inside the span and the public
  reader after it, so the figures understate the reader if anything.
- **The 9.43 ms residual is not supported.** It was what remained after a source difference taken from
  other sessions. Here everything but the source comes to 11.54 ms [10.33, 12.76], and it has the parts
  above.

## What it does not say

- **2.60 ms is unexplained.** #3789's `clock.rs` ran the same source, API, consumer, state and CPUs as
  its matched cell and was faster. The two allocate the input differently and check the output
  differently. Neither was tested as the cause.
- The source part belongs to 0.5.38, not to master. Decoder-only, master (d870a2a5, before #4111) was
  1.24 ms [0.05, 2.42] *faster* than #3789's source. With the full hash the two are not resolved,
  -0.18 ms [-0.79, 0.44].
- None of this is a `decode_parallel` result, and nothing is adopted from it.

## Against the forecast

The total was right (13.5 ms) and the parts were not. Hashing was 3 ms larger than forecast, the source
half as large, the `clock.rs` term thirteen times larger, and the state and CPU terms had the wrong sign.

## Between the batches

Another registered attempt built binaries on the machine between the two batches, from 10:43 to 10:48.
It left no visible shift: the gap was 13.74 ms in the first batch and 13.51 ms in the second, the hash
10.08 and 10.02 ms, and the machine had settled at 41 and 36 degrees. No arm's mean moved by more than 1.6 ms.

## What it means for the lifecycle screen

`bench-inmem-lifecycle-i9` times ten *unrestricted* threads. There the fresh public reader, decoder-only,
varied by 4.25 ms (s.d.) here, against 0.97 ms on one CPU a core, because of a few slow runs. With the
screen's 96 pairs that is about ±1.2 ms, for a forecast gain of 0.4 ms. **As registered it cannot
resolve x4.** On one CPU a core the same number of pairs would give about ±0.3 ms. These half-widths
assume independent runs and are estimates. The registration is unchanged and is not queued.
