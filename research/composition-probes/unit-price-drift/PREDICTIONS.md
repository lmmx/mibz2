# Predictions, written before the forced-route measurement

Known when written (exploratory, VM, one worker, kept output, min of 6): per-unit stage prices of
0.5.35's direct route on distinct Wikidata (chunk c00, 342 Open blocks of n > 800k) are 0.75 to 1.02
of the x1 benchmark's. The exceptions are `within_cap` (2.7% of all c00 time, 0.3% of x1) and 19 full
blocks it refuses, which take 12.3% of c00's time at 5.60 ns/B in Segmented against 2.22 in Open.

- **P1** The 19 refused blocks have m/n in (0.27, 0.33]: they miss the cap narrowly.
- **P2** With only the cap raised, Open decodes each of them at 2.3 to 3.0 ns/B, 0.40 to 0.55 of Segmented.
- **P3** One-worker time on c00 falls 6 to 8% from the cap alone. x1 is unchanged (no x1 block is refused).
- **P4** Counting retained rows and strips with a vector sum in place of the scalar pre-scan
  removes at least 75% of its time: a further 2 to 2.5% on c00 and at most 0.3% on x1.
- **P5** (guard) text blocks in the band have m/n >= 0.40 and stay refused at any cap below 0.38.
- **Kill:** if Open is slower than 0.85 of Segmented on the refused blocks, or c00 gains under 3% in
  total, the admission rule stands and only the bound is recorded.
