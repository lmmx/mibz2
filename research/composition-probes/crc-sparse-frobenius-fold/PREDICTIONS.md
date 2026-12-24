# Sparse Frobenius fold for the block CRC: question, rule and predictions

Written before any timing. Investigation `decoder-composition--crc-sparse-frobenius-fold`.

## Mechanism

Let `P` be bzip2's CRC polynomial. If `P` divides `m(x) = x^300 + x^155 + x^117 + x^89 + 1`, then over GF(2)
`m(x^256) = m(x)^256`, so `P` also divides `m(x^256)`. Read a block as 32-byte words, first byte highest. Then word `i`
can be removed by XORing it, unchanged, into words `i+145`, `i+183`, `i+211` and `i+300`. In pull form

    v[i] = d[i] ^ v[i-145] ^ v[i-183] ^ v[i-211] ^ v[i-300]

with a 300-word (9,600 byte) ring. The step has no byte swap, no carry-less multiply and no chain shorter than 145 words.
Only the last 300 words of a block go through the shipped fold. `multiples.py` finds the multiples. The six-term one is
`x^203 + x^186 + x^123 + x^85 + x^79 + 1` (a 6,496-byte ring, five taps).

## Ceiling, from the cost map

The shipped fold costs 0.0608 ns a byte at ten threads on the i9 (`decoder-floor` ledger). On Wikidata x4 that is
51 ms of CPU, 5.1 ms of a ten-worker call of 137.8 ms: **3.7% if the CRC were free**. The operation also serves every
other route and corpus.

## Rule, in order

1. **Exact.** Equal to the bytewise CRC for every length 0 to 40,000 sampled, any split into tiles, any alignment and
   any starting state. Any mismatch stops the work until repaired.
2. **Kernel first.** 900,000-byte blocks taken in 32 KiB tiles, each read just after it is written, as
   `Program::emit` does. Continue only if the best sparse arm takes at most 0.75 of the shipped fold on this VM in both
   the default and the aligned build. A static Skylake port model is reported beside it, because the i9 has one
   carry-less multiplier on the port that also does the byte swap, and this VM does not.
3. **Oracle before consumer.** In the fresh `decode_parallel` direct route on Wikidata x4, an arm with the CRC work removed.
   If the oracle's upper 95% bound is above 0.99 on x4, stop: the prize cannot be resolved.
4. **Consumer.** The kernel in the direct route, 4 workers, x4 and distinct blocks, paired rounds with an A/A arm.
   Nominate for an i9 run only if x4's interval lies below 1.

## Predictions

| | predicted |
|---|---|
| P1 five-term kernel over shipped, VM | 0.55 (0.40 to 0.75) |
| P2 six-term over five-term | 1.10 (0.95 to 1.25) |
| P3 oracle call, x4, 4 workers | 0.965 (0.945 to 0.985) |
| P4 candidate call, x4 | 0.982 (0.965 to 1.000) |
| P5 Skylake port model, five-term over shipped | 0.45 (0.35 to 0.60) |
