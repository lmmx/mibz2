#!/usr/bin/env python3
"""Research flow: a deterministic, read-only forecast of uncovered workstation minutes.

Claim `anticipatory-research-flow`, Stage 1 (frontier/flow/RULES.md holds the frozen question,
contract and decision rules). This module predicts; it never acts. It changes no priority, launch,
queue, tag, ownership or spending, and nothing in frontier.py consults it for a decision.

A snapshot (schema `research-flow/1`) is a plain JSON object:

    {"schema": "research-flow/1", "cutoff": ISO, "source": {...exact pins...},
     "runs":        [{"recipe", "pin", "start", "end"|null, "outcome"?, "expect_s"?, "ref"?}],
     "admissions":  [{"recipe", "pin"|null, "at", "until"|null, "blocked"?, "ref"?}],
     "availability":[{"from", "to"|null, "state": "available"|"offline"|"unknown"}]}

Times are UTC `YYYY-MM-DDTHH:MM:SSZ`. A run without `end` had not ended by the cutoff (or its end
was never recorded). An admission is queued supply: present from `at` until `until` (withdrawn) or
until a run of the same recipe (and, when both pins are known, a matching pin) starts.

Guarantees, each exercised by tests/test_research_flow.py:
- Deterministic: identical input (in any record order) gives byte-identical canonical output.
- No future leakage: every forecast at time t reads only `prefix(snapshot, t)`.
- Exact-pin dedup: one underlying obligation counts once; a re-pinned admission supersedes the
  older pin of the same recipe; an admission already consumed by a matching start is not supply.
- No credit for blocked or unacquired work: blocked admissions and candidate actions are never
  supply; a candidate's effect is reported separately as a marginal avoided gap.
- Unknown is not zero: missing estimates, overrun, undated records and unknown/offline
  availability make the forecast unknown/offline instead of inventing a number.
"""

import argparse
import datetime as dt
import hashlib
import json
import pathlib
import statistics
import subprocess
import sys

SCHEMA = "research-flow/1"
HORIZONS = (60, 90)
THRESHOLD = 15  # minutes of forecast gap that count as a binary pressure signal
STATES = ("available", "offline", "unknown")
FMT = "%Y-%m-%dT%H:%M:%SZ"


class SnapshotError(ValueError):
    """A malformed snapshot: refused, never guessed at."""


# ---------------------------------------------------------------- time and canonical form


def ts(value):
    """Seconds since the epoch for an exact UTC stamp; SnapshotError otherwise."""
    if not isinstance(value, str):
        raise SnapshotError(f"timestamp {value!r} is not a string")
    try:
        return int(dt.datetime.strptime(value, FMT).replace(tzinfo=dt.timezone.utc).timestamp())
    except ValueError:
        raise SnapshotError(f"timestamp {value!r} is not {FMT}") from None


def iso(seconds):
    return dt.datetime.fromtimestamp(seconds, dt.timezone.utc).strftime(FMT)


def _r(x):
    return None if x is None else round(float(x), 3)


def canonical(obj):
    """Canonical JSON bytes: sorted keys, no whitespace variance, floats already rounded."""
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode()


def digest(obj):
    return hashlib.sha256(canonical(obj)).hexdigest()


def family(recipe):
    """Recipes whose service is pooled for estimation (as in the 29 November replay)."""
    return "bench-recalibrate" if recipe.startswith("bench-recalibrate-") else recipe


def pins_match(a, b):
    """Recorded pins are often prefixes; unknown (None) matches nothing exactly."""
    if not a or not b:
        return False
    return a.startswith(b) or b.startswith(a)


# ---------------------------------------------------------------- normalisation


