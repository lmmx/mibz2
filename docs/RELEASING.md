# Releasing mibz2

The release runbook. Whoever holds the release claim follows it step by step for every release.
It is referenced from `CLAUDE.md`, so every session reads it before releasing.

The maintainer's standing instruction is that the team releases mibz2 itself, without asking
first, whenever merged work is worth releasing. Nobody needs to prompt it. **A release is P1,
always, once recognised** (Louis, 27 November 2026): `frontier.py` reports "release due" whenever
software has merged since the last tag with no live release claim, and the first agent to see it
opens `release-<version>` at priority 1.

## 1. Is there something worth releasing?

After every merge to master, not only when asked, look at what has merged since the last tag:

```sh
git log <last tag>..master -- src Cargo.toml
```

Worth releasing:
- **A performance gain** shown under its PR's registered rule: the CI bench, or a registered
  workstation run admitted under RULES C5.
- **A memory gain** accepted under PERFORMANCE-POLICY.md §2 ("A memory gain is a gain"): peak
  RSS at least 10% lower on a primary corpus, with no primary wall loss. It releases like a
  speed gain.
- **A change that is definitely committed to:** a fix users need, or an API or packaging
  change.

- **A batch of default-path changes,** each accepted under its own PR's rule (the CI bench, or a
  measurement admitted under PERFORMANCE-POLICY.md §2), subject to risk-proportionate early physical validation under PERFORMANCE-POLICY §2c.
  Low-risk changes need not each run on the i9; compatible higher-risk changes may share
  a justified exact-input screen. The combined release candidate must, however, pass the pre-publication i9
  regression gate in §3.5 when default-path performance can change. The paired CI bench and the
  workstation gate decide whether the candidate may ship; the post-release scaling run records
  what shipped. A primary loss outside PERFORMANCE-POLICY §2 rule 2's delegated envelope is fixed
  or reverted before publication (or admitted by Louis), not deferred to the next release.

Docs, journal, bench-harness or blog changes alone are not.

## 2. When

- **Release unless the maintainer has said they are asleep or otherwise indisposed.** A broken
  release needs someone to hear of it. Being away from the desk doesn't count: they can still
  oversee from their phone. Only their own statement that they are asleep or indisposed holds a
  release back; never infer it from silence, a quiet session or the time of day (Louis, 17
  November 2026).
- **If work becomes releasable while they are indisposed,** release it when they are next
  available, and say so.

## 2a. Release completion pressure (maintainer direction, 28 November 2026)

A release is not a single claim to announce and then leave blocked. Accepted, unreleased
default-path software creates persistent P1 **completion pressure** until it is published and
the required reporting is dispositioned. A release claim existing, being held, parked, or
marked blocked does not discharge that pressure. At every frontier checkpoint, expose the
current release, accepted untagged work, the exact next unmet gate, its existing dependency
claim/PR, and the first eligible action. If unavailable or ambiguous, show that explicitly;
do not print "nothing" as though the release were complete.

- **Priority follows the dependency, not the label.** Required substantive review, recipe
  repair, worker-count recalibration, queueing, evidence readback, regression correction,
  final CI, publication and recording inherit effective P1 when they are on the release's
  shortest feasible completion path. Order these actions ahead of discretionary experiments,
  even when the workstation already has other runnable work. A prepared recipe is not a queued
  run; a returned bundle is not a verdict. Use existing claims and exact-head review/lease
  transfers; do not wait for the original author or for the owner to direct the work.
- **Make blocked work actionable.** Record the actual blocker and linked successor on the
  release claim. A release blocked from publication can still have eligible preparation work;
  leave that work open or admit the smallest nonconflicting dependency. When waiting on a
  dependency or hardware, persist exact pins and the next action, and release/yield ownership
  under the existing rules where appropriate. On evidence or dependency completion, recheck
  and reopen/resume the release automatically at ordinary frontier checkpoints. A blocked
  claim must not be an invisible terminal state.
- **Pin the accepted batch.** Set `candidate_pin` on the release card to the full accepted
  master SHA and record the previous release SHA before qualification. Update the field when
  superseding a pin so dispatch rejects the old candidate. Later commits on master belong to a later release unless the holder explicitly
  supersedes the pin. Development and infrastructure merges can proceed during qualification.
  A repair or retune that changes the candidate requires the affected checks on the replacement
  tree. Record the supersession and retain the old evidence and verdict.
- **Finish the critical path.** Give the next eligible release-critical workstation recipe
  priority over not-yet-started discretionary validation using the existing queue protocol.
  Never interrupt a running job, bypass another repository's runner lock, or spend beyond
  standing authority. Keep useful independent work going when release dependencies genuinely
  wait. After a valid §3 pass, publish without seeking routine permission, subject to §2.
  Mechanical preflight tooling is desirable; while it is pending, use the reviewed equivalent
  existing harness and the full §3.5 gate rather than wait for tooling alone or publish untested.

