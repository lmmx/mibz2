# R1 visit-lower-bound: rigorous lower bounds on visits/probes for classes of decoders

State: IN PROGRESS (checkpoint 1: derivations drafted, block-1 counts in, 12-block run started).

## Question

Where must the campaign NOT look? Rigorous, scoped lower bounds:
(a) tour decoders over a retained set R emitting return words: relation between |R|, dictionary size
    (distinct return words), construction work (induced first-return map pieces);
(b) retained sets defined by bounded local tests on L-runs (Pass-1 computable): lower bound on |R| on
    Wikidata from the captures;
(c) copy-based decoders: rank acquisitions >= phrases resumed;
(d) the absolute floor of any decoder (write n bytes + CRC them) in x1 ms from the price sheet.
Each bound translated into the maximum possible saving against the hole budgets (BRIEF.md section 3).

## Early findings (block 1, to be replaced by the 12-block table)

- Open's bands = pieces of the first-return map in "row -> LF" coordinates (domain R in row order,
  codomain = rank of LF(pi_R(x)), the last row before the return), labelled by the return word and not
  crossing a gap of R: block 1 P_rl_adj = 3199 vs census bands 3204. In plain row -> row coordinates the
  same map has 47,544 pieces (~r): the coordinate choice is what makes Open's bands small.
- LZ77 (copy-or-fresh-char, linear text, from sa/lcp oracles; exactness checked: 0 bad copies,
  0 non-maximal in a 200-phrase brute-force sample): block 1 z = 20,083 (44.8 B/phrase).
- Phrase-start rows: 84.5% lie in thin runs, but the runs that contain them cover 61.8% of all rows:
  any run-granular retained set containing every phrase-start rank has |R| >= 555,840 = 6.2 m.

## Mechanism / Exactness / Counts / Charged budget / Verdict / Replay

(pending: see checkpoint 2)
