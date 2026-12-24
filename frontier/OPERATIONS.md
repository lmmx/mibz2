# Integration and operations: load the relevant procedure

The common execution contract is [README.md](README.md). This runbook retains the detailed standing merge, identity, safety, CI, release and workstation procedures previously repeated in the entry documents. Read the applicable section before acting; it is not mandatory startup reading. Authority is unchanged. Research iteration and lightweight records follow [CAPABILITIES.md](CAPABILITIES.md), prospectively, without changing C2 or production acceptance.

## The merge gates (every agent that merges)

- **Before any merge:** `python3 .github/coordination/coord.py head-sha --pr <n> --sha <sha>` (from the repository root) must pass, and its SHA is the
  merge's expected head. It passes only for the PR's exact 40-character head, never a prefix.
- **A failed gate stops the merge.** Check the command's exit status directly; never hide failure behind a successful `tail`, `tee` or other pipe stage. If piping output, enable shell `pipefail` first and verify the complete gate succeeds. This applies to both head checks (incident `2026-12-02T033000Z-e41953.md`).
- **Heavy checks run when asked for** (Louis, 23 December 2026). A push runs only the light checks:
  frontier, no-ai-attribution and pre-commit, formatting included. At the head you mean to
  integrate, pin for the workstation or have reviewed as final, ask for the rest:
  `python3 .github/coordination/coord.py ready --pr N --sha SHA` adds the `ready` label once GitHub
  has that head. It is a request, not permission to merge. The next push withdraws it and stops
  what it left running. Asking again starts every check over, so re-run a failed job alone
  (CI-INCIDENTS.md). Add no other label to a head pinned for the workstation: it leaves skipped
  checks there, which admission refuses until the head is asked for again.
- **The gate decides, not the label or a colour.**
  `python3 .github/coordination/coord.py checks --pr N --sha SHA` runs master's
  `.github/ci_gate.py` over every check in `.github/ci_checks.json`, and exits 0 only if each is:
  - *validated:* it passed, in the newest run at that exact head, since the label now on the PR
    was added;
  - *omitted:* the complete diff cannot reach it; or
  - *excepted:* it did not run, and an exception below says not to wait. That is not evidence, so
    the squash message names it (the gate prints the lines).

  *Pending*, *never run* and *failed* refuse. So a missing or skipped job, a removed label, a new
  push, a retargeted base, a run older than seven days, and a workflow or toolchain that has since
  changed on master all refuse. For that last one merge master and push: a run asked for again
  still tests the base of the last push. No pass is carried from another head. An answer the gate cannot
  read is exit 2, never a pass.
  - A PR that removes a check needs it named with `--retired WORKFLOW/JOB`, after its independent
    review has named it. One that adds a check adds its row to the table; a test holds the two
    together.
  - GitHub starts no run for a path filter it could not match, such as a diff over 300 files. The
    gate then says *never run*: split the PR.
- **Green means equivalent validation at the exact head.** The gate also reads every other check
  and legacy commit status there.
  A successful GitHub Actions `pre-commit (all files)` check at that exact head satisfies
  the pre-commit contract independently of the external `pre-commit.ci - pr` / `- push`
  status. It runs the pinned configured hooks over all files; the configured `ty` exclusion
  retains the separate typing job. A missing, skipped, pending, stale or failed fallback
  never substitutes. Other statuses and actual Actions failures still block. An unexplained
  external failure remains unexplained; equivalent validation is not an outage diagnosis.
- **Run only relevant heavy checks.** The Test and CI workflows classify the complete Git diff using `.github/ci_scope.py`. A prose/frontier-data-only change keeps applicable lightweight checks and site checks but skips the decoder suite and packaging matrix. A change confined to frontier operational tooling (`frontier/tools/*.py`) and its dedicated tests, plus prose, runs frontier.yml's regression suites and skips the same; one confined to the workstation queue and submission tooling runs only Test's `submit` job, and the benchmark workflows ignore it. The release chain's declaration (`bench/release-chain.toml`) counts as that tooling too: frontier.yml runs its suite. One confined to `research/` artifacts, plus prose and frontier data, skips the decoder suite and packaging too, unless a path is read by the decoder build or its tests or by the validator of a recipe with a live queue row (a directory that it names counts whole, but for the *unread* paths of [recipe validation](#recipe-validation-keys-reuse-and-the-daily-check)), or is a `Cargo.toml` above the packaged research source (cargo would then leave that source out of the crate), or is a `.gitattributes` (git would then write the files below it differently). AB recipe validation, frontier, attribution, site and Lean documentation checks keep their own triggers. Unknown or mixed-scope changes, decoder/packaging/fixture, classifier and workflow changes, manual runs and release tags retain the full applicable suites. This is automated scope, not an agent-by-agent waiver.

