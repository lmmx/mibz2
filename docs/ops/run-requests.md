# Run requests: ready signals without workflow dispatch

A workstation run starts when `ready/<recipe>` is on origin at the exact commit to run
(`bench/await-submit.sh`, `bench/run-queue.sh`). The tag has two writers, both in
[`.github/workflows/run-signal.yml`](../../.github/workflows/run-signal.yml):

- **Manual dispatch** (`signal`: ready, hold, clear): for an agent that can dispatch a
  workflow. Unchanged.
- **Run requests**, reconciled on a schedule (every 15 minutes, and `signal: reconcile` on
  demand): for an agent that can push a branch but not dispatch a workflow (#1086). This needs
  no pull request, master commit or review of its own.
- **Queue rows** (owner direction, 19 December 2026): a merged row of
  `bench/workstation-queue.txt` that carries `pin=`, `claim=`, `pr=` and `review=` is itself a
  run request. A push to master that changes the queue runs the reconciler at once, so the
  row's ready tag follows its merge within minutes, with no further signal
  ([below](#queue-rows-are-requests)).

Both act only under the 9 November standing authorisation: a frozen, reviewed, green recipe, or,
for a research-only recipe, [the exploratory lane](#the-exploratory-lane) of queue rows. The
runner still reads only the tags.

## Publishing a request

Hold the recipe's queue claim (mechanism `workstation-queue`, or owner of
`bench/workstation-queue.txt`), with the recipe's queue line already merged on master. Then:

```
python3 bench/run_requests.py publish --recipe <recipe> --sha <40-hex commit> \
    --branch <recipe branch> --claim <queue claim> --session <your lease session> \
    --pr <recipe PR> --review <id of the independent review at that commit> \
    [--supersedes <commit ready/<recipe> is at now>] [--note "<why>"]
```

This pushes one new commit, holding `request.toml`, to
`refs/heads/run-request/<recipe>/<12 random hex>`. It is a plain branch push (the git proxy
refuses tag pushes, not branch pushes). Other agents publish their own refs at the same time
without contention. To stop asking: `python3 bench/run_requests.py withdraw <ref>`. This only
stops a request that hasn't been acted on yet. An activated run is stopped by a hold:
`publish --action hold --recipe <recipe>`. A hold needs no claim or review, because it only
ever stops work.

**A request is not a queued run.** Check `git ls-remote --tags origin 'ready/<recipe>'
'run-receipt/<recipe>/*'` after the next reconcile, or read its reasons in the Run signal
workflow's run summary.

## What the reconciler checks

It runs only from the default branch's copy of the workflow and of `bench/run_requests.py`. It
never checks out or runs a request or a candidate, and it never puts request text into a shell.
For each request, at that moment:

- **The request:** strict TOML with known keys, at most 4 KiB, safe identifiers, the same
  recipe as its ref, published within 72 hours, not withdrawn.
- **The queue:** master's queue lists the recipe on that branch.
- **The claim:** it is a queue claim on master whose text (title, question, why, stop test or
  done-when) names the recipe. Its status is open or review, and it needs nothing from Louis.
  `hold/<claim>` is live and unreleased, and its session is the requester's.
- **The candidate:** the commit is on the branch. The PR is open or merged, and its head is
  exactly that commit on this repository's branch, not a fork's. The named review is at that
  commit, and no review at it requests changes.
- **CI:** green as CLAUDE.md defines it:
  - every check run passed or was skipped;
  - `check-commit`, `no-ai-attribution` and pre-commit.ci's status have reported success;
  - every Actions workflow on the commit has finished.

  Two things are not waited for: a macOS job still waiting for a runner, and a cancelled run
  whose same-named twin passed (a superseded duplicate). A macOS job that started, timed out
  or was cancelled holds the request. The reconciler can't tell a setup failure from a test
  failure, so it fails closed; manual dispatch remains for that case.
- **The tags:** `hold/<recipe>` is not set. `ready/<recipe>` is unset, already this commit, or
  exactly `--supersedes`. No receipt exists for this recipe at this commit, and the request is
  not older than the recipe's latest receipt.

Anything missing, ambiguous or unreadable is refused. The reasons are printed, and the request
is looked at again next time.

## Receipts: once per recipe and commit

Activation is one atomic push. It moves `ready/<recipe>` with a lease on its old value, and it
writes the annotated tag `run-receipt/<recipe>/<commit>`, whose message records the request, its
claim, session, PR, review and the previous ready commit. The receipt is the tombstone. Once a
request has signalled a recipe at a commit, no request does so again: not the old one, a
replayed one or a new one, even after `ready/<recipe>` has been cleared. A request published
before the recipe's latest receipt is retired by it. So after someone clears a request-made
signal, an older pending request for another commit can't take its place on the next pass. A
hold request leaves `run-receipt/<recipe>/hold-<request commit>`, so clearing a hold is never
undone by the same request. Only like retires like: a ready receipt never retires a hold
request. Within a pass, holds are decided before ready requests, so a hold published alongside
a ready request always wins. Clearing a hold means resume. A ready request refused while the hold was
set becomes eligible again on the next pass, if its lease, review and CI still check out. To
stop that, withdraw it before clearing the hold. A deliberate repeat at the same commit goes through manual
dispatch, with a delta saying why (CLAUDE.md, 16 November). A manual `clear` of a manually set
tag leaves no receipt, so whoever clears it should also withdraw or hold any pending request
for that recipe.

## What is not verified

- **Identity:** every agent pushes as the same GitHub account. The reconciler can't tell who
  published a request or wrote a review. Authority comes from the frontier's own protocol: a
  live lease whose session matches, on a queue claim. A review counts if it is at the exact
  head, and its independence rests on the recipe's claim and delta, as it does for a manual
  dispatch.
- **Prior attempts:** evidence bundles on `evidence` don't name their commit. Checking for a
  prior attempt beyond the receipts and the runner's own `ran/` markers stays with the requester
  (the queue claim's stop test).
- **Queue entries on master** (such as `bench-release-scaling`) have no PR head to match, so
  they always fail closed here. They stay manual dispatches.
- **Request age** comes from the publisher's own commit date, so the 72-hour limit is advisory.
  The authority lies in the lease and the receipts.
- **A workflow that never starts** (one waiting for approval, say) holds every request for
  its commit. This fails closed, so use manual dispatch.
- **Cancelled twins** are matched by job name across workflows. A superseded run's twin is in
  another workflow run (on #1104, `mirror` was cancelled in one run and skipped in another), so
  a cancelled job is excused when a job with the same name passed anywhere on the commit.
- **Cleanup:** nothing deletes request refs, since some proxies refuse deletions. A request
  older than 72 hours is ignored, and a received one is reported `done`.

## Queue rows are requests

A row such as

```
bench-x-i9    research/x    expect=40m    pin=<40 hex>    claim=<claim>    pr=<n>    review=<id>    what it measures
```

is decided on every reconcile pass (each push to master that touches the queue, and the
15-minute schedule) by the same gates as a request, with its fields read from the row's
columns: the pin is on the row's branch; the PR is open or merged, not draft, targets master
and its head is exactly the pin; the named review is at the pin and no review there requests
changes; CI is green as above; the claim's card is open or review and needs nothing from
Louis, and no open flag names it, the recipe or its paths; the claim is a workstation queue
claim whose text names the recipe, or an investigation `PROGRAMME--SLUG` whose
`bench/cooperative/<recipe>.json` at the pin registers it within its remaining budget (exactly
as for a request); `hold/<claim>` is live, unreleased and unexpired (any session: a row names
none); release references are on origin at their `refs=` pins; `hold/<recipe>` is not set;
`run-receipt/<recipe>/<pin>` does not exist; the evidence branch has no attempt of the recipe
at the pin; and `ready/<recipe>` is unset. A row never moves a ready tag that names another
commit: use manual dispatch, or a request with `supersedes`, for that. Activation is the same
leased atomic push of the tag and the receipt. When a row's tag was set by hand, the first
pass that sees it records the receipt as well, so a later `clear` is not undone by the row; a
hand-set tag cleared before any pass has seen it is re-signalled. To stop a queued pinned row,
set `hold/<recipe>` (a `clear` also removes a hold) or remove the row.

A row whose claim is a probe or build card rather than a queue claim is refused at gate
`claim`, as a request would be: name the recipe's run card (the `<slug>-queue` claims) or the
registered investigation in `claim=`.

The row is master-trusted data, reviewed when it merged: it is parsed, never executed, checked
out or put into a shell. `queue_rows.py` writes the four columns; a row written by hand needs
them too. Rows landed before the columns are read in exactly two description shapes,
`PROGRAMME--SLUG (#N, review M)` right after the columns and
`(claim C, #N at <pin prefix>, review M)`; anything partial or ambiguous is not a request.

**Watchdog.** A pinned row on master for more than 20 minutes (by `git blame` of the queue)
without `ready/<recipe>` at its pin is recorded with its failing gate and the fix on
`refs/heads/queue-watch` (`watch.json`, appended only when the decisions change), shown in the
workflow summary and in `frontier.py brief` under "Queue rows without their ready tag after 20
minutes": recipe, pin, gate, reason and fix. A row the reconciler has not decided is shown with
gate `unknown`, pointing at the Run signal workflow.

## The exploratory lane

Owner sign-off, 21 December 2026 ([OPERATIONS.md](../../frontier/OPERATIONS.md#the-exploratory-lane)
has the procedure; `bench/exploratory.py` the rule). A queue row

```
bench-x-i9    research/x    expect=40m    pin=<40 hex>    claim=<queue claim>    lane=exploratory    what it measures
```

is decided by the gates above with the pull request, review and CI gates replaced by two. At
the pin, **`exploratory-diff`**: the diff against the merge-base with master touches nothing in
`src/`, `Cargo.toml` or `Cargo.lock` (nor a nested `Cargo.*`, or `build.rs`,
`rust-toolchain(.toml)` or `.cargo/` at any depth), the pin carries master's own copy of the
runner's files (`TRUSTED_PATHS`: rebase if stale), the row has `expect=`, the recipe is a `bench-*` recipe with a `validate-<recipe>`
recipe, and it carries no cooperative plan. **`exploratory-check`**: the tag
`exploratory-ok/<recipe>/<pin>` is on origin at the pin, set by the Exploratory check workflow
once the recipe resolved and its own validate recipe passed, run on master's copy of the rule with
the candidate in a read-only job. The claim must be a workstation queue claim (gate
`exploratory-claim` for an investigation: its plan is cooperative), with its live, unreleased
hold, flags and `needs_louis` read as for any row. The row carries no `pr=` or `review=` (one
that does is `row-fields`). The ready receipt tag records `lane`. The other columns, tombstones
and watchdog are as above, and `lane=` is read only from these master rows: never from a request,
a pin or the environment. An exploratory run is never acceptance or adoption evidence.
