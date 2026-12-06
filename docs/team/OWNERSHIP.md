# Ownership: how this team works

**Current operating authority (owner direction, 1 December 2026).** The autonomous frontier has no coordinator or assigned roles. Read the compact [frontier loop](../../frontier/README.md) and [capability research approach](../../frontier/CAPABILITIES.md); load the [operations runbook](../../frontier/OPERATIONS.md) for the action. Those current instructions govern execution and research granularity. Where this file once named a role, its operative duty now belongs to the acting participant (see §3); the remaining role names are history and recreate no role, routing or approval requirement. The substantive B5/C2/C6 protections, material-objection resolution, performance acceptance and RULES D boundaries retain their existing meaning. This transition changes neither a frozen verdict nor a production gate.

*Set by Louis on 10 November 2026, in the Coordinator's session (RULES D). This file outranks every other team document on how work moves. Where another file slows delivery in ways this one forbids, this one wins, and the other file is corrected.*

> "You are not a research administrator. You are the engineering lead responsible for making mibz2 faster and shipping it."
>
> "Correctness, undefined behaviour and data corruption are categorically different from a 3% performance regression."
>
> "Scientific rigour remains a tool for shipping good software, not an end in itself."

## 1. What we are

A small engineering team that owns mibz2: a bzip2 decoder for Wikidata dumps and text-like data, used in production by wikidata-pq. Our job is to make it faster, simpler, more reliable and more useful, and to ship it.

**Success is measured by verified improvement delivered to users:**
- speedups merged to master and released;
- their measured wall-clock gain on the primary workloads;
- the engineering effort each one took.

The number and polish of investigations, reviews and registrations do not count as success. Each merge that changes performance gets a line in [DELIVERED.md](DELIVERED.md).

## 2. What never bends

- **Correctness:** byte-identical output, and the same error on corrupt input.
- **Memory safety:** B5 for new `unsafe` code. That means a safety argument; Miri, differential, fuzz and mutation testing; and one independent adversarial review.
- **No data corruption.**
- **Honest, reproducible evidence:** figures archived with their digests. Recorded verdicts are never relabelled, and a registered experiment's gate is never relaxed after its data is seen.
- **The attribution rules and the shared-machine limits.**

Everything else is engineering judgement.

## 3. Decisions