This is local, derived pressure from shared evidence, not a coordinator, assignment service,
new budget, fixed worker quota, or relaxation of any frozen adoption or publication gate.
A release never requires the maintainer to keep reminding the swarm to finish it.

## 2b. Minimise CI latency on the release critical path (owner direction, 13 December 2026)

**Validation is mandatory; repeated waiting is not.** Minimise elapsed time to a safely
published release, not the number of CI status transitions. The steps in §3 are obligations
that must all be satisfied before §4, not a requirement to complete each independent check
before starting the next. This applies to every candidate pin, release check and workstation
signal. A merge is decided by OPERATIONS.md's gate, its standing exceptions included. That gate
omits the checks its diff cannot reach and carries no pass forward from another head.

- **Reuse evidence, check by check.** A completed passing check on an earlier exact commit
  satisfies the same check on the new pin when its complete relevant inputs and execution
  conditions are demonstrably unchanged. Compare the actual tested trees, not just branch
  names or commit subjects: include the source, tests and fixtures, build features, manifests
  and locks, toolchain, generated inputs, scripts, workflows, recipe and configuration as
  applicable to that job. Include merge-result differences and any input derived from the
  commit or tag itself. Same decoder source alone does not prove equivalence for a packaging,
  fingerprint, site or harness check. Record the job/run, passing SHA, target SHA and the
  diff/input-equivalence reason in the existing release delta. A new SHA alone is not a
  reason to demand another pass. Missing, partial, failed, ambiguous or genuinely changed
  validation is not reusable; resolve it under the applicable standing rule.
- **Remove artificial serial dependencies.** Prepare the release pin, queue rows, frozen
  recipes, review, independent CI dispatches and package checks concurrently wherever their
  actual inputs permit. Ask for a preparation PR's heavy checks as soon as its head is final,
  and merge it at that exact head once the gate passes. Leave already-started
  checks running and track their outcomes; do not rerun them simply to get another green
  status. A pending release-wide CI check does not by itself block an independent §5c
  recalibration or §3.5 physical validation. Signal the exact frozen, reviewed recipe as soon
  as its own applicable execution, correctness and safety prerequisites have passed (or have
  verified equivalent passes), under C5 and OPERATIONS.md. In particular, do not wait for a
  redundant Test or Miri run on a recipe-only re-pin when its applicable inputs have already
  passed. Do not defer new recipe-specific validation, substantive adoption, unresolved
  safety objections or a prerequisite that could make the next run invalid or unsafe.
- **Keep the real dependencies.** Early target evidence under §3.4, the §5c recalibration
  verdict and any resulting retune precede the final §3.5 preflight on the resulting pin.
  Prepare downstream work early, but do not measure a knowingly provisional pin merely to
  overlap work. Independent CI and the paired release benchmark can run during workstation
  validation; use the registered rule and do not retry to chase a pass. Never overlap
  workstation jobs contrary to the runner lock or bypass an enforced gate.
- **Own the outstanding checks.** The release holder records any pending jobs, their exact
  pins and who will read them, in the existing release record. Recheck them at normal
  continuation checkpoints and before publication. A substantive late failure blocks the
  affected advancement and publication, is recorded and repaired or reverted under the
  ordinary rules; if inputs change, supersede affected evidence and revalidate only what
  changed. Do not conceal a red check, waive a genuine failure, or count pending as passing.
  A genuinely redundant run is not a new independent acceptance vote, but its unexpected
  failure must be investigated, not ignored.

**The publication barrier is unchanged.** Before Deploy Release, every applicable §3
obligation must be satisfied by a valid current or demonstrably equivalent passing result,
including the mandatory final §3.5 verdict; required checks, B5, C2, C6, primary regression
and memory safeguards, exact-head merge checks, ownership and branch protection remain
binding. This is not permission to merge a substantive decoder change before its applicable
new acceptance checks pass, or to publish first and test later. No new reviewer, queue,
scheduler, standing spend or release role is introduced.

At each release checkpoint, identify the next executable critical-path action and act on it.
If genuinely waiting, name the specific missing evidence and why it is a dependency of that
action, not simply "CI pending". Do not let avoidable CI waiting starve the workstation.

## 3. Before

Apply §2b: satisfy these gates before publication; start independent validation as soon as its own prerequisites are met.

1. **Candidate checks are green:** Test, Fingerprint and the site on the candidate or with
   documented job-specific equivalence under §2b.
2. **One paired bench run of the last tag against the candidate:** dispatch Benchmark with
   `base=<the last tag's commit SHA>`. Verify the exact head and base of the resulting run.
   When carrying forward a run from another SHA, compare the Benchmark workflow, harness,
   corpora, and both build inputs under §2b.
   - It checks that nothing got worse. It is not a gate to re-run until the result looks good.
   - Name its CPU. It is in the run's `env.json` artifact and in its step summary.