def normalise(snapshot):
    """Validate and canonicalise. Returns a new snapshot dict with integer-second times
    (`_s` keys), sorted, deduplicated records, and `undated` counts. Raises SnapshotError."""
    if not isinstance(snapshot, dict) or snapshot.get("schema") != SCHEMA:
        raise SnapshotError(f"not a {SCHEMA} snapshot")
    cutoff = ts(snapshot.get("cutoff"))
    runs, undated = {}, 0
    for r in snapshot.get("runs") or ():
        if not isinstance(r, dict) or not isinstance(r.get("recipe"), str) or not r["recipe"]:
            raise SnapshotError(f"run without a recipe: {r!r}")
        if r.get("start") in (None, ""):
            undated += 1
            continue
        start = ts(r["start"])
        end = ts(r["end"]) if r.get("end") not in (None, "") else None
        if end is not None and end < start:
            raise SnapshotError(f"run {r['recipe']} ends before it starts")
        if start > cutoff or (end is not None and end > cutoff):
            raise SnapshotError(f"run {r['recipe']} at {r['start']} is after the cutoff")
        pin = r.get("pin") or None
        key = (r["recipe"], pin or "", start)
        rec = {"recipe": r["recipe"], "pin": pin, "start_s": start, "end_s": end}
        for k in ("outcome", "ref"):
            if r.get(k) not in (None, ""):
                rec[k] = str(r[k])
        if isinstance(r.get("expect_s"), int) and r["expect_s"] > 0:
            rec["expect_s"] = r["expect_s"]
        if key in runs and runs[key] != rec:
            raise SnapshotError(f"conflicting duplicate run {key}")
        runs[key] = rec
    ordered = sorted(runs.values(), key=lambda r: (r["start_s"], r["recipe"], r["pin"] or ""))
    for i, r in enumerate(ordered):
        # One workstation (its machine lock): a run with no recorded end had ended, at an unknown
        # time, by the next recorded start. Its possible extent is [start, bound).
        if r["end_s"] is None:
            later = [x["start_s"] for x in ordered[i + 1:] if x["start_s"] > r["start_s"]]
            r["bound_s"] = later[0] if later else None
    adm = {}
    for a in snapshot.get("admissions") or ():
        if not isinstance(a, dict) or not isinstance(a.get("recipe"), str) or not a["recipe"]:
            raise SnapshotError(f"admission without a recipe: {a!r}")
        if a.get("at") in (None, ""):
            undated += 1
            continue
        at = ts(a["at"])
        until = ts(a["until"]) if a.get("until") not in (None, "") else None
        if at > cutoff or (until is not None and (until < at or until > cutoff)):
            raise SnapshotError(f"admission {a['recipe']} at {a['at']} is out of range")
        pin = a.get("pin") or None
        rec = {"recipe": a["recipe"], "pin": pin, "at_s": at, "until_s": until}
        if a.get("blocked"):
            rec["blocked"] = str(a["blocked"])
        if a.get("ref"):
            rec["ref"] = str(a["ref"])
        key = (a["recipe"], pin or "", at)
        prev = adm.get(key)
        if prev is not None and prev != rec:
            # The same obligation recorded twice: keep the earliest withdrawal, never two.
            ends = [u for u in (prev["until_s"], until) if u is not None]
            rec = dict(prev, until_s=min(ends) if ends else None)
        adm[key] = rec
    avail = []
    for v in snapshot.get("availability") or ():
        if v.get("state") not in STATES:
            raise SnapshotError(f"availability state {v.get('state')!r}")
        f = ts(v.get("from"))
        to = ts(v["to"]) if v.get("to") not in (None, "") else None
        if to is not None and to < f:
            raise SnapshotError("availability interval ends before it starts")
        avail.append({"from_s": f, "to_s": to, "state": v["state"]})
    return {
        "cutoff_s": cutoff,
        "source": snapshot.get("source") or {},
        "runs": ordered,
        "admissions": sorted(adm.values(), key=lambda a: (a["at_s"], a["recipe"], a["pin"] or "")),
        "availability": sorted(avail, key=lambda v: (v["from_s"], v["to_s"] or 0, v["state"])),
        "undated": undated,
    }


def prefix(snap, t):
    """What was observable at t: nothing later than t survives, not even a later end."""
    runs = []
    for r in snap["runs"]:
        if r["start_s"] > t:
            continue
        ended = r["end_s"] is not None and r["end_s"] <= t
        rec = {k: v for k, v in r.items() if k not in ("outcome", "bound_s") or ended}
        rec["end_s"] = r["end_s"] if ended else None
        if r["end_s"] is None and r.get("bound_s") is not None and r["bound_s"] <= t:
            rec["superseded"] = True  # visible at t: a later start shows it is no longer running
        runs.append(rec)
    adm = []
    for a in snap["admissions"]:
        if a["at_s"] > t:
            continue
        rec = dict(a)
        rec["until_s"] = a["until_s"] if a["until_s"] is not None and a["until_s"] <= t else None
        adm.append(rec)
    avail = [
        dict(v, to_s=v["to_s"] if v["to_s"] is not None and v["to_s"] <= t else None)
        for v in snap["availability"]
        if v["from_s"] <= t
    ]
    return {"cutoff_s": t, "runs": runs, "admissions": adm, "availability": avail,
            "undated": snap["undated"], "source": snap["source"]}


