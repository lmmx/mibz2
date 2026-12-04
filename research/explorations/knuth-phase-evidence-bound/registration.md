# Registration: phase evidence bound for speculative bzip2 Huffman lanes

Frozen 2026-12-04 before any phase-evidence measurement. Investigation
`explore--knuth-phase-evidence-bound`; draws on
`frontier/deltas/2026-11-27-explore-huffman-self-sync.md@1f1083a072`. Offline exact counting on
`corpora/wikidata.bz2` (SHA-256 `82f65ace…`, 431 blocks). No timing, no production change.

## Question

The 2026-11-27 STOP for within-block speculative Huffman scanning has two halves:
(a) *statistical*: a lane started mid-block cannot recover the selector phase (symbol index
mod 50 and group), measured by a merge-only estimator (801 index hypotheses leave about 131
distinct states after 16 kbit); (b) *dominance*: the magic-candidate scan already parallelises
across blocks with no redundant decoding. This registration addresses (a) only.

Claim to test (a theorem plus its quantitative consequence):

1. Every bzip2 table is a complete prefix code (Kraft sum exactly 1) — checked on all tables.
2. Hence, under any table's implied model Q(s) = 2^-len(s), every parse of N bits has
   likelihood 2^-N: table/phase hypotheses are indistinguishable by their own implied models.
3. The only memoryless evidence available to a scoring speculator is the gap between the true
   per-table symbol law P and Q. Per symbol, a correct hypothesis scores E_P[log2 P + len] =
   D(P||Q) and a wrong one scores about -D(Q'||P'): evidence rate J = D(P||Q) + D(Q'||P').
   Hard contradictions add a premature EOB (rate about 2^-len(EOB)).

## Measurements (all 431 blocks unless stated)

- M1: Kraft sum of every table (exact rational).
- M2: per-table redundancy D(P||Q) in bits/symbol (P = exact per-block per-table frequencies
  from the true decode), symbol-weighted over the corpus.
- M3: phase-scoring experiment on a deterministic sample (every 4th block; 32 start
  boundaries a block at true symbol boundaries drawn with seed 20261204; index offsets
  d in {-25..25} \ {0} plus the true d = 0): decode up to 5,000 symbols with the selector
  schedule shifted by d, score each symbol under an *oracle* order-0 model (the block's exact
  per-table P, smoothed by +0.5 counts), and record the cumulative log-likelihood margin of
  d = 0 over the best wrong d, plus premature-EOB contradictions.
- M4: the same with an oracle order-1 model (per-table bigram over previous symbol) as a
  sensitivity row.

## Decision rule (frozen)

- **REFUTES the statistical half** if, under the order-0 oracle, the true d = 0 has the
  strictly highest cumulative score among all 51 hypotheses within 2,000 symbols for >= 95% of
  sampled starts. Then (a) is not a sound reason; only (b) stands.
- **CONFIRMS (a) with a bound** if fewer than 50% of starts are identified within 5,000 symbols.
- Otherwise **PARTIAL**: report the distribution.

Caveats fixed in advance: the oracle model uses information a real lane lacks (exact block
frequencies), so REFUTES shows information is present, not that a practical estimator exists;
CONFIRMS under the oracle is a bound on every order-0 estimator. Bit-position uncertainty is
removed (starts at true boundaries); only index/phase is hypothesised, matching the
2026-11-27 experiment D.

## Second part (no frozen performance rule; exact counts)

- Map decoder mathematical cores to knuth-fascicles inventory records (pinned commit), marking
  each operative (contains the formula/algorithm) or locator-only.
- Exact falsifier for the operative candidate "CRC-32 over RLE1 runs by x^(8m) mod p jumps":
  count RLE1 run-extension bytes in wikidata's decoded output. Null if < 1% of output.