- **When not to wait for CI.** The standing exceptions, which the gate applies and lists as
  *excepted*, are the two below and GitHub's macOS runners (next bullet). None covers a failure:
  one at this head stands until the same job passes there in this PR's own run, whatever started
  the failed one and whatever has been re-run, asked for again or unlabelled since. None applies
  to workstation admission, which judges an exact pin by its own rules (`bench/run_requests.py`,
  `bench/ab_recipe_ci.py`). The head-sha checks still run before and after.
  - **A PR that only queues** (Louis, 17 November 2026): its diff touches nothing but
    `bench/workstation-queue.txt`. It waits for no CI and needs no label. The queue file's own
    test (`python3 bench/test_workstation_queue.py`) passes first; the gate runs it too.
  - **A blog-only PR** does not wait for `look`, preview or deploy (the standing publishing rule).
    The gate runs `check_prose.py`, which `look` would have.

  Anything else waits. A job the diff can't reach is omitted by the gate, not by an author's
  argument, and content that passed at another head is checked again.
  **Release preparation and validation:** apply [RELEASING.md §2b](../docs/RELEASING.md#2b-minimise-ci-latency-on-the-release-critical-path-owner-direction-13-december-2026).
  For a pin or a release check, carry forward verified job-specific passes; do not make unrelated release-wide CI a
  prerequisite of an independent workstation check. Applicable merge gates still bind;
  leave pending redundant jobs running, track their results and disposition actual failures.
- **GitHub's macOS runners never hold a merge** (Louis, 18 November 2026: "Ignore GitHub flakey
  macOS runners! … it's never worth holding back for that").
  The gate lists such a job as *excepted*, never as validated.
  - *What it covers:* a macOS job that is queued, waiting for a runner, cancelled, timed out or
    failed in setup, before any project step ran. The PR merges once every other check run and
    equivalent pre-commit validation are green on the head.
  - *No waiting and no re-run:* don't wait for such a job or re-run it. Name it in the merge's
    squash message.
  - *Real failures still count:* a macOS job whose project steps ran and failed (class A or D,
    CI-INCIDENTS.md) is a real failure and holds the merge as usual.
- **The merge itself:** pass that SHA as `expectedHeadSha`, the merge tool's parameter. The tool
  silently drops a name it doesn't have, such as `sha`, and then nothing checks the head.
- **After the merge:** `python3 .github/coordination/coord.py head-sha --pr <n> --sha <sha> --merged` (from the repository root) must pass: the PR is
  merged, at exactly that head. A merge call that returned success is not a checked merge.

## Contribution terminality and recurring claims

A particular contribution can have a verified terminal disposition while its research claim stays open for future contributions. Keep four facts distinct: the claim's status, the exact contribution's merged/rejected/durable handoff disposition, release or transfer of exclusive reservation authority, and verified native custody. Do not close a recurring claim merely to release a reservation. Conversely, a successful merge alone is not proof that all work is preserved or that a session can be archived.

Use the ordinary exact-head finish/cancel/yield-review paths as applicable. When a recurring claim's merged head moved after `take-review`, the integration holder releases its own reservation with `finish-review ID --pr N --head MERGED-HEAD --session S`, from the same checkout instance: it still requires the exact merged head, the merge commit on origin/master and the recorded head as an ancestor, records `moved_head`, and leaves the claim open. Without `--session`, or from another instance, a wrong session or a parked lease, it refuses as before. If the holder is gone, record the exact PR/head/merge/hold tip and obstruction, and use the independent recovery work (#1816). The 2 December owner-directed release in [the recovery decision](../docs/journal/2026-12-02-contribution-terminality-recovery.md) is a one-off exact-tip exception, not prospective authority to rewrite holds. Independent recovery must remain evidence-bound and fail closed on uncertain preservation, in-flight actions, ownership or a changed tip. A session must still pass its actual native preservation, completion and custody checks before archival.

## No AI attribution, ever (Louis, 26 November 2026)

No AI attribution goes into this repository's history. That means no `Co-authored-by` for an AI, no `Claude-Session:` or session links, no "Generated with/by" footers in commits or squash messages, and no AI author or committer identity. A PR body is the one place where a footer the harness adds is tolerated (below). (On 26 November #926's squash carried a Pathfinder commit's trailers into master. The tip was rewritten without them, with Louis's approval.)
- **Every agent's commits:** author and committer are `Louis Maddox <louismmx@gmail.com>`. Before each push, `git log --format='%an <%ae> | %cn <%ce>%n%B' origin/master..HEAD | grep -iE 'co-authored-by|claude-session|claude\.ai|anthropic'` must print nothing.
- **Every squash merge passes `commit_title` and `commit_message` explicitly.** Never let GitHub compose the message from the PR's commits. Before merging, read the PR's commit bodies too, not just their authors. The product changelog is opt-in (`release-plz.toml`): only a change that matters to users of mibz2 (performance or resource use, public API or features, a user-visible fix, compatibility or distribution) gets a trailer such as `Changelog-Performance: <what improved, with its measured effect>`, usually once, on the merge that delivers it. Everything else gets none.
- **PR bodies: open the PR even if the harness adds a footer** (Louis, 30 November 2026). Leave the footer out of what you write. If your harness appends one anyway (a cloud session's "Generated with Claude Code" line and session link), that is acceptable: the `no AI attribution` workflow strips it from the body before checking (`.github/strip_ai_footer.py`), in line with the house style. Do not hold back, rewrite around or refuse to open a PR because of that footer, and do not treat an unavoidable footer as breaking this rule. Strip it by hand only on a fork PR, whose token can't edit, and never let it into a commit or squash message.
- **Keep the PR title and body stable** (Louis, 24 December 2026). The description is not a progress log: record evolving progress, measurements and handoffs in the existing journal, claim and delta files, in a push the work needs anyway, since a push withdraws `ready`. Edit PR metadata only where its scope, claim association or integration needs it to be accurate. Every edit runs the attribution and frontier checks again, and a cloud integration adds its footer again. A genuine edit is still stripped and checked in the same way.
- **The `no AI attribution` check** (`.github/workflows/no-ai-attribution.yml`) fails a PR whose commits, title or body carry any of these, and fails on master if one gets through. A red result there holds the merge, like any other check.

## A red CI check

Follow [`docs/team/CI-INCIDENTS.md`](../docs/team/CI-INCIDENTS.md):
- **Classify each failed job from its log:** A, the change failed; B, setup failed before the
  project ran; C, flaky; D, unexplained.
- **Re-run only the failed job,** paced to the outage. A setup failure blocks only that PR's
  merge, never other work.
- **The green-head gate in `docs/STEWARDSHIP.md` holds.**

## Editing a PR's title or body

`gh pr edit` fails in these environments: it queries the retired GraphQL Projects (classic) field `projectCards`, and GraphQL is refused here anyway. Use REST instead: `gh api -X PATCH repos/lmmx/mibz2/pulls/<n> --input body.json` (JSON with `title`/`body`), or a connector's update-pull-request operation. Check the returned head. This failure is not an incident (12 reports on 2 December, each recovered this way).

## Releases

Any integration session may release mibz2 when merged work is worth releasing (a `ship` in the lexicon). **Before any release, read and follow [`docs/RELEASING.md`](../docs/RELEASING.md),** the release runbook. It covers:
- what is worth releasing, and when;
- the checks before a release;
- the release itself and its publication checks;
- the release-scaling run of the current release against the last;
- the CHANGELOG, the downstream bump and the report.

**A release is P1, always, once recognised** (Louis, 27 November 2026). `frontier.py brief`, `status`
and `check` report "release due" whenever software has merged to master since the last tag and no
release claim is live. The first agent to see it opens `release-<version>` at priority 1, and an
agent takes it ahead of other work. Default-path changes accepted under their own PRs' rules make a
release worth preparing without a separate workstation run per change. Before publication, the
combined candidate must pass the i9 regression gate when default-path performance can change
(`docs/RELEASING.md` §3.5), as well as any required worker-count recalibration (§5c). A returned
bundle must be read and judged; a queued run or green CI alone is not a pass. A release is worth a delta.

**Release priority persists through blockers** (RELEASING §2a). Follow the shortest eligible dependency
through review, recalibration, queueing, result readback and publication before discretionary work.
A blocked or held release does not discharge this pressure. Qualify and publish the pinned candidate while development continues on master.
Use the reviewed existing harness if mechanical helpers are pending; never waive the release gate.
Resume on changed shared evidence, without requiring another maintainer instruction.

## Workstation recipes: one tarball back

Every `just` recipe the maintainer runs on their own machine and sends results back from:
- **Writes everything into one new directory per attempt,** never reused (`mkdir`, not
  `mkdir -p`, on a timestamped path), its own console log included:
  `exec > >(tee -a "$DIR/console.log") 2>&1` right after the directory is made. The
  maintainer runs the bare `just` command, with no `| tee`.
- **Writes nothing to the maintainer's home directory itself.** Results go in the checkout
  (`target/`). The workstation queue's logs and once-per-commit markers are state, under
  `${XDG_STATE_HOME:-~/.local/state}/mibz2/workstation/` (`logs/`, `ran/`);
  anything disposable is cache, under `${XDG_CACHE_HOME:-~/.cache}/mibz2/`.
- **Ends with `bash bench/bundle.sh "$DIR"`.** It packs the directory into one `DIR.tar.gz`
  beside it, leaving out symbolic links (a shared corpus) and files over 50 MB, and prints the
  path. The maintainer uploads that one file: the chat takes at most 5 files a message.
- **Is given to the maintainer as the git commands to get the branch and the `just` command,**
  nothing else. For a frozen recipe whose run is evidence, the command is
  `just submit <recipe>`. It runs the recipe unchanged, then archives the bundle on the
  `evidence` branch (RULES C5). Nothing needs uploading. If the submission fails, the bundle is
  kept and `just submit-bundle <tarball>` retries it without a rerun. Whoever takes the run's
  claim reads the bundle from the `evidence` branch at the commit its evidence receipt names,
  and checks its SHA-256.

**Responsive dispatch and cooperative demonstrations.** New runner instances default to a
60-second idle interval (`RUN_QUEUE_POLL`), refresh after every attempt and rotate repository
turns. Standalone waiters use `AWAIT_SUBMIT_POLL` (also 60 seconds). A pinned
`bench/cooperative/<recipe>.json` opts into the balanced demonstration driver described in
[the batch contract](../bench/cooperative/README.md). It yields only after archiving a complete
batch. A fresh recipe's first turn is admission and a pending attempt's turn is advancement, so fresh
arrivals cannot starve pending work; between batches the shortest declared estimate goes first, with a
pass-over bound, and pending attempts are rebuilt from their markers on restart (LIFECYCLE.md §6). Missing publication is
recovery, never retry authority. No running copied runner is updated by a repository merge.
Idle output reports changes, not polls: each entry's state (completed with evidence, failed
with its exit, ended without an evidence receipt, unended, attempted here without a published
receipt, held, not ready, runnable) is logged when first seen terminal and when it changes; an
unreadable origin once per reason and on recovery; and an `idle, nothing runnable:` count line
when the picture changes or every `RUN_QUEUE_HEARTBEAT` seconds (default 1800).
Legacy experiments and release qualification retain their complete atomic execution.

