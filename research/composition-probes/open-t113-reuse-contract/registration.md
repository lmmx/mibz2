# T113 attribution prerequisite

Frozen before running this check, 10 December 2026.

Question: do exact reuse-class totals and class miss totals identify whether the
eligible skipped subset contains expensive visits? If not, supply sharp bounds,
constructive witnesses, and a reproducible acquisition/readback handoff. Also
check the address/core semantics the handoff needs. This is separate from the
held T115 four-lane Wikidata census (`open-t115-lockstep-line-reuse`).

Budget: one bounded source review and at most 100,000 small exhaustive cases;
no workstation run, no production changes, no decoder performance verdict.

Decision: report non-identification only with two explicit populations sharing
all observed class totals and differing on skipped misses. Verify the proposed
bounds against exhaustive binary assignments through population size 8. Verify
line boundaries, repeated touches versus distinct lines, physical-core isolation,
and non-touching skipped probes with small deterministic traces. Stop with the
usable checker and exact next acquisition requirements; no inference of wall
speedup from the model. Retain failures rather than modifying this decision rule.