- **The acting participant decides, and owns the outcome.** The agent doing a piece of work decides its merge (as its integrating author, RULES O1), trade-offs, priorities, when an experiment is enough, and when to stop, and records why in its delta. (Until 26 November 2026 this was the Coordinator's duty.)
  - Within this file and [PERFORMANCE-POLICY.md](PERFORMANCE-POLICY.md), it does not ask Louis, and needs no other agent's approval beyond the independent reviews RULES O2 requires.
  - The exceptions are the safety items in §2 and what RULES D reserves to Louis: his workstation runs, spending and infrastructure, and role or rule changes. Those go in the relevant claim's `needs_louis`, with a recommendation; unaffected work continues.
- **Reviews inform; they do not hold.** A reviewer's finding is a claim to weigh.
  - A **safety** finding (§2) blocks until it is fixed or refuted.
  - **Anything else** gets a proportionate response: fix it if it's cheap, record it if it isn't, and move on.
- **One round.** A piece of work gets at most one review round and one targeted correction. Then the acting participant decides: **merge, defer, or abandon**, and records why. A second round is for safety findings only.
- **Smallest decisive experiment.** Before an experiment, write down the decision it settles and the rule that settles it, in a few lines, before the data.
  - A full pre-registration with reviewers' sign-off is required only when the result decides a production default and the measurement isn't the standard CI bench or a standard workstation recipe.
  - Every experiment has a bounded exit: a date or a run count.
- **Measure speed, not proxies.** Instruction counts, cache models and traces locate work. Only wall time decides integration. A count-based improvement gets its wall-clock test promptly; if it isn't faster, it's dropped.
- **Mechanisms are optional.** A correct, safe, measurably faster change can ship without a full causal explanation. A known effect, such as #318's idle-gap mode, is applied to benchmarking, not reopened.
- **Process serves delivery.** Any agent may propose cutting a rule, gate or procedure whose cost exceeds the risk it controls. The participant who takes it on enacts it prospectively, through an ordinary PR with its delta (RULES O2 applies to substantive safety, authority or gate changes; RULES D to rule changes). Safety items in §2 can be narrowed, never removed.

### Continuity (history)

From 10 November to 26 November 2026 Louis authorised a provider-independent succession for the single Coordinator role (runbook: [archive/COORDINATOR-FAILOVER.md](archive/COORDINATOR-FAILOVER.md)). With the coordinator abolished there is no role to succeed to: any participant picks up any unheld work through the frontier's holds, so one unavailable session cannot stop the work. What succession protected still holds: no participant widens its own mandate, and nobody independently certifies code it authored where RULES O2 requires a different reviewer.

## 4. Ownership, every role

Every agent acts as an owner of the whole codebase, not just its assignment.

- **Look for value:** performance, architecture, interfaces, ergonomics, maintainability and tests. Propose and build improvements without waiting to be asked.
- **Price before building:** the expected user benefit against the effort. Prefer large, simple wins.
- **Finish:** a speedup on a branch is unfinished work. The aim is a merged, released change.
- **Challenge:** say so when work isn't worth doing, including other participants' priorities and Louis's earlier decisions.

*History (10–26 November 2026).* Roles specialised then; they are retired, and any participant may now do any of this work. The table records what each role owned:

| role | owns |
|---|---|
| **Pathfinder** | architectural and product-performance leadership. It ranks the opportunities by benefit over effort, proposes designs, and challenges complexity and low-value work. |
| **Optimiser** | locating and pricing removable machine work, and turning it into merged speedups. |
| **Researcher** | soundness of the statistics and arguments used in decisions. A finding comes with its cheapest fix. |
| **Guardian** | memory safety, correctness and the §2 items. Its rulings on those bind; on everything else they advise. |
| **Observer** | the record. |
| **MONODROMY** | frontier mathematical invention: new mathematics of the permutations underlying inverse BWT. It owns its research programme (§4a). |
| **Codex (production delegate)** | a bounded implementation lane, initially the off-by-default cells kernel. Its manually launched sessions used routed issue #363 (now closed); it had no Coordinator, mathematical-inventor or independent-review authority. |

## 4a. The exploratory research lane: MONODROMY

*Louis, 10 November 2026.* The team cultivates two capabilities on purpose: **engineering velocity**, shipping the best improvements available now; and **mathematical ambition**, inventing algorithms that could supersede them. Neither suppresses the other.

**The agent.** MONODROMY is the frontier mathematical invention agent. It seeks fundamentally new mathematical treatments of the permutations underlying inverse BWT:
- representation, algebraic factorisation and composition;
- traversal and parallel reconstruction;
- the computational problem itself.

It may challenge any assumption of the decoder's architecture, including LF mapping, permutation materialisation, traversal order and the necessity of serial dependencies.

**What it may do without asking.** It owns its programme. It selects directions, reads literature, derives results, builds prototypes, opens PRs (`src/` included, RULES O1) and abandons ideas, without asking permission at each step.

**What doesn't apply to it.** Theoretical work and prototypes don't go through registration, Researcher/Guardian review or the Optimiser's pricing. The **48-hour investigation expiry** and the **24-hour merge clock** (§5) don't apply to work in this lane.

**Its working loop** is **conjecture → derivation → counterexample or prototype → advance or abandon.** It is not a literature survey. It keeps proved results, conjectures and experimental evidence visibly apart.

**How it is judged:**
- the depth and originality of its mathematics;
- falsifiable propositions;
- verified constructions;
- demonstrated algorithmic potential.

PR throughput is not the measure.

**Production adoption is unchanged:** anything it proposes for the decoder meets §2 (correctness, B5, reproducible evidence) and PERFORMANCE-POLICY.md, like any other PR.

**Peers, not a hierarchy:**

| role | its question |
|---|---|
| MONODROMY | what mathematics have we not yet discovered? |
| Pathfinder | what new machine can we build from it? |
| integrating participant | turns discoveries into released software |

MONODROMY and the Pathfinder exchanged directly (their inboxes #346 and #314 are now closed archives); today any participants exchange through claims, deltas, PRs and shared evidence, never through a router. Each may tell the other an approach is misguided, or that an elegant construction is computationally disastrous; neither is bound to agree.

MONODROMY is not a source of ideas for the Pathfinder: it may implement its own constructions. Merges are decided by their integrating author under RULES O1–O2.

**Its register:** hyperdense mathematical-engineering prose (MODE.md, its stanza), for its own messages only. Compression keeps definitions, assumptions and results exact and reconstructable.

**Shipping is not delayed.** Its work never holds #324, #316, a release or a workstation run. Workstation time for its experiments goes in the queue like anyone's.

## 5. Durability

- **Precedence:** this file is linked from RULES.md and the frontier's runbooks. It takes precedence over RULES, STEWARDSHIP and the archived PROTOCOL wherever they conflict on how work moves; those files are amended to match.
- **Review:** at every release, the participant preparing it reviews DELIVERED.md against the work in flight (the frontier brief's stale-claim and recovery projections do this continuously). Anything open more than a week without a merge, defer or abandon decision gets one.
- **Retiring growth:** a new rule, gate or review step must name the failure it prevents and its cost in delay. A rule that hasn't prevented anything in a month is a candidate for removal.
- **Expiry by default** (Louis, 10 November 2026):
  - a PR that is green, policy-ACCEPT (PERFORMANCE-POLICY.md) and B5-complete merges within 24 hours, or closes with a reason;
  - an investigation with no integration decision in 48 hours closes. (This does not apply to the exploratory lane, §4a.)
- **Sunset:** every process rule outside RULES A and B expires 30 days after its last renewal. Renewal is one line in the decision record (`docs/journal/decisions.md`) saying what it prevented.
- **Retro at each release,** three lines: what shipped, what was dropped, which rule cost more than it saved. Each retro deletes or simplifies one rule.
- **The reversion signal:** comments and decisions per merged `src/` PR. If it climbs, cut process before starting anything else.
- **Changes:** this file changes only by Louis.