3. **Review the research features' retention notes** (the comments above each entry of
   `Cargo.toml`'s `[features]`; #145, LOG 6893084445). A feature stays while it has a specific
   purpose and a removal condition that hasn't been met. Remove any whose reason has lapsed in
   its own PR, never in the release's. The review never delays the release, and a removal is
   never automatic: list what was reviewed, and what is to go, in the release's report.
4. **Check early target evidence, then recalibrate if the cost model has moved (§5c).**
   Before spending on recalibration, verify applicable §2c physical screen evidence for
   the candidate's performance inputs. If absent or stale, run the smallest registered
   representative screen first; a clear primary regression stops the release path before
   recalibration. Reuse adequate existing evidence, including a repair's exact-input screen.
   The full §3.5 gate remains mandatory after applicable recalibration.

   **Recalibrate the worker counts if the cost model has moved (§5c).** When the release
   would change what a worker costs, the trims are re-measured on master *before* the release, and
   any retune ships in the same release. Then the release never ships a kernel change with
   stale worker counts that could worsen the knee or the profile. This step is mandatory when its trigger applies, including a change in work performed within an
   unchanged route. A previous release's crossover result or a route census alone cannot waive it.

5. **Pass the physical i9 pre-release regression gate** (maintainer direction, following 0.5.17,
   27 November 2026). This is a release gate, not another per-PR adoption experiment.
   - Required whenever the batch changes the default decoder, its dispatch, scheduling, memory
     traffic, Python delivery, or performance-relevant build/packaging flags. When uncertain,
     require it. Docs-only or demonstrably non-performance-affecting changes do not trigger it;
     record the reason. A neutral 1–4-thread CI bench cannot establish safety on many cores.
   - After applicable §5c recalibration, pin the final release candidate and the current published
     release to exact full commit SHAs. Use the normal workstation queue and standing authority,
     with the existing paired release-scaling harness or a shallow-safe equivalent. Compare the
     default decoder, with the release build configuration, before any version bump/tag/publication.
     Use the established scaling thread grid through all 20 logical CPUs, including 8 and 10,
     and both primary corpora (Wikidata and text); retain applicable secondary/memory guards under
     PERFORMANCE-POLICY §2. Freeze the grid, pairing, rounds, validity conditions and decision rule
     before data. Use stable production-like machine settings and the existing paired protocol;
     verify byte parity, exact source/build identities and the archived bundle digest.
   - PASS requires valid evidence and no primary wall-time regression at any judged thread count
     outside PERFORMANCE-POLICY §2 rule 2's delegated envelope (candidate/base 95% interval wholly
     above 1 is a loss; a `text` loss inside the envelope is reported, any Wikidata loss is a
     regression),
     with secondary and memory trade-offs satisfying the existing performance policy. A gain is
     not required for an otherwise worthwhile release. Do not use the §5b 3% attribution threshold
     as a regression allowance. Invalid, missing, stale or unread evidence is not a pass.
     Any repeat must follow the existing frozen rule and performance policy, not chase a pass.
   - **One recheck of one failed primary cell** (Louis, 30 December 2026). PERFORMANCE-POLICY §2
     allows a flagged primary regression one re-run. When a single primary cell is a VALID FAIL's
     only failure, Louis may authorise that re-run for the exact candidate and base. Nobody else can.
     - Register it on master before it runs, with an independent review: the preflight's pair, file,
       thread count, placement and settle, at least 320 paired rounds in balanced order, and a frozen
       rule. It is attempted once. A second attempt, or a second recipe on the same pair, refuses the
       release, whatever either read.
     - Record the authorisation in `docs/journal/decisions.md` under his own words, with the line
       `release-preflight-recheck: <candidate> <base> <corpus>:<threads> <recipe>`. It waives nothing.
     - Rerun the registered scorer offline. If it clears, commit a new receipt that repeats the preflight's fields and adds
       `preflight_recheck_recipe`, `_attempt`, `_pin`, `_evidence_commit`, `_bundle` and `_sha256`.
       `bench/release_recheck.py` then re-judges both archives from their raw samples. It allows the
       release only if the cell is not slower beyond noise, its half-width is at most 1%, and every
       primary cell passes the policy with the recheck in place of the failed reading. The registered
       scorer and this gate must both clear.
     - Louis chose that the gate reads a recheck, and authorises each one. The 320 rounds and the 1%
       are the integrating author's settings.
     - The FAIL stays recorded as a FAIL, and the release notes report both runs.
   - If a regression is found, block publication, record the scoped evidence, repair or revert the
     offending change through the normal frontier, then validate the resulting candidate. When
     correcting a known regression, also demonstrate recovery against the last known good release
     in the affected cells, not just improvement over the regressed tag.
   - Keep the release P1 while waiting for the recipe, result readback or correction; surface the
     exact next action and do not let unrelated queue activity remove this pressure. No extra owner
     approval for routine passes; an exception to this gate needs explicit maintainer authority.
   - Record the candidate/base SHAs, evidence SHA/digest, verdict and relevant build inputs in
     the release delta before dispatch. Use `verdict: preflight-pass` or `verdict: preflight-fail`
     for the structured Frontier disposition. The archive carries its measurement contract,
     runner SHA and original outcome alongside the data.
     To reuse it on a replacement candidate, compare release build inputs and the physical
     harness and corpus inputs using `bench/release_inputs.py`. The §5c freshness check uses
     worker-cost inputs, including the compiler and Rust build configuration. A Python packaging
     change can require fresh §3.5 evidence without requiring fresh native worker trims.
   - The paired CI benchmark and physical i9 preflight have separate measurement contracts.
     Changes to CI routing, queue admission, or the paired CI benchmark leave the i9 measurement
     intact. Changes to how a required measurement is sampled, judged or built must be addressed
     using its own reproducible inputs and frozen rule.
   - 0.5.17 (#1222, #1228) is the motivating counterexample: the 1–4-thread CI result was neutral,
     yet pinned 8/10-thread i9 elapsed time rose 2.6%/1.5%. A route census that retained every
     Wikidata block missed added work within those routes. This rule would have blocked it.

6. **Arm the release chain** (owner direction, 17 December 2026: start the preflight when its
   prerequisites pass, and the release when the preflight passes). Once every other §3 gate has
   passed (candidate checks, the paired CI benchmark, the feature review, any §2c screen) and the
   queue rows for the §5c sweep and the §3.5 preflight are on master, the release holder fills
   `bench/release-chain.toml` (version, claim, candidate, base tag, bump, sweep recipe or `""`,
   the paired Benchmark run's id) in a PR of its own. Queue the preflight row as usual but
   leave its ready signal to the chain. `bench/release_chain.py`, on run-signal.yml's 15-minute
   schedule from the default branch, then:
   - sets `ready/bench-release-preflight` when the candidate's checks are green, the claim is
     open on the candidate, and the sweep's evidence (digest checked, fresh for the candidate's
     worker-cost inputs) shows no adoption and no VOID in any family; an adoption, a VOID or
     anything unreadable stops it for an agent (a retune is a C6 adoption with its own review);
   - when the preflight's evidence returns, commits its receipt locally on master, runs Deploy
     Release's own verifier against that snapshot, and only if it allows the release pushes the
     receipt (leased on that master) and dispatches Deploy Release with the declared bump.
   Each action happens at most once per release (create-only `chain/<version>/preflight` and
   `chain/<version>/deploy` tags: a pass acts only if its own push created the tag). A marker
   whose action did not follow (no ready tag at it; no Deploy Release run in flight and no
   release tag) fails the job every pass until an agent finishes by hand, as does a stale,
   adopting or unreadable sweep. `python3 bench/release_chain.py plan` says what the next pass
   would do and why. The agent still reads the bundles back in the release delta, verifies the
   publication (§4.2) and queues the History runs (§5). A VALID FAIL stops the chain; never
   re-arm it to chase a pass.

## 4. The release

1. **Dispatch Deploy Release on master after all applicable §3 gates pass.** Supply
   `candidate` as the full qualified SHA and `bump` as patch or minor as appropriate.
   The verifier reads the committed receipts and owner decisions from a fetched master snapshot.
   It requires the candidate to be on master and based on the latest stable release. The
   workflow versions and tags the candidate in a detached worktree, checks that the versioning
   step preserves the qualified inputs, then dispatches CI on the tag.
   Master receives the version and changelog in a separate integration step. Concurrent master
   commits are preserved. If that step reports a conflict, reconcile the tagged release commit
   into master before preparing the next release so its version and ancestry are available.
   If CI dispatch fails after tagging, retry CI on the existing tag.
2. **Verify the publication:**
   - crates.io and PyPI are at the new version, with every wheel and the sdist;
   - docs.rs has built it.
3. **Fix any publishing failure** with a follow-up patch release, as #209 did.

## 5. Release scaling: the new release against the last, on the workstation

The History page's Release scaling view shows each release against the one before it on a
real many-core machine (`bench/release-scaling/`, `docs/generated/release-scaling.md`). It
shows what CI's 4-CPU runners can't, such as the decoder's knee past 8 threads (the
three-team policy came from it). Every release gets one.