**A batch past its allowance with nothing waiting** (owner sign-off, 21 December 2026). A
cooperative batch is never interrupted at `batch_seconds`. When one runs past it, the batch
runner asks the queue runner, once and after measurement has ended, whether any other entry is
waiting for the machine. The runner passes each run the command for this as
`WORKSTATION_WAITING_PROBE` (`run-queue.sh --waiting-probe`). The probe reads every served
repository afresh, as at a boundary. Waiting means:
- a ready tag with no hold, at a pin not yet attempted;
- or another attempt's pending cooperative turn.

The asking attempt itself is left out. The probe starts without the runner's memory of this
run's refusals, so an entry refused this run still counts as waiting, which errs towards the
allowance. Another repository's waiting entries are counted, never named, because the answer is
published in the asking repository's evidence.
- **Nothing waiting:** the batch held the machine from no one. It is not marked `overran`, and
  its evidence counts as complete, a final bundle included.
- **Another entry waiting, or the answer unknown:** the allowance applies, as before. The batch
  is archived as partial evidence with `overran: true`, and the attempt ends. Unknown covers a
  probe that fails, an unreadable repository, and a run outside the queue runner, which has no
  probe.

Either way the batch row records an `allowance` object: `batch_seconds`, the batch's effort, the
answer (`none`, `waiting` or `unknown`) and the waiting entries. The cumulative
`budget_seconds` is a separate finite-spend bound, and this rule does not relax it. The rule
applies to attempts whose pin carries it: native runs use `bench/cooperative.py` at the
pin, and housed runs use the trusted copy. The overrun observer stays observational.

