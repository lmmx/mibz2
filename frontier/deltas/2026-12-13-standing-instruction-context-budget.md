claim: standing-instruction-context-budget
by: claude-code
outcome: partial
evidence: frontier/SWARM.md, frontier/swarm-procedures/{applicability.toml,baseline-7171cff.toml,*.md}, frontier/tools/swarm.py (`context`, `instruction_context`), frontier/tools/pressure_relief.py (`instruction_context_section`), tests/test_swarm.py (InstructionContextTests)
verdict: refactor and derived pressure implemented on base 7171cff1; awaiting the card's exact-head independent review of semantic equivalence and pressure behaviour before integration

**Result:** SWARM.md is now the common contract plus a routing table ("Read by operation"); command-specific procedures moved **verbatim** to `frontier/swarm-procedures/` (scoped swarms, independent peers, halt and takeover, custody, flux and pulse, consolidation, bootstrap recovery, history). Every moved section keeps a stub heading in its original place, naming its trigger and linking on, so all inbound anchors (README, HARNESS-PROFILES, blog posts) and in-text "above/below" references still resolve. Only relative links were rewritten. `swarm.py context` measures each scenario's deduplicated transitive mandatory read set from `applicability.toml`; `brief` shows a "Standing-instruction context pressure" section only on pressure or unknown.

Mandatory read closure in UTF-8 bytes / whitespace words (document size, not model tokens or observed reads). Before: `swarm.py context --rev 7171cff14cdaf966d34913c36eef057d60dea691 --declaration frontier/swarm-procedures/baseline-7171cff.toml`; after: `swarm.py context` on this head. CLAUDE.md and the README loop (about 2,100 words together) are shared by every row.

| scenario | before words | after words | change | budget |
|---|---:|---:|---:|---:|
| take one | 3,402 | 2,788 | −18% | 2,950 |
| take one, consolidating | 3,970 | 3,425 | −14% | 3,600 |
| recover | 4,395 | 3,842 | −13% | 4,050 |
| swarm / re-swarm launcher | 13,908 | 5,611 | **−60%** | 5,900 |
| scoped (pref, coverage, regulatory, release) | 13,908 | 7,550 | −46% | 7,950 |
| flux or pulse custodian | 13,908 | 8,872 | −36% | 9,300 |
| launcher on independent peers | 13,908 | 7,695 | −45% | 8,100 |
| orderly halt / hard takeover | 13,908 | 6,228 | −55% | 6,550 |

**Residual against the card's 1,000–1,500-word design target:** SWARM.md is 2,613 words (from 12,478). What remains is binding for every launcher or worker: the Words table (812 words; every command's definition, with the regulatory and exchange/aide rows moved), Launch, Clean departure (every worker), Going quiet, History only when needed, No private missions, the routing table and nine stubs. Custody (1,569 words with departure feedback and run records) is mandatory for every launcher, so moving it saved nothing for launchers but removed it from every worker's path. Reaching 1,500 would mean rewording binding definitions, which this verbatim refactor deliberately did not do.

**Clause migration:** a mechanical check (every non-heading line of SWARM.md at 7171cff1 present in new SWARM.md or a procedure, after normalising rewritten relative links) found 152/152 units; the two normalisation misses are the regulatory-swarm row (moved as a paragraph, body byte-identical) and one `flags/README.md` link (rewritten to `../flags/README.md`), both verified identical. A link and anchor check over SWARM.md, every procedure, README, HARNESS-PROFILES, OPERATIONS, CLAUDE.md and the two blog posts linking SWARM.md anchors reports zero broken targets. `REGULATION_PREMISES` inference now also treats a premise under `frontier/swarm-procedures/` as legacy regulatory evidence, so moving text does not silently narrow `regulate`'s inferred demand.

**Pressure:** declared nodes carry `when` (any-of conditions; empty = common) and `imports`; scenarios carry conditions, roots and a reviewed `budget_words`. Derived, read-only pressures: irrelevant mandatory text (a node whose `when` misses the scenario, directly or by transitive import), a duplicated paragraph of 25+ words in two mandatory places, and words over budget. Optional and reference material is not demand. Missing source or section, unknown node, cycle or malformed declaration makes the scenario `unknown`: visible, never "in budget", never a waiver. Hermetic fixtures (11 tests, 5 subtests) cover flux made mandatory for ordinary swarm, an unnecessary transitive import, duplicate versus short repeat, normal-path growth versus optional growth, repair clearing, stable output on unchanged evidence, and each fail-closed case. No launch, spending or reservation mutation anywhere.

**Next:** an independent reviewer takes `take-review standing-instruction-context-budget --pr 3228 --head <exact head>` and checks (1) semantic equivalence: verbatim migration, stub routing, and that each trigger sentence names every condition under which the moved text bound before; (2) the pressure rules and budgets. Then integrate under the ordinary merge gates.

**Incidents:** none
**Utility:** 3 | The ordinary launcher's mandatory instruction read drops 60% with no rule reworded, and future growth on normal paths becomes a visible derived pressure rather than a periodic manual prune.
