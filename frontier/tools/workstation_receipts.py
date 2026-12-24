"""Workstation receipts: what the workstation is doing, read from the evidence branch.

A queued or manual workstation run publishes small immutable JSON receipts beside its bundle on
origin's `evidence` branch (bench/receipt.sh), under receipts/<recipe>/<start>-<pin12>/:

    started.json   the exact pin, branch, args, start, host, the waiter's log, and, when the
                   queue line declares expect=, expect_seconds, eta and overdue_at
    evidence.json  the archived bundle: run, bundle path, evidence commit, sha256, outcome
    ended.json     the exit status and end time

    ended.json may carry outcome "interrupted" (the runner saw a signal, or found the attempt
                   unended at a later dispatch): shown as interrupted, never as failed or passed.

A signalled job the runner saw and would not start leaves refusals/<recipe>/<pin12>-<key>.json
(event refused: recipe, pin, stage, reason, refused_at, branch_head). It is not an attempt and
consumes nothing. read_refusals/refusal_lines show the latest one per recipe until it is cleared
(a later attempt of the recipe started) or superseded (the recipe's ready pin is a different
commit): a refusal names its cause, and an agent with repository access alone can correct it.

Nothing is posted to an issue and nothing is addressed to anyone: these files are the shared
record, and this module only reads them. An attempt is classified from its own receipts and the
clock, never from a message: evidenced, failed, ended without evidence, running (with its ETA),
overdue (past overdue_at without an end), unended (no estimate, past UNENDED_HOURS), or
superseded (a later attempt started without this one's end being recorded; this assumes one
workstation, as its machine lock does).
A cooperative attempt (started.json says `cooperative`) also publishes batch-NNNN.json per
archived batch and may publish suspended.json; it is classified by the shared lifecycle
(experiment_lifecycle.interpret, bench/cooperative/LIFECYCLE.md): yielded, stalled, suspended,
superseded (only by an explicit receipt), recovery-required, evidenced (final only), running,
overdue or malformed. A later start never supersedes a cooperative attempt: it yields by design.
Malformed receipts are reported as such, never guessed at. The receipts are observations, not
verdicts: a bundle's scientific reading belongs to the claim that registered the run.
"""

import datetime as dt
import importlib.util
import json
import pathlib
import re
import subprocess
import sys

ROOT = "receipts/"
EVENTS = ("started", "evidence", "ended")  # (a refusal is not an attempt: see read_refusals)
COOPERATIVE_STATES = {  # experiment_lifecycle state -> the row state shown here
    "complete": "evidenced",
    "recovery-required": "recovery-required",
}
UNENDED_HOURS = 12  # an unestimated attempt without an end is reported after this long
RECENT_DAYS = 14  # how far back the brief and `frontier.py workstation` look
_PATH = re.compile(
    r"^receipts/(?P<recipe>[A-Za-z0-9._-]+)/(?P<stamp>\d{8}T\d{6}Z)-(?P<pin12>[0-9a-f]{12})/"
    r"(?P<event>started|evidence|ended|suspended|batch-\d{4})\.json$"
)


def _lifecycle():
    mod = sys.modules.get("experiment_lifecycle")
    if mod is None:
        path = pathlib.Path(__file__).resolve().parent / "experiment_lifecycle.py"
        spec = importlib.util.spec_from_file_location("experiment_lifecycle", path)
        mod = importlib.util.module_from_spec(spec)
        sys.modules["experiment_lifecycle"] = mod
        spec.loader.exec_module(mod)
    return mod


def _git(cwd, *args, stdin=None):
    p = subprocess.run(
        ["git", *args], cwd=cwd, input=stdin, capture_output=True, text=True, check=False
    )
    return p.returncode, p.stdout


def _ts(value):
    try:
        return dt.datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
    except (TypeError, ValueError):
        return None


