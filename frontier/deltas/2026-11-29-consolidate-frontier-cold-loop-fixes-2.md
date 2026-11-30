claim: frontier-cold-loop-fixes
by: claude-code
outcome: done
evidence: master 67389e87 re-probed in a private bare clone (nothing pushed to lmmx/mibz2); frontier/claims/frontier-cold-loop-fixes.toml
**What was asked:** take one. Every P1/P2 claim was held or path-blocked: release-0-5-20 freshly held, the three `frontier.py` claims behind #1599's live integration hold, the RSS trims behind plan-schedule's `src/parallel.rs`. A sibling won the consolidation of the duplicate pair takeable-honours-live-holds / brief-take-path-conflicts a minute before me, so I took this idea, flagged "premise changed" because #1562 edited `frontier.py` after this morning's narrowing.
**What I found:** the premise change does not touch scope. #1562 (producer/integrator by checkout instance) added instance checks only; every one of the 11 defects reproduces unchanged:
- F1 `--help` exits 2; M5 `--help` line 16 and README step 4 still list `mark --status open|idea|done|dropped|blocked`, no `review`.
- B5 `claim` and `mark` with no id: `IndexError: list index out of range`.
- F2 bare `brief` offers explore/synthesise; `brief --can shell,rust,repo-write` drops them (they need `long-context`).
- M1+M2 `claim explore --bogus 1` with no `--by` acquires, `holder = "unknown"`.
- F3 a second `release` prints "released" and pushes a third commit (2 -> 3).
- M4 `verify` after `release`: "has lapsed: re-claim it".
- F4 `verify`/`release` without `--session`: "not held by session None".
- B3 `mark --status review --pr 999` writes `status = "review"` and no `pr`.
- B4 `check` still compares `resolved_by` with the flag's own `by:` (frontier.py ~3423).
**What changed:** a dated re-confirmation paragraph at the head of the claim's question naming the new lock order. Stop test untouched; status stays `idea`. No tooling edits (the file is held).
**What's next:** after #1599 releases `frontier.py`, the three queued claims on that file go first; then admit this one and port the 11 fixes item by item (B4 still needs the flag-author design choice recorded in the earlier delta).
**Incidents:** none
**Utility:** 1 | stops the premise-changed prompt from re-attracting a re-audit; fixes nothing itself.
**Friction:** first `claim --consolidate` failed on an unset repository-local git identity, second lost the admission-epoch CAS to a sibling; the third acquired.
**Retain obligations:** 6dc65e048cf5 | re-probed after #1562's premise change: all 11 defects still present, scope unchanged.
