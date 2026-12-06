# Finishing the coordinator removal: inventory and cutover (#2393)

The coordinator was abolished on 26 November 2026, but one part of it kept working. The
workstation posted every start, failure and evidence notice on PR #145, addressed
`TO: coordinator`. The PR's title and body still described compact30's role protocol, and
agents kept posting coordination there. This note records what was live, what changed, how the
cutover protects runs already in flight, and what is left on purpose as historical citation.
Claim: `retire-coordinator-channel`.

## What was live (producers and consumers)

| Item | What it did | Now |
|---|---|---|
| `bench/submit.sh` (`just submit`) | archived the bundle on `evidence`, then posted a `TO: coordinator` LOG with the marker `<!-- evidence: run sha256 -->` on the queue file's `# channel: 145` | archives the bundle as before, then publishes `receipts/<attempt>/evidence.json`; it posts only where a repository still declares its own `# channel:` (mibz2 declares none) |
| `bench/await-submit.sh` (the queue's waiter) | posted **Started:** and **Failed:** LOGs to #145 | publishes `started.json` (exact pin, branch, args, host, log, `expect_seconds`, `eta`, `overdue_at`) and `ended.json` (exit, end); for an older pin, a stand-in for `gh` captures that pin's own submit.sh notice and turns it into `evidence.json` after checking its digest against the evidence branch |
| `.just/submit.just` | refused to run without `gh` signed in | a manual run on a clean checkout publishes its own started, evidence and ended receipts; `gh` is not needed |
| `bench/workstation-queue.txt` | `# channel: 145`; "the coordinator maintains this file" | `# receipts: evidence`; any participant maintains it under the standing queue authorisation; `expect=` documented |
| queue metadata lookup | the checkout's copy first, then master's, key by key | master's copy when it has one, else the checkout's, never a mix. A checkout left at an old pin can no longer bring `# channel: 145` back |
| `.github/workflows/channel-routing.yml` | ran on every comment, flagged misrouted role messages on #145 | removed |
| `.github/coordination/coord.py` | route, verify, check, audit, warn for #145 and the inboxes; `head-sha` | `head-sha` only (unchanged interface); routing tests and fixtures removed |
| `frontier.py workstation` | "Physical workstation state: unknown" | a "Workstation receipts" section: running with ETA, overdue, unended, failed, evidenced, superseded, malformed |
| `frontier.py brief` | nothing about running work | a short Workstation section, shown only when an attempt is running, overdue, unended, malformed or recently failed |
| RULES, OWNERSHIP, PERFORMANCE-POLICY, STEWARDSHIP, RELEASING, CI-INCIDENTS, ACQUISITION-FIRST, research charter, team README | operative "the Coordinator decides/merges/reviews"; #145 as the notice and LOG channel; E2 transcription | migrated by meaning (owner decision, `docs/journal/decisions.md`, 2 December 2026); #1065 adopted with its review's corrections |
| OPERATIONS.md | "#145 stays only as the workstation's evidence noticeboard" | receipts procedure; #145 retired and closed |
| blog, 26 November post | said every coordinator function had moved into files | true once this lands, so the post is unchanged. A dated update paragraph was drafted, but touching the post makes CI gate its pre-existing inline-code density (37.4 per 1,000 words, over 25) |

The release tooling is unchanged except for one test. `bench/release_preflight.py` still lists
`channel-routing.yml` among the check-only workflows, so deleting that workflow classifies as
metadata and does not disturb the v0.5.24 repair. Its fixture test now skips a listed workflow
that no longer exists.

## Cutover and in-flight safety

- `bench/run-queue.sh` loads the waiter from origin's default branch on every pass. The
  first pass after this merge therefore publishes receipts, whatever pin it runs. A waiter that
  was already running when the merge landed (it runs from a copy) may still post its last notice
  on #145. Commenting on a closed PR still works, so no evidence is lost. The bundle is archived
  on `evidence` either way, and the frontier reads bundles from there, as it already did.
- A manual `just submit` from a checkout older than this merge uses that checkout's own scripts,
  so it may post on #145 once. Updating the checkout ends that.
- In-flight evidence at the cutover: the last workstation notices on #145 were
  `release-preflight/20261202T220240Z` (sha256 `43dbdf76…817c`, archived at evidence
  `4550a447`) and its waiter's Failed notice. Both bundles were already read by the release
  claim. Nothing else was running.
- #145's comments stay where they are. It is renamed and closed as an archive, and its body
  points here. Its comment ids remain citations in source, recipes, journals and the blog.

## Kept on purpose (historical citations, not dependencies)

- `#145 LOG/QUEUED/REVIEW <id>` citations in `src/`, `.just/bench.just`, `Cargo.toml`,
  `.github/workflows/test.yml` comments, `docs/journal/`, `docs/notebook/`, `frontier/deltas/`,
  research data and published posts. These cite frozen rules and verdicts.
- Provenance lines such as "set by Louis … in the Coordinator's session", RULES' amendment log
  and M3 row, the dated research-charter launches, and `docs/team/archive/`.
- `frontier/claims/preflight-check-only-workflows.toml` names `channel-routing.yml` in its
  frozen question.
- Test stand-ins print `…/pull/145#issuecomment-1` as a fake `gh` URL. These cover repositories
  that still declare a notice issue.
- The closed role inboxes (#160–#162, #222, #314, #346, #363), already closed on 26 November.

## Interaction with #2253 (workstation-duration-pressure)

#2253 is reviewed but unmerged, and blocked by a live hold until about 03:34Z. It adds an
on-machine overrun watcher and a `workstation_runs` reader. That reader classifies runs from
#145's Started/Failed notices, and the watcher falls back to a #145 LOG. Once this lands,
#2253 needs master merged in (conflicts in `bench/await-submit.sh` and
`frontier/tools/frontier.py`). Its reader should then take its inputs from
`frontier/tools/workstation_receipts.py`, which already carries `expect=`, `eta` and
`overdue_at` from the same queue column. Its channel fallback should keep the report local
instead, since mibz2's queue declares no channel. The receipts implement the same `expect=`
syntax, so its queue lines need no change.
