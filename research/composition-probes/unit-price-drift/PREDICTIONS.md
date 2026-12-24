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

# Read after the first measurement, and the admission rule frozen before held-out data

P1 to P3 held (19 of 19 at m/n 0.2707 to 0.302; Open/Segmented 0.46 to 0.48 inside one process; c00
about -6.8% from the refused blocks). An apparent 6% gain on blocks the change does not touch was
noise: identical arms differ by up to 8% in total on this VM. P4's first vector form compiled to
scalar code and saved nothing; the second, safe and baseline SSE2, costs 0.23 ns a record against
2.07. A cap of 0.35 n alone was too wide: it admits Rust-source blocks Open decodes at 1.15 to 1.76.

**Rule R (frozen now).** In the band 0.10 <= r/n < 0.21 admit when strips <= 16,384 and either
m <= min(256,000, 0.27 n) (today's rule) or m <= 0.31 n and m <= 2 x records. Everything else is
unchanged. It is fitted on the 2026-12-14 prefix, x1, `text`, docs, Rust source and research data.

**Held out:** windows of the same dump past the 256 MiB prefix, and text kinds not used above.
- **H1** every held-out full Wikidata block R newly admits runs at <= 0.70 of Segmented.
- **H2** no held-out block of another kind that R newly admits runs above 1.10, and their summed time is <= 1.02.
- **H3** where R admits nothing new, corpus time is within the A/A spread.
- **Kill for R:** H1's sum above 0.80, or H2 failing. The pre-scan change stands or falls separately.

# Held-out readback, and one registered confirmation

- **H1 UNTESTED.** Neither the six mid-dump windows nor the 128 MiB after the prefix hold a single
  refused full Wikidata JSON block (0 of about 2,100). Refusals cluster in the first chunk of the dump.
- **H2 MISSED as written.** Wikidata's RDF exports (Turtle, entity and lexeme) hold 38 blocks R newly
  admits. Their summed time is about 0.65 of Segmented, but one lexeme block (m/n 0.310) reads 1.101
  against the 1.10 limit, from three repetitions. By the rule above R is killed as registered.
  The git log's one newly admitted block reads 0.65; R refuses its two slower ones (1.06, 1.38).
- **H3** cannot be read from these runs: identical arms move by up to 8%, and two cells of the four-way run by more.

**The clause was not measurable:** it compared one block's three-repetition minimum with a limit closer
than this VM's own spread. **Confirmation C (registered before it runs):** the shipped code against the
branch, whole calls, output kept, order alternating, on the three RDF windows, chunk c00, x1 and the
guards `text`, Rust source and git log; 12 pairs at one worker and 12 at four.
- **Pass:** RDF pooled and c00 geometric-mean ratios have 95% upper bounds below 1; x1, `text`, Rust
  source and git log have none wholly above 1 and no mean above 1.01.
- **Otherwise** R is dropped and only the counting pass goes forward, if it passes the same guards alone.

# 23 December, after CI: R dropped, the counting pass alone

**R is dropped.** Confirmation C did not pass, and its rule was to drop R. The PR kept R anyway, which was
wrong. CI then read `runs` at 4 threads 1.405 [1.358, 1.452] with 14% more memory. `runs` had been generated
as a guard and never timed.

**The counting pass alone (registered before it runs).** Routes are master's. Callgrind instructions, one
worker, against base on x1, c00, `text`, `runs` and Rust source: none above 1.001, and c00 at least 1% lower.
Whole calls, 12 rounds with a repeat of base, on the same corpora at 1 and 4 workers: no corpus wholly above 1
unless the repeat of base is too. Fail either and the PR is closed.