def read(cwd=None, ref="refs/remotes/origin/evidence", now=None, days=RECENT_DAYS):
    """(attempts, error): {attempt id: {event: receipt dict, or {"malformed": reason}}}.

    Only attempts started within `days` of `now` are read (None reads all). The ref is read as
    it is: fetching it is the caller's business. error is a string when the ref or its tree
    cannot be read (unknown, never "idle")."""
    rc, sha = _git(cwd, "rev-parse", "--verify", "-q", f"{ref}^{{commit}}")
    if rc != 0:
        return {}, f"{ref} is unavailable"
    sha = sha.strip()
    rc, out = _git(cwd, "ls-tree", "-r", "--name-only", sha, ROOT)
    if rc != 0:
        return {}, f"cannot list {ROOT} on {ref}"
    now = now or dt.datetime.now(dt.timezone.utc)
    floor = None if days is None else now - dt.timedelta(days=days)
    wanted = []
    for path in out.splitlines():
        m = _PATH.match(path)
        if not m:
            continue
        start = dt.datetime.strptime(m["stamp"], "%Y%m%dT%H%M%SZ").replace(tzinfo=dt.timezone.utc)
        if floor and start < floor:
            continue
        wanted.append((m, path))
    attempts = {}
    if not wanted:
        return attempts, None
    p = subprocess.run(
        ["git", "cat-file", "--batch"],
        cwd=cwd,
        capture_output=True,
        check=False,
        input="".join(f"{sha}:{p}\n" for _, p in wanted).encode(),
    )
    if p.returncode != 0:
        return {}, f"cannot read receipts on {ref}"
    blob, pos = p.stdout, 0
    for m, _path in wanted:
        nl = blob.index(b"\n", pos)
        header = blob[pos:nl].split()
        pos = nl + 1
        attempt = f"{m['recipe']}/{m['stamp']}-{m['pin12']}"
        if len(header) < 3 or header[1] != b"blob":
            attempts.setdefault(attempt, {})[m["event"]] = {"malformed": "missing"}
            continue
        size = int(header[2])
        raw = blob[pos : pos + size].decode(errors="replace")
        pos += size + 1
        try:
            rec = json.loads(raw)
            if not isinstance(rec, dict):
                raise ValueError("not an object")
            if rec.get("attempt") not in (None, attempt):
                raise ValueError(f"names attempt {rec.get('attempt')!r}")
        except ValueError as e:
            rec = {"malformed": str(e)[:80]}
        attempts.setdefault(attempt, {})[m["event"]] = rec
    return attempts, None