**Execution-duration observations.** A queue row may declare `expect=25m` (seconds,
minutes or hours, including fractional values). The waiter starts a cheap observer for the
active invocation, independent of blocked benchmark completion, at twice that estimate
(`WORKSTATION_OVERRUN_FACTOR`, default 2). A cooperative invocation uses the exact plan's
`batch_seconds`; waiting between yielded batches is not execution time. Missing or malformed
estimates remain unknown. The observer closes the machine lock and console descriptors,
runs in its own process group, and is stopped and joined on completion or yield. It never
interrupts, reruns, retags or scores the benchmark.

At the threshold it preserves one deterministic, sanitized report for that invocation and
threshold under the workstation's state directory and tries the existing guarded
`swarm.py incidents record` route at most three times. A configured repository-local Git
identity is required by that route. Failed publication stays explicitly unknown with the
local report retained; there is no fallback to the retired issue channel. The report names
recipe, full pin, start, expected and elapsed seconds; absent an exact stage observation,
execution versus finalisation remains unresolved. A marker written only when this exact
invocation returns distinguishes wrapper completion from pending receipt publication; its
exit code is not a scientific verdict. Receipt-based overdue and missing-evidence
roots point to owner-only inspection/publication recovery and create no recruitment supply.

**Terminal queue reconciliation.** `frontier.py workstation` keeps evidence presence separate
from readback. Only a final bundle naming the exact candidate plus a completed or
verdict-bearing delta's `evidence:` citation proposes removal. Other historical citations
remain preserved and can be reconciled into a delta; a missing citation is not a scientific
failure. Remove eligible queue rows in a batch, then use `run-signal.yml` with `signal=retire`
and space-separated `recipe@full-sha` pairs. The default-branch-only job repeats the common
readback check (`workstation --retire-check`), refuses queued or held recipes and commits
without branch provenance, and deletes only the specified tag value with a Git lease.
All normal signal and reconcile jobs share its concurrency group; newer ready pins survive
a stale retirement. The report command itself changes nothing. Re-read current state before
using an old list. Bare tags without evidence are inert, not execution supply.

**Console logger restoration.** A recipe that saves `exec 3>&1 4>&2` must restore
`exec 1>&3 2>&4` before waiting for its tee process and archiving. Restoring `4>&2`
leaves two writers on the logger pipe and can hang after a valid outcome. The regression
fixture keeps this failure separate from the benchmark verdict; frozen recipes and evidence
are never retimed merely to repair the wrapper.

**Workstation receipts: how a run is observed.** Nothing is posted to an issue and nothing is
addressed to anyone. Each attempt publishes small immutable JSON receipts beside the bundles on
the `evidence` branch, under `receipts/<recipe>/<UTC start>-<pin12>/` (`bench/receipt.sh`,
append-only, compare-and-swap pushes, never forced):
- `started.json`: the exact 40-hex pin, branch, args, start, host, the waiter's log path and,
  when the queue line declares `expect=<N><s|m|min|h>`, `expect_seconds`, `eta` and
  `overdue_at` (start + 2 × estimate);
- `evidence.json`: the archived bundle (run, path, evidence commit, SHA-256, outcome line);
- `ended.json`: the exit status and end time.
The queued path's waiter (`bench/await-submit.sh`, loaded from master) publishes start and end
for any pin, and turns an older pin's attempted notice into `evidence.json` after checking its
digest against the evidence branch, so a queued old pin does not post to the retired #145; a manual
`just submit` on a clean checkout publishes its own. Read them with `frontier.py workstation`
(running with ETA, overdue, failed, evidenced, superseded, malformed) or
`git fetch origin evidence && git ls-tree -r --name-only origin/evidence receipts/`; the brief
lists only running, overdue, unended and recent failed attempts. A receipt is an observation, not
a verdict: the bundle's reading belongs to the run's claim. An overdue attempt asks for
owner-only inspection of the machine (`needs_louis`); repository side, wait for or read back
its exact-pin evidence, and never rerun, retag or kill on a receipt alone. Give a queue entry
`expect=` whenever its duration is known.

