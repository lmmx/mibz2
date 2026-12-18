# What the swarm rules replaced

**When to read:** Reference only: why the swarm rules took this shape. Never a mandatory read.

*Moved verbatim from [SWARM.md](../SWARM.md) on 13 December 2026 (claim `standing-instruction-context-budget`); only relative links were rewritten. "Above" and "below" keep their SWARM.md meaning: SWARM.md retains a stub heading, in the original order, for every moved section. The common contract in SWARM.md still binds.*
## What this replaced

Until today `swarm` meant the launcher fanned out "as many useful independent tasks" as it judged available, and refilled capacity as workers finished. asoc-autom found three problems with that, each observed: a launcher that sizes and refills by its own reading of the work is a dispatcher without a checkpoint; subagents used as participants cannot be brought to rest through the files; and finished sessions accumulated because nobody owned their archival. The fixed launch target, `take one`, custody, and flux as the one bounded form of refill address them in turn. Claims, holds, the admission epoch, continuations, merge gates, release priority and RULES D are unchanged.
