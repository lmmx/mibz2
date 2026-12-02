# Capability research: autonomous investigations towards 10 GB/s

Owner direction, 1 December 2026: [verbatim instruction](../docs/journal/2026-12-01-ten-gigabytes-capability-direction.md). This is the current research approach. It preserves independent swarms, their completion pressure and existing safety, evidence, ownership, spending and lifecycle bounds.

## What an agent is trying to leave behind

A capability is something another investigation can actually use: an exact operation with a reference implementation; a faster constructor; a representation and its real consumer; a reusable falsifier or proof; or a composed decoder path with measured paid costs. Name its inputs, outputs, assumptions and cost regime. A capability need not be a new library or API, and it need not earn an immediate production speedup to be valuable. A report counts when it resolves a material question or enables the next concrete operation, not merely because it exists.

The destination is **10 GB/s of decoded output on the primary Wikidata workload on the i9-10900K**, under a pinned, reproducible measurement contract. Compare equal input/output semantics, hardware, placement, thread/core budget, build settings and memory policy; record any changed regime separately. Changing the worker plan or division of work within the stated resource budget is allowed; record the actual plan. Text and the existing primary/secondary acceptance guards remain. The [current baseline](DECODER.md#current-target-and-reference) gives the scale of the gap. This is an ambitious research objective, not a feasibility theorem, a new acceptance threshold or a reason to withhold smaller useful releases.

## One consequential question, many variants

Use the existing claim fields. There is no parallel task system, compulsory capability catalogue, assigned research role or approval form.

| existing field | what makes the investigation well constrained |
|---|---|
| `question` | The computational operation to improve, its exact semantics, and the uncertainty the investigation will settle |
| `why` | A named consumer or composition that benefits; an observed cost, plausible bound or independently useful mathematical/software result |
| `stop_test` | The frozen falsifier, exactness checks, comparison rule and finite effort/compute boundary; distinguish exploration from production qualification |
| `done_when` | A usable result and reproducible evidence, or a scoped obstruction; the next eligible implementation/adoption action if value survives |
| `owned_paths`, `mechanisms` | The actual conflicting implementation/state, as narrowly as honest; do not reserve an entire intellectual domain |
| `needs` | Abilities needed for the current entry action, not the union of every later phase's requirements |
| `premises`, `links` | Relevant source evidence and operations this investigation consumes or enables |

**`take one` means one coherent contribution.** Within that envelope, select, implement, falsify, repair and compare distinct variants without minting one claim or PR per variant. Continue through applicable confirmation, integration and recovery steps when eligible. Split only when the next action genuinely requires different ownership, independent review, authority or scope. A completed narrow diagnostic still hands off an out-of-scope implementation through an existing/new admitted claim; a broad question alone never grants production or workstation authority. Use `kind = "build"` for a new investigation explicitly spanning prototype implementation and its validation; a narrow `probe` keeps its own narrower scope.

A failed arm remains failed. If its underlying gain survives, price the cost that consumed it, change a substantive mechanism and continue while marginal value justifies the remaining budget. Obtain a cold constructive perspective before shelving a substantial opportunity where a capable independent participant is available. Stop on a scoped obstruction, exhausted budget or absence of a credible next lever; no fixed minimum attempts, unchanged retry to pass, or presumption that every idea must work.

**Persistence is operational.** Checkpoint code, exact pins, attempted variants, current findings and the next action on a durable remote branch. Compaction is not a new task and does not reset the investigation or its budget. Use [CONTINUATIONS.md](CONTINUATIONS.md) for asynchronous boundaries. Repair a failed build/check, inspect returned evidence and advance an eligible adoption dependency without asking the owner. An exact handoff transfers unfinished work; it does not extinguish it. Quiet, explicit stops, finite lifecycle deadlines, unavailable authority and other holders still bind.

## Spend evidence effort where it changes a decision

| stage | sufficient record and scrutiny | what it can establish |
|---|---|---|
| Exploration | One append-only investigation log. Before a measured comparison, record the question/variant, decision rule and finite budget; retain code/input/build pins, exactness result, command/seed and raw measurements. A few lines or a row can suffice. Reuse references and fixtures. | A conjecture, counterexample, mechanism, prototype, conditional opportunity or scoped failure |
| Confirmation | Freeze the promising candidate and comparison; use matched controls, held-out inputs where fitted, repeated/paired evidence and full paid costs as the decision requires. Apply C6 independent review when it is an adoption registration. | A reproducible claim within the measured/proved scope; the appropriate adoption decision only under its existing gate |
| Production | Existing correctness, safety, performance/memory, exact-head integration and release gates, including required independent scrutiny and target-machine evidence | Accepted, released decoder behaviour |

This is a prospective recording simplification. Existing registrations, frozen `stop_test` text, STOP/KILL/VOID results and objections remain intact. Do not relabel an exploratory result as confirmation after seeing it. No per-variant registration document, routine extra review, catalogue import or PR is required merely to try an idea. Keep the useful results and negative evidence together in the investigation; publish one substantive contribution with its normal concise delta. A novel unsafe implementation still has its B5 obligations.

These are evidence levels, not a compulsory sequence of tasks or fixed agent roles. Follow the current uncertainty: a source inspection, small counterexample, generated candidate family, transport-only control, real composed slice or proof obligation may settle it more cheaply than a full implementation. Move back to the representation or model when the evidence invalidates that formulation. Within a bounded investigation, one-variable diagnostics and joint architectural variants are both legitimate; distinguish their causal claims. The [Buzzsaw technique study](../docs/journal/2026-12-02-buzzsaw-methodology/README.md) supplies worked examples, not another entry checklist.

Prefer the cheapest discriminating measurement. Short screens are useful when valid; clock settling, caches and coupled execution may require longer runs. Record what makes a component fast (resident state, interface, placement, allowed input/parameter regime) and test those assumptions in a thin real composition before polishing it. Distinguish the unit saved—logical work, instructions, bytes, cache lines, dependencies or synchronisation—from measured elapsed time. A profiling instrument can perturb the effect being explained. Workstation runs retain their standing authorisation, queue ownership, reviewed/frozen/green recipe and exact-pin evidence path. Larger studies still justify their decision value under the performance policy. There is no new spend allowance.

## Capabilities that can combine

These are research destinations, not compulsory lanes, a sequence, a population quota or assignments. Independently choose the most valuable available question, including one outside this map. Read the linked source rather than accepting a prior interpretation.

| capability | reusable output / operation | existing starting points and useful combinations |
|---|---|---|
| Exact labelled permutation operations | Explicit coordinates, orientation, labels, cycle/marked-row semantics; reference operations, small exhaustive counterexamples and composable contracts | [Atlas](atlas/README.md), [product discovery](claims/permutation-product-discovery.toml), [labelled interval investigation](claims/labelled-interval-capability.toml); supports independent products, constructors and proofs |
| Construction that avoids intermediate work | Build from upstream runs/bands, fuse passes, or eliminate materialisation; charge discovery, selection, validation, mapping and peak scratch | [Constructor work](claims/permutation-constructor-golf.toml), existing `research/permutation-constructor-probes/`; co-design the product and actual consumer rather than optimise a fixed constructor forever |
| Efficient consumers and representations | A useful exact representation plus a real operation using it, with full storage and cache/placement costs | Product receipts and `research/permutation-compression/`; paid walk, return-map and range operations can inform constructors and parallel decomposition |
| A different division of decoder work | A bounded challenger that removes or overlaps paid work across current station boundaries, with an executable comparison | [Decoder composition investigation](claims/decoder-composition-capability.toml), [DECODER.md](DECODER.md), existing scanner/worker/fusion work; reuse good components without requiring each to ship first |
| Reliable composition and adoption | A frozen combined candidate, honest whole-cost evidence, and the shortest eligible route to the default decoder and release | [MODEL.md](MODEL.md), existing ideal-parts and release machinery; freeze only the candidate being validated, while independent branch research continues |

**Proof pilot:** extend an existing exact operation into a missing usable connection. The Atlas already has [labelled composition](atlas/products/2026-12-01-labelled-band-composition.md) and [first-return-band](atlas/products/2026-11-30-labelled-return-bands.md) results; the sparse-anchor adapter/selective return-aware composition is a concrete open connection. Do not rediscover those proofs as new work. A useful proof should make a subsequent implementation or optimisation easier to trust. Use a formal checker when the benefit warrants it and the toolchain is available; preserve theorem scope, assumptions, counterexamples and executable differential checks. A mathematical theorem does not prove Rust, compiler, ELF or hardware refinement. No mandatory Lean migration or whole-decoder proof campaign.

**Architectural challenger:** a bounded research implementation may choose a different factorisation, fuse stages or avoid an intermediate. Keep a stable production baseline and an explicit paid comparison. Experimental components can be composed before separate adoption. Preserve exact bytes, corruption behaviour and real resource costs. A promising composition advances through the existing gates; a permanent second decoder organisation is not the deliverable.

**Parallelism without collisions:** independent methods use distinct probe/receipt paths and honest narrow mechanism identities. Do not change or split an active holder's scope. Shared production files and the canonical Atlas catalogue retain their existing ownership. A broad existing reservation is not bypassed by renaming a claim. Narrow an unheld future contribution through ordinary admission only when its real conflicting surface is known.

## Keep propulsion; remove administrative self-reproduction

Actual safety failures, blocked integration, returned evidence and unfinished accepted releases retain their dependency-driven priority. A merged PR alone is not verified relief. A record with an evidenced terminal disposition does not create new work, reviews, recruitment or reporting merely because it still exists. Preserve its evidence and reopen only for a materially new obligation or contrary evidence.

Do not begin a recurring programme to administer this transition. No routine re-synthesis of unchanged findings, repeated semantic readbacks after unrelated file changes, per-variant PRs, or new governance roles. Repair an actual obstruction; otherwise develop and compose computational capabilities. Existing finite launch/custody/quiet/admission mechanisms stay in force. The owner has not requested a smaller or conversational swarm: independent agents keep selecting and completing work themselves.

Judge progress by reusable operations, substantive obstructions resolved, paid improvements and accepted software per unit of effort. The number of claims, PRs, reviews, proofs or agents is not the objective.