# ---------------------------------------------------------------- estimation and supply


def service_estimate(pre, recipe):
    """(seconds, basis) from runs returned within the prefix; (None, 'none') if no history."""
    done = [r for r in pre["runs"] if r["end_s"] is not None]
    same = [r for r in done if family(r["recipe"]) == family(recipe)]
    pool, basis = (same, "recipe") if same else (done, "all")
    if not pool:
        return None, "none"
    return statistics.median(r["end_s"] - r["start_s"] for r in pool), basis


def availability_at(pre, t):
    """'available', 'offline', 'unknown', or 'assumed' when nothing was recorded."""
    state = "assumed"
    for v in pre["availability"]:
        if v["from_s"] <= t and (v["to_s"] is None or t < v["to_s"]):
            state = v["state"]
    return state


def supply(pre, t):
    """(items, reasons): the projected supply at t and anything that makes it unknown.

    items: dicts with kind running|pending, recipe, pin, arrival (minutes from t, always 0 for
    supply that is already ready or running), service (remaining minutes) and basis."""
    items, reasons = [], []
    if pre["undated"]:
        reasons.append(f"{pre['undated']} undated record(s)")
    running = [r for r in pre["runs"] if r["end_s"] is None and not r.get("superseded")]
    for r in running:
        est, basis = service_estimate(pre, r["recipe"])
        elapsed = t - r["start_s"]
        if est is None:
            reasons.append(f"no service history for running {r['recipe']}")
            continue
        if elapsed > est:
            reasons.append(f"running {r['recipe']} overran its estimate ({elapsed // 60} > {est / 60:.1f} min)")
            continue
        items.append({"kind": "running", "recipe": r["recipe"], "pin": r["pin"], "arrival": 0.0,
                      "service": (est - elapsed) / 60, "basis": basis})
    latest = {}
    for a in pre["admissions"]:
        if a["until_s"] is not None:
            continue
        # Exact-pin dedup and re-pin supersession first: one obligation per recipe, the latest
        # admission. An older pin it replaced is stale, never separate supply.
        prev = latest.get(a["recipe"])
        if prev is None or (a["at_s"], a["pin"] or "") >= (prev["at_s"], prev["pin"] or ""):
            latest[a["recipe"]] = a
    for recipe in sorted(latest):
        a = latest[recipe]
        if a.get("blocked"):
            continue  # held, owner-blocked or unacquired: no credit
        consumed = any(
            r["recipe"] == a["recipe"] and r["start_s"] >= a["at_s"]
            and (a["pin"] is None or r["pin"] is None or pins_match(a["pin"], r["pin"]))
            for r in pre["runs"]
        )
        if consumed:
            continue
        est, basis = service_estimate(pre, recipe)
        if est is None:
            reasons.append(f"no service history for queued {recipe}")
            continue
        items.append({"kind": "pending", "recipe": recipe, "pin": a["pin"], "arrival": 0.0,
                      "service": est / 60, "basis": basis})
    return items, reasons


def uncovered(items, horizon):
    """G_H: idle minutes in [0, H) of a serial, work-conserving, non-preemptive machine."""
    clock = busy = 0.0
    for it in sorted(items, key=lambda i: (i["arrival"], i["service"], i.get("recipe", ""))):
        start = max(clock, it["arrival"])
        if start >= horizon:
            break
        busy += min(start + it["service"], horizon) - start
        clock = start + it["service"]
    return max(0.0, horizon - busy)


def coverage(items):
    """D: minutes until the projected contiguous supply runs out (from 0)."""
    clock = 0.0
    for it in sorted(items, key=lambda i: (i["arrival"], i["service"], i.get("recipe", ""))):
        if it["arrival"] > clock:
            break
        clock += it["service"]
    return clock


def marginal(items, candidate, horizon):
    """Delta_j = G_H(S) - G_H(S + {(L_j, B_j)}): conditional machine minutes, not saved time."""
    extra = {"arrival": float(candidate[0]), "service": float(candidate[1]), "recipe": "~candidate"}
    return uncovered(items, horizon) - uncovered(items + [extra], horizon)


