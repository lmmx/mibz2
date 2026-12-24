# R1 visit-lower-bound: rigorous lower bounds on visits/probes for classes of decoders

State: SKELETON (in progress). Owner of this file: R1 visit-lower-bound participant.

## Question

Where must the campaign NOT look? Rigorous, scoped lower bounds:
(a) tour decoders over a retained set R emitting return words: relation between |R|, dictionary size
    (distinct return words), construction work (induced first-return map on k pieces);
(b) retained sets defined by bounded local tests on L-runs (Pass-1 computable): lower bound on |R| on
    Wikidata from the captures;
(c) copy-based decoders: rank acquisitions >= phrases resumed;
(d) the absolute floor of any decoder (write n bytes + CRC them) in x1 ms from the price sheet.
Each bound translated into the maximum possible saving against the hole budgets (BRIEF.md section 3).

## Plan

1. Read prices (holes.py floors, cost map, stages) and Lean FirstReturn/Cost laws.
2. Prove (a)/(c) as combinatorial lemmas; formalise a small one in core Lean.
3. Measure (b) on 6-12 captured blocks (fit split), vectorised numpy.
4. Translate each into a max saving vs the Runs->Output, Links->Output, Tour->Output holes.

## Mechanism (exact)

(pending)

## Exactness

(pending)

## Counts

(pending)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