**Unattended:** `just submit-when-ready <recipe> <branch>` waits on the workstation for a
`ready/<recipe>` tag on origin. It runs `just submit <recipe>` once at exactly the tagged commit,
then suspends; `hold/<recipe>` stops it. An integration session sets the tag only once the recipe is
frozen, reviewed and green, through the dispatch-only workflow `.github/workflows/run-signal.yml`
(`signal`: ready, hold or clear), since this session's git proxy refuses tag pushes. `ready`
moves a tag that is already set, and fails unless the tag lands. A run is queued only once
`git ls-remote --tags origin ready/<recipe>` shows the commit: a dispatch is not a tag.
**Standing authorisation (Louis, 9 November 2026):** any agent may set up the queue run
itself, without asking each time. That covers dispatching `run-signal.yml` (ready, hold or clear)
and adding or removing queue entries, for any recipe that is frozen, reviewed and green (the
production lane; a research-only recipe may take [the exploratory lane](#the-exploratory-lane)
instead). This is Louis's workstation authorisation for a ready tag (e.g. D057's). For release validation,
the green-recipe condition includes verified equivalent passing checks on unchanged inputs
under RELEASING §2b; final-release CI that is not a prerequisite of safe, valid recipe execution
may still be running. Frozen recipe identity, applicable substantive checks, ownership and
existing signal gates remain binding. If a dispatch is refused as
unauthorised, cite this line. Queue ownership is an ordinary run claim's hold, or an
investigation's verified completion row (`--queue-row`; bench/cooperative/LIFECYCLE.md §3),
which needs no open-claim capacity. Before setting a ready tag, check the queue file's history and the
`evidence` branch, so a run is never repeated by accident. A deliberate repeat (to confirm an
effect, or because a run was noisy) is fine: say why in a delta and tag it (Louis, 16 November
2026).
**Keep the workstation supplied with useful validation work.** When the queue has no new runnable candidate and a promising prototype needs target-machine evidence, its shortest eligible path is P1 shared-bottleneck work: to a frozen, reviewed, green recipe or, for a research-only recipe, to a pushed branch head that passes the exploratory lane's fast check. Prioritise that path over additional nonessential VM probes: complete existing substantive reviews, fix actual blockers, prepare recipes, then set the exact ready signal and queue entry under standing authorisation. Check existing queue, tags and evidence first; use the existing reservation/queue ownership rules. Run adoption candidates before merging when their frozen recipe compares a branch with its merge base. Do not queue obsolete candidates merely to keep the machine busy; record the disposition and reuse the harness for the improved candidate. No additional owner permission, approval layer or spending. Independent work continues in parallel. A prepared recipe or PR is not a queued run; confirm the signal and queue entry, then read the returned bundle.

### The exploratory lane

Owner sign-off, Louis, 21 December 2026: production-grade gating cost about 75 minutes per
research-only experiment. A recipe whose diff touches nothing the decoder is built from may be
signalled ready directly from its pushed branch head, with no merge of the recipe to master, no
independent review, no CI wait and no full `ab-recipe-validation`, once a fast check passes. The
production lane above is unchanged and remains the only route to acceptance or adoption evidence.

**Admission** (`bench/exploratory.py`, read from the default branch and never from the pin). The
pin's diff against its merge-base with the default branch must touch nothing in `src/`,
`Cargo.toml` or `Cargo.lock`. Also refused, because cargo reads them to build those sources: a
`Cargo.toml` or `Cargo.lock`, `build.rs`, `rust-toolchain(.toml)` or a `.cargo/` directory at any
depth. Both sides of a rename count. The pin must also carry the default branch's own copy of the
files the run executes from its checkout (`just submit`, the submit and receipt scripts, this rule;
`TRUSTED_PATHS` in `bench/exploratory.py`), so a branch that is stale on one of them rebases first
(the merge-base diff alone would pass a stale copy). `expect=` is required on the row. The recipe must be a `bench-*` recipe with its own
`validate-bench-*` recipe at the pin, and must not carry a cooperative plan
(`bench/cooperative/<recipe>.json`): batched, budgeted evidence stays in the production lane. A
pin refused here takes the production lane unchanged.

**The fast check** is the whole of what the lane checks: the recipe resolves (`just --show`) and
its own `validate-<recipe>` passes with each queue row's arguments. The Exploratory check
workflow runs it on the default branch's copy of the rule, in a job that can only read and keeps
no credentials, and a separate job sets `exploratory-ok/<recipe>/<pin>` once it passes. The
reconciler and the waiter read that tag; neither runs the candidate.

**The sequence.** (1) Push the branch. (2) In a queue-only PR (which waits for no CI), add the
row `<recipe> <branch> expect=<N>m pin=<40 hex> claim=<queue claim> lane=exploratory <what it
measures>`: the pin is the pushed head, `claim` is a workstation queue claim naming the recipe
(not an investigation, whose plan is cooperative), and the row carries no `pr=` or `review=`.
(3) Dispatch `exploratory-check.yml` with the recipe and the pin. (4) The next reconcile (a
dispatch of `run-signal.yml` with `signal: reconcile`, or at most 15 minutes) signals the row, or
`frontier.py brief` names the gate it failed (`exploratory-diff`, `exploratory-check`,
`exploratory-claim`, or a gate below). A manual `run-signal.yml` `ready` with `lane: exploratory`
applies the same rule and is refused for a recipe whose rows are not `lane=exploratory` (and a
production `ready` for a recipe whose rows are).

**Unchanged:** the claim's live, unreleased, exclusive hold and its flags and `needs_louis`, the
queue row on the default branch, release references, one signal per pin (the receipt tombstone),
holds, the one-run-at-a-time machine lock, housing, `expect=` and its overrun observer, the
cooperative time and budget caps, custody and the release's priority.