def forecast(snap, t, horizon, candidates=()):
    """The read-only forecast at t from prefix(snap, t) alone."""
    pre = prefix(snap, t)
    items, reasons = supply(pre, t)
    avail = availability_at(pre, t)
    out = {
        "at": iso(t), "horizon": horizon, "availability": avail,
        "supply": [dict(i, service=_r(i["service"]), arrival=_r(i["arrival"])) for i in items],
        "reasons": reasons,
    }
    if avail in ("offline", "unknown"):
        out.update(state=avail, gap=None, coverage=None)
    elif reasons:
        out.update(state="unknown", gap=None, coverage=None)
    else:
        out.update(state="ok", gap=_r(uncovered(items, horizon)), coverage=_r(coverage(items)))
    pending = [i for i in items if i["kind"] == "pending"]
    out["reactive"] = not pending and not any("queued" in r for r in reasons)
    if out["state"] == "ok":
        out["marginal"] = [
            {"lead": _r(L), "service": _r(B), "avoided": _r(marginal(items, (L, B), horizon))}
            for L, B in candidates
        ]
    return out


# ---------------------------------------------------------------- historical replay


def _actual(snap, t, horizon):
    """(gap minutes, censored) over [t, t+H) from the union of recorded run intervals."""
    end_w = t + horizon * 60
    spans = []
    for r in snap["runs"]:
        if r["start_s"] >= end_w:
            continue
        if r["end_s"] is None:
            if r.get("bound_s") is not None and r["bound_s"] <= t:
                continue  # ended (time unknown) before the window opened
            return None, True
        if r["end_s"] <= t:
            continue
        spans.append((max(r["start_s"], t), min(r["end_s"], end_w)))
    busy, cur_s, cur_e = 0, None, None
    for s, e in sorted(spans):
        if cur_e is None or s > cur_e:
            if cur_e is not None:
                busy += cur_e - cur_s
            cur_s, cur_e = s, e
        else:
            cur_e = max(cur_e, e)
    if cur_e is not None:
        busy += cur_e - cur_s
    return (horizon * 60 - busy) / 60, False


def _binary(pairs):
    tp = sum(p and a for p, a in pairs)
    fp = sum(p and not a for p, a in pairs)
    fn = sum(a and not p for p, a in pairs)
    tn = len(pairs) - tp - fp - fn
    f1 = (2 * tp / (2 * tp + fp + fn)) if (2 * tp + fp + fn) else None
    return {"tp": tp, "fp": fp, "fn": fn, "tn": tn, "f1": _r(f1)}


def replay(snapshot, since=None, horizons=HORIZONS, threshold=THRESHOLD):
    """Score the predictors of RULES.md at every recorded start t (since <= t, t + H <= cutoff)."""
    snap = normalise(snapshot)
    floor = ts(since) if since else None
    points, summary = [], []
    for h in horizons:
        rows = []
        counts = {"window_past_cutoff": 0, "censored": 0, "unknown": 0, "offline": 0}
        for r in snap["runs"]:
            t = r["start_s"]
            if floor is not None and t < floor:
                continue
            if t + h * 60 > snap["cutoff_s"]:
                counts["window_past_cutoff"] += 1
                continue
            actual, censored = _actual(snap, t, h)
            if censored:
                counts["censored"] += 1
                continue
            f = forecast(snap, t, h)
            row = {"at": f["at"], "recipe": r["recipe"], "H": h, "state": f["state"],
                   "actual": _r(actual), "coverage_gap": f["gap"], "reactive": f["reactive"],
                   "reasons": f["reasons"], "supply": [i["recipe"] for i in f["supply"]]}
            if f["state"] != "ok":
                counts[f["state"] if f["state"] in counts else "unknown"] += 1
            else:
                cur = [i for i in f["supply"] if i["kind"] == "running"]
                row["one_run_gap"] = _r(max(0.0, h - sum(i["service"] for i in cur)))
            rows.append(row)
        scored = [x for x in rows if x["state"] == "ok"]
        res = {"H": h, "points": len(rows), "scored": len(scored), **counts}
        if scored:
            res["actual_mean"] = _r(statistics.mean(x["actual"] for x in scored))
            for k in ("one_run_gap", "coverage_gap"):
                err = [x[k] - x["actual"] for x in scored]
                res[k] = {"mae": _r(statistics.mean(abs(e) for e in err)),
                          "bias": _r(statistics.mean(err)),
                          **_binary([(x[k] >= threshold, x["actual"] >= threshold) for x in scored])}
            res["reactive"] = _binary([(x["reactive"], x["actual"] >= threshold) for x in scored])
            res["constant"] = _binary([(True, x["actual"] >= threshold) for x in scored])
        res["verdict"] = verdict(res)
        summary.append(res)
        points.extend(rows)
    return {"schema": SCHEMA, "input_sha256": digest(snapshot_canonical(snap)),
            "since": since, "threshold": threshold, "summary": summary, "points": points}


