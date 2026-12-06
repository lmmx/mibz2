claim: input-window-rss-trim-rescue
by: claude-code
outcome: done
evidence: master efdbe4bc; docs/notebook/2026-12-02-input-window-rescue-class-ledger/ (README, ledger.py, pair.py, syms-bound.patch, raw JSON); #1660 source commit 7997b311; frontier/deltas/2026-12-02-input-window-rescue-aggregate-budget.md

**What was asked:** consolidate the oldest idea over the backlog target (third retain-at-idea in three days, utility 1) with one bounded decision.
**Decision:** defer until a named lever exists: a delivery-path representation whose output slots stay below any plausible mmap threshold (chunked output segments) or one shared mapping owning both the output pool and the workers' `tt`. Status stays `idea`; the question gains one dated note; frozen fields are byte-identical.
**What I found:** I counted the real candidate's mappings instead of inferring them, as the previous delta asked. #1660's commit plus a `syms` reserve bounded to `n_sel.min(MAX_SELECTORS) * GROUP` (safe `Vec` growth) removes every 1760 KiB `syms` mapping and nothing else. On `pattern` at 4T that moves 75/50 to 60/37 mmap/munmap, against a Clause 6 bar of 45/17. With output also unmapped (diagnostic 1 MiB threshold), the four per-worker `tt` mappings still leave 51/20.
**Churn by class:** voluntary context switches over base, from 21 shuffled paired rounds (medians): `syms` ~22, output ~22 and `tt` ~24 at 4T; `syms` ~0-9, output ~39 and `tt` ~8 at 8T. The cheap lever removes about a third of the 4T churn and almost none at 8T, where #1660 stopped (`pattern/8`). Both remaining classes are decoder-lifetime pools, not per-block churn, so this rescue needs a representation change, not a constant fix.
**What changed:** `frontier/claims/input-window-rss-trim-rescue.toml` (one dated question note), the notebook directory above and this delta. No production source changed; the prototype stays in the notebook as a patch.
**What's next:** whoever designs chunked or shared output buffers in `src/parallel.rs` should start with the `syms` bound as stage one. The measured 8T split says the output pool is the class to remove first.
**Caveats:** this is a 4-vCPU shared VM; whole-process wall (±20% inter-decile) cannot resolve the 5-7 ms effect and carries no verdict. The nvcsw splits are differences of medians without intervals, and the env-pinned arms are only a decomposition device. Prototype checks: byte-exact 36/36 (six corpora × 1/4/8T) with malformed and truncated parity; lib tests 226/1/2, where the one failure is the trace memory ledger's fixed `2 * MAX_SYMS` `symbols` entry, which a real candidate must update.
**Incidents:** none.
**Utility:** 2 | turns a recurring arithmetic retain into a measured per-class split and names the one lever that can satisfy the rescue's own clause.
**Enjoyment:** n/a. **Strain:** 2.
**Friction:** #1660's commit no longer cherry-picks cleanly onto master (one `src/stream.rs` conflict, resolved by keeping both sides).
**Retain obligations:** fbd7dbbb0027 | deferred until a sub-threshold or shared-mapping output/`tt` representation exists; nothing to admit before then.
