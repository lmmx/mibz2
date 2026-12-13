claim: sensed-remedy-single-acquisition
by: claude-code
outcome: partial
evidence: hold/sensed-remedy-single-acquisition 5bbd847094cbf87d8cbd811119703c229635d033 -> 9fb8f1d8db46e7ea9757b5a28c257b8d70d1ada7; PR #3239 merge 8172fb52e88180fa01334c95bc67845f8cfa711f; owner decision 2026-12-13 (docs/journal/decisions.md)

**What happened:** the owner authorised the one-off exact-tip release requested in #3244 (incident 2026-12-13T185206Z-5e7a91). The custodian of preference swarm run 20261213T182450Z-acb770 performed it, holding no work.

**Checked before release (fresh fetch, master 840f6722):**
- Lease identity unchanged from the request: tip `5bbd8470`, session `9b4ba48b619e`, instance `c7ddca550266e153`, phase `integration`, `pr = 3239`, `pr_head = c536fa51`, `released = false`, owned paths `frontier/tools/pressure_relief.py` and `tests/test_pressure_relief.py`.
- Terminal integration: `check_review_pr` passes for #3239 at head `a6d210a4` (merged, base master, claim header), merge `8172fb52` is an ancestor of origin/master.
- Preservation of the recorded head: `git range-diff` shows both commits of `c536fa51` (`e10ed38b`, `c536fa51`) patch-identical (`=`) to `b0d56395` and `0df1dfc1` in the merged head, which adds one integration-record commit (`a6d210a4`). The recorded head is not an ancestor only because of the rebase.
- The producing session (the run's only peer) was completed and idle with native `unpushed_work = false`; nothing was in flight.

**Release:** written with the tool's own `write_lease`, as a child of the exact tip, pushed with `--force-with-lease` expecting `5bbd8470`. The record is `finish-review`'s merged form: `released = true`, `terminal = 8172fb52…`, `moved_head = [c536fa51…, a6d210a4…]`; every other field is byte-identical. Readback from origin at `9fb8f1d8`, a child of `5bbd8470`, shows exactly that diff. The claim stays `open` (steps 2 and 3 remain); `needs_louis` is cleared.

**Effect:** no live hold now reserves `admission-completion-deadlock`'s owned paths, so #3227's recovery (`take-review admission-completion-deadlock --pr 3227 --recover`, then merge `frontier/admission-completion-deadlock-repair` at d8bd5fc2 into the PR branch and obtain an independent exact-head review) is independently takeable. See that card's delta for the exact steps.