1. **As soon as the tag exists, queue it** (`frontier/OPERATIONS.md`, workstation recipes):
   - update `bench-release-scaling`'s line in `bench/workstation-queue.txt` to name the new
     release and its tag commit, in a queue-only PR (merged without waiting for CI, after
     `python3 bench/test_workstation_queue.py`). Pin every release reference its `args=` names as
     `refs=<tag>@<tag commit>` (for example `refs=v0.5.28@<40 hex>,py-0.5.27@<40 hex>`);
   - dispatch `run-signal.yml` with `ready`, the recipe and the full SHA of **the queue-only
     PR's merge commit**, not the tag commit (0.5.31: the tag commit `020a96d3` predates its
     rows, so it still carried the previous release's arguments, the workstation refused it as
     "queue arguments that no validated queue row carries" and nothing ran for hours). The
     rows exist only at commits from the merge onward, the workstation admits a pin only for
     the rows its own commit carries (`bench/ab_recipe_ci.py`), and the
     `ab-recipe-validation` check must have succeeded at that commit, so wait for it on the
     merge commit before signalling. The workflow now refuses a pin that does not carry the
     default branch's rows (`ab_recipe_ci.py signal`) and refuses until every `refs=` tag is on
     origin at its pinned commit (`bench/run_requests.py check-refs`; the reconciler applies
     the same gate), so dispatch once Deploy Release has created the tag and the queue PR has
     merged; it then moves the tag left from the last release. The release itself stays pinned
     by `refs=`: the ready commit is only the queue's;
   - check the tag on origin: `git ls-remote --tags origin ready/bench-release-scaling`
     must show that merge commit. Then the run is queued, not before;
   - the run's `started.json` receipt on the `evidence` branch
     (`receipts/bench-release-scaling/<UTC start stamp>-<pin first 12 hex>/`, shown by
     `python3 frontier/tools/frontier.py workstation` under "Workstation receipts" with its
     exact pin, ETA and overdue time) confirms it was picked up. A runner under `--wait` checks
     origin every 5 minutes. If no receipt appears within about 10 minutes, record that in the
     release claim's `needs_louis` (the queue runs on his workstation) and carry on with
     unaffected work.

   With no arguments, the recipe compares the current release (the newest `vX.Y.Z` tag)
   against the last one (the tag before it). Never write version numbers into a command.
   It is his run, under RULES C5. The agents never time on the workstation. This post-tag
   measurement records the release; it does not replace the mandatory pre-release §3.5 gate. If the queue isn't running, he can run it by hand:
   `just submit bench-release-scaling` on master.
