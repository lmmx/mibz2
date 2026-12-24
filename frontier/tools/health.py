#!/usr/bin/env python3
"""Swarm health observatory: one read-only, versioned snapshot of the six regulatory mechanisms.

An instrument of observation, not a regulator (docs/journal/2026-12-13-swarm-health-observatory.md).
It reads the structured observations the swarm's own mechanisms already compute and reports,
for each, whether it shows healthy operation, legitimate regulation, unresolved obstruction,
unknown observations or a stale source:

- CODE RED: pressure_relief's sensed recovery frontier (alarms, eligible and blocked roots);
- Incidents: swarm.py's incident reader, both master and the off-master record branch;
- Flags: frontier.py's open flags, with the claims they hold;
- Workstation supply: frontier.py's replenishment pressure, queue state and receipts;
- Convergence: convergence.py's sensed chains;
- Sensate flow: admission occupancy, swarm.py's regulatory frontier, flux/pulse flow state and
  the integration flow (pending against recently completed).

It never acquires, assigns, reprioritises, launches or edits anything. It writes only the files
it is asked to write (`--out`), and nothing it publishes is read by any regulatory mechanism.
Absence of a warning is health only when the observation behind it was complete.

Usage:
  health.py [--json]                             # live snapshot to stdout (summary or JSON)
  health.py --out DIR [--history DIR]            # publication bundle, updating history in DIR
The pure core (`assess_*`, `assemble`, `apply_history`) takes plain dicts; tests/test_health.py
feeds it fixtures, including the December admission-cap pathology.
"""

from __future__ import annotations

import argparse
import contextlib
import datetime as dt
import importlib.util
import json
import os
import pathlib
import re
import statistics
import subprocess
import sys
import time

SCHEMA = "mibz2.swarm-health/1"
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
REPO_ROOT = ROOT.parent
REPO = "lmmx/mibz2"
GH = f"https://github.com/{REPO}"

STATES = ("healthy", "regulating", "obstructed", "unknown", "stale")
SEVERITY = {"healthy": 0, "regulating": 1, "stale": 2, "unknown": 2, "obstructed": 3}
COLOURS = {
    "healthy": "brightgreen",
    "regulating": "blue",
    "obstructed": "red",
    "unknown": "lightgrey",
    "stale": "orange",
}
MECHANISMS = (
    (
        "code-red",
        "CODE RED",
        "Integration obstructions: unresolved PRs with failed checks, "
        "lineage mismatches, conflicts or impossible acquisition paths",
    ),
    (
        "incidents",
        "Incidents",
        "Reported failures of the harness, tools, integration or protocol, "
        "and whether each has been reviewed",
    ),
    (
        "flags",
        "Flags",
        "Evidence-backed objections that hold their scope until a different agent resolves them",
    ),
    (
        "workstation",
        "Workstation supply",
        "Whether useful physical validation reaches the i9 workstation queue and returns evidence",
    ),
    (
        "convergence",
        "Convergence",
        "Whether mature results move to a disposition, or are passed "
        "over, re-pinned or buried in follow-ons",
    ),
    (
        "flow",
        "Sensate flow",
        "Admission occupancy, regulatory demand, recruitment flow and integration throughput",
    ),
)
EXPECTED_INTERVAL_MINUTES = 30
STALE_AFTER_MINUTES = 120
RECURRING_INCIDENTS = 5  # reports of one kind in 7 days that make a recurrence visible
INCIDENT_REVIEW_HOURS = 24  # an unreviewed report older than this: the review loop is not closing
FLAG_OVERDUE_DAYS = 7  # an open flag on live work older than this: undispositioned
STERILE_HOURS = 12  # a condition observed this long ...
STERILE_RECORDS = 3  # ... while this many administrative records were added
EPISODE_RETENTION_DAYS = 90
UNOBSERVED_CLOSE_HOURS = 24  # an open episode unseen this long in partial observations ends
# The sensor code each mechanism's reading depends on, besides health.py itself. When one of
# these changes, a condition that vanishes at that observation may have been reclassified
# rather than relieved, so its ending is recorded as unverified.
SENSOR_FILES = {
    "code-red": ("frontier/tools/pressure_relief.py", "frontier/tools/frontier.py"),
    "incidents": ("frontier/tools/swarm.py",),
    "flags": ("frontier/tools/frontier.py",),
    "workstation": ("frontier/tools/frontier.py",),
    "convergence": ("frontier/tools/convergence.py", "frontier/tools/frontier.py"),
    "flow": ("frontier/tools/swarm.py", "frontier/tools/frontier.py"),
}
GENERATOR_FILE = "frontier/tools/health.py"
RECENT_HOURS = 6  # integration throughput window


def _t(value):
    if value is None:
        return None
    if isinstance(value, dt.datetime):
        return value if value.tzinfo else value.replace(tzinfo=dt.timezone.utc)
    s = str(value).strip().replace("Z", "+00:00")
    try:
        t = dt.datetime.fromisoformat(s)
    except ValueError:
        return None
    return t if t.tzinfo else t.replace(tzinfo=dt.timezone.utc)