def classify(attempts, now=None, unended_hours=UNENDED_HOURS):
    """One row per attempt, newest first: {attempt, recipe, pin, state, detail, ...}."""
    now = now or dt.datetime.now(dt.timezone.utc)
    rows = []
    for attempt, ev in attempts.items():
        recipe, rest = attempt.split("/", 1)
        stamp = rest.split("-", 1)[0]
        start = dt.datetime.strptime(stamp, "%Y%m%dT%H%M%SZ").replace(tzinfo=dt.timezone.utc)
        st, evd, end = (ev.get(k) or {} for k in EVENTS)
        bad = sorted(k for k, v in ev.items() if isinstance(v, dict) and v.get("malformed"))
        row = {
            "attempt": attempt,
            "recipe": recipe,
            "pin": st.get("pin") or end.get("pin") or rest.split("-", 1)[1],
            "branch": st.get("branch", ""),
            "start": start,
            "eta": _ts(st.get("eta")),
            "overdue_at": _ts(st.get("overdue_at")),
            "evidence": evd if evd and not evd.get("malformed") else None,
            "exit": end.get("exit") if end and not end.get("malformed") else None,
            "ended_at": _ts(end.get("ended_at")),
        }
        cooperative = bool(st.get("cooperative")) or any(k.startswith("batch-") for k in ev)
        row["cooperative"] = cooperative
        # the exploratory lane (frontier/OPERATIONS.md): a run labelled so is never acceptance or
        # adoption evidence, whatever its state; the label is in the receipts, read as written
        lane = st.get("lane") or (evd.get("lane") if evd else None) or end.get("lane") or ""
        row["lane"] = lane if isinstance(lane, str) else ""
        if cooperative and not bad:
            res = _lifecycle().interpret(ev, now, attempt, overrun_hours=unended_hours)
            row["state"] = COOPERATIVE_STATES.get(res["state"], res["state"])
            row["detail"] = res["detail"]
            row["batches_done"] = res["batches_done"]
            if res["state"] == "recovery-required":
                row["detail"] += (
                    f" (recover the retained bundle, never rerun); log {end.get('log') or st.get('log') or '?'}"
                )
        elif bad:
            row["state"], row["detail"] = "malformed", f"malformed receipt(s): {', '.join(bad)}"
        elif row["evidence"]:
            e = row["evidence"]
            row["state"] = "evidenced"
            row["detail"] = (
                f"{e.get('run')} sha256 {str(e.get('sha256'))[:12]} at evidence "
                f"{str(e.get('evidence_commit'))[:8]}: {e.get('outcome', '')}"
            )
            if row["exit"] not in (None, 0):
                row["detail"] += f" (just submit exited {row['exit']})"
        elif end and end.get("outcome") == "interrupted":
            row["state"] = "interrupted"
            row["detail"] = (
                f"{end.get('why') or 'interrupted'}; a bundle may still be archived: check the "
                f"evidence branch; log {end.get('log') or st.get('log') or '?'}"
            )
        elif end:
            if row["exit"] == 0:
                row["state"], row["detail"] = (
                    "ended without evidence",
                    "exit 0, no evidence receipt",
                )
            else:
                row["state"] = "failed"
                row["detail"] = (
                    f"exit {row['exit']}, no evidence receipt (a bundle may still be archived: "
                    f"check the evidence branch); log {end.get('log') or '?'}"
                )
        elif not st:
            row["state"], row["detail"] = "malformed", "no started receipt"
        elif row["overdue_at"] and now >= row["overdue_at"]:
            row["state"] = "overdue"
            row["detail"] = (
                f"no end receipt {_age(now - start)} after its start; ETA was "
                f"{_hm(row['eta'])}, overdue since {_hm(row['overdue_at'])}"
            )
        elif row["overdue_at"]:
            row["state"] = "running"
            row["detail"] = f"ETA {_hm(row['eta'])}, overdue after {_hm(row['overdue_at'])}"
        elif now - start >= dt.timedelta(hours=unended_hours):
            row["state"] = "unended"
            row["detail"] = (
                f"no end receipt {_age(now - start)} after its start; no estimate declared"
            )
        else:
            row["state"], row["detail"] = (
                "running",
                "no estimate declared (expect= on its queue line)",
            )
        if row["lane"]:
            row["detail"] = (
                f"[{row['lane']} lane: never acceptance or adoption evidence] {row['detail']}"
            )
        rows.append(row)
    rows.sort(key=lambda r: r["start"], reverse=True)
    # one machine lock: a later start means an earlier unended attempt is not still running
    later = None
    for r in rows:
        if later and not r.get("cooperative") and r["state"] in ("running", "overdue", "unended"):
            r["state"] = "superseded"
            r["detail"] = f"no end receipt, and {later} started after it"
        later = later or r["attempt"]
    return rows


def _hm(t):
    return t.strftime("%Y-%m-%d %H:%MZ") if t else "?"