**Labelled everywhere.** The row's `lane=exploratory` is the label, read from the default
branch's queue by every script and never from the pin or the environment. The ready receipt tag
records `lane`; `started.json`, `ended.json` and `evidence.json` carry `"lane": "exploratory"`;
the archive goes to `exploratory/<recipe>/<stamp>.tar.gz` on the `evidence` branch, apart from
the recipe's own directory. **An exploratory run is never acceptance or adoption evidence:**
nothing in it qualifies a production change, a C6 registration or an adoption verdict. To
use its result that way, rerun the experiment through the production lane at a reviewed pin. That
pin must be a different commit: a run happens once per recipe and commit, and an exploratory
attempt at a pin consumes it (a deliberate repeat at the same commit is the manual dispatch with a
delta, as above). Its claim reads it as a lightweight exploratory record
([CAPABILITIES.md](CAPABILITIES.md)); `frontier.py workstation` and the brief mark it.

**The reset.** For a lane row the waiter, once the pin is admitted and before anything runs,
resets the checkout to a clean copy of the pin: tracked files restored, an unfinished merge or
rebase abandoned, every untracked file discarded, ignored or not. It does so again when the run
ends, whatever the outcome. Kept: `corpora/`, `windows/`, `prefix/` (data inputs, whether
directories or symlinks), a `target` that is itself a symlink, and otherwise only the bundles
`just submit` keeps for a retry (`target/<recipe>/*.tar.gz`). The rest of `target/`, the build
cache, is wiped, because an unreviewed recipe can write there what a production run would
consume: the cost is one rebuild after each exploratory run. Ignored root result files
(for example `/occupancy-*.json`) go with the rest; a recipe that needs one to survive must
archive it. Housed, corpora are mounted read-only, so a recipe cannot change them; run natively
it can alter the kept data inputs, so verify them before a production run follows. A hard kill (SIGKILL, power loss) skips the
post-run reset, so the next waiter's pre-run reset is what bounds the leftovers. A refusal resets nothing. A
file the run leaves behind is discarded rather than failing the run (production still fails it).
Housed, the host checkout is reset to the commit it already has, never to the pin. The queue
runner still refuses a dirty checkout when it starts, to protect uncommitted work, and counts
nothing an exploratory run leaves as the dirt it refuses further runs for.

**Readers.** `experiment_lifecycle.evidence_matches`/`evidence_state` and the archive readers in
`frontier.py` skip any attempt carrying a `lane` label and any bundle under `exploratory/`, so an
exploratory attempt neither completes a pin's evidence nor hides a production run still owed. The
ledger lists a pin whose newest attempt is exploratory as `consumed` (not occupied capacity). After
the run, remove the row by hand, then dispatch `run-signal.yml` with `signal: clear` for the
recipe so the next row can be signalled. A production queue-row grant for a recipe with any
exploratory receipts needs its usual confirm step. `TRUSTED_PATHS` is stale-branch protection:
a pin's recipe still runs arbitrary code, which the Trust paragraph covers.

**Trust.** The lane runs a pushed, unreviewed branch's recipe on the workstation, under the
requester's live hold. It narrows what that can change (the decoder's sources and manifests are
out of reach of the diff), not who may push; housing (above) contains it where the owner
configured it.

### Concurrent workstation submissions

Owner direction, 15 December 2026. A versioned release retains priority over independent
experiments. Keep the existing release rows first and place later release work before any
waiting research appends. No one may remove or change another holder's row. A completion
grant reserves only its reviewed recipe, under the shared admission epoch, for up to six
hours. The fresh queue remains the single input to the unchanged, locked runner.