def iso(t):
    return t.astimezone(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ") if t else None


def hours(a, b):
    a, b = _t(a), _t(b)
    if a is None or b is None:
        return None
    return round((b - a).total_seconds() / 3600.0, 1)


def worst(states):
    states = [s for s in states if s]
    return max(states, key=lambda s: SEVERITY[s]) if states else "unknown"


def link(label, url):
    return {"label": label, "url": url}


def pr_url(n):
    return f"{GH}/pull/{n}"


def blob(path, ref="master"):
    return f"{GH}/blob/{ref}/{path}"


def condition(
    key,
    state,
    summary,
    *,
    cause="",
    affected=(),
    evidence=(),
    remedy=None,
    since=None,
    since_basis=None,
    relief="",
):
    return {
        "key": key,
        "state": state,
        "cause": cause,
        "summary": summary,
        "affected": list(affected),
        "evidence": list(evidence),
        "remedy": remedy or {"takeable": None, "action": "", "how": ""},
        "since": since,
        "since_basis": since_basis,
        "relief": relief,
    }


def mechanism(
    mid,
    *,
    state,
    summary,
    conditions=(),
    completeness="complete",
    issues=(),
    metrics=None,
    relief="",
    sources=(),
):
    name, meaning = next((n, m) for i, n, m in MECHANISMS if i == mid)
    return {
        "id": mid,
        "name": name,
        "meaning": meaning,
        "state": state,
        "summary": summary,
        "completeness": completeness,
        "issues": list(issues),
        "metrics": metrics or {},
        "conditions": list(conditions),
        "relief": relief,
        "sources": list(sources),
    }


def unavailable(mid, error, sources=()):
    """A mechanism whose observation failed: unknown, never healthy."""
    return mechanism(
        mid,
        state="unknown",
        completeness="unavailable",
        issues=[error],
        summary=f"Observation unavailable: {error}. This is not a clear reading.",
        sources=sources,
    )


def _settle(mid, conds, completeness, issues, *, clear, metrics=None, relief="", sources=()):
    """Mechanism state from its conditions: obstruction wins even when partial; with no
    pathology, a partial observation is unknown, not healthy. A condition the sensor could
    not fully observe makes the observation partial, whatever the sensor's own issues say."""
    issues = list(issues)
    unseen = sum(1 for c in conds if c["state"] == "unknown")
    if unseen and completeness == "complete":
        completeness = "partial"
        issues.append(f"{unseen} condition(s) could not be fully observed")
    if any(c["state"] == "obstructed" for c in conds):
        state = "obstructed"
    elif completeness != "complete":
        state = "unknown"
    elif any(c["state"] == "regulating" for c in conds):
        state = "regulating"
    elif any(c["state"] == "stale" for c in conds):
        state = "stale"
    else:
        state = "healthy"
    counts = {s: sum(1 for c in conds if c["state"] == s) for s in STATES}
    if state == "healthy":
        summary = clear
    elif state == "unknown":
        summary = "No pathology seen in a partial observation; that is not health: " + "; ".join(
            issues[:2]
        )
    else:
        parts = [
            f"{counts[s]} {s}"
            for s in ("obstructed", "regulating", "unknown", "stale")
            if counts[s]
        ]
        lead = next(c["summary"] for c in sorted(conds, key=lambda c: -SEVERITY[c["state"]]))
        summary = f"{', '.join(parts)}. {lead}"
    return mechanism(
        mid,
        state=state,
        summary=summary,
        conditions=conds,
        completeness=completeness,
        issues=issues,
        metrics=metrics or {},
        relief=relief,
        sources=sources,
    )


# ---------------------------------------------------------------- CODE RED

CAUSES = (
    (r"not on master", "registration-lineage", "the PR's claim is not registered on master"),
    (
        r"reservation belongs to a different PR",
        "reservation-lineage",
        "the PR's reservation belongs to another PR",
    ),
    (r"terminal check failure", "check-failure", "a terminal check failed at the exact head"),
    (
        r"not admitted|admission route unknown|max_open_claims|open-claim",
        "admission",
        "the PR's claim is not admitted and no admission route is observed",
    ),
    (r"ancestry unknown", "ancestry-unknown", "producer-base ancestry could not be verified"),
    (r"merge conflict", "merge-conflict", "a verified merge conflict"),
    (r"differs from review pointer", "review-lineage", "review pointers disagree with the PR"),
)


UNOBSERVED = re.compile(r"was not observed|ancestry unknown|unknown eligibility")


def classify_cause(reason):
    for pattern, cid, words in CAUSES:
        if re.search(pattern, reason or ""):
            return cid, words
    return "other", "another obstruction"


def assess_code_red(obs):
    src = [
        link(
            "CODE RED rule", blob("frontier/README.md") + "#the-loop-autonomous-work-towards-10-gbs"
        ),
        link("Sensor: pressure_relief.py", blob("frontier/tools/pressure_relief.py")),
    ]
    if not obs.get("ok"):
        return unavailable("code-red", obs.get("error") or "recovery sensor failed", src)
    prs = obs.get("prs") or {}
    eligible = obs.get("eligible") or {}
    programmes = set(obs.get("programmes") or ())
    conds = []
    by_cause = {}
    for key, reasons in sorted((obs.get("alarms") or {}).items()):
        _, n, head = key.split(":", 2)
        n = int(n)
        why = "; ".join(sorted({r for _, r in reasons}))
        cause, words = classify_cause(why)
        roots = {r for r, _ in reasons}
        remedies = sorted(k for k, origins in eligible.items() if roots & set(origins))
        action = obs.get("actions", {}).get(key, {})
        external = action.get("state") in ("external", "held", "unknown")
        info = prs.get(n) or prs.get(str(n)) or {}
        state = "obstructed"
        note = ""
        header = info.get("claim") or ""
        if UNOBSERVED.search(why) and cause in ("admission", "ancestry-unknown"):
            # The sensor did not see what it needed (bounded scan, unread ancestry): the
            # swarm's brief still counts it as CODE RED, but the observation is incomplete.
            state, cause = "unknown", f"{cause}-unobserved"
        elif cause == "registration-lineage" and header.split("--")[0] in programmes:
            cause = "investigation-lineage"
            known = obs.get("known_defects", {}).get("investigation-pr-recovery")
            note = (
                " Programme investigations have no claim card by design (CAPABILITIES.md), "
                "so the recovery sensor cannot classify this PR; that sensor defect is "
                "recorded in claim investigation-pr-recovery"
                + (f" (status {known})" if known else "")
                + ". The PR is nonetheless "
                "unintegrated and no remedy is advertised."
            )
        by_cause[cause] = by_cause.get(cause, 0) + 1
        conds.append(
            condition(
                # One episode per PR: a change of cause is the same unrelieved PR.
                f"code-red:pr:{n}",
                state,
                f"PR #{n} ({info.get('title', 'title unknown')}): {why}.{note}",
                cause=cause,
                affected=[f"#{n}"] + ([info["claim"]] if info.get("claim") else []),
                evidence=[link(f"PR #{n} at {head[:12]}", pr_url(n))]
                + (
                    [link(f"claim {header}", blob(f"frontier/claims/{header}.toml"))]
                    if header and cause != "investigation-lineage"
                    else []
                )
                + (
                    [
                        link(
                            "sensor defect: investigation-pr-recovery",
                            blob("frontier/claims/investigation-pr-recovery.toml"),
                        )
                    ]
                    if cause == "investigation-lineage"
                    else []
                ),
                remedy={
                    "takeable": bool(remedies),
                    "action": ", ".join(remedies)
                    if remedies
                    else (f"{action.get('state')}: {action.get('reason')}" if action else ""),
                    "how": (
                        "acquire atomically (`frontier.py claim` or `take-review`) before work"
                        if remedies
                        else "no independently takeable remedy is sensed; the blocker itself is "
                        "the work" + (" and lies outside this swarm" if external else "")
                    ),
                },
                since=info.get("created_at"),
                since_basis="PR opened",
                relief="the PR is merged, closed or its exact head no longer shows this obstruction",
            )
        )
    alarm_roots = {r for v in (obs.get("alarms") or {}).values() for r, _ in v}
    for key, origins in sorted(eligible.items()):
        if set(origins) & alarm_roots:
            continue
        conds.append(
            condition(
                f"recovery:{key}",
                "regulating",
                f"Eligible recovery remedy {key} for {', '.join(origins)}",
                cause="recovery-remedy",
                remedy={
                    "takeable": True,
                    "action": key,
                    "how": "acquire atomically before substantive work",
                },
                relief="the originating observation clears",
            )
        )
    issues = list(obs.get("issues") or [])
    completeness = "partial" if issues else "complete"
    metrics = {
        "alarms": len(obs.get("alarms") or {}),
        "eligible_remedies": len(eligible),
        "not_takeable_roots": len(obs.get("blocked") or ()),
        "by_cause": by_cause,
        "open_prs": obs.get("open_prs"),
    }
    m = _settle(
        "code-red",
        conds,
        completeness,
        issues,
        clear="No unresolved PR obstruction is sensed on a complete observation.",
        metrics=metrics,
        sources=src,
        relief="Each obstructed PR merges, closes or loses its obstruction at its exact "
        "head. A report, flag or new claim about it is not relief.",
    )
    if by_cause:
        top = ", ".join(f"{v} {k}" for k, v in sorted(by_cause.items(), key=lambda x: -x[1]))
        n_obs = sum(
            1 for c in conds if c["state"] == "obstructed" and c["key"].startswith("code-red:")
        )
        n_unk = sum(1 for c in conds if c["state"] == "unknown")
        m["summary"] = (
            f"The swarm's brief shows {len(obs['alarms'])} CODE RED alarm(s) ({top}): "
            f"{n_obs} observed obstructions, {n_unk} the sensor could not fully observe; "
            f"{len(eligible)} independently takeable remed{'y' if len(eligible) == 1 else 'ies'}."
        )
    return m


# ---------------------------------------------------------------- incidents

_INC_TIME = re.compile(r"^(\d{4}-\d{2}-\d{2})T(\d{2})(\d{2})(\d{2})Z")


def incident_time(name):
    m = _INC_TIME.match(name.removeprefix("review-"))
    if m:
        return _t(f"{m[1]}T{m[2]}:{m[3]}:{m[4]}Z")
    m = re.match(r"^(\d{4}-\d{2}-\d{2})", name.removeprefix("review-"))
    return _t(f"{m[1]}T00:00:00Z") if m else None


def assess_incidents(obs, now):
    src = [
        link("Incident rules", blob("frontier/incidents/README.md")),
        link("Off-master records", f"{GH}/blob/swarm/incidents/incidents.json"),
    ]
    if not obs.get("ok"):
        return unavailable("incidents", obs.get("error") or "incident reader failed", src)
    now = _t(now)
    reports = obs.get("reports") or []
    open_ = [r for r in reports if not r.get("reviewed")]
    kinds = {}
    for r in open_:
        kinds.setdefault(r["kind"], []).append(r)
    week = [r for r in reports if (t := incident_time(r["name"])) and (now - t).days < 7]
    recur = {}
    for r in week:
        recur[r["kind"]] = recur.get(r["kind"], 0) + 1
    conds = []
    for kind, rs in sorted(kinds.items()):
        oldest = min((incident_time(r["name"]) for r in rs), default=None, key=lambda t: t or now)
        age = hours(oldest, now)
        overdue = age is not None and age > INCIDENT_REVIEW_HOURS
        names = sorted(r["name"] for r in rs)
        conds.append(
            condition(
                f"incidents:{kind}",
                "obstructed" if overdue else "regulating",
                f"{len(rs)} unreviewed `{kind}` report(s), oldest {age} h"
                + (
                    f" (review loop not closing past {INCIDENT_REVIEW_HOURS} h)"
                    if overdue
                    else " (reported, awaiting review)"
                )
                + (
                    f"; {recur.get(kind, 0)} `{kind}` report(s) in 7 days"
                    if recur.get(kind, 0) > 1
                    else ""
                ),
                cause="unreviewed",
                affected=names,
                evidence=[link(n, _incident_url(n, obs)) for n in names[:6]],
                remedy={
                    "takeable": True,
                    "action": "write a review receipt under the relevant claim",
                    "how": "frontier/incidents/README.md, Review and clearing; receipts via "
                    "`swarm.py incidents record`",
                },
                since=iso(oldest),
                since_basis="report timestamp",
                relief="a receipt with a disposition (tracked, transient, duplicate or resolved). "
                "Tracked stops the pressure because a claim carries the issue; it is not a fix.",
            )
        )
    for kind, n in sorted(recur.items()):
        if n >= RECURRING_INCIDENTS and kind not in kinds:
            conds.append(
                condition(
                    f"incidents:recurring:{kind}",
                    "regulating",
                    f"`{kind}` recurring: {n} reports in 7 days, all reviewed. Receipts account for "
                    "reports; they do not stop a recurring cause",
                    cause="recurring",
                    evidence=[
                        link("incident records", f"{GH}/blob/swarm/incidents/incidents.json")
                    ],
                    remedy={
                        "takeable": None,
                        "action": "the claim tracking the cause",
                        "how": "read the 'tracked' receipts for the claim that owns it",
                    },
                    relief=f"new `{kind}` reports stop arriving",
                )
            )
    issues = list(obs.get("problems") or [])
    if not obs.get("remote_ok", True):
        issues.append("off-master incident records unavailable")
    completeness = "partial" if issues else "complete"
    dispositions = {}
    for r in reports:
        if r.get("reviewed"):
            dispositions[r["reviewed"]] = dispositions.get(r["reviewed"], 0) + 1
    metrics = {
        "reports": len(reports),
        "unreviewed": len(open_),
        "reports_7d": len(week),
        "by_kind_7d": dict(sorted(recur.items(), key=lambda x: -x[1])),
        "dispositions": dispositions,
    }
    return _settle(
        "incidents",
        conds,
        completeness,
        issues,
        clear="Every incident report has a review receipt.",
        metrics=metrics,
        sources=src,
        relief="Each report receives a receipt. A recurring kind is relieved only when "
        "new reports of it stop arriving, not when receipts are written.",
    )


def _incident_url(name, obs):
    if name in (obs.get("on_master") or ()):
        return blob(f"frontier/incidents/{name}")
    return f"{GH}/blob/swarm/incidents/incidents.json"


# ---------------------------------------------------------------- flags


def assess_flags(obs, now):
    src = [link("Flag rules", blob("frontier/flags/README.md"))]
    if not obs.get("ok"):
        return unavailable("flags", obs.get("error") or "flag reader failed", src)
    now = _t(now)
    conds = []
    owner = set(obs.get("owner_flags") or ())
    for fl in obs.get("flags") or []:
        opened = _t(fl.get("opened"))
        age_d = round((now - opened).total_seconds() / 86400, 1) if opened else None
        live = [
            t
            for t, s in (fl.get("target_status") or {}).items()
            if s in ("idea", "open", "review", "blocked")
        ]
        terminal_only = (
            bool(fl.get("target_status"))
            and not live
            and not any("/" in t for t in fl.get("targets") or ())
        )
        overdue = age_d is not None and age_d > FLAG_OVERDUE_DAYS and not terminal_only
        owner_only = fl["name"].removesuffix(".md") in owner
        state = "obstructed" if overdue else "regulating"
        summary = (
            f"`{fl['name']}` ({fl.get('invariant', '')}) holds "
            f"{', '.join(fl.get('targets') or []) or 'its scope'}; open {age_d} days"
        )
        if terminal_only:
            summary += "; every flagged claim is terminal, so it holds nothing live"
        elif overdue:
            summary += f" (undispositioned past {FLAG_OVERDUE_DAYS} days)"
        if owner_only:
            summary += "; named in Needs Louis"
        conds.append(
            condition(
                f"flags:{fl['name']}",
                state,
                summary,
                cause="open-flag",
                affected=list(fl.get("targets") or []),
                evidence=[link(fl["name"], blob(f"frontier/flags/{fl['name']}"))],
                remedy={
                    "takeable": not owner_only,
                    "action": "resolve the flag"
                    if not owner_only
                    else "owner decision (Needs Louis)",
                    "how": "a different agent from the flagged work's author meets its 'What would "
                    "resolve it' and sets status: resolved with resolved_by",
                },
                since=iso(opened),
                since_basis="flag date",
                relief=fl.get("resolve") or "the flag's own resolution condition",
            )
        )
    return _settle(
        "flags",
        conds,
        "complete" if not obs.get("issues") else "partial",
        list(obs.get("issues") or []),
        clear="No open flags.",
        metrics={
            "open": len(obs.get("flags") or []),
            "overdue": sum(1 for c in conds if c["state"] == "obstructed"),
        },
        sources=src,
        relief="An open flag is the immune system working; it is pathological only when "
        "it stays undispositioned on live work.",
    )


# ---------------------------------------------------------------- workstation


def assess_workstation(obs, now):
    src = [
        link(
            "Replenishment rule",
            blob("frontier/README.md") + "#the-loop-autonomous-work-towards-10-gbs",
        ),
        link("Queue", blob("bench/workstation-queue.txt")),
        link("Evidence branch", f"{GH}/commits/evidence"),
    ]
    if not obs.get("ok"):
        return unavailable("workstation", obs.get("error") or "queue reader failed", src)
    qs = obs.get("queue_state") or "unknown"
    conds, issues = [], []
    if qs == "unknown":
        issues.append(f"queue state unknown ({obs.get('queue_reason', '')})")
    if obs.get("pressure_note", "").startswith("inactive (fail-closed"):
        issues.append(obs["pressure_note"])
    if obs.get("receipt_error"):
        issues.append(f"receipts unknown ({obs['receipt_error']})")
    for cid, prs in obs.get("review_ready") or []:
        conds.append(
            condition(
                f"workstation:review:{cid}",
                "obstructed",
                f"Starved queue while {cid} waits only on review/merge of {', '.join(f'#{n}' for n in prs)}",
                cause="starved-review-ready",
                affected=[cid] + [f"#{n}" for n in prs],
                evidence=[link(f"PR #{n}", pr_url(n)) for n in prs],
                remedy={
                    "takeable": True,
                    "action": f"exact-head review or integration of {cid}",
                    "how": "`take-review` the PR; no new work slot required",
                },
                relief="a runnable ready pin is queued",
            )
        )
    for cid in obs.get("actionable") or []:
        conds.append(
            condition(
                f"workstation:path:{cid}",
                "obstructed",
                f"Starved queue with an unheld shortest path: {cid}",
                cause="starved-actionable",
                affected=[cid],
                evidence=[link(cid, blob(f"frontier/claims/{cid}.toml"))],
                remedy={
                    "takeable": True,
                    "action": f"claim {cid}",
                    "how": "`frontier.py claim` (P1 effective while the queue is starved)",
                },
                relief="a frozen, reviewed recipe is queued for it",
            )
        )
    only_capability = not (
        obs.get("review_ready") or obs.get("actionable") or obs.get("in_progress")
    )
    for cid, missing in obs.get("capability_blocked") or []:
        conds.append(
            condition(
                f"workstation:capability:{cid}",
                "obstructed" if only_capability else "regulating",
                f"Starved queue; {cid} needs {', '.join(missing)}, which a fresh sibling lacks",
                cause="capability",
                affected=[cid],
                remedy={
                    "takeable": False,
                    "action": f"a participant with {', '.join(missing)}",
                    "how": "report the unmet capability; do not work around it",
                },
                relief="a capable participant takes it",
            )
        )
    for cid, note in obs.get("in_progress") or []:
        conds.append(
            condition(
                f"workstation:moving:{cid}",
                "regulating",
                f"{cid}: {note}",
                cause="in-progress",
                affected=[cid],
                relief="its recipe reaches the queue",
            )
        )
    for row in obs.get("duration") or []:
        key = f"workstation:attempt:{row['recipe']}:{row['pin'][:12]}"
        conds.append(
            condition(
                key,
                "obstructed",
                f"{row['recipe']} at {row['pin'][:12]} attempt {row['attempt']}: {row['state']}",
                cause="attempt-unresolved",
                affected=[row["recipe"]],
                remedy={
                    "takeable": False,
                    "action": "owner-only workstation inspection",
                    "how": "preserve the run; never rerun its pin",
                },
                relief="the receipt interpreter sees final evidence",
            )
        )
    if qs == "cooperative":
        conds.append(
            condition(
                "workstation:cooperative",
                "regulating",
                "Cooperative attempts pending between batches; at most one short "
                "experiment is attracted",
                cause="cooperative",
            )
        )
    if qs == "replenished" and not conds:
        pass
    metrics = {
        "queue": qs,
        "queue_reason": obs.get("queue_reason", ""),
        "runnable": obs.get("runnable", []),
        "pressure": obs.get("pressure_note", ""),
        "recent_receipts": obs.get("recent", []),
    }
    clear = (
        "Queue replenished: a runnable pin awaits the workstation."
        if qs == "replenished"
        else "Queue starved, but no unfinished workstation-validation candidate is waiting."
    )
    return _settle(
        "workstation",
        conds,
        "partial" if issues else "complete",
        issues,
        clear=clear,
        metrics=metrics,
        sources=src,
        relief="A useful runnable pin is queued, and every started attempt returns "
        "exact-pin evidence. An empty queue with nothing useful to run is healthy.",
    )


# ---------------------------------------------------------------- convergence


def assess_convergence(obs):
    src = [link("Sensor: convergence.py", blob("frontier/tools/convergence.py"))]
    if not obs.get("ok"):
        return unavailable("convergence", obs.get("error") or "convergence sensor failed", src)
    out = obs.get("out") or {}
    conds, unknown = [], []
    for c in out.get("chains") or []:
        st = c.get("state")
        if st == "dispositioned":
            continue
        why = "; ".join(c.get("reasons") or []) or "converging"
        if c.get("pressure"):
            state = "obstructed"
        elif st == "unknown":
            unknown.append(c["id"])
            state = "unknown"
        elif st == "immature":
            continue
        else:
            state = "regulating"
        conds.append(
            condition(
                f"convergence:{c['id']}",
                state,
                f"{c['id']} [{st}]: next {c.get('next') or 'unknown'}. {why}",
                cause=st,
                affected=[c["id"]],
                evidence=[link(c["id"], blob(f"frontier/claims/{c['id']}.toml"))],
                remedy={
                    "takeable": st == "actionable" and bool(c.get("next")),
                    "action": c.get("next") or "",
                    "how": "the chain's next disposition, acquired atomically",
                },
                since=None,
                since_basis=None,
                relief="a recorded disposition (integration, publication or a scoped STOP)",
            )
        )
        conds[-1]["metrics"] = c.get("metrics") or {}
    issues = [f"{len(unknown)} chain(s) of unknown state"] if unknown else []
    owner = [d["decision"] for d in out.get("owner_decisions") or []]
    return _settle(
        "convergence",
        conds,
        "partial" if unknown else "complete",
        issues,
        clear="No mature chain is stalled.",
        metrics={
            "chains": len(out.get("chains") or []),
            "pressure": sum(1 for c in out.get("chains") or [] if c.get("pressure")),
            "owner_decisions": owner,
        },
        sources=src,
        relief="The next action of each pressured chain is taken and recorded.",
    )


# ---------------------------------------------------------------- sensate flow


def assess_flow(obs, now):
    src = [
        link("Sensate backpressure", blob("frontier/sensate-backpressure.md")),
        link("Swarm runbook", blob("frontier/SWARM.md")),
        link("Admission ceiling", blob("frontier/config.toml")),
    ]
    if not obs.get("ok"):
        return unavailable("flow", obs.get("error") or "flow observation failed", src)
    conds, issues = [], list(obs.get("issues") or [])
    adm = obs.get("admission") or {}
    open_n, max_n = adm.get("open"), adm.get("max")
    blocked = adm.get("admission_blocked") or []
    if type(open_n) is int and type(max_n) is int:
        saturated = open_n >= max_n
        if saturated and blocked:
            conds.append(
                condition(
                    "flow:admission-obstructs-completion",
                    "obstructed",
                    f"Admission saturated ({open_n}/{max_n}) while {len(blocked)} finished or "
                    "in-flight obligation(s) wait on admission: saturation is suppressing completion, "
                    "not only new work",
                    cause="admission-saturation",
                    affected=blocked[:20],
                    evidence=[link("max_open_claims", blob("frontier/config.toml"))],
                    remedy={
                        "takeable": None,
                        "action": "dispositions of existing open claims, or "
                        "the lifecycle repair (admission-completion-deadlock)",
                        "how": "complete or terminally disposition existing obligations; "
                        "raising the ceiling is an owner decision",
                    },
                    relief="the waiting obligations progress without consuming new admission, or "
                    "occupancy falls",
                )
            )
        elif saturated:
            conds.append(
                condition(
                    "flow:admission-saturated",
                    "regulating",
                    f"Admission saturated ({open_n}/{max_n}); no completion is observed waiting on it",
                    cause="admission-saturation",
                    relief="occupancy falls below the ceiling",
                )
            )
        if blocked and not saturated:
            conds.append(
                condition(
                    "flow:admission-pending",
                    "regulating",
                    f"{len(blocked)} implementation(s) wait on admission, which has room "
                    f"({open_n}/{max_n})",
                    cause="admission-route",
                    affected=blocked[:20],
                    remedy={
                        "takeable": True,
                        "action": "consolidate/admit each claim",
                        "how": "`frontier.py claim ID --consolidate`, within max_open_claims",
                    },
                    relief="each claim is admitted and its PR integrates",
                )
            )
        changes = [
            c
            for c in obs.get("ceiling_changes") or []
            if (_t(now) - _t(c["date"] + "T00:00:00Z")).days < 14
        ]
        if len(changes) >= 2:
            conds.append(
                condition(
                    "flow:ceiling-interventions",
                    "regulating",
                    f"The owner changed max_open_claims {len(changes)} times in 14 days ("
                    + ", ".join(f"{c['date']}: {c['max_open_claims']}" for c in changes)
                    + "). Repeated manual relief of the same constraint is evidence that it is not "
                    "self-regulating",
                    cause="owner-intervention",
                    evidence=[
                        link("config.toml history", f"{GH}/commits/master/frontier/config.toml")
                    ],
                    relief="occupancy stays below the ceiling without further owner changes",
                )
            )
    else:
        issues.append("admission occupancy unknown")
    reg = obs.get("regulation") or {}
    if reg.get("error"):
        issues.append(f"regulatory frontier unknown ({reg['error']})")
    else:
        demand = reg.get("demand") or []
        eligible = reg.get("eligible") or {}
        if demand and not eligible:
            conds.append(
                condition(
                    "flow:regulatory-demand-unmet",
                    "obstructed",
                    f"{len(demand)} unterminated regulatory obligation(s) and no eligible action: "
                    "the blockers are the work, not a healthy regulatory system",
                    cause="regulatory-demand",
                    affected=demand[:30],
                    evidence=[link(c, blob(f"frontier/claims/{c}.toml")) for c in demand[:6]],
                    remedy={
                        "takeable": False,
                        "action": "the blockers listed by `swarm.py regulate`",
                        "how": "follow each obstructed root to its legitimate remedy",
                    },
                    relief="an eligible regulatory action appears, or the obligations terminate",
                )
            )
            conds[-1]["blocked_roots"] = [list(b) for b in (reg.get("blocked") or [])[:20]]
        elif demand:
            conds.append(
                condition(
                    "flow:regulatory-demand",
                    "regulating",
                    f"{len(demand)} regulatory obligation(s); {len(eligible)} eligible action(s): "
                    + ", ".join(sorted(eligible)[:6]),
                    cause="regulatory-demand",
                    affected=demand[:30],
                    remedy={
                        "takeable": True,
                        "action": ", ".join(sorted(eligible)[:6]),
                        "how": "acquire atomically; `swarm.py regulate` bounds any launch",
                    },
                )
            )
    for run in obs.get("runs") or []:
        reason = run.get("reason") or ""
        if run.get("mode") in ("flux", "pulse") and run.get("state") == "active":
            paused = (run.get("flow") or {}).get("paused") or reason.startswith("deferred")
            conds.append(
                condition(
                    f"flow:run:{run['tag']}",
                    "regulating",
                    f"{run['mode']} run {run['tag']}: {'paused, ' if paused else ''}{reason[:240]}",
                    cause="recruitment",
                    evidence=[link(run["tag"], f"{GH}/tree/swarm/run/{run['tag']}")],
                    relief="the restraint it names clears",
                )
            )
    tempo = obs.get("tempo") or ""
    if tempo:
        conds.append(
            condition(
                "flow:tempo",
                "regulating",
                tempo,
                cause="quiet-or-drain",
                relief="the configured quiet or drain period ends",
            )
        )
    integ = obs.get("integration") or {}
    pending, useful = integ.get("pending"), integ.get("completed_recent")
    if type(pending) is int and type(useful) is int:
        if pending > max(2, useful):
            conds.append(
                condition(
                    "flow:integration-congestion",
                    "regulating",
                    f"Integration congestion: {pending} PR(s) awaiting review or merge against "
                    f"{useful} merged in {RECENT_HOURS} h (flux pauses recruitment on this)",
                    cause="congestion",
                    relief="exact-head review, readback or integration of pending work",
                )
            )
    else:
        issues.append("integration throughput unknown")
    metrics = {
        "open_claims": open_n,
        "max_open_claims": max_n,
        "ideas": adm.get("ideas"),
        "admission_blocked": len(blocked),
        "regulatory_demand": len(reg.get("demand") or []),
        "regulatory_eligible": len(reg.get("eligible") or {}),
        "pending_integrations": pending,
        f"merged_{RECENT_HOURS}h": useful,
        "active_runs": len([r for r in obs.get("runs") or [] if r.get("state") != "stopped"]),
        "median_merge_hours_recent": integ.get("median_merge_hours"),
    }
    stopped = obs.get("stopped_dispositions")
    if stopped:  # unknown stays absent, never zero
        metrics.update(
            {
                "stopped_disposed_runs": stopped.get("disposed_runs"),
                "stopped_preserved_handles": stopped.get("preserved"),
                "stopped_outstanding_custody": stopped.get("outstanding_custody"),
            }
        )
    return _settle(
        "flow",
        conds,
        "partial" if issues else "complete",
        issues,
        clear="Admission has room, regulatory demand is met and integration keeps pace.",
        metrics=metrics,
        sources=src,
        relief="Saturation should suppress new obligations while existing ones still "
        "complete. Relief is completion, not a raised ceiling or a new report.",
    )


# ---------------------------------------------------------------- snapshot


def assemble(mechs, meta, now):
    """The versioned snapshot. Overall: obstructed beats unknown beats regulating beats healthy."""
    now = _t(now)
    by = {m["id"]: m for m in mechs}
    ordered = [by[i] for i, _, _ in MECHANISMS if i in by]
    overall = worst(m["state"] for m in ordered)
    obstructed = [m["name"] for m in ordered if m["state"] == "obstructed"]
    unknown = [m["name"] for m in ordered if m["state"] in ("unknown", "stale")]
    if overall == "obstructed":
        text = f"Obstructed: {', '.join(obstructed)}."
    elif overall in ("unknown", "stale"):
        text = f"Not established: {', '.join(unknown)} could not be fully observed."
    elif overall == "regulating":
        text = "Regulating: legitimate constraints are operating; nothing is obstructed."
    else:
        text = "Healthy on a complete observation of all six mechanisms."
    if unknown and overall == "obstructed":
        text += f" Also unknown: {', '.join(unknown)}."
    return {
        "schema": SCHEMA,
        "observed_at": iso(now),
        "source": meta.get("source", {}),
        "freshness": {
            "expected_interval_minutes": EXPECTED_INTERVAL_MINUTES,
            "stale_after_minutes": STALE_AFTER_MINUTES,
            "rule": "A reader computes age = now - observed_at. Past stale_after_minutes "
            "the snapshot says nothing about current health.",
        },
        "overall": {
            "state": overall,
            "summary": text,
            "states": {m["id"]: m["state"] for m in ordered},
        },
        "mechanisms": ordered,
        "activity": meta.get("activity", {}),
        "trends": meta.get("trends", {}),
        "notes": meta.get("notes", []),
        "role": "Observation only. Nothing here acquires, assigns, prioritises or launches work, "
        "and no regulatory mechanism reads it.",
    }


def stale_check(snapshot, now):
    """The consumer's rule, also used by tests and the summary: state as of `now`."""
    age = hours(snapshot.get("observed_at"), now)
    if age is None:
        return "unknown", None
    if age * 60 > snapshot["freshness"]["stale_after_minutes"]:
        return "stale", age
    return snapshot["overall"]["state"], age


# ---------------------------------------------------------------- history


def _activity_total(activity):
    """Administrative record total, or None unless every count was read: a total over a
    failed read would make the next good read look like a burst of new records."""
    keys = ("incidents", "flags", "deltas", "claims", "incident_records_off_master")
    values = [(activity or {}).get(k) for k in keys]
    if any(type(v) is not int for v in values):
        return None
    return sum(values)


def _reclassified(previous, current):
    """Mechanisms whose classifier or sensor code changed between two observations."""
    if not previous or not current:
        return set()
    if previous.get(GENERATOR_FILE) != current.get(GENERATOR_FILE):
        return {mid for mid, _, _ in MECHANISMS}
    return {
        mid
        for mid, files in SENSOR_FILES.items()
        if any(previous.get(f) != current.get(f) for f in files)
    }


def apply_history(snapshot, episodes, now):
    """Update the condition-episode ledger and annotate each condition with its episode.

    An episode opens when a condition key is first observed as obstructed or regulating and
    stays open while observed. A condition the sensor could not fully observe (state unknown)
    holds its episode open without counting as an observation. An episode ends with
    *verified relief* only when its key is absent from a complete observation of its
    mechanism and the code that classifies it is unchanged. It ends unverified when that code
    changed, or when it has gone unseen for UNOBSERVED_CLOSE_HOURS in partial observations.
    Each episode records how many administrative records (incidents, flags, deltas, claims)
    were added while it lasted, so a condition that persists despite reports and corrective
    contributions is visible as such. Returns (ledger, sample).
    """
    now = _t(now)
    if isinstance(episodes, dict):
        previous_revisions = episodes.get("revisions")
        episodes = episodes.get("episodes") or []
    else:
        previous_revisions = None
    source = snapshot.get("source") or {}
    current_revisions = source.get("revisions")
    # A failed observation carries no revisions: keep the last known ones, so a code change
    # across a failed run is still detected at the next good one.
    revisions = current_revisions or previous_revisions
    reclassified = _reclassified(previous_revisions, current_revisions)
    episodes = [dict(e) for e in episodes or []]
    total = _activity_total(snapshot.get("activity"))
    open_by_key = {e["key"]: e for e in episodes if not e.get("ended_at")}
    seen, held = set(), set()
    for m in snapshot["mechanisms"]:
        for c in m["conditions"]:
            key = c["key"]
            e = open_by_key.get(key)
            if c["state"] == "unknown":
                # Present but not fully observed: neither an observation nor relief.
                if e is not None:
                    held.add(key)
                    c["episode"] = {
                        "first_observed": e["first_observed"],
                        "observed_hours": hours(e["first_observed"], now),
                        "observations": e["observations"],
                        "recurrence": e.get("recurrence", 0),
                        "records_added": None,
                        "persistent_despite_activity": False,
                        "not_fully_observed": True,
                    }
                continue
            if c["state"] not in ("obstructed", "regulating"):
                continue
            seen.add(key)
            if e is None:
                prior = [x for x in episodes if x["key"] == key and x.get("ended_at")]
                e = {
                    "key": key,
                    "mechanism": m["id"],
                    "cause": c["cause"],
                    "causes": [c["cause"]],
                    "first_observed": iso(now),
                    "observations": 0,
                    "records_at_start": total,
                    "records_since": iso(now) if total is not None else None,
                    "recurrence": len(prior),
                    "worst": c["state"],
                }
                episodes.append(e)
                open_by_key[key] = e
            if e.get("records_at_start") is None and total is not None:
                e["records_at_start"], e["records_since"] = total, iso(now)
            e.pop("unobserved_since", None)
            e["last_observed"] = iso(now)
            e["observations"] += 1
            e["state"] = c["state"]
            e["cause"] = c["cause"]
            causes = e.setdefault("causes", [e["cause"]])
            if c["cause"] not in causes:
                causes.append(c["cause"])
            e["summary"] = c["summary"][:200]
            e["worst"] = worst([e.get("worst", "healthy"), c["state"]])
            dur = hours(e["first_observed"], now)
            added = (
                total - e["records_at_start"]
                if total is not None and e.get("records_at_start") is not None
                else None
            )
            counted = hours(e.get("records_since"), now) if e.get("records_since") else None
            sterile = (
                c["state"] == "obstructed"
                and counted is not None
                and counted >= STERILE_HOURS
                and added is not None
                and added >= STERILE_RECORDS
            )
            c["episode"] = {
                "first_observed": e["first_observed"],
                "observed_hours": dur,
                "observations": e["observations"],
                "recurrence": e["recurrence"],
                "records_added": added,
                "persistent_despite_activity": sterile,
            }
    complete = {m["id"] for m in snapshot["mechanisms"] if m["completeness"] == "complete"}
    for key, e in open_by_key.items():
        if key in seen or key in held:
            continue
        last = e.get("last_observed") or e["first_observed"]
        if e["mechanism"] in reclassified:
            # The classifying code changed: a vanished key may be a reclassified one.
            e["ended_at"] = iso(now)
            e["relief"] = "unverified: ended at a change of the code that classifies this mechanism"
            e["duration_hours"] = hours(e["first_observed"], now)
        elif e["mechanism"] in complete:
            e["ended_at"] = iso(now)
            e["relief"] = "verified: absent from a complete observation"
            e["duration_hours"] = hours(e["first_observed"], now)
        else:
            e["unobserved_since"] = e.get("unobserved_since") or iso(now)
            gone = hours(e["unobserved_since"], now)
            if gone is not None and gone >= UNOBSERVED_CLOSE_HOURS:
                e["ended_at"] = iso(now)
                e["relief"] = (
                    f"unverified: unseen for {UNOBSERVED_CLOSE_HOURS} h in partial "
                    "observations of its mechanism"
                )
                e["duration_hours"] = hours(e["first_observed"], last)
    cutoff = now - dt.timedelta(days=EPISODE_RETENTION_DAYS)
    episodes = [e for e in episodes if not e.get("ended_at") or _t(e["ended_at"]) >= cutoff]
    sample = {
        "t": iso(now),
        "master": (source.get("master") or "")[:12],
        "overall": snapshot["overall"]["state"],
        "m": {
            m["id"]: [
                m["state"],
                sum(1 for c in m["conditions"] if c["state"] == "obstructed"),
                m["completeness"][0],
            ]
            for m in snapshot["mechanisms"]
        },
        "records": total,
    }
    return {"revisions": revisions, "episodes": episodes}, sample


def history_trends(episodes, samples, now):
    """Trends from the observatory's own record: only what it has actually observed."""
    now = _t(now)
    if isinstance(episodes, dict):
        episodes = episodes.get("episodes") or []
    if not samples:
        return {"since": None, "note": "no observatory samples yet"}
    first = min(s["t"] for s in samples)
    week = [s for s in samples if (now - _t(s["t"])).days < 7]
    share = {}
    for mid, _, _ in MECHANISMS:
        rows = [s["m"].get(mid) for s in week if s["m"].get(mid)]
        if rows:
            share[mid] = {
                st: round(sum(1 for r in rows if r[0] == st) / len(rows), 3)
                for st in STATES
                if any(r[0] == st for r in rows)
            }
    closed = [e for e in episodes if e.get("ended_at")]
    verified = [e for e in closed if str(e.get("relief", "")).startswith("verified")]
    by_mech = {}
    for e in verified:
        by_mech.setdefault(e["mechanism"], []).append(e.get("duration_hours") or 0)
    open_eps = [e for e in episodes if not e.get("ended_at") and e.get("worst") == "obstructed"]

    def held_hours(e):
        # An episode not seen lately is measured to its last sighting, not to now.
        end = e.get("last_observed") if e.get("unobserved_since") else now
        return hours(e["first_observed"], end)

    oldest = sorted(open_eps, key=lambda e: e["first_observed"])[:10]
    return {
        "since": first,
        "samples": len(samples),
        "samples_7d": len(week),
        "state_share_7d": share,
        "verified_reliefs": len([e for e in verified if e.get("worst") == "obstructed"]),
        "unverified_endings": len(closed) - len(verified),
        "relief_hours_median": {k: round(statistics.median(v), 1) for k, v in by_mech.items() if v},
        "recurring": sorted({e["key"] for e in episodes if e.get("recurrence", 0) >= 1}),
        "longest_open_obstructions": [
            {
                "key": e["key"],
                "first_observed": e["first_observed"],
                "observed_hours": held_hours(e),
                "recurrence": e.get("recurrence", 0),
                "unobserved_since": e.get("unobserved_since"),
            }
            for e in oldest
        ],
        "timeline": [
            {"t": s["t"], "overall": s["overall"], **{k: v[0] for k, v in s["m"].items()}}
            for s in samples[-336:]
        ],
    }


# ---------------------------------------------------------------- publication


def badge(label, state, message):
    return {
        "schemaVersion": 1,
        "label": label,
        "message": message,
        "color": COLOURS[state],
        "cacheSeconds": 600,
    }


def badges(snapshot):
    out = {
        "overall": badge("swarm health", snapshot["overall"]["state"], snapshot["overall"]["state"])
    }
    for m in snapshot["mechanisms"]:
        n = sum(1 for c in m["conditions"] if c["state"] == m["state"])
        msg = m["state"] + (f" ({n})" if m["state"] in ("obstructed", "regulating") and n else "")
        out[m["id"]] = badge(m["name"], m["state"], msg)
    t = _t(snapshot["observed_at"])
    out["observed"] = {
        "schemaVersion": 1,
        "label": "health observed",
        "message": t.strftime("%d %b %H:%M UTC"),
        "color": "informational",
        "cacheSeconds": 600,
    }
    return out


def summary_markdown(snapshot):
    """A plain-text rendering for readers without JavaScript (and for an external observer)."""
    s = snapshot
    src = s.get("source") or {}
    lines = [
        f"# Swarm health — {s['overall']['state'].upper()}",
        "",
        f"Observed {s['observed_at']} at master `{src.get('master', '')[:12]}`. "
        f"Schema `{s['schema']}`. Stale after {s['freshness']['stale_after_minutes']} minutes: "
        "compare `observed_at` with the current time before trusting it.",
        "",
        s["overall"]["summary"],
        "",
        "| Mechanism | State | Completeness | Summary |",
        "|---|---|---|---|",
    ]
    for m in s["mechanisms"]:
        lines.append(
            f"| {m['name']} | {m['state']} | {m['completeness']} | "
            f"{m['summary'].replace('|', '/')[:300]} |"
        )
    for m in s["mechanisms"]:
        lines += ["", f"## {m['name']}: {m['state']}", "", m["meaning"] + ".", ""]
        if m["issues"]:
            lines.append("Observation issues: " + "; ".join(m["issues"]))
            lines.append("")
        lines.append(f"Relief: {m['relief']}")
        lines.append("")
        for c in sorted(m["conditions"], key=lambda c: -SEVERITY[c["state"]])[:40]:
            ep = c.get("episode") or {}
            extra = []
            if c.get("since"):
                extra.append(f"since {c['since']} ({c['since_basis']})")
            if ep.get("observed_hours") is not None:
                extra.append(f"observed {ep['observed_hours']} h")
            if ep.get("recurrence"):
                extra.append(f"recurrence {ep['recurrence']}")
            if ep.get("persistent_despite_activity"):
                extra.append(f"PERSISTS DESPITE {ep['records_added']} new records")
            r = c["remedy"]
            take = {
                True: "takeable",
                False: "not independently takeable",
                None: "takeability unknown",
            }[r["takeable"]]
            ev = ", ".join(f"[{e['label']}]({e['url']})" for e in c["evidence"][:4])
            lines.append(
                f"- **{c['state']}** {c['summary']}"
                + (f" ({'; '.join(extra)})" if extra else "")
                + f". Remedy: {take}"
                + (f": {r['action']}" if r["action"] else "")
                + (f". Evidence: {ev}" if ev else "")
            )
        if len(m["conditions"]) > 40:
            lines.append(f"- ... {len(m['conditions']) - 40} more in health.json")
    lines += ["", "---", "", s["role"], ""]
    return "\n".join(lines)


def write_bundle(snapshot, out, history_dir=None):
    out = pathlib.Path(out)
    (out / "current" / "badges").mkdir(parents=True, exist_ok=True)
    hist = pathlib.Path(history_dir or out) / "history"
    hist.mkdir(parents=True, exist_ok=True)
    ep_path = hist / "episodes.json"
    episodes = json.loads(ep_path.read_text()) if ep_path.exists() else {}
    episodes, sample = apply_history(snapshot, episodes, snapshot["observed_at"])
    month = snapshot["observed_at"][:7]
    samples_path = hist / f"samples-{month}.jsonl"
    samples = []
    for p in sorted(hist.glob("samples-*.jsonl"))[-2:]:
        samples += [json.loads(x) for x in p.read_text().splitlines() if x.strip()]
    samples.append(sample)
    snapshot["history"] = history_trends(episodes, samples, snapshot["observed_at"])
    out_hist = out / "history"
    out_hist.mkdir(parents=True, exist_ok=True)
    (out_hist / "episodes.json").write_text(json.dumps(episodes, indent=1, sort_keys=True) + "\n")
    prev = (hist / samples_path.name).read_text() if (hist / samples_path.name).exists() else ""
    (out_hist / samples_path.name).write_text(prev + json.dumps(sample, sort_keys=True) + "\n")
    (out / "current" / "health.json").write_text(json.dumps(snapshot, indent=1) + "\n")
    (out / "current" / "summary.md").write_text(summary_markdown(snapshot))
    for name, b in badges(snapshot).items():
        (out / "current" / "badges" / f"{name}.json").write_text(json.dumps(b) + "\n")
    return snapshot


# ---------------------------------------------------------------- live adapter


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules.setdefault(name, mod)
    spec.loader.exec_module(mod)
    return sys.modules[name]


def _modules():
    if str(HERE) not in sys.path:
        sys.path.insert(0, str(HERE))
    import frontier as f  # noqa: PLC0415
    import pressure_relief as pr  # noqa: PLC0415
    import swarm  # noqa: PLC0415
    import convergence  # noqa: PLC0415

    return f, pr, swarm, convergence


def _guard(fn, *args, **kw):
    """Run one sensor; a failure is an unavailable observation, never a crash or a clear."""
    try:
        return fn(*args, **kw)
    except SystemExit as exc:
        return {"ok": False, "error": f"shared state unknown ({str(exc).splitlines()[0][:200]})"}
    except Exception as exc:  # noqa: BLE001 - observational
        return {"ok": False, "error": f"{type(exc).__name__}: {str(exc)[:200]}"}


def _gh_json(endpoint, timeout=20):
    proc = subprocess.run(
        ["gh", "api", "--hostname", "github.com", endpoint],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    if proc.returncode:
        raise ValueError(f"gh api {endpoint.split('?')[0]} failed")
    return json.loads(proc.stdout)


def observe_code_red(f, pr, state):
    last = None
    for attempt in range(3):
        try:
            projected, claims, _holds, prs, _sig = pr.live_projection(
                f,
                claims=state["claims"],
                all_holds=state["holds"],
                prs=None,
                pressure=state["pressure"],
                release_ids=state["release_ids"],
                queue_state=state["queue_state"],
                can=state["can"],
            )
            break
        except ValueError as exc:
            last = exc
            if pr._snapshot_moved(exc) and attempt < 2:
                continue
            raise
    else:
        raise last
    info = {}
    for p in prs:
        info[p["number"]] = {
            "title": p.get("title", "")[:120],
            "created_at": p.get("created_at"),
            "claim": pr.claim_header(p.get("body")),
        }
    actions = {
        k: {"state": a.state, "reason": a.reason}
        for k, a in (projected.get("actions") or {}).items()
    }
    state["regulation_signals"] = _sig
    state["live_prs"] = prs
    state["live_claims"] = claims
    state["cr_actions"] = actions
    progs = sorted(c["id"] for c in state["claims"] if f.is_programme(c))
    known = {
        c["id"]: c.get("status") for c in state["claims"] if c["id"] == "investigation-pr-recovery"
    }
    return {
        "ok": True,
        "alarms": projected.get("alarms") or {},
        "eligible": projected.get("eligible") or {},
        "blocked": projected.get("blocked") or (),
        "issues": projected.get("issues") or [],
        "prs": info,
        "actions": actions,
        "open_prs": len(prs),
        "programmes": progs,
        "known_defects": known,
    }


def observe_incidents(swarm):
    remote_ok = True
    try:
        _, remote = swarm.incident_snapshot()
    except (RuntimeError, ValueError):
        remote, remote_ok = {}, False
    reports, problems = swarm.incidents(ROOT, remote)
    on_master = {p.name for p in (ROOT / "incidents").glob("*.md")}
    return {
        "ok": True,
        "reports": reports,
        "problems": problems,
        "remote_ok": remote_ok,
        "on_master": sorted(on_master),
    }


def observe_flags(f, state):
    flags = f.open_flags(fetch=False, strict=True)
    by_id = {c["id"]: c for c in state["claims"]}
    owner_text = " ".join(
        str(c.get("needs_louis") or "")
        for c in state["claims"]
        if c.get("status") not in ("done", "dropped")
    )
    rows = []
    for p, h in flags:
        name = p.name
        m = re.match(r"(\d{4}-\d{2}-\d{2})", name)
        body = ""
        rc, text = f.git("show", f"origin/master:frontier/flags/{name}")
        if rc == 0:
            body = text
        elif p.exists():
            body = p.read_text(encoding="utf-8", errors="replace")
        res = re.search(r"\*\*What would resolve it:\*\*\s*(.+)", body)
        targets = f.flag_targets(h)
        rows.append(
            {
                "name": name,
                "targets": sorted(targets),
                "invariant": h.get("invariant", ""),
                "opened": f"{m[1]}T00:00:00Z" if m else None,
                "resolve": res.group(1).strip()[:400] if res else "",
                "target_status": {t: by_id[t].get("status") for t in targets if t in by_id},
            }
        )
    owner = {
        r["name"].removesuffix(".md") for r in rows if r["name"].removesuffix(".md") in owner_text
    }
    return {"ok": True, "flags": rows, "owner_flags": sorted(owner)}


def observe_workstation(f, pr, state):
    p = state["pressure"]
    qs = state["queue_state"]
    out = {
        "ok": True,
        "queue_state": qs.get("state", "unknown"),
        "queue_reason": qs.get("reason", ""),
        "runnable": [r for r, _ in qs.get("runnable") or []],
        "pressure_note": p.get("status_note", ""),
        "review_ready": [(c["id"], nums) for c, nums in p.get("review_ready") or []],
        "actionable": [c["id"] for _, c in p.get("actionable") or []],
        "capability_blocked": [(c["id"], miss) for _, c, miss in p.get("capability_blocked") or []],
        "in_progress": [(c["id"], note) for c, note in p.get("in_progress") or []],
    }
    rows, err, _ = f.workstation_receipt_rows()
    out["receipt_error"] = err
    out["duration"] = []
    out["recent"] = [{k: r.get(k) for k in ("recipe", "state", "attempt")} for r in rows[:6]]
    for row in rows:
        if row.get("state") in pr.UNRESOLVED_DURATION_STATES and pr._pin(row.get("pin") or ""):
            try:
                settled = f.pin_has_evidence(qs, row["recipe"], row["pin"])
            except Exception:  # noqa: BLE001
                settled = False
            if not settled:
                out["duration"].append(
                    {k: row.get(k) for k in ("recipe", "pin", "attempt", "state")}
                )
    return out


def observe_convergence(convergence, state):
    chains, env = convergence.chains_from_state(can=state["can"])
    return {"ok": True, "out": convergence.sense(chains, env)}


def observe_flow(f, pr, swarm, state):
    issues = []
    claims = state.get("live_claims") or {c["id"]: c for c in state["claims"]}
    claims_list = list(claims.values()) if isinstance(claims, dict) else claims
    open_n = sum(1 for c in claims_list if c.get("status") == "open")
    try:
        max_n = f.max_open_claims(f.config())
    except Exception:  # noqa: BLE001
        max_n = None
    prs = state.get("live_prs") or state.get("prs") or []
    # Completion waiting on admission, exactly as the recovery sensor classifies it: an
    # implementation PR whose claim is not admitted (its integration depends on consolidate:).
    waiting = sorted(
        f"#{k.split(':')[1]} {a['reason'].split(' ')[1]}"
        for k, a in (state.get("cr_actions") or {}).items()
        if k.startswith("integration:") and "waits on admission" in a["reason"]
    )
    adm = {
        "open": open_n,
        "max": max_n,
        "ideas": sum(1 for c in claims_list if c.get("status") == "idea"),
        "admission_blocked": waiting,
    }
    reg = {}
    signals = state.get("regulation_signals")
    if signals is None:
        reg = {"error": "recovery signals unavailable"}
    else:
        try:
            out = swarm.regulation_frontier(
                pr,
                signals,
                claims=claims_list,
                all_holds=state["holds"],
                live=f.live,
                prs=prs,
                can=state["can"],
                conflicts=getattr(f, "conflicts", None),
                max_open=max_n,
                open_count=open_n,
            )
            reg = {
                "demand": out.get("demand") or [],
                "eligible": out.get("eligible") or {},
                "blocked": list(out.get("blocked") or ()),
            }
        except Exception as exc:  # noqa: BLE001
            reg = {"error": f"{type(exc).__name__}: {str(exc)[:160]}"}
    runs, history, stopped = [], None, None
    try:
        history = swarm.runs()
        for tag, _rev, d in history:
            if d.get("state") == "stopped":
                continue
            runs.append(
                {
                    "tag": tag,
                    "mode": d.get("mode"),
                    "state": d.get("state"),
                    "reason": (d.get("reason") or "")[:400],
                    "flow": d.get("flow"),
                    "started": d.get("started"),
                    "updated_at": d.get("updated_at"),
                }
            )
    except (RuntimeError, ValueError) as exc:
        issues.append(f"run records unreadable ({str(exc).splitlines()[0][:120]})")
    if history is not None:  # a valid later disposition supersedes a stopped snapshot (SWARM.md)
        try:
            views = swarm.stopped_run_views(history)
            valid = [v["facts"] for v in views if v["source"] == "disposition"]
            stopped = {
                "disposed_runs": len(valid),
                **{
                    k: sum(x[k] for x in valid)
                    for k in ("handles", "preserved", "retired", "outstanding_custody", "complete")
                },
            }
            issues += [
                f"stopped-run disposition invalid, snapshot governs: {v['problems'][0][:160]}"
                for v in views
                if v["problems"]
            ]
        except (RuntimeError, ValueError) as exc:
            issues.append(f"stopped-run dispositions unreadable ({str(exc).splitlines()[0][:120]})")
    try:
        words = f.rest_state()
        tempo = words[2] if words and words[0] in ("quiet", "drain") else ""
    except Exception:  # noqa: BLE001
        tempo, _ = "", issues.append("quiet/drain state unknown")
    integ = {
        "pending": sum(
            1
            for p in prs
            if not p.get("draft") and pr.claim_header(p.get("body")) not in (None, "none")
        )
    }
    try:
        merged = state["merged_recent"]
        integ["completed_recent"] = merged["count"]
        integ["median_merge_hours"] = merged["median_hours"]
    except (KeyError, TypeError):
        integ["completed_recent"] = None
    ceiling = ((state.get("trends") or {}).get("admission_ceiling") or {}).get("changes") or []
    return {
        "ok": True,
        "admission": adm,
        "regulation": reg,
        "runs": runs,
        "stopped_dispositions": stopped,
        "tempo": tempo,
        "integration": integ,
        "issues": issues,
        "ceiling_changes": ceiling,
    }


def merged_recent(now):
    """Merged claim-linked PRs in the last RECENT_HOURS and open-to-merge latency (14 days)."""
    rows = []
    for page in (1, 2, 3):
        batch = _gh_json(
            f"repos/{REPO}/pulls?state=closed&sort=updated&direction=desc&per_page=100&page={page}"
        )
        rows += batch
        if len(batch) < 100 or (batch and (now - _t(batch[-1]["updated_at"])).days > 14):
            break
    merged = [r for r in rows if r.get("merged_at")]
    recent = [
        r
        for r in merged
        if hours(r["merged_at"], now) is not None and hours(r["merged_at"], now) <= RECENT_HOURS
    ]
    lat = [
        hours(r["created_at"], r["merged_at"])
        for r in merged
        if (now - _t(r["merged_at"])).days < 14
    ]
    daily = {}
    for r in merged:
        d = r["merged_at"][:10]
        if (now - _t(r["merged_at"])).days < 14:
            row = daily.setdefault(d, {"lat": [], "admin": 0, "other_lat": []})
            h = hours(r["created_at"], r["merged_at"])
            row["lat"].append(h)
            if ADMIN_TITLE.match(r.get("title") or ""):
                row["admin"] += 1
            else:
                row["other_lat"].append(h)
    return {
        "count": len(recent),
        "median_hours": round(statistics.median(lat), 1) if lat else None,
        "daily": [
            {
                "date": d,
                "merged": len(v["lat"]),
                "administrative": v["admin"],
                "other": len(v["other_lat"]),
                "median_open_to_merge_hours": round(statistics.median(v["lat"]), 1),
                "median_open_to_merge_hours_other": (
                    round(statistics.median(v["other_lat"]), 1) if v["other_lat"] else None
                ),
            }
            for d, v in sorted(daily.items())
        ],
    }


# Titles of the frontier's own bookkeeping PRs (admission, consolidation, records, incidents):
# a proxy for administrative throughput, distinct from research, decoder and docs changes.
ADMIN_TITLE = re.compile(r"^(frontier|chore\(frontier\)|feat\(frontier\)|fix\(frontier\))[:(]")


def activity_counts(f):
    """Administrative record counts on master plus off-master incident records."""
    out = {}
    for name in ("incidents", "flags", "deltas", "claims"):
        rc, listing = f.git("ls-tree", "--name-only", f"origin/master:frontier/{name}")
        out[name] = len([x for x in listing.splitlines() if x != "README.md"]) if rc == 0 else None
    try:
        import swarm  # noqa: PLC0415

        _, remote = swarm.incident_snapshot()
        out["incident_records_off_master"] = len(remote)
    except Exception:  # noqa: BLE001
        out["incident_records_off_master"] = None
    return out


def repository_trends(f, now, merged):
    """Trends reconstructed from the repository's own dated records; nothing is estimated."""
    trends = {}
    rc, log = f.git(
        "log", "--format=COMMIT %cI", "-p", "origin/master", "--", "frontier/config.toml"
    )
    ceiling, when = [], None
    for line in log.splitlines() if rc == 0 else []:
        if line.startswith("COMMIT "):
            when = line[7:]
        m = re.match(r"^\+max_open_claims\s*=\s*(\d+)", line)
        if m and when:
            ceiling.append({"date": when[:10], "max_open_claims": int(m[1])})
    trends["admission_ceiling"] = {
        "source": "git log -p frontier/config.toml on master",
        "changes": sorted(ceiling, key=lambda x: x["date"]),
    }
    # incident reports per day (filename timestamps) and review latency (receipt record time)
    rc, names = f.git("ls-tree", "--name-only", "origin/master:frontier/incidents")
    all_names = set(names.splitlines()) if rc == 0 else set()
    receipt_time = {}
    rc, log = f.git("log", "--format=%cI %s", "refs/remotes/origin/swarm/incidents")
    for line in log.splitlines() if rc == 0 else []:
        t, _, subj = line.partition(" ")
        m = re.match(r"record incident (\S+)", subj)
        if m:
            all_names.add(m[1])
            if m[1].startswith("review-"):
                receipt_time.setdefault(m[1][7:], t)
    rc, log = f.git(
        "log",
        "--format=COMMIT %cI",
        "--diff-filter=A",
        "--name-only",
        "origin/master",
        "--",
        "frontier/incidents",
    )
    when = None
    for line in log.splitlines() if rc == 0 else []:
        if line.startswith("COMMIT "):
            when = line[7:]
        elif line.startswith("frontier/incidents/review-") and when:
            receipt_time.setdefault(line.split("/")[-1][7:], when)
    reports = [
        n
        for n in all_names
        if n.endswith(".md") and not n.startswith("review-") and n != "README.md"
    ]
    daily = {}
    for n in reports:
        t = incident_time(n)
        if t and (now - t).days < 30:
            daily[t.date().isoformat()] = daily.get(t.date().isoformat(), 0) + 1
    weekly = {}
    for n in reports:
        t, r = incident_time(n), _t(receipt_time.get(n))
        if t and r and r >= t:
            wk = (t - dt.timedelta(days=t.weekday())).date().isoformat()
            weekly.setdefault(wk, []).append((r - t).total_seconds() / 3600)
    trends["incidents"] = {
        "source": "incident filenames (report time) and receipt record times on master and swarm/incidents",
        "reports_per_day_30d": [{"date": d, "reports": n} for d, n in sorted(daily.items())],
        "review_latency_hours_by_week": [
            {
                "week": w,
                "reviewed": len(v),
                "median": round(statistics.median(v), 1),
                "p90": round(sorted(v)[int(0.9 * (len(v) - 1))], 1),
            }
            for w, v in sorted(weekly.items())
        ],
    }
    if merged and merged.get("daily"):
        trends["completion"] = {
            "source": "merged pull requests (GitHub API), open-to-merge hours",
            "daily_14d": merged["daily"],
        }
    return trends


def collect(now=None, can=None):
    """Read shared state once and observe all six mechanisms. Returns the assembled snapshot."""
    started = time.monotonic()
    now = _t(now) or dt.datetime.now(dt.timezone.utc)
    f, pr, swarm, convergence = _modules()
    notes = []
    ok, _ = f._fetch_master(strict=False)
    master = f.git("rev-parse", "origin/master")[1] if ok else ""
    head = f.git("rev-parse", "HEAD")[1]
    can = set(can or swarm.SIBLING_CAN.split(","))
    for ref in ("swarm/incidents",):
        f.git("fetch", "-q", "--no-tags", "origin", f"+refs/heads/{ref}:refs/remotes/origin/{ref}")
    state = {"can": can}
    try:
        state["claims"] = f.load("claims")
        cards = f.load("blog")
        state["holds"] = f.holds(strict=False)
        state["flags"] = f.open_flags(fetch=False, strict=False)
        prs, pr_error = f.read_open_prs()
        state["prs"] = prs or []
        review_lines, pending = f.review_projection(state["claims"] + cards, prs, pr_error)
        state["queue_state"] = f.read_workstation_queue_state(fetch=True)
        state["pressure"] = f.workstation_pressure(
            state["claims"],
            state["holds"],
            state["flags"],
            prs,
            pr_error,
            review_lines,
            pending,
            state["queue_state"],
            can=can,
        )
        r2r = f.result_to_release(
            state["claims"],
            state["holds"],
            state["flags"],
            prs,
            pr_error,
            review_lines,
            pending,
            state["queue_state"],
            state["pressure"],
            can=can,
        )
        state["release_ids"] = r2r["release_state"].get("release_critical_ids") or ()
        base_ok = prs is not None
    except (Exception, SystemExit) as exc:  # noqa: BLE001
        base_ok = False
        notes.append(f"shared state unreadable: {type(exc).__name__}: {str(exc)[:200]}")
    merged = _guard(merged_recent, now)
    if isinstance(merged, dict) and merged.get("ok") is False:
        notes.append(f"merged-PR history unavailable: {merged['error']}")
        merged = None
    state["merged_recent"] = merged
    timings = {}

    def timed(name, fn, *a):
        t0 = time.monotonic()
        r = _guard(fn, *a)
        timings[name] = round(time.monotonic() - t0, 1)
        return r

    trends = _guard(repository_trends, f, now, merged)
    if isinstance(trends, dict) and trends.get("ok") is False:
        notes.append(f"repository trends unavailable: {trends['error']}")
        trends = {}
    state["trends"] = trends
    down = {"ok": False, "error": notes[0] if notes else "shared state unreadable"}
    cr = timed("code-red", observe_code_red, f, pr, state) if base_ok else down
    inc = timed("incidents", observe_incidents, swarm)
    fl = timed("flags", observe_flags, f, state) if base_ok else down
    ws = timed("workstation", observe_workstation, f, pr, state) if base_ok else down
    cv = timed("convergence", observe_convergence, convergence, state) if base_ok else down
    fw = timed("flow", observe_flow, f, pr, swarm, state) if base_ok else down
    mechs = [
        assess_code_red(cr),
        assess_incidents(inc, now),
        assess_flags(fl, now),
        assess_workstation(ws, now),
        assess_convergence(cv),
        assess_flow(fw, now),
    ]
    if master and head and master != head:
        notes.append(
            f"checkout {head[:12]} differs from origin/master {master[:12]}; "
            "card-derived readings may lag"
        )
    activity = _guard(activity_counts, f)
    run = os.environ.get("GITHUB_RUN_ID")
    revisions = {}
    for path in sorted({GENERATOR_FILE, *(p for v in SENSOR_FILES.values() for p in v)}):
        rc, blob_id = f.git("rev-parse", f"HEAD:{path}")
        revisions[path] = blob_id.strip()[:12] if rc == 0 else None
    meta = {
        "source": {
            "repository": REPO,
            "master": master,
            "checkout": head,
            "generator": "frontier/tools/health.py",
            "generator_revision": revisions.get(GENERATOR_FILE),
            "revisions": revisions,
            "capabilities_assumed": sorted(can),
            "workflow_run": f"{GH}/actions/runs/{run}" if run else None,
            "collection_seconds": round(time.monotonic() - started, 1),
            "sensor_seconds": timings,
        },
        "activity": activity if activity.get("ok") is not False else {},
        "trends": trends,
        "notes": notes,
    }
    return assemble(mechs, meta, now)


BRANCH_README = """# observatory/health

The swarm health observatory's published observations, written by the `Swarm health` workflow
(`.github/workflows/swarm-health.yml`) from `frontier/tools/health.py` on master. A data-only
branch: it shares no history with the code, and nothing in the swarm reads it.

| file | what it is |
|---|---|
| `current/health.json` | the latest snapshot (schema `mibz2.swarm-health/1`) |
| `current/summary.md` | the same snapshot as plain Markdown |
| `current/badges/*.json` | shields.io endpoint badges, one per mechanism, plus `overall` and `observed` |
| `history/episodes.json` | every condition episode: first and last observed, recurrence, verified relief |
| `history/samples-YYYY-MM.jsonl` | one compact line per observation: each mechanism's state |

Every commit is one observation; `git log` on this branch is the observation history.

**Freshness.** `observed_at` is when the observation was taken; the workflow runs about every
30 minutes. Past `freshness.stale_after_minutes` a snapshot says nothing about current health.
An absent warning means health only where the mechanism's `completeness` is `complete`.

**States.** `healthy`: no pathology on a complete observation. `regulating`: a legitimate
constraint is operating. `obstructed`: useful work cannot progress through its expected
mechanism. `unknown`: necessary observations are unavailable or partial. `stale`: the source is
too old to establish current health.

How to read and check it: https://lmmx.github.io/mibz2/health/guide/
"""


def failed_snapshot(error, now):
    """What is published when the observatory itself fails: every mechanism unavailable."""
    mechs = [unavailable(mid, f"observatory failure: {error}") for mid, _, _ in MECHANISMS]
    return assemble(
        mechs,
        {
            "source": {"repository": REPO, "generator": "frontier/tools/health.py"},
            "notes": [f"the observatory failed: {error}"],
        },
        now,
    )


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--json", action="store_true", help="print the snapshot as JSON")
    ap.add_argument(
        "--from", dest="source", help="publish this saved snapshot (JSON) instead of observing"
    )
    ap.add_argument("--out", help="write the publication bundle (current/, history/) here")
    ap.add_argument("--history", help="read previous history/ from this directory (default: --out)")
    ap.add_argument("--now", help="observation time (ISO), for replay")
    ap.add_argument(
        "--can",
        default="",
        help="capabilities assumed for takeability (default: a fresh sibling's)",
    )
    args = ap.parse_args(argv)
    can = {x for x in args.can.split(",") if x} or None
    if args.source:
        snap = json.loads(pathlib.Path(args.source).read_text())
        snap.pop("history", None)
    else:
        try:
            # Sensors may print; stdout is reserved for the snapshot itself.
            with contextlib.redirect_stdout(sys.stderr):
                snap = collect(now=args.now, can=can)
        except Exception as exc:  # noqa: BLE001 - publish the failure, never silence
            snap = failed_snapshot(
                f"{type(exc).__name__}: {str(exc)[:200]}",
                _t(args.now) or dt.datetime.now(dt.timezone.utc),
            )
    if args.out:
        write_bundle(snap, args.out, args.history)
        (pathlib.Path(args.out) / "README.md").write_text(BRANCH_README)
    if args.json:
        print(json.dumps(snap, indent=1))
    elif not args.out:
        print(summary_markdown(snap))
    else:
        print(
            f"health {snap['overall']['state']}: {snap['overall']['summary']} "
            f"({snap['source'].get('collection_seconds', '?')} s) -> {args.out}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