def verdict(res):
    """The frozen decision rule of frontier/flow/RULES.md, applied to one horizon."""
    uncensored = res["points"]
    if res["scored"] < 10 or (uncensored and (uncensored - res["scored"]) * 2 > uncensored):
        return "INSUFFICIENT"
    if not res["coverage_gap"]["mae"] < res["one_run_gap"]["mae"]:
        return "STOP"
    f1 = res["coverage_gap"]["f1"] or 0.0
    rivals = [res[k]["f1"] or 0.0 for k in ("reactive", "constant")]
    return "SHADOW-USEFUL" if f1 >= max(rivals) else "NOT-DISTINCTIVE"


def snapshot_canonical(snap):
    """A normalised snapshot rendered back to schema form, for hashing and freezing."""
    return {
        "schema": SCHEMA, "cutoff": iso(snap["cutoff_s"]), "source": snap["source"],
        "runs": [{k: (iso(v) if k in ("start_s", "end_s") and v is not None else v)
                  for k, v in r.items() if k != "bound_s"} for r in snap["runs"]],
        "admissions": [{k: (iso(v) if k in ("at_s", "until_s") and v is not None else v)
                        for k, v in a.items()} for a in snap["admissions"]],
        "availability": [{k: (iso(v) if k in ("from_s", "to_s") and v is not None else v)
                          for k, v in x.items()} for x in snap["availability"]],
        "undated": snap["undated"],
    }


# ---------------------------------------------------------------- live adapter (read-only)


def _git(cwd, *args):
    p = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, check=False)
    return p.returncode, p.stdout