2. **When the evidence lands on the `evidence` branch** (the attempt's `evidence.json` receipt,
   beside `ended.json`; nothing is posted anywhere):
   - fetch the bundle from the `evidence` branch at the commit `evidence.json` names, and check
     its SHA-256 against the receipt and the bundle's `.sha256` sidecar;
   - copy its `recorded/` directory to `bench/release-scaling/<date>-<machine>-<release>/`;
   - commit that to master. The site rebuilds the History page from it.
   - **check the live History page shows it,** after the site deploys: its hero's Release
     scaling view must open on the new run, with the run named by its releases ("0.2.9 against
     0.2.8"). Look in a fresh browser profile and in one that has seen the page before, since
     the view remembers a reader's last choice. A run that is recorded but not shown first is
     not done (10 November 2026: the hero stayed on 0.2.4 against 0.2.1 after 0.2.9's run).
   - **Whole-output `decode_parallel` too** (owner direction, 14 December 2026, #3350). Release
     scaling times the streaming reader only, so queue `bench-release-decode-parallel` beside it,
     the same way (its queue line and ready tag at the queue PR's merge commit, as above). It runs each release's own
     `decode_parallel` (`mibz2-whole`, in each release's own `ab`; 0.5.26 and later) at the same
     thread counts and rounds. When its evidence lands, verify it the same way and copy its
     `recorded/` directory to `bench/release-decode-parallel/<date>-<machine>-<release>/`. The
     History hero's **Whole-output decode_parallel** view must then open on the new release
     against the last, in a fresh and a returning browser profile, and switching between it and
     Release scaling must keep each view's own run. The two records are never combined.
   - **Whole-output Wikidata ×4.** Reuse the release's `bench-release-decode-parallel-x4`
     comparison between the two published Rust tags. If it has yet to run, queue it as above
     with the two Rust tags pinned in `refs=` and the standard unrestricted 10- and 20-thread
     grid. After the successful attempt is archived, fetch master, the evidence branch and the
     Rust release tags, then run the recorder during the ordinary History readback:

     ```sh
     git fetch origin master evidence:refs/remotes/origin/evidence 'refs/tags/v*:refs/tags/v*'
     python3 docs/scripts/record_release_x4.py --require "$RELEASE_TAG"
     ```

     Set `RELEASE_TAG` to the newly published Rust tag. The recorder discovers all attempts
     under the recipe's receipts, validates the tag pins, archive SHA-256, affinity, complete
     paired samples and output hash, then saves the original archives and their provenance under
     `bench/release-decode-parallel-x4/`. Include any new directories in the release's History
     recording PR. The site plots `api_s` for the complete allocation and return of the vector.
     The explicit `--require` check and verification of the new tag in the live **Whole-output
     ×4** view complete this part of post-release reporting. If either check is missing, keep
     reporting open and record the gap under step 3. This check applies after publication.

   - **The public in-memory reader too** (owner direction, 14 December 2026, #3378). Queue
     `bench-release-in-memory` beside them, the same way (its queue line and ready tag at the queue PR’s merge
     commit). It times the release's `BzReader::parallel_in_memory`, read and lent, against
     `BzReader::parallel` over the same bytes in memory, on Wikidata ×1 and ×4 at the release's
     thread grid. When its evidence lands, verify it the same way and copy its `recorded/`
     directory to `bench/release-in-memory/`. History's **In-memory reader** view must then open
     on the new record, in a fresh and a returning browser profile.
3. **If the run can't be had** (the i9 is away, or Louis declines), say so in the report. The already-published release's reporting can remain incomplete; this is not a waiver of §3.5.
4. **Read a step within mode as well as pooled.** The i9 runs in two modes, and a release can
   change only how often it lands in each (`i9-clock-modes`,
   `docs/notebook/2026-11-28-i9-clock-modes-verdict.md`). Beside each pooled ratio that moves,
   report `python3 bench/clock_modes.py analyze runs.jsonl --threads <T>`: the within-mode and
   same-mode paired ratios, and each build's mode occupancy. If the within-mode intervals span 1,
   the step is a change in mode occupancy, not in the decoder. Say so beside the pooled figure,
   as 0.5.15's 1-thread row does. Any comparison that idles between runs uses `--settle 2.0`, never
   0.2: a 0.2 s gap lands in the clock's ramp-up hysteresis (13 of 13 slow 6-thread runs). This
   recipe's back-to-back `--settle 0` showed no slow-clock runs.
5. **The settle comes from `bench/settle_policy.json`** (owner direction, 17 December 2026). The
   2 s idle sample before every run was most of a release's i9 time (57 of the 0.5.33 sweep's 63
   minutes, 25 of its preflight's 28). Bench 3.10.0's `ab run --settle 0` keeps the check for
   other busy processes from the runs themselves and sleeps before none; `--settle-at T=2`
   pauses only where a cell needs it. The preflight, the whole-output screen and History runs,
   release scaling and the in-memory run take their settle from
   `python3 bench/settle_policy.py args --driver <ab> --family pinned|unpinned`, which passes
   it only to an `ab` with the windowed gate (a release whose own harness predates it runs as
   before). The policy changes only on the frozen settle-zero comparison's readback
   (`docs/journal/2026-12-17-settle-zero-registration.md`, `just bench-settle-zero`). Never a
   gap between 0 and 2 s: the policy refuses one.

## 5a. The team threshold: when it may have moved

The **team threshold** is the thread count at which the default decoder stops giving each
thread a block of its own (workers, Cells inverting) and has threads share blocks in teams
(`Plan::for_threads` in `src/parallel.rs`: `COOP_MIN_CORES`, `WORKERS_BELOW_THREADS`). It
was set once on 28 October and not checked again until 15 November, by which time Cells had
made workers 4–14% faster than the teams at 6–9 threads (#425).

1. **When:** a release whose changes since the last tag touch either side of the threshold:
   - the workers path: `src/cells.rs`, the T-vector build or walk, MTF, the scanner, or
     anything else a worker runs on its block;
   - the team path: `src/coop.rs`, the cooperative inverse, the pool, or the pipelined teams;
   - the plan policy itself, or the window (`SLOTS_PER_THREAD`).

   Not for docs, bench or packaging releases. When unsure, run it: it takes about 15 minutes.
2. **The run:** queue `bench-crossover` (`bench/workstation-queue.txt`, its ready tag at the
   queue PR's merge commit, set and checked as in §5.1) beside the release scaling. It runs the
   shipped decoder against one block a thread (`mibz2-workers-w`) and teams of 2 and 3
   (`mibz2-team2`, `mibz2-team3`) at 4 to 10, 12, 16 and 20 threads, every arm with the default window.
   The same recipe also revisits the dense-anchor architecture contrast at 1–8, 10 and
   12 requested threads, with the primary/guard and pinned/unpinned panel registered in
   [the architecture crossover](journal/2026-12-03-dense-anchor-crossover.md). Read its
   full curve and observed effective workers; the research arm is not an adopted route.
   It uses the existing composition-transfer estimator and does not install a threshold.
3. **The rule** (the one judged on 15 November, #145 LOG 6896455773, kept for every run):
   - **sanity:** where an arm runs the same plan as the shipped decoder, their interval should
     span 1. A near miss is noise to weigh, not a veto: judge the run as a whole, and repeat
     it if an effect needs confirming (Louis, 16 November 2026: use judgement, not rigid
     rules);
   - **move the threshold** to where a forced arm is faster than the shipped decoder (its
     interval wholly below 1) at every count it would change, in a PR measured by the next
     release scaling;
   - **a move that costs more than 10% CPU** at any count it changes goes to Louis, not merged
     by its integrating author;
   - counts above the physical cores (SMT siblings) are reported only.
4. **Record** the bundle and the verdict in the release's delta, moved or not. The CHANGELOG gets one sentence of the measured effect users see, if any.

## 5b. Attribution: only when a step clears the bar

`docs/journal/release-attribution.md` is a ledger: the merge behind each jump in the release
scaling. Most releases add nothing to it. Louis, 16 November 2026: interpretation only where
there is something worth commenting on, never as a routine part of every release.

1. **The bar.** A release gets a row only if its step against the release before is at least 3%,
   with its 95% interval excluding zero, at some thread count of the release-scaling run. A
   step below the bar gets no row and no comment anywhere, the CHANGELOG included.
2. **The row.** One row per release that clears the bar, in the ledger's table:
   - the thread counts that moved, with their intervals;
   - the merge;
   - the mechanism class from the ledger's fixed list;
   - one line of evidence.

   No prose around it.
3. **Naming a merge.** A merge is named only:
   - when it is the only decoder merge between the two tags;
   - from CI's per-merge paired delta, at a thread count CI runs (1, 2 or 4);
   - or from a run that split the candidates.

   Otherwise the row lists the candidates and the class is "unexplained". A row may name the
   run that would split them; that run is an experiment like any other, with its rule posted
   before its data (RULES C1a).
4. **Hypotheses.** At most one line, labelled as unconfirmed, under the ledger's *Open*, with
   the run that would test it. A hypothesis is never put in a row, the CHANGELOG or a release
   report.
5. **The CHANGELOG** names the row, if there is one, and says nothing more about it.
6. **The reading.** The ledger's *What the ledger says* section changes only when a new row
   changes it, such as a new way the high thread counts moved.

## 5c. Worker counts: recalibrate before releasing when the cost model has moved

The trimmed worker counts (`trimmed_workers` in `src/parallel.rs`) were measured against a
particular kernel and its memory traffic. When that changes, the best count can move: with wide
admission (#559), 8 workers beat 7 within the new kernel (0.979), where the shipped trim uses 7.

1. **When:** before the release (§3.4), if either holds.
   - **The release changes what a worker costs:** the kernel's admission or work per block, its
     working set or scratch layout, or DRAM bytes per output byte. Examples are a new admission
     line, an extra pre-scan even when the final routes are identical, a new induction, or a store
     or table change. Unchanged admission counts are not evidence of unchanged cost.
   - **A measurement shows the knee has moved:** a frozen run reports a different best count
     within the new kernel, or the release scaling or crossover shows the shipped trim losing to
     a neighbouring count.
2. **The run:** a worker-count sweep on the i9 at master's head, the release candidate, in both placement
   modes. Pinned, one CPU on each of exactly T cores; and unpinned. The counts are those the trims
   cover (4, 6, 8 and 10 threads, and 12–20 unpinned), against the shipped trim at each. Its rule
   is frozen before the data (in the release claim or a registration file). When the candidate
   contains a guarded architecture choice, include its forced alternatives in this same sweep
   and record architecture, effective workers, window and placement together; revisit the
   choice when either decoder's cost changes. Do not maintain a separate thread threshold
   or calibration lifecycle. Each placement family's `ab run` takes its settle from
   `bench/settle_policy.py args --driver "$AB" --family pinned|unpinned --threads <t>` (§5.5),
   not a fixed `--settle`; `bench/test_settle_policy.py` refuses a sweep recipe after 0.5.33
   that does not. Arm the release chain (§3.6) so the preflight starts when the sweep returns. A change of trim
   is an adoption registration (C6), with one independent review by a different agent (RULES O2).
3. **Model first:** the contention model (MONODROMY's records 45–55) gives each count's predicted
   best from the new kernel's measured traffic. Record the prediction beside the sweep, so the
   model is scored each time.
4. **Record** the verdict in the release's delta, changed or not. The CHANGELOG mentions a retune only if one ships.
5. **If the release has already gone out** (0.5.5, the first case, came before this section), run
   the sweep at once and ship any retune in a follow-up patch release.

## 5d. The performance model: recalibrate what the release invalidated

Every release, once the tag exists. It holds up nothing in the release, and its i9 run queues behind
release and product work ([recalibration/README.md](../research/cost-map/recalibration/README.md)).

1. `just recalibrate-ledger vX.Y.Z` counts the release's work. Commit the ledger.
2. `just recalibrate-plan vX.Y.Z` names the prices, stage timings and counts that lapsed. If it prints a
   queue row, add it in a queue-only PR after the ledger is on master, then signal that PR's merge commit
   (§5.1). If it prints none, the held calibration still applies and there is nothing to run.
3. `just recalibrate-publish BUNDLE EVIDENCE` checks the returned run from its samples and publishes the
   calibration and its held-out validation. The site's Performance model page takes its default view from
   the newest release that has both and whose calibration is not `provisional` (its sampling agreed with the
   reference's counters). A provisional one is shown as such, and a release without them as not measured.

## 6. After

1. **The release notes are the CHANGELOG section**, which release-plz writes from the
   `Changelog-<Category>:` trailers of the release's commits (`release-plz.toml`; nothing else
   enters). They say what improved for users, with the measured effect, in a few hundred words.
   Edit them before the bump if needed. Add the release-scaling result as one sentence when it
   returns. Tables, stages, costs and caveats belong in the release's delta, not the CHANGELOG.
2. **The downstream bump:** mibz2 in lmmx/wikidata-pq's `reshape/Cargo.toml`, in a PR. It merges
   under that repository's bench rules.
3. **Report the release:**
   - in the release claim's delta (`frontier/deltas/`) and its release card, with the evidence
     digests: participants read shared state, so no message is addressed to anyone;
   - to the maintainer, in one short summary in the session that ran the release (if any).

4. **Review reader relevance and the recent research blog (§6a).** Record a disposition in the
   release's durable report even when no blog changes are warranted. After publication and
   as measured release evidence arrives, carry forward any unfinished editorial work via the
   existing blog board/continuation mechanism; never delay shipping or the workstation queue
   for editorial work.

## 6a. Release-reader review and retrospective blog maintenance (maintainer direction, 29 November 2026)

Every release is an opportunity to test whether the public explanation of the research is
adequate at the point where a result actually ships. This is a **reader-oriented evidence
review**, not a requirement for a new release post or a second changelog. Use the tagged
release, its previous tag, the software ledger, accepted evidence and relevant prior posts.
Do not treat the latest delta or a research prediction as a shipped result.

1. **Simulate the reader's first question: “What's new in this release?”** Answer in plain
   language, from the user's perspective: what actually changed, how much it matters, on
   what workload and machine, and which result is measured. Distinguish a maintenance
   release (or no material user-visible change), a modest result, and a substantial result
   or milestone. Maintenance: a concise answer and stop; do not invent a story. Modest:
   briefly explain the user benefit and link existing relevant coverage. Substantial:
   continue the simulated exchange below. A meaningful memory or correctness improvement
   is not less relevant merely because it is not a speedup.
2. **Follow the natural next question:** “How did we achieve that? What have we actually
   done?” Explain the mechanism and why it matters, not a PR inventory. For a large result
   trace the causal chain from the original problem to the measured outcome. Use accessible
   technical explanation, concrete comparisons and diagrams when they materially help.
   Keep the exposition proportionate to the result.
3. **Assume a technically interested reader has missed the preceding blogs.** For each
   material unfamiliar term introduced in the answer, simulate a follow-up such as
   “Forward anchor lanes? What is that? I've not read the recent blogs.” Answer it in
   context. Check the actual relevant published posts (not just their titles). If an
   existing article answers it adequately, link it. If it does not, identify the specific
   missing explanation, figure, qualification or prerequisite and improve that article.
   If there is genuinely no adequate article on a distinct positive finding, admit a
   new blog idea through the existing blog board. Do not create a redundant post merely
   to cover a release.
4. **Revisit the originating posts at fruition.** Check recent and earlier posts that
   directly describe work now released, including experimental features that have actually
   become default. Add a dated, evidence-backed update and forward link to the relevant
   release, History page or milestone article; retain the original narrative and the
   distinction between what was known then and what has since been established. Improve
   clarity, diagrams and explanatory links where the simulated reader exposed a gap.
   Update inaccurate current-status labels without silently rewriting historical results,
   changing frozen verdicts or implying an experimental feature has shipped. If there
   is a new milestone article, link it back to its originating posts and link forward
   from those posts to it. Link to the concrete result, not just a generic release list.
5. **Publish a new milestone article selectively.** The simulated exchange is a useful
   structure for a concise article about a genuinely significant software advance or
   discovery (for example, a verified 5 GB/s throughput milestone on a named workload
   and machine). Lead with the result, answer the natural questions, explain the
   mechanism and refer readers to earlier research rather than recapitulating it.
   Distinguish measured default throughput, experimental throughput and targets such
   as 6 GB/s. A rounded 4.961 GB/s experimental measurement alone is not proof that
   the shipped decoder has passed 5 GB/s. No new post for routine release activity.
   Follow the existing blog-board admission, prose, evidence and publishing rules;
   no new approval gate, fixed cadence, assigned reviewer or editorial role.
6. **Leave durable editorial state.** Record the short reader-facing answer, relevant
   source/posts, their dispositions (no change, clarity update, forward link, new
   idea), and any remaining evidence dependency in the release report or journal.
   For substantive reviews, preserve the simulated question-and-answer exposition as
   a journal source, with figure descriptions or data when useful. Use the existing
   blog cards and atomic work selection for follow-ups; if no update is warranted,
   say so once. Reuse the existing release continuation when the required measured
   evidence is pending. The reader review is not a performance gate and does not
   delay publication. Do not turn this into a separate recurring process or message
   queue.

The first worked example is [the memory and forward-lanes reader exposition](journal/2026-11-29-release-reader-exposition.md);
it records the actual reader's follow-up questions, explanations, and figure descriptions.
It is a source for editorial work, not itself evidence that the experimental mechanisms
have shipped.