def _age(d):
    m = int(d.total_seconds() // 60)
    return f"{m // 60} h {m % 60:02d} min" if m >= 60 else f"{m} min"


def lines(rows, error=None, limit=8):
    """Report lines for `frontier.py workstation` (and, filtered, for the brief)."""
    if error:
        return [f"- unknown: {error} (no receipt can be read; not the same as idle)"]
    if not rows:
        return [
            f"- no receipts in the last {RECENT_DAYS} days (receipts start with this migration)"
        ]
    out = []
    for r in rows[:limit]:
        out.append(
            f"- {r['state']}: {r['recipe']} @ {r['pin'][:12]} started {_hm(r['start'])}: "
            f"{r['detail']} (receipts/{r['attempt']}/)"
        )
    if len(rows) > limit:
        out.append(f"- ... {len(rows) - limit} older attempt(s)")
    return out


def brief_lines(rows, error=None, refusals=()):
    """At most a few lines: only what someone may need to act on or wait for. `refusals` are
    unresolved_refusals pairs."""
    if error:
        return [f"- workstation receipts unknown: {error}"]
    act = [
        r
        for r in rows
        if r["state"]
        in ("running", "overdue", "unended", "malformed", "yielded", "stalled", "suspended")
    ]
    recent = [
        r for r in rows if r["state"] in ("failed", "ended without evidence", "recovery-required")
    ][:2]
    out = lines(act + recent, limit=4) if act or recent else []
    out = refusal_lines(list(refusals)) + out
    if any(r["state"] in ("overdue", "unended") for r in act):
        out.append(
            "- an overdue attempt is an observation, not a verdict: inspecting the workstation is "
            "owner-only (needs_louis); repository side, wait for or read back its exact-pin evidence"
        )
    return out


_REFUSAL = re.compile(
    r"^refusals/(?P<recipe>[A-Za-z0-9._-]+)/(?P<pin12>[0-9a-f]{12})-(?P<key>[0-9a-f]{8})\.json$"
)


def read_refusals(cwd=None, ref="refs/remotes/origin/evidence", now=None, days=RECENT_DAYS):
    """(refusals, error): refusal receipts newest first, each a dict with its path. Malformed
    files are skipped (a refusal is an observation; it never blocks a reader)."""
    rc, sha = _git(cwd, "rev-parse", "--verify", "-q", f"{ref}^{{commit}}")
    if rc != 0:
        return [], f"{ref} is unavailable"
    sha = sha.strip()
    rc, out = _git(cwd, "ls-tree", "-r", "--name-only", sha, "refusals/")
    if rc != 0:
        return [], None
    now = now or dt.datetime.now(dt.timezone.utc)
    floor = None if days is None else now - dt.timedelta(days=days)
    found = []
    for path in out.splitlines():
        m = _REFUSAL.match(path)
        if not m:
            continue
        rc, raw = _git(cwd, "show", f"{sha}:{path}")
        try:
            rec = json.loads(raw)
            when = _ts(rec["refused_at"])
            if (
                rc != 0
                or not isinstance(rec, dict)
                or rec.get("event") != "refused"
                or when is None
            ):
                continue
            if rec.get("recipe") != m["recipe"] or not str(rec.get("pin", "")).startswith(
                m["pin12"]
            ):
                continue
        except (ValueError, KeyError, TypeError):
            continue
        if floor and when < floor:
            continue
        rec["path"], rec["when"] = path, when
        found.append(rec)
    found.sort(key=lambda r: r["when"], reverse=True)
    return found, None


def unresolved_refusals(refusals, rows, current=None):
    """The latest refusal of each recipe that nothing has since resolved.

    Cleared: an attempt of the recipe started after it (the corrected job progressed).
    Superseded: `current` (recipe -> the commit its ready tag names, when known) is another
    commit, so a corrected dispatch is waiting. Returned as (refusal, note) pairs; note is ""
    for an open refusal, else why it is no longer blocking."""
    started = {}
    for r in rows:
        started[r["recipe"]] = max(started.get(r["recipe"], r["start"]), r["start"])
    latest, out = {}, []
    for ref in refusals:
        latest.setdefault(ref["recipe"], ref)
    for recipe, ref in latest.items():
        if recipe in started and started[recipe] >= ref["when"]:
            continue
        pin = (current or {}).get(recipe)
        out.append(
            (
                ref,
                f"superseded: ready/{recipe} now names {pin[:12]}, awaiting its dispatch"
                if pin and pin != ref["pin"]
                else "",
            )
        )
    out.sort(key=lambda p: p[0]["when"], reverse=True)
    return out


def refusal_lines(pairs, limit=3):
    out = []
    for ref, note in pairs[:limit]:
        head = (
            f" ({ref['branch']} head {ref['branch_head'][:12]})" if ref.get("branch_head") else ""
        )
        tail = (
            f" [{note}]"
            if note
            else " [open: nothing ran and nothing was consumed; correct and re-signal]"
        )
        out.append(
            f"- refused: {ref['recipe']} @ {ref['pin'][:12]} at {ref['stage']}, {_hm(ref['when'])}: "
            f"{ref['reason']}{head} ({ref['path']}){tail}"
        )
    return out
