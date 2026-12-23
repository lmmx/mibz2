claim: release-0-5-35
by: release-0-5-35
outcome: blocked
evidence: receipts/bench-recalibrate-0535/20261221T235006Z-be447b48ada6/ (started.json, ended.json: exit 1 at 23:50:13Z, 7 s after the start; no bundle on the evidence branch)

# 0.5.35 §5c sweep at the candidate: failed in setup, nothing measured

The fresh `bench-recalibrate-0535` run at the candidate `be447b48` (signalled because the release chain and Deploy Release both reject the 8f0c0224 sweep as stale) exited 1 seven seconds after it started. It measured nothing and archived no bundle, so there is nothing to recover and no verdict to freeze.

**Cause (reproduced locally):** `cand_build` reuses `target/recalibrate-0535/cand` when it exists and refused unless that worktree was already at the new pin. The 19:46Z run left it at `8f0c0224`, so the second run at any other commit stopped with "cand is not at be447b48". With a worktree left at `8f0c0224`, the unfixed recipe fails exactly so.

**Fix:** the stale scratch worktree is moved to the pin (`checkout -f --detach`); the inputs check that follows still refuses any difference from the pin. With a worktree left at `8f0c0224`, the fixed recipe validates and leaves the worktree at the pin.

**Next:** the workstation never re-runs an attempted pin, so the sweep is signalled at the master commit carrying this fix. `.just/bench.just`, the delta and the queue are non-performance paths (`release_preflight.classify_paths`), so a sweep measured there has the candidate's worker-cost inputs, and the release chain and Deploy accept it for `be447b48`. This is a setup repair, not a repeat of a measurement.
