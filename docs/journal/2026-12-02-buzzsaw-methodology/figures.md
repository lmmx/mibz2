# Figures: source and reconstruction instructions

All diagrams here are original analytical diagrams for this study. They are not reproductions of the article's performance plots. Historical performance numbers in the study come from the cited records, without new measurement. The earlier second-reading journal retains its own eight figure descriptions.

## Figure 1. Connections between techniques

This is the diagram embedded in the substantive response. Use a top-to-bottom flowchart with six rectangular nodes, short labels, and directed arrows. The principal vertical path is reusable representation → arithmetic and ownership invariants → layout and publication → real composed execution. Two feedback nodes sit beside that path: controls and physical counters, and proof obligations and counterexamples. Do not encode throughput, chronology, elapsed time, team hierarchy or causal effect size with node position, size or arrow width.

Exact source:

```mermaid
flowchart TD
    A["Reusable representation"] --> B["Arithmetic and ownership invariants"]
    B --> C["Layout and publication"]
    C --> D["Real composed execution"]
    E["Controls and physical counters"] --> C
    D --> E
    F["Proof obligations and counterexamples"] --> B
    D --> F
    F --> A
```

The edge list is complete:

| From | To | Interpretation |
|---|---|---|
| Reusable representation | Arithmetic and ownership invariants | Identify the law under which content can be reused and the conditions its consumers need |
| Arithmetic and ownership invariants | Layout and publication | Encode compatible content periods, writer assignment and safe reuse in physical structure |
| Layout and publication | Real composed execution | Execute the representation with its actual lifetime, ordering and consumer costs |
| Controls and physical counters | Layout and publication | Use a discriminating intervention to revise geometry, physical work or pacing |
| Real composed execution | Controls and physical counters | A composition failure changes the diagnostic question and the appropriate control |
| Proof obligations and counterexamples | Arithmetic and ownership invariants | Refine or reject the law needed to justify reuse and progress |
| Real composed execution | Proof obligations and counterexamples | Expose the actual interface, error, lifetime and counter boundaries requiring justification |
| Proof obligations and counterexamples | Reusable representation | Change the formulation when its domain or assumed invariant is wrong |

These are interpretive connections between source-backed episodes, not a controlled causal estimate. The detailed search and epistemic appendices provide the sources and limits of each episode.

## Figure 2. Re-enterable research activities

This supplementary diagram explains the proposed mibz2 practice. It is not an account of a compulsory Buzzsaw pipeline, a new task scheduler or a fixed role allocation. Draw four nodes in a top-to-bottom layout, with feedback arrows showing that evidence can return an investigation to an earlier question. The nodes are activities an autonomous investigation can revisit. Retain the existing finite budget, ownership, evidence and production gates outside the drawing.

```mermaid
flowchart TD
    A["Discover a cheaper operation"] --> B["Search an implementation family"]
    A --> C["Test the real composition"]
    B --> C
    C --> D["Stabilise and finish"]
    C -->|"Assumption fails"| A
    C -->|"Mechanism remains promising"| B
    D -->|"Boundary counterexample"| A
```

The two forward routes permit a direct composition of existing capabilities or a new implementation search. The three feedback routes distinguish a failed assumption, a surviving mechanism with an inadequate implementation, and a boundary error found during final verification. An arrow does not waive a frozen verdict, grant additional authority, reset an effort budget or require another owner conversation.

## Table 1. Mibz2 activity census

Recreate the table in response section 7 with these exact category counts: new algorithm/mathematics/prototype 11; measurement/validation/scientific synthesis 12; software integration/queue/release 7; regulation/recovery/incidents 19; admission/consolidation/dependency review 28; editorial writing/publication/coverage 14. Total 91. If a bar chart is desired, use a zero-based horizontal count axis, one bar per category, and label the unit **delta records on 1 December 2026 at pinned pre-transition snapshot**, never hours, agents or spend. Avoid a pie chart labelled research productivity.

The 19+28 subtotal is 47. It describes the visible procedural surface; it is not a waste fraction. Row-level assignments, boundary notes and source URLs are in `allocation/dec1_coded.csv`. The six-day dataset and exact extraction pin are in the allocation README and scripts.

## Tables in the response

The superoptimisation comparison and evidence-regime table are categorical analytical mappings. Their full labels and cells are preserved in `response.md`; neither table encodes a numerical ordering, quota, timing estimate or compulsory sequence. The benchmark occupancy table in the search appendix is reproducible from its included Python calculation and pinned JSONL source, with contaminated comparisons distinguished from successful harness execution.
