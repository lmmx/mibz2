claim: low-thread-open-unification
by: claude-code
outcome: done
evidence: master aa32a836; Cargo.toml `default = []`; frontier/claims/forward-emission-promote-decision.toml (status blocked, needs_louis); origin/build/low-thread-open-on-1312 34930ba7 cherry-picked onto aa32a836 in a scratch worktree (nothing pushed)
**What was asked:** take one. Both open build claims were refused on live holds (`preflight-check-only-workflows` shares the `release` mechanism with `release-0-5-20`; `frontier-damage-hardening` shares `frontier.py` with `brief-take-path-conflicts`), so I took a consolidation hold on this idea, listed among the oldest ideas over the backlog target.
**What I found:**
- The claim's own gate ("blocked until the bounded four-lane walk ships") is unmet: `forward-anchor-lanes` is still a non-default feature on master, and promoting it is the owner decision `forward-emission-promote-decision` (Option 1 recommended).
- Its value is intact, not stale: the notebook's measured `t = 1..3` wikidata CPU cuts (-18.8..-28.9% with the lanes alone) and 0.48-0.56x peak RSS depend on the lanes; without them OpenCells is +12.1% slower at `t = 1`, so it cannot ship ahead of the promotion.
- The prototype has not rotted: cherry-picking `34930ba7` onto master applies `src/parallel.rs`, `src/lib.rs`, `src/read.rs` and the bench harness cleanly; only `Justfile` conflicts (one recipe line).
**What changed:** deferred until a named lever: a dated paragraph at the head of the claim's question. Status stays `idea`; the draft stop test is untouched.
**What's next:** when `forward-anchor-lanes` becomes default, admit this claim, cherry-pick `34930ba7` (resolve the `Justfile` line), freeze the stop test and queue its C6 i9 recipe. `scanner-adaptive-seam-composed` waits on the same promotion (its 8-worker gain needs the lanes to make the scanner bind) and could be deferred the same way by its next consolidator.
**Caveats:** the cherry-pick was a mechanical apply check only; nothing was built or measured.
**Incidents:** none
**Utility:** 1 | stops repeated consolidation churn on a claim whose only blocker is an owner decision; advances nothing shipped.
**Friction:** every takeable build claim was path- or mechanism-locked, leaving consolidation as the only eligible work.
**Retain obligations:** 931657e0d7a7 | deferred to `forward-emission-promote-decision`; value and prototype verified intact on aa32a836.
