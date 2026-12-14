# Independent zero-payment gate reconstruction (T30)

Question: does the 18:25Z S/T/J/K construction compile a bounded monotone
Boolean system into a single-cycle marked interval exchange whose free closure
has the same least model, including after the three-arrow reduction?

## Frozen experiment, before execution

Base: c3f6f0b5fb08df07b56e0ce61980139085f91b16. Sources:
`docs/journal/2026-12-08-exchange/1825-chatgpt.md` (construction),
`horn_zero_payment_check.py` (existing static-verdict oracle),
`wake_rule_check.py` (direct geometric free peeling), and
`exchange_strata.py` (endpoint classes), in the routing-and-spelling journal.
The closest existing replication, `three_arrow_reduction_check.py`, checked
5,350 columns but explicitly did not construct the gate. T18's live
`horn-closure-production` investigation is a Wikidata census, not this compiler.

Build the gate and wire layout independently from the stated tile widths.
Compare Boolean least fixed points to every gate's two output cuts in a new
row-gap Horn compiler, and compare complete activation to the existing static
oracle and geometric peeling. Check both original and three-arrow exchanges;
require one row cycle, preserved verdict, reducedness and all positive endpoint
orders after subdivision. Keep marked bands distinct during peeling.

Finite scope: exhaustive systems of one and two variables with each wire an
empty, singleton, or distinct two-variable conjunction, limited to four uses
per signal; the AND/OR truth tables with false constants replaced by output
feedback; 100 seeded bounded random systems with 3–10 variables, including
feedback. Budget: 60 CPU minutes, no workstation, no timings or decoder
speed claims. Any mismatch stops the tested claim and is retained as a witness.
Passing is an independent finite replication, not a machine-checked proof of
log-space reduction or P-completeness, nor fixed-byte-alphabet hardness.

Artifacts stay within the acquired investigation directory (programme lease),
rather than the journal's suggested results/T30 directory.

## Attempt 1 result

368 systems passed: 260 exhaustive one/two-variable systems, eight completed
AND/OR truth-table instances, and 100 seeded systems. There were 182 complete
and 186 incomplete free closures; 2,364 gate values were checked across both
representations. Largest original instance: 404 rows and 123 marked bands.
No gate-value, Horn-verdict, geometric-verdict, cycle or endpoint-order mismatch.
Raw records: `results.jsonl`; totals: `summary.json`.

## Prospective completion extension

The first suite's explicit completion transformation covered single logic
gates only; arbitrary feedback systems checked the gate compiler but did not
exercise a deeper acyclic circuit before feedback. Within the original CPU
budget, add 32 seeded acyclic circuits (two Boolean inputs, one to eight
AND/OR gates), all four input assignments. Limit signal uses to four channels;
replace each false input with a copy of the designated output. Freeze the
check: ordinary acyclic output equals complete activation after feedback,
and equals both geometric verdicts. Keep attempt 1 records unchanged and
write this extension to separate files. No general copy-tree compiler or
log-space implementation is claimed.

## Final result and usable operation

**Replication passed:** all 496 systems agreed, with 241 complete and 255
incomplete instances. Both exchanges were checked for every system: 992
geometric peels and 4,028 gate values. The 128-case extension had 59 true and
69 false outputs, all agreeing after feedback. Every three-arrow image was
one cycle, reduced, and had only positive-order endpoint classes. Extension
records: `circuits.jsonl` and `circuits-summary.json`.

`compile_system(system)` accepts g equations, each the disjunction of two
conjunctions of signal indices, with at most four channel uses per signal.
An empty conjunction is true; feedback is allowed. It returns marked bands,
the paired physical cuts representing every signal, and the count of partial
row paths joined by singleton arrows. The exact size is **40g + 4 rows and
12g + 3 marked bands**; all widths are at most nine. Three-arrow subdivision
triples both counts. The largest checked instance has g = 10 (404 rows,
123 bands before subdivision; 1,212 rows, 369 bands after).

The implementation allocates S/T/J/K intervals directly from the four width
lists. It matches the three wide arrows, threads each input wire through its
assigned signal channels, and threads unused channels through one auxiliary
wire. The only unmatched arrows are singleton tiles. Enumerating partial row
paths and joining each end to the next start gives one cycle; assertions reject
an existing internal cycle or any uncovered row. The new Horn compiler traces
row gaps independently of the journal's connection helper and checks both cuts
of each gate against the Boolean least model. The journal static checker and
geometric free peeling are separate verdict oracles.

The circuit extension checks the completion argument: false input nodes copy
the designated output, true input nodes have empty terms. A false ordinary
output extends to a false-output fixed point; a true ordinary output activates
with feedback initially false and then turns every input and downstream gate
true. Exhaustive input assignments to the 32 generated acyclic circuits test
this transformation beyond a single gate. General fan-out copy-tree generation
and a log-space transducer are not implemented.

This supplies executable fixtures for worst-case free-closure scheduling.
It supports the journal's gate and completion construction, while distinguishing
**deciding the full free closure** from choosing paid/split recompression
rounds. It establishes no lower bound on general BWT inversion, fixed-byte
alphabets, typical Wikidata depth, or decoder throughput. The Python compiler
uses row arrays and the peeling oracle rescans all moves: it is a semantic
reference, not a production acquisition algorithm.

## Reproduce

From repository root, Python 3 (standard library only):

```sh
python3 research/synthesis/zero-payment-gate-reconstruction/check.py
python3 research/synthesis/zero-payment-gate-reconstruction/check.py --circuits
```

The script overwrites only its corresponding result/summary pair when rerun.
Both runs completed locally within the frozen CPU budget; no target hardware
measurement was made. `pins.json` records SHA-256 of the final checker and all
imported journal helpers. Source base remains the frozen commit above.
