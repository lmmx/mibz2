# Stateful RLE1 output selection over shared encoded-word DAGs

Claim: permutation-product-discovery--rle1-dag-output-select

Frozen before implementation or data, 2 December 2026. Source master:
c4c0a30821d3bdc7de837daa8252fb1bdaa737f8. Reuse the five-case boundary
transfer in research/composition-probes/rle1-boundary-summary/probe.py;
weighted-orbit-slicing identifies stateful RLE1 output as an unresolved connection.

Question: can cached five-case transfers turn a shared DAG of encoded bytes into
an exact decoded-byte select/range index without expanding the preceding encoded
or decoded words? This is a DAG query, not a permutation constructor or BWT validator.
Input is an acyclic concatenation DAG with byte leaves and empty identity. Output
is scalar RLE1's successful output, or precisely its partial output plus
RunUnfinished on a malformed final group. Selection returns byte, encoded emission
event position and offset within that event, with an explicit terminal-flush event.
The event position is not claimed to be the original row that supplied the byte.

Implement with safe standard-library Python and the existing transfer reference.
Freeze decision: retain if all selects/ranges, lengths, terminal errors and event
coordinates match independent scalar/event oracles, including empty input, reused
subtrees, count byte 0/255 and unfinished final runs. Test a counterexample to
context-free per-word decoded lengths. Preserve failures before repairs.

Finite budget: 90 minutes, at most 600 CPU seconds and 512 MiB for checks. Exhaust
ternary strings through length 7 with multiple DAG associations, exhaustive ranges
on smaller cases, 500 seeded random/run-heavy cases, malformed API fixtures and
analytical shared-DAG inputs with encoded length at least 2^40. No timing comparison,
workstation work, production change, current price or adoption claim. Record node
counts, heights and query descents; charge DAG discovery/build, every cached state
and length, integers, lookup/stack and output copies. A large algebraic fixture does
not establish real-corpus compression or a paid speedup.

Next eligible connection, only if exactness survives: existing constructor and
composition investigations may attach these transfers to an already justified
word DAG and price its construction/query/memory costs; no new mandatory task.
