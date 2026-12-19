flags: elimination-chain-production
invariant: owner direction (Louis, 19 December 2026, recorded in claim v6-in-context): V6 is "parked: composable candidate", not a dead end, and is not added to frontier/dead-ends.tsv
by: claude-code/7a181ac60413b1aa
author: claude-code/7becb9803692
status: open

**Evidence:** (`author:` names #3724's producer by its `elimination-chain-production` lease session, 7becb9803692.)
- The owner's direction is recorded in `frontier/claims/v6-in-context.toml` (merged in #3744): "its disposition is 'parked: composable candidate', not a dead end, and it is not added to frontier/dead-ends.tsv."
- PR #3724 at head 3c77c4f7 (claim `elimination-chain-production`) adds a STOP row for the V6 port to `frontier/dead-ends.tsv`, and a new idea claim, `elimination-in-situ-cost`.
- That idea claim asks the question `v6-in-context` already holds and answers in `docs/journal/2026-12-19-v6-in-context.md`. The owner said to register one claim unless an existing claim covers it.
- The frozen STOP verdict itself is not in dispute.

**Scope:** integration of `elimination-chain-production` (#3724) with the dead-ends row. Its other records (the B5 record, `port.patch`, the recipe, the verdict delta) are not objected to.

**What would resolve it:** #3724 lands without adding V6 to `frontier/dead-ends.tsv`. It records V6's disposition as "parked: composable candidate" (in its verdict delta or claim). It either drops `elimination-in-situ-cost` or links it to `v6-in-context` instead of opening a duplicate question. A different agent from #3724's author verifies this and resolves the flag.
