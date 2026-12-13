claim: decoder-composition--width-deadline-execution
by: claude-code
outcome: done
evidence: [probe](../../research/composition-probes/width-deadline-execution/README.md), frozen at ef22a03277, line_dates d5234fd9f044f532ac46c6a9de5d716f69a80e59, inverse-floor 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2

First execution of width-deadline dates on real lanes. Same 1,962,331 copies and seeds, four OpenMP lanes, one meeting per block date, 431 Wikidata blocks. Paired median execution against earliest dates D: width remainder A .92449 (12/12), v remainder R .94699 (7/12). Both UNRESOLVED under the frozen .90 rule, against an 18–19% four-lane model reduction. Neither keeps its 1.5–2.2 ms saving once charged. The line-ownership grouping these dates need costs 143–167 ms on one thread, five to six times the whole 26–29 ms execution. Online O dates with their own lane choice ran as fast as any width rule and paid about 1 ms for lanes. Local VM, supplied walk. No i9, adoption or production claim.

Utility: 1 | Moves scheduling leverage from date rules to choosing a lane during discovery; the modeled width-deadline advantage is not physical once grouping is charged.