1. Acquire or renew the investigation with `--queue-row RECIPE --pin SHA --pr N --review ID`
   under [LIFECYCLE §3](../bench/cooperative/LIFECYCLE.md#3-execution-authority). Check applicable
   CI, exact registration, source carry and the frozen budget. Use the reviewed branch tip.
   The release holder need not drop its lease. A broad queue maintenance lock still conflicts.
2. On a clean branch from fresh master, run
   `python3 frontier/tools/queue_rows.py --write PROGRAMME--SLUG=20m`, substituting the
   registered investigation and its expected duration. Additional arguments append other
   independently granted rows held by this checkout, in order. The command rechecks live
   grants, exact reviews, CI, tags, prior attempts, registration and budgets. It writes only
   the queue. `--preflight` performs the same checks without writing.
3. Test the queue, commit it alone and open a queue-only PR. Run the same command with
   `--check` on that exact commit immediately before the ordinary exact-head merge. If
   the base or another writer changes the queue, regenerate from fresh master with only
   outstanding grants. Preserve every existing line. Never resolve a concurrent append by
   replacing the file or reusing stale checks. Identical submissions already on master
   go to signal verification or readback. A different pin needs its own resolution.
4. Once the rows land, the run-signal reconciler treats each row (its `pin=`, `claim=`,
   `pr=` and `review=` columns) as a run request and sets its ready tag within minutes,
   under the request gates, with a receipt tag ([run-requests.md](../docs/ops/run-requests.md#queue-rows-are-requests)).
   Keep the grant live until then. Confirm from fresh master with the same arguments and
   `--confirm`, then renew without `--queue-row` or release. A row still unsignalled after
   20 minutes appears in `frontier.py brief` with its failing gate and fix: fix that gate,
   not the signal. `--before-signal` and a manual `run-signal.yml` dispatch remain for a
   row the reconciler cannot read; never retag an observed attempt. Keep release priority.
   Each investigation owns its original evidence, stop rule and readback. Refresh old
   clients before acquiring queue locks.

Prepared runs wait in the **workstation queue**, `bench/workstation-queue.txt`
An entry goes in only once nothing about it remains to be decided; a row that names a release
reference in `args=` pins it as `refs=<tag>@<commit>`, and no ready tag is issued until it is on origin there. One
command, `just workstation-queue`, runs every ready entry once, then suspends.
- **Several repositories, one runner:** the same runner serves every checkout listed in
  `${XDG_CONFIG_HOME:-~/.config}/workstation/repos` (one absolute path a line) or given with
  `--repo PATH`; with neither, this checkout alone. The repositories take turns, one run each.
  Each keeps its own queue, tags and evidence branch (the queue file's `# repo:` line), its
  receipts where it declares `# receipts: evidence` (another repository may still declare a
  `# channel: N` notice issue of its own), and its state under
  `${XDG_STATE_HOME:-~/.local/state}/<repo>/workstation/`.
- **One run at a time on the machine:** the runner, `just submit-when-ready` and `just submit`
  all hold an flock on `${XDG_STATE_HOME:-~/.local/state}/workstation/queue.lock`, and refuse
  while anything else holds it. Another repository's runner (wikidata-pq's) is kept apart only
  once it takes the same lock.
- **Housing (optional, owner-configured):** with `backend = podman` in
  `${XDG_CONFIG_HOME:-~/.config}/workstation/housing`, every experiment's pin code runs only in a
  rootless Podman container that sees the exact-pin source, its build and output directories,
  the toolchain and declared inputs, and nothing else (no network, capabilities or credentials;
  the owner's memory limit verified or dispatch refuses). Dispatch, locks, markers, receipts and
  submission stay host-side and come from the default branch. Refusals consume no attempt and
  never fall back to native. Deployment, configuration and trust boundary:
  [bench/podman/README.md](../bench/podman/README.md). A recipe meant to run housed must write
  only under `target/`, need no network, sudo or MSRs, and read corpora from `corpora/`.

`bench-team-size` and `bench-release-scaling` follow it; give any older recipe the same
shape when it is next used.

## Recipe validation: keys, reuse and the daily check

`ab-recipe-validation` (`.github/workflows/ab-recipe-validation.yml`, `bench/ab_recipe_ci.py`) keeps one guarantee: a signalled commit's recipe was validated against exactly the inputs at that commit. It no longer runs every `validate-bench-*` recipe serially.

- **Only live recipes.** A validator runs only when its recipe has a live (uncommented) row in `bench/workstation-queue.txt` at the commit. The signal and admit paths refuse a recipe without one.
- **Key (version one: conservative and static).** Per recipe, a hash of: its `validate-*` Justfile definition and every recipe it runs or depends on, the Justfile settings and assignments, `bench/cooperative/<recipe>.json`, the recipe's own live queue rows (`args=` and `refs=tag@commit` pins), the research directories its definition names, **all of `bench/`** (except the queue file and the plans, which are taken per recipe so that a queue row or another recipe's plan does not move every key, and the *unread* paths below), `examples/ab.rs`, `Cargo.lock`, `Cargo.toml`, `rust-toolchain.toml`, `bench/ab_recipe_ci.py`, `frontier/tools/experiment_lifecycle.py` (which `bench/cooperative.py` loads), the names in `frontier/tools/`, the workflow, and always the build inputs (`src/`, `benches/`, `examples/`, `tests/`, `build.rs`). It errs towards too much. Not hashed: anything outside the tree (a git tag or ref, a pinned commit's contents, the network, the runner image) and files a validator reads from research directories that neither its definition nor its entry names. The daily run covers both.
- **Unread paths.** `unread` in `bench/ab-validation-inputs.json` lists paths that no validator reads and that change often: the release chain's declaration, the recorded History runs, and the stage pages' data. A key takes only whether each `bench/` one exists. Any other file, a new one included, is hashed as before. The list is checked, not trusted: in every validation, on a pull request too, a run that opens, lists or looks for one, links to or renames a directory that holds one, or runs a git command that could take one's content or existence from the commit, fails with status `uncovered`, and no pass is stored. A git command counts as reading every one unless its options are known and its arguments show otherwise (`_git_touches`); the log names the command. Then take the path off the list, or name it in that recipe's own entry, whose key hashes it from then on. A pin whose inputs file has no such list keeps the key its manifest was written with. `.github/ci_scope.py` reads the same list, so a change to an unread research file does not select the decoder suite merely because a live recipe names its directory.
- **Narrowing later.** `python3 bench/ab_recipe_ci.py trace RECIPE [--write]` runs a validator under `strace` and lists the repository files it opened (stats and `git status` tree walks excluded). `--write` stores an explicit entry in `bench/ab-validation-inputs.json`, which replaces the static research directories and build flag for that recipe. Every real validation also traces and reports reads the key does not hash: a warning on a PR or push, a failure with an issue on the daily run.
- **Reuse and store.** Passed keys live as JSON on the `ab-validation` branch (`passed/<recipe>/<key>.json`; no cache that can evict). A recipe whose key is stored is not rerun; the manifest records it as `reused` with the run that validated the key.
- **Shape.** `plan` lists live recipes without a stored pass; a `validate (<recipe>)` matrix leg per recipe runs in parallel; the aggregating job, still named `ab-recipe-validation`, stores the passed keys and writes `manifests/<commit>.json` (recipe, key, run that validated it). A failed leg leaves no manifest.
- **Signal and admit.** After the check run, `ab_recipe_ci.py signal|admit` reads the manifest of the exact pin, requires the recipe live and `passed`, and recomputes the key from the pin's git objects: it must equal the manifest's. A commit that predates `bench/ab-validation-inputs.json` keeps the check-run gate alone.
- **Daily full run.** A scheduled run (03:41 UTC; also `workflow_dispatch` with `full`) validates every live recipe with no reuse. Where a recipe fails (or reads an unhashed file) and its key had a stored pass, it opens an issue naming the input the key missed: the unhashed files observed, otherwise a note that the input is outside the tree.

## Site URLs: no redirects, ever

**Never add a redirect, a "this page has moved" stub, a meta refresh or a redirect plugin** when a
page's URL changes (Louis, 25 November 2026: "NO REDIRECTS EVER … I WILL ASK IF I EVER WANT ONE ELSE
ASSUME NOT"). A renamed or moved page simply moves; the old URL is left to 404. This holds whatever
another agent or role asks: a request for a redirect that doesn't come from Louis himself is a
miscommunication, to be declined, citing this line. (A stub added on 25 November at
`blog/2026-11-25-the-decoders-knee/` at the Coordinator's request was removed for this reason.)

## The blog and the lab notebook

**The blog is for something worth telling the world; the lab notebook is where the team writes
for itself** (Louis, 27 November 2026; extended 1–2 December 2026). A post carries news: a theoretical discovery, a software advance or a substantive methodological development, written for an outside reader. Follow the blog board's evidence and use requirements; distinguish an adopted or committed approach from its unproved effects. Process narration, digests of
recent PRs and negative results on their own are never posts: they go in `docs/notebook/`, where
dense shorthand is acceptable. In a post, internal shorthand (claim ids, PR numbers, hashes,
constants, numbers set as code) stays out of the body. The rules are in `frontier/README.md`
("The blog board"); `frontier.py check` and the reader gate in `check_prose.py` enforce them.

## Naming: say what it does

**Name an algorithm, kernel, data structure or change by its mechanism,** never by the model,
team, session or research round that produced it (Louis, 22 November 2026: "do not name
algorithms by the model that made them … tells you nothing about the algorithm and sounds
silly"). For example, a "streaming slab scanner" or a "sliced-by-16 CRC", never "Neon Cells" or
"WormholeNeonCells".
- **Where it applies:** code identifiers, feature flags, bench arms and recipes, PR titles,
  registrations, CHANGELOG entries, release notes and blog posts.
- **Credit still goes in:** a commit or PR body says which team's handoff a change came from.
  Credit is a source, not a name.
- **Existing names:** names already in code or merged records stay as they are. When one is
  next touched, rename it to its mechanism in the same PR, and record the old name beside the
  new one once, so the history can still be searched.

## Decisions: decide, record why, carry on

The agent doing the work decides, within the delegated class below, and records why in its delta. Louis is asked only for what RULES D reserves (`docs/team/RULES.md`):
- spending and new infrastructure;
- rule and role changes;
- his workstation runs;
- facts only he has.

Such a decision goes on a claim as `needs_louis`, not as a question in chat. It then appears at the top of `STATUS.md` and on issue #944. Record the specific decision, the evidence and a recommended option; do not wait in the session. Continue independent eligible work under the active swarm instruction.

**Optimise and rescue before abandoning a promising direction (Louis, 27 November 2026).** A STOP/KILL is binding for the registered implementation and evidence, not a command to abandon the underlying computational advantage. When a correct prototype shows substantial component-level or oracle value but loses on total cost, actively price and optimise the expensive phase, eliminate redundant work, redesign, and remeasure under the same frozen bar. Do not declare a research line dead merely because its initial paid constructor is slow. Before shelving a substantial opportunity that still has credible headroom, obtain a cold constructive second perspective from another capable participant when available: expose the actual code, cost ledger, failed variants, remaining budget and a concrete question about improvement. Use shared claims/PRs and existing holds, not a coordinator, an approval queue or a request to Louis; the review is to generate better algorithms, not certify a verdict. If the next pass identifies a distinct plausible mechanism, implement the smallest discriminating change, preserve each attempt, and iterate as long as marginal expected benefit justifies the cost. Stop when the advantage itself is ruled out in scope, the measured feasible budget is exhausted, or independent reasoning and attempted improvements leave no credible next lever; say precisely why. No fixed number of iterations, no retries of an unchanged experiment to get a pass, no relaxing C2, no unbounded spend, no mandatory peer ceremony for ordinary negative results.

## Delegated as a class: design, acceptance, adoption

Louis delegated these as a class (RULES C6, 9 November 2026):
- experiment and bench design (workload, corpora, thread grid, method, repeats, evidence criteria, priorities);
- master's merge acceptance rule;
- adoption policy.

**Registrations:**
- **An adoption registration** (one that decides a production default, or a merge outside PERFORMANCE-POLICY.md) is frozen before its data, with one review by a different agent from its author.
- **Any other experiment** needs only its decision rule written down before its data (RULES C1a), in its claim, append-only investigation log or a registration file.
- **C2 is never relaxed** after the data is seen.

## Retired coordination machinery (history)

- **#145** (the compact30 channel, later the coordinator's message board and, until 2 December
  2026, the workstation's notice board) is closed and renamed as a read-only archive (issue
  #2393). Its comment ids stay valid citations for the evidence and verdicts they hold. Do not
  post on it or on any other general message board: coordination is claims, holds, PRs, deltas,
  flags and frontier state, and workstation observability is the receipts above. A comment that
  appears there after the cutover is an old producer's (a waiter started before the migration):
  read its evidence from the `evidence` branch as usual.
- **The role inboxes** (#160–#162, #222, #314, #346, #363) are closed.
- **`coord.py`'s routing commands and the `channel-routing` workflow** are removed; their code is
  in git history. **`coord.py head-sha`** stays, as the merge check.
- **`docs/team/`'s role specs, `MODE.md` and `PROTOCOL.md`** are history in `docs/team/archive/`.
- **compact30** (`docs/journal/compact30-channel/`) stays frozen history.

The reasons are in `docs/journal/2026-11-26-rhizome/` and the cross-readings beside it.
