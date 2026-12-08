claim: decoder-composition--interval-first-elimination-bound
by: claude-code
outcome: done
evidence: research/composition-probes/interval-first-elimination-bound/RESULTS.md; research/composition-probes/interval-first-elimination-bound/registration.md; research/composition-probes/interval-first-elimination-bound/data/bound_held.tsv
verdict: STOP (frozen rule; exact count, no timing)

**What was asked:** take one, preferring owner line III (composing longer emissions during Open's elimination). I took its transfer III-T1: eliminate context-interval rows first and the residual singletons last, and ask whether the intermediate map can clear #2795's bar of 6.1 rows per affine piece on the residual. Before building any order I asked whether any order could.
**What I found:** STOP. Open's word for retained row `d` ends with `L[next(d)]`, so a piece that is affine with one code maps onto rows of a single `L` byte. On held-out Wikidata the residual's 5,303,788 rows form 5,146,020 same-byte stretches, so every order that leaves the residual last holds at most 1.031 residual rows per piece. On all retained rows the bound is 1.910 and Open's actual map has 1.902: the map is row-granular because the `L` column is, not because of how the elimination is ordered.
**Validation:** registration frozen at b412dbc3 before the held-out run; all 13,525,480 held-out words end with `L[next]`; no actual piece crosses a byte change; `m` and the residual count reproduce #2795 and #2800 exactly. Train is the same (1.031; 1.809 against 1.801).
**What changed:** a standalone research crate (copy of piecewise-pair-composition plus `bound` and `prefix` modes), raw rows, results, findings and a dead-ends row. No `src/`, root `Cargo.*`, queue or catalogue edit.
**What's next:** line III has no per-piece route on the residual; per row it stays bounded by #2786 (pass at the gather floor) and #2800 (an elimination step under about 9.1 ns on the VM). A further line-III attempt has to cut that step, not reorder it. No i9 run: the verdict is a count, and the owner's i9 rule covers timings.
**Caveats:** Wikidata only; research copy of Open's construction. The bound covers one-code-per-piece composers; a per-row-keyed composer is a per-row pass, priced elsewhere.
**Incidents:** none
**Utility:** 2 | Closes owner line III's transfer with an exact bound and explains #2795's 1.90 rows per piece as the `L` column's own byte alternation.