def _receipts_module():
    import importlib.util

    path = pathlib.Path(__file__).resolve().parent / "workstation_receipts.py"
    spec = importlib.util.spec_from_file_location("research_flow_workstation_receipts", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _queue_rows(text):
    out = set()
    for line in text.splitlines():
        s = line.strip()
        if s and not s.startswith("#"):
            out.add(s.split()[0])
    return out


def from_repository(cwd, since, cutoff, evidence="refs/remotes/origin/evidence",
                    master="refs/remotes/origin/master", queue="bench/workstation-queue.txt"):
    """A snapshot from what the caller has fetched: receipts on `evidence` for runs, and the
    history of the queue file on `master` for admissions. Raises SnapshotError when unreadable."""
    lo, hi = ts(since), ts(cutoff)
    rc, ev_sha = _git(cwd, "rev-parse", "--verify", "-q", f"{evidence}^{{commit}}")
    rc2, ms_sha = _git(cwd, "rev-parse", "--verify", "-q", f"{master}^{{commit}}")
    if rc or rc2:
        raise SnapshotError("evidence or master ref unavailable")
    ev_sha, ms_sha = ev_sha.strip(), ms_sha.strip()
    attempts, error = _receipts_module().read(cwd=cwd, ref=ev_sha, days=None)
    if error:
        raise SnapshotError(error)
    runs, undated = [], 0
    for attempt, ev in sorted(attempts.items()):
        st = ev.get("started") or {}
        en = ev.get("ended") or {}
        start = st.get("started_at")
        if "malformed" in st or not start:
            undated += 1
            continue
        if not lo <= ts(start) <= hi:
            continue
        end = en.get("ended_at") if "malformed" not in en else None
        if end and ts(end) > hi:
            end = None
        if end and ts(end) < ts(start):
            undated += 1  # an inconsistent pair is not evidence of anything
            continue
        rec = {"recipe": st.get("recipe") or attempt.split("/")[0], "pin": st.get("pin"),
               "start": start, "end": end, "ref": f"receipts/{attempt}"}
        if isinstance(st.get("expect_seconds"), int):
            rec["expect_s"] = st["expect_seconds"]
        out = (ev.get("evidence") or {}).get("outcome") or en.get("outcome")
        if out and end:
            rec["outcome"] = str(out)[:80]
        runs.append(rec)
    # Queue history: a row is admitted at the first master commit (committer time) that has it,
    # and withdrawn at the commit that removes it. Pins are not in the queue file (ready tags).
    rc, log = _git(cwd, "log", "--first-parent", "--reverse", "--format=%H %ct", f"--since={since}",
                   f"--until={cutoff}", ms_sha, "--", queue)
    if rc:
        raise SnapshotError("cannot read queue history")
    commits = [line.split() for line in log.splitlines() if line.strip()]
    admissions, present = [], {}
    if commits:
        rc, before = _git(cwd, "show", f"{commits[0][0]}^:{queue}")
        for recipe in sorted(_queue_rows(before) if rc == 0 else ()):
            # Its run, if any, may predate the receipts: consumption is unobservable, so it is
            # recorded but never credited (unknown is not available work).
            present[recipe] = {"recipe": recipe, "pin": None, "at": since, "until": None,
                               "ref": f"{commits[0][0][:12]}^",
                               "blocked": "present before the window; consumption unobservable"}
    for sha, ct in commits:
        rc, body = _git(cwd, "show", f"{sha}:{queue}")
        rows = _queue_rows(body) if rc == 0 else set()
        at = iso(min(max(int(ct), lo), hi))
        for recipe in sorted(set(present) - rows):
            a = present.pop(recipe)
            a["until"] = at if ts(at) >= ts(a["at"]) else a["at"]
            admissions.append(a)
        for recipe in sorted(rows - set(present)):
            present[recipe] = {"recipe": recipe, "pin": None, "at": at, "until": None,
                               "ref": sha[:12]}
    admissions.extend(present[k] for k in sorted(present))
    return {"schema": SCHEMA, "cutoff": cutoff,
            "source": {"evidence": ev_sha, "master": ms_sha, "queue": queue, "since": since},
            "runs": runs, "admissions": admissions, "availability": [],
            "note": "admissions from queue-row presence on master; pins and ready tags unrecorded"
            + (f"; {undated} receipt attempt(s) undated or inconsistent" if undated else "")}


def with_live_supply(snapshot, queue_state):
    """Replace reconstructed queue supply at the cutoff by the frontier's own runnable projection
    (frontier.py read_workstation_queue_state): exactly its runnable (recipe, ready pin) pairs are
    pending; every other open row is recorded as not runnable now. Parity, not a second queue
    model. An unknown or unreadable queue state raises SnapshotError (unknown, never supply)."""
    if not isinstance(queue_state, dict) or queue_state.get("state") in (None, "unknown"):
        reason = (queue_state or {}).get("reason") if isinstance(queue_state, dict) else None
        raise SnapshotError(f"queue state unknown: {reason or 'unreadable'}")
    runnable = {}
    for item in queue_state.get("runnable") or ():
        recipe, pin = item[0], item[-1]
        runnable[recipe] = pin
    out = dict(snapshot, admissions=[])
    for a in snapshot["admissions"]:
        a = dict(a)
        if a.get("until") is None and not a.get("blocked") and a["recipe"] not in runnable:
            a["blocked"] = "not runnable now (no unconsumed ready tag)"
        out["admissions"].append(a)
    for recipe in sorted(runnable):
        out["admissions"].append({"recipe": recipe, "pin": runnable[recipe], "at": snapshot["cutoff"],
                                  "until": None, "ref": f"ready/{recipe}"})
    out["source"] = dict(snapshot.get("source") or {}, queue_state=queue_state.get("state"))
    return out


def shadow_lines(cwd, now=None, lookback_days=10, horizons=HORIZONS, queue_state=None):
    """The brief's read-only shadow section. Never raises; unreadable means unknown. Pass the
    brief's queue_state: without it the reconstructed rows are not trusted as supply."""
    try:
        now_s = int((now or dt.datetime.now(dt.timezone.utc)).timestamp())
        cutoff = iso(now_s)
        since = iso(now_s - lookback_days * 86400)
        raw = from_repository(cwd, since, cutoff)
        snap = normalise(with_live_supply(raw, queue_state))
    except Exception as e:  # noqa: BLE001 (observational: never break the brief)
        return [f"- unknown: research-flow snapshot unreadable ({type(e).__name__}: {str(e)[:80]})"]
    lines = []
    for h in horizons:
        f = forecast(snap, now_s, h)
        sup = ", ".join(f"{i['recipe']} {i['kind']} {i['service']:.0f}m" for i in f["supply"]) or "none"
        if f["state"] == "ok":
            head = f"forecast uncovered {f['gap']:.0f} of next {h} min (coverage {f['coverage']:.0f} min)"
        else:
            head = f"{f['state']} over next {h} min: {'; '.join(f['reasons'])[:160] or f['availability']}"
        lines.append(f"- H={h}: {head}; supply: {sup}; availability {f['availability']}")
    src = snap["source"]
    lines.append(
        f"- inputs: evidence {src.get('evidence', '?')[:10]}, master {src.get('master', '?')[:10]}, "
        f"at {cutoff}; shadow only (frontier/flow/RULES.md): changes no priority, launch or queue"
    )
    return lines


# ---------------------------------------------------------------- prospective record and readback

PROSPECTIVE = "research-flow-prospective/1"
READBACK_GRACE = 60  # minutes after a window closes before its receipts are trusted as complete
SPACING = 90  # minutes between records scored together (no two scored windows overlap at H=90)


def _forecast_row(snap, t, h):
    f = forecast(snap, t, h)
    row = {"H": h, "state": f["state"], "coverage_gap": f["gap"], "coverage": f["coverage"],
           "reactive": f["reactive"], "availability": f["availability"], "reasons": f["reasons"],
           "supply": [[i["recipe"], i["kind"], i["pin"], i["service"]] for i in f["supply"]]}
    if f["state"] == "ok":
        cur = [i for i in f["supply"] if i["kind"] == "running"]
        row["one_run_gap"] = _r(max(0.0, h - sum(i["service"] for i in cur)))
    return row


def prospective(raw, queue_state, horizons=HORIZONS):
    """A prospective record of the shadow forecast at the snapshot's cutoff, from `raw` (a
    from_repository snapshot) and the brief's queue state. Unknown queue state is recorded as an
    unknown forecast with its reason, never as supply and never dropped (frontier/flow/RULES.md)."""
    t = ts(raw["cutoff"])
    src = dict(raw.get("source") or {})
    try:
        snap = normalise(with_live_supply(raw, queue_state))
        rows = [_forecast_row(snap, t, h) for h in horizons]
        src = snap["source"]
        sha = digest(snapshot_canonical(snap))
    except SnapshotError as e:
        rows = [{"H": h, "state": "unknown", "coverage_gap": None, "coverage": None,
                 "reactive": None, "availability": None, "reasons": [str(e)[:160]], "supply": []}
                for h in horizons]
        sha = None
    return {"schema": PROSPECTIVE, "at": raw["cutoff"], "source": src, "input_sha256": sha,
            "forecasts": rows}


def readback(record, raw, horizons=None):
    """Score one prospective record against `raw`, a later from_repository snapshot whose cutoff is
    the readback time. A window is `pending` until READBACK_GRACE minutes after it closes;
    a run overlapping it without a recorded end is `censored`. Nothing else is inferred."""
    if not isinstance(record, dict) or record.get("schema") != PROSPECTIVE:
        raise SnapshotError(f"not a {PROSPECTIVE} record")
    t = ts(record.get("at"))
    snap = normalise(raw)
    rows = []
    for f in record.get("forecasts") or ():
        h = f.get("H")
        if not isinstance(h, int) or h <= 0 or (horizons and h not in horizons):
            continue
        out = {"H": h, "state": f.get("state"), "coverage_gap": f.get("coverage_gap"),
               "one_run_gap": f.get("one_run_gap"), "reactive": f.get("reactive")}
        if t + (h + READBACK_GRACE) * 60 > snap["cutoff_s"]:
            out["actual"], out["readback"] = None, "pending"
        else:
            actual, censored = _actual(snap, t, h)
            out["actual"] = _r(actual)
            out["readback"] = "censored" if censored else "observed"
        rows.append(out)
    return {"schema": PROSPECTIVE + "/readback", "at": record["at"],
            "record_sha256": digest(record), "source": snap["source"],
            "read_at": iso(snap["cutoff_s"]), "windows": rows}


def score(readbacks, horizons=HORIZONS, threshold=THRESHOLD, spacing=SPACING):
    """The frozen verdict of RULES.md over prospective readbacks. Records are taken earliest first,
    skipping any less than `spacing` minutes after the last one kept, so scored windows are
    disjoint; every record, kept or skipped, is counted."""
    ordered = sorted(readbacks, key=lambda b: (ts(b["at"]), b.get("record_sha256", "")))
    kept, last = [], None
    for b in ordered:
        if last is None or ts(b["at"]) - last >= spacing * 60:
            kept.append(b)
            last = ts(b["at"])
    summary = []
    for h in horizons:
        rows = [w for b in kept for w in b["windows"] if w["H"] == h]
        counts = {"records": len(ordered), "spaced": len(kept),
                  "pending": sum(w["readback"] == "pending" for w in rows),
                  "censored": sum(w["readback"] == "censored" for w in rows)}
        seen = [w for w in rows if w["readback"] == "observed"]
        scored = [w for w in seen if w["state"] == "ok"]
        res = {"H": h, "points": len(seen), "scored": len(scored), **counts,
               "unknown": len(seen) - len(scored)}
        if scored:
            res["actual_mean"] = _r(statistics.mean(w["actual"] for w in scored))
            for k in ("one_run_gap", "coverage_gap"):
                err = [w[k] - w["actual"] for w in scored]
                res[k] = {"mae": _r(statistics.mean(abs(e) for e in err)),
                          "bias": _r(statistics.mean(err)),
                          **_binary([(w[k] >= threshold, w["actual"] >= threshold) for w in scored])}
            res["reactive"] = _binary([(w["reactive"], w["actual"] >= threshold) for w in scored])
            res["constant"] = _binary([(True, w["actual"] >= threshold) for w in scored])
        res["verdict"] = verdict(res) if scored else "INSUFFICIENT"
        summary.append(res)
    return {"schema": PROSPECTIVE + "/score", "threshold": threshold, "spacing": spacing,
            "summary": summary}


# ---------------------------------------------------------------- CLI


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("replay", help="score the frozen predictors on a snapshot file")
    r.add_argument("file")
    r.add_argument("--since")
    r.add_argument("--horizon", default=",".join(map(str, HORIZONS)))
    r.add_argument("--points", action="store_true", help="include every decision point")
    f = sub.add_parser("forecast", help="the forecast at one time from a snapshot file")
    f.add_argument("file")
    f.add_argument("--at", required=True)
    f.add_argument("--horizon", type=int, default=90)
    f.add_argument("--candidate", action="append", default=[], metavar="LEAD,SERVICE")
    s = sub.add_parser("snapshot", help="freeze a snapshot from fetched origin/evidence and master")
    s.add_argument("--since", required=True)
    s.add_argument("--cutoff", required=True)
    sub.add_parser("shadow", help="the brief's read-only shadow lines, now")
    sub.add_parser("record", help="a prospective record of the shadow forecast, now (stdout)")
    b = sub.add_parser("readback", help="score prospective record files against receipts, now")
    b.add_argument("files", nargs="+")
    a = p.parse_args(argv)
    repo = str(pathlib.Path(__file__).resolve().parents[2])
    try:
        if a.cmd == "replay":
            data = json.loads(pathlib.Path(a.file).read_text())
            out = replay(data, since=a.since, horizons=tuple(int(x) for x in a.horizon.split(",")))
            if not a.points:
                out.pop("points")
        elif a.cmd == "forecast":
            snap = normalise(json.loads(pathlib.Path(a.file).read_text()))
            cands = [tuple(float(x) for x in c.split(",")) for c in a.candidate]
            out = forecast(snap, ts(a.at), a.horizon, cands)
        elif a.cmd == "snapshot":
            out = from_repository(repo, a.since, a.cutoff)
        elif a.cmd == "record":
            sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
            import frontier  # noqa: PLC0415 (only the CLI needs the live queue projection)

            now_s = int(dt.datetime.now(dt.timezone.utc).timestamp())
            raw = from_repository(repo, iso(now_s - 10 * 86400), iso(now_s))
            out = prospective(raw, frontier.read_workstation_queue_state(fetch=False))
        elif a.cmd == "readback":
            records = [json.loads(pathlib.Path(x).read_text()) for x in a.files]
            now_s = int(dt.datetime.now(dt.timezone.utc).timestamp())
            first = min(ts(r.get("at")) for r in records)
            raw = from_repository(repo, iso(first - 10 * 86400), iso(now_s))
            backs = [readback(r, raw) for r in records]
            out = {"readbacks": backs, "score": score(backs)}
        else:
            sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
            import frontier  # noqa: PLC0415 (only the CLI needs the live queue projection)

            print("\n".join(shadow_lines(repo, queue_state=frontier.read_workstation_queue_state(fetch=False))))
            return 0
    except SnapshotError as e:
        print(f"refused: {e}", file=sys.stderr)
        return 2
    sys.stdout.write(json.dumps(out, indent=1, sort_keys=True) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
