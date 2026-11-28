"""Launch, quiet, run records, incidents and departure feedback: the mechanics of frontier/SWARM.md.
    swarm.py settings                         launch target, Claude ceiling, quiet state, flux bounds
    swarm.py incidents                        unreviewed operational incident reports, by kind
    swarm.py runs                             every run record on origin (swarm/run/*)
    swarm.py run start --mode swarm|reswarm|flux [--requested N]   publish a new run record
    swarm.py run note TAG [--started N] [--archived N] [--unarchived N] [--blocked N]
                          [--state launching|active|draining|stopped] --reason R
    swarm.py run charge TAG --live N --spare N --useful N --pending N --duplicates N
                          --capability-blocked N [--repair N] [--unreliable]
                                              flux only: one attempt, before each creation
    swarm.py flow replay FILE [--rate-max N]  the recruitment controller against a frozen trace
    swarm.py consolidation                    every consolidation candidate (brief shows the first few)
    swarm.py depart [--prune]                 departure check; --prune deletes local branches already on a remote ref
    swarm.py feedback [--advance | --init]    new deltas and incidents since the feedback cursor

Run records and the feedback cursor live off master, each on its own branch, as `hold/*` does:
`swarm/run/<tag>` is a chain of commits each carrying `run.json`, and `swarm/feedback` one carrying
`feedback.json`. Every write is a push guarded by `--force-with-lease`, so of two writers exactly
one succeeds and a lost race is reported, never retried blindly. A run record is telemetry and
an expenditure ledger, never an authority: only the owner's own command starts a run, and nothing
here creates, archives or messages a session. Standard library only (Python 3.11+).
"""

import datetime as dt
import hashlib
import json
import os
import pathlib
import re
import secrets
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
REPO = ROOT.parent
SETTINGS = "swarm.toml"
INTS = (
    "swarm_size",
    "claude_swarm_size",
    "flux_enabled",
    "flux_max_live",
    "flux_max_launches",
    "flux_minutes",
    "flux_check_minutes",
    "flux_rate_max",
)
OPTIONAL = ("claude_swarm_size", "flux_rate_max")
CLAUDE_DEFAULT = 49
CUSTODY_MINUTES = 120
RUN_PREFIX = "refs/heads/swarm/run/"
FEEDBACK_REF = "refs/heads/swarm/feedback"
FLUX_POINTER = "refs/heads/swarm/flux"
MODES = ("swarm", "reswarm", "flux")
RUN_STATES = ("launching", "active", "draining", "stopped")
COUNTS = ("started", "archived", "unarchived", "blocked")
INCIDENT_NAME = re.compile(r"\d{4}-\d{2}-\d{2}T\d{6}Z-[0-9a-f]{4,}\.md")
DISPOSITIONS = {"transient", "duplicate", "tracked", "resolved"}
FEEDBACK_FIELDS = (
    "Sensed",
    "Incidents",
    "Enjoyment",
    "Strain",
    "Most enjoyed",
    "Friction",
    "Utility",
    "Flag",
)


def git(*args, inp=None, env=None):
    r = subprocess.run(
        ["git", "-C", str(REPO), *args],
        input=inp,
        capture_output=True,
        text=True,
        env={**os.environ, **(env or {})},
    )
    return r.returncode, r.stdout.strip() + ("\n" + r.stderr.strip() if r.returncode else "")


def now():
    return dt.datetime.now(dt.timezone.utc)


def stamp(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


# ---------------------------------------------------------------- settings and quiet


def _parse_time(value):
    if isinstance(value, dt.datetime):  # a naive time is ambiguous: unreadable, like a naive string
        return value.astimezone(dt.timezone.utc) if value.tzinfo else None
    if isinstance(value, str):
        m = re.fullmatch(r"(\d{4}-\d{2}-\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?Z", value.strip())
        if m:
            return dt.datetime.fromisoformat(f"{m[1]}T{m[2]}:{m[3]}:{m[4] or '00'}+00:00")
    return None


def settings(ref="origin/master"):
    """Read swarm.toml from `ref` (falling back to the checkout). Return (values, problems).

    A missing file is legacy, not a stop: launch target 0, no quiet. A present file that cannot be
    read, or any malformed value, is reported; `tempo` turns an unreadable file into quiet.
    """
    body = None
    if ref and git("rev-parse", "--verify", "-q", f"{ref}^{{commit}}")[0] == 0:
        rc, out = git("show", f"{ref}:frontier/{SETTINGS}")
        body = out if rc == 0 else None  # the authoritative ref lacks it: legacy, no local fallback
    elif (ROOT / SETTINGS).exists():
        body = (ROOT / SETTINGS).read_text(encoding="utf-8")
    if body is None:
        return {"present": False}, []
    try:
        raw = tomllib.loads(body)
    except tomllib.TOMLDecodeError as exc:
        return {"present": True, "unreadable": True}, [f"{SETTINGS} is not valid TOML: {exc}"]
    values, problems = {"present": True}, []
    for key in raw:
        if key not in INTS and key != "quiet_at":
            problems.append(f"{SETTINGS}: unknown key {key!r}")
    for key in INTS:
        v = raw.get(key)
        if v is None:
            if key not in OPTIONAL:
                problems.append(f"{SETTINGS}: {key} is missing")
            continue
        if type(v) is not int or v < 0:
            problems.append(f"{SETTINGS}: {key} must be a non-negative integer, not {v!r}")
            values.setdefault("invalid", []).append(key)
            continue
        values[key] = v
    if "quiet_at" in raw:
        t = _parse_time(raw["quiet_at"])
        if t is None:
            problems.append(
                f"{SETTINGS}: quiet_at {raw['quiet_at']!r} is not a UTC time like 2026-11-28T15:05Z"
            )
            values["unreadable"] = True
        else:
            values["quiet_at"] = t
    return values, problems


def fetch_master():
    """Fetch origin's master before reading any gate from it; None on success, else the reason."""
    rc, out = git(
        "fetch", "-q", "--no-tags", "origin", "+refs/heads/master:refs/remotes/origin/master"
    )
    return (
        None
        if rc == 0
        else f"origin/master cannot be fetched, so the gates are unknown: {out.splitlines()[-1:]}"
    )


def drained(ref="origin/master"):
    """None when limits.toml allows holds; otherwise why recruitment must not proceed."""
    rc, body = git("show", f"{ref}:frontier/limits.toml")
    if rc:
        rc_c, cfg = git("show", f"{ref}:frontier/config.toml")
        if rc_c:
            return "limits unreadable (quiet)"
        try:
            migrated = "limits_file" in tomllib.loads(cfg)
        except tomllib.TOMLDecodeError:
            return "config.toml unreadable (quiet)"
        return "limits.toml missing after migration (quiet)" if migrated else None
    try:
        cap = tomllib.loads(body).get("max_live_holds")
    except tomllib.TOMLDecodeError:
        return "limits.toml unreadable (quiet)"
    if type(cap) is not int or cap < 0:
        return "max_live_holds unreadable (quiet)"
    return "drain: max_live_holds is 0" if cap == 0 else None


def launch_target(values):
    """The number of fresh siblings one explicit `swarm` may request. Invalid means none."""
    if "invalid" in values or values.get("unreadable") or "swarm_size" not in values:
        return 0
    claude = values.get("claude_swarm_size", CLAUDE_DEFAULT)
    return max(0, min(values["swarm_size"], claude))


def tempo(values, t=None):
    """('open' | 'closing' | 'quiet', words). Unreadable settings are read as quiet."""
    t = t or now()
    if values.get("unreadable"):
        return (
            "quiet",
            f"QUIET: frontier/{SETTINGS} cannot be read; pencils down (SWARM.md, going quiet)",
        )
    q = values.get("quiet_at")
    if q is None:
        return "open", ""
    if t >= q:
        return (
            "quiet",
            f"QUIET since {stamp(q)}: pencils down. Hand off, delta, release, stop (SWARM.md)",
        )
    minutes = int((q - t).total_seconds() // 60)
    return (
        "closing",
        f"CLOSING: quiet at {stamp(q)}, {minutes} minute(s) from now; land your contribution before then",
    )


# ---------------------------------------------------------------- compare-and-swap records


def identity():
    rc_n, name = git("config", "--local", "--get", "user.name")
    rc_e, email = git("config", "--local", "--get", "user.email")
    if rc_n or rc_e or not name or not email:
        return None
    return {
        "GIT_AUTHOR_NAME": name,
        "GIT_AUTHOR_EMAIL": email,
        "GIT_COMMITTER_NAME": name,
        "GIT_COMMITTER_EMAIL": email,
    }


def read_ref(ref, name):
    """(sha, data) for one record branch on origin; ('', None) when absent. Failure is not absence."""
    rc, out = git("ls-remote", "origin", ref)
    if rc:
        raise RuntimeError(f"cannot read {ref}: {out}")
    if not out:
        return "", None
    sha = out.split()[0]
    rc, out = git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", sha)
    if rc:
        raise RuntimeError(f"cannot fetch {ref}: {out}")
    rc, body = git("show", f"{sha}:{name}")
    if rc:
        raise RuntimeError(f"{ref} carries no {name}")
    return sha, json.loads(body)


def write_ref(ref, name, data, parent, message):
    """Commit `data` as `name` onto `ref` (child of `parent`) and push, guarded by `parent`."""
    env = identity()
    if env is None:
        return False, "repository-local Git identity is not configured; nothing was written"
    rc, blob = git(
        "hash-object", "-w", "--stdin", inp=json.dumps(data, indent=2, sort_keys=True) + "\n"
    )
    if rc:
        return False, blob
    rc, tree = git("mktree", inp=f"100644 blob {blob}\t{name}\n")
    if rc:
        return False, tree
    rc, sha = git("commit-tree", tree, "-m", message, *(["-p", parent] if parent else []), env=env)
    if rc:
        return False, sha
    rc, out = git(
        "push", "--porcelain", f"--force-with-lease={ref}:{parent}", "origin", f"{sha}:{ref}"
    )
    return rc == 0, out


def runs():
    """Every run record on origin, newest first."""
    rc, out = git("ls-remote", "origin", f"{RUN_PREFIX}*")
    if rc:
        raise RuntimeError(f"cannot list run records: {out}")
    found = []
    for line in filter(None, out.splitlines()):
        ref = line.split()[1]
        sha, data = read_ref(ref, "run.json")
        if data:
            found.append((ref[len(RUN_PREFIX) :], sha, data))
    return sorted(found, key=lambda r: r[2].get("started_at", ""), reverse=True)


def run_start(mode, requested):
    unknown = fetch_master()
    if unknown:
        sys.exit(f"not started: {unknown}")
    values, problems = settings()
    if problems:
        sys.exit("not started; settings are not clean:\n- " + "\n- ".join(problems))
    state, words = tempo(values)
    if state == "quiet":
        sys.exit(f"not started: {words}")
    if drained():
        sys.exit(f"not started: {drained()}")
    t = now()
    record = {
        "mode": mode,
        "state": "launching" if mode != "flux" else "active",
        "started_at": stamp(t),
        "updated_at": stamp(t),
        "custody_deadline": stamp(t + dt.timedelta(minutes=CUSTODY_MINUTES)),
        "requested": None,
        "attempts": 0,
        **{k: None for k in COUNTS},
        "reason": "started",
    }
    if mode == "flux":
        if values.get("flux_enabled") != 1:
            sys.exit("not started: flux_enabled is not 1 in frontier/swarm.toml")
        bounds = {
            k[5:]: values.get(k)
            for k in INTS
            if k.startswith("flux_") and k not in ("flux_enabled", "flux_rate_max")
        }
        if not all(isinstance(v, int) and v > 0 for v in bounds.values()):
            sys.exit(f"not started: every flux bound must be a positive integer ({bounds})")
        bounds["claude_ceiling"] = values.get("claude_swarm_size", CLAUDE_DEFAULT)
        bounds["rate_max"] = values.get("flux_rate_max", FLOW_CEILING_DEFAULT)
        live_runs = [
            r for r in runs() if r[2].get("mode") == "flux" and r[2].get("state") != "stopped"
        ]
        if live_runs:
            sys.exit(
                f"not started: flux run {live_runs[0][0]} is {live_runs[0][2]['state']}; one at a time"
            )
        # The pointer serialises starts: of two racing custodians exactly one moves it.
        ptr_sha, ptr = read_ref(FLUX_POINTER, "flux.json")
        if ptr and ptr.get("run"):
            _, prev = read_ref(RUN_PREFIX + ptr["run"], "run.json")
            if prev is None:  # records are published before the pointer: this is not "no run"
                sys.exit(
                    f"not started: the flux pointer names {ptr['run']}, which has no record; "
                    "uncertain state admits nobody (report it in frontier/incidents/)"
                )
            if prev.get("state") != "stopped":
                sys.exit(
                    f"not started: flux run {ptr['run']} is {prev.get('state')}; one at a time"
                )
        record["bounds"] = bounds
        record["deadline"] = stamp(t + dt.timedelta(minutes=bounds["minutes"]))
    else:
        target = launch_target(values)
        if requested is None:
            requested = target
        if not 0 < requested <= target:
            sys.exit(f"not started: requested {requested}, launch target {target}")
        record["requested"] = requested
    tag = f"{t.strftime('%Y%m%dT%H%M%SZ')}-{secrets.token_hex(3)}"
    # The record first, then (flux) the pointer: a pointer never names a record that is not there.
    ok, out = write_ref(RUN_PREFIX + tag, "run.json", record, "", f"run {tag}: {mode} started")
    if not ok:
        sys.exit(f"not published:\n{out}")
    if mode == "flux":
        ok, out = write_ref(FLUX_POINTER, "flux.json", {"run": tag}, ptr_sha, f"flux run {tag}")
        if not ok:
            rsha, rec = read_ref(RUN_PREFIX + tag, "run.json")
            rec.update(
                state="stopped",
                reason="lost the start race; never admitted anyone",
                updated_at=stamp(now()),
            )
            stopped, why = write_ref(
                RUN_PREFIX + tag, "run.json", rec, rsha, f"run {tag}: stopped, lost start race"
            )
            if not stopped:
                print(
                    f"run {tag} lost the start race and could NOT be marked stopped ({why}); "
                    f"stop it with `swarm.py run note {tag} --state stopped --reason ...`",
                    file=sys.stderr,
                )
            sys.exit(
                f"not started: another custodian moved the flux pointer first, or the push failed:\n{out}"
            )
    print(f"run {tag} published ({mode}); tag every session and wakeup with it")
    if mode == "flux":
        print(
            f"recruitment deadline {record['deadline']}; custody deadline {record['custody_deadline']}"
        )


def _mine(tag):
    sha, data = read_ref(RUN_PREFIX + tag, "run.json")
    if not data:
        sys.exit(f"no run record {tag} on origin")
    return sha, data


def run_note(tag, counts, state, reason):
    sha, data = _mine(tag)
    if data["state"] == "stopped":
        sys.exit(f"run {tag} is stopped; a stopped run is final")
    if state and state not in RUN_STATES:
        sys.exit(f"state must be one of {RUN_STATES}")
    if state == "active" and data["state"] == "draining":
        sys.exit("a draining run cannot become active again")
    data.update({k: v for k, v in counts.items() if v is not None})
    data.update({"state": state or data["state"], "reason": reason, "updated_at": stamp(now())})
    ok, out = write_ref(
        RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: {data['state']}, {reason}"
    )
    if not ok:
        sys.exit(f"not recorded (someone moved the record first, or the push failed):\n{out}")
    print(
        f"run {tag}: {data['state']}; "
        + ", ".join(f"{k} {data.get(k)}" for k in ("attempts", *COUNTS))
    )


# ---------------------------------------------------------------- flow regulation
#
# Within an already-authorised flux run, admission is limited per check window (flux_check_minutes)
# as well as by the live and total caps. The rate is admissions per window. It starts at
# FLOW_START (bounded: no completion history yet), never exceeds the owner ceiling (flux_rate_max,
# snapshotted at start; lowering applies at once, raising never reaches a started run), rises by one after a window whose admissions were absorbed (useful dispositions in
# the next observation >= admissions), halves after one that was not, and resumes at one after a
# pause (hysteresis). Nothing carries across windows: an idle window banks no credit. Each fresh
# observation can pause ordinary inflow; every remediable pause names the constructive action that
# would clear it, and while one holds, at most REPAIR_PER_WINDOW fresh peer may be admitted when the
# custodian counts an eligible, unheld, capability-matched repair (`--repair`). The peer is still
# told only `take one`: the repair's pressure in the ordinary draw is what makes it attractive.

FLOW_CEILING_DEFAULT = 2  # admissions per window when flux_rate_max is unset
FLOW_START = 2  # the first window's rate, before any absorption has been observed
PENDING_LIMIT = 3  # integrations awaiting review or merge at which ordinary inflow pauses
REPAIR_PER_WINDOW = 1
OBSERVATIONS = ("useful", "pending", "duplicates", "capability_blocked")


def flow_restraint(obs, spare):
    """(limit, action, repairable) for the first condition that pauses ordinary inflow, or None."""
    if not obs.get("reliable", False):
        return (
            "observation unreliable (stale fetch, shallow history or uncertain native records)",
            "refresh: fetch master, `git fetch --unshallow origin`, re-read native records; "
            "admit nobody until the observation is fresh",
            False,
        )
    if obs["duplicates"] > 0:
        return (
            f"duplicated work: {obs['duplicates']} unreviewed incident(s)",
            "review the duplicated-work incident and repair the ownership or availability "
            "defect it shows (`swarm.py incidents`)",
            True,
        )
    if obs["pending"] >= PENDING_LIMIT:
        return (
            f"integration congestion: {obs['pending']} awaiting review or merge "
            f"(pause at {PENDING_LIMIT})",
            "exact-head review, evidence readback or integration of the pending PRs "
            "(brief: Awaiting review or merge)",
            True,
        )
    if spare - obs["capability_blocked"] <= 0:
        if obs["capability_blocked"]:
            return (
                f"no eligible work: {obs['capability_blocked']} item(s) blocked on a missing "
                "capability",
                "record the missing capability on the blocked claim; recruitment cannot supply it",
                False,
            )
        return (
            "no eligible independent work",
            "existing participants consolidate, explore or synthesise; recruit nobody",
            False,
        )
    return None


def flow_decide(state, window, obs, spare, ceiling):
    """Pure: (new_state, decision) for one fresh observation in check window `window`.

    `state` is the run record's `flow` (None before the first decision). The decision gives the
    ordinary and repair budgets left in this window, the rate, the limiting condition and its
    paired constructive action. Identical inputs give identical outputs; no input creates
    admission the caps would refuse (the caller checks those first).
    """
    ceiling = max(0, ceiling)
    if state is None:
        rate, note = FLOW_START, "bounded start (no completion history)"
        state = {}
    elif state.get("window") != window:
        prev = state.get("ordinary", 0) + state.get("repair", 0)
        rate = state.get("rate", ceiling)
        if state.get("paused"):
            rate, note = 1, "resume at one after a pause"
        elif prev == 0:
            note = "rate held (nothing admitted last window)"
        elif obs["useful"] >= prev:
            rate, note = rate + 1, f"absorbed ({obs['useful']} useful >= {prev} admitted)"
        else:
            rate, note = rate // 2, f"not absorbed ({obs['useful']} useful < {prev} admitted)"
            rate = max(1, rate)
    else:
        rate, note = state.get("rate", ceiling), state.get("note", "")
    rate = min(rate, ceiling)
    fresh = state.get("window") == window
    ordinary = state.get("ordinary", 0) if fresh else 0
    repair = state.get("repair", 0) if fresh else 0
    restraint = flow_restraint(obs, spare)
    eligible = max(0, spare - obs["capability_blocked"])
    if ceiling == 0:
        restraint = ("flux_rate_max is 0", "none: the owner has stopped recruitment", False)
    new = {
        "window": window,
        "rate": rate,
        "note": note,
        "ordinary": ordinary,
        "repair": repair,
        "paused": bool(restraint) or bool(fresh and state.get("paused")),
    }
    if restraint:
        limit, action, repairable = restraint
        repair_left = 0
        if repairable and ceiling:
            repair_left = max(0, min(REPAIR_PER_WINDOW, obs.get("repair", 0)) - repair)
        return new, {
            "ordinary": 0,
            "repair": repair_left,
            "rate": rate,
            "limit": limit,
            "action": action,
        }
    left = max(0, min(rate - ordinary, eligible))  # spare is fresh and net of unclaimed peers
    if left == 0:
        limit = f"rate {rate} per window spent ({ordinary} admitted)"
        action = "wait for the next window; work already admitted absorbs the supply"
    else:
        limit, action = f"rate {rate} per window, {ordinary} already admitted in it", ""
    return new, {"ordinary": left, "repair": 0, "rate": rate, "limit": limit, "action": action}


def flow_window(started, t, minutes):
    return max(0, int((t - started).total_seconds() // (60 * max(1, minutes))))


def run_charge(tag, live_count, spare, obs=None):
    """Charge one creation attempt, before calling the harness. Refuse unless every gate is open."""
    unknown = fetch_master()
    if unknown:
        sys.exit(f"not charged; admit nobody: {unknown}")
    sha, data = _mine(tag)
    _, ptr = read_ref(FLUX_POINTER, "flux.json")
    if (ptr or {}).get("run") != tag:
        sys.exit(
            f"not charged; admit nobody: the flux pointer names {(ptr or {}).get('run')}, not {tag}"
        )
    values, problems = settings()
    t = now()
    deadline = _parse_time(data.get("deadline", ""))
    state, words = tempo(values)
    bounds = data.get("bounds") or {}
    max_live = min(bounds.get("max_live", 0), values.get("flux_max_live", 0))
    max_launches = min(
        bounds.get("max_launches", 0),
        values.get("flux_max_launches", 0),
        bounds.get("claude_ceiling", CLAUDE_DEFAULT),
        values.get("claude_swarm_size", CLAUDE_DEFAULT),
    )
    obs = obs or {}
    missing = [k for k in OBSERVATIONS if obs.get(k) is None or obs[k] < 0]
    reasons = [
        (data.get("mode") != "flux", "not a flux run"),
        (data.get("state") != "active", f"run is {data.get('state')}"),
        (bool(problems), "settings are not clean: " + "; ".join(problems)),
        (values.get("flux_enabled") != 1, "flux_enabled is not 1"),
        (state == "quiet", words),
        (bool(drained()), str(drained())),
        (deadline is None or t >= deadline, "the recruitment deadline has passed"),
        (
            data.get("attempts", 0) >= max_launches,
            f"attempts {data.get('attempts')} of {max_launches} spent",
        ),
        (
            live_count is None or live_count >= max_live,
            f"live {live_count} is not below {max_live}",
        ),
        (spare is None or spare <= 0, f"spare eligible work {spare} is not positive"),
        (
            bool(missing),
            "flow observation missing or negative: "
            + ", ".join("--" + k.replace("_", "-") for k in missing),
        ),
    ]
    refused = [why for bad, why in reasons if bad]
    if refused:
        sys.exit("not charged; admit nobody:\n- " + "\n- ".join(refused))
    minutes = bounds.get("check_minutes") or values.get("flux_check_minutes") or 5
    started = _parse_time(data.get("started_at", "")) or t
    window = flow_window(started, t, minutes)
    ceiling = min(
        bounds.get("rate_max", FLOW_CEILING_DEFAULT),
        values.get("flux_rate_max", FLOW_CEILING_DEFAULT),
    )
    flow, decision = flow_decide(data.get("flow"), window, obs, spare, ceiling)
    nxt = stamp(started + dt.timedelta(minutes=minutes * (window + 1)))
    kind = "ordinary" if decision["ordinary"] > 0 else "repair" if decision["repair"] > 0 else None
    shown = f"rate {decision['rate']}/window; limit: {decision['limit']}"
    if kind is None:
        if flow != data.get("flow"):  # remember the pause for hysteresis; charges nothing
            data.update(
                {
                    "flow": flow,
                    "updated_at": stamp(t),
                    "reason": f"flow paused: {decision['limit']}",
                }
            )
            write_ref(RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: flow paused")
        sys.exit(
            f"not charged; admit nobody: {shown}\n- next window from {nxt}"
            + (f"\n- constructive action: {decision['action']}" if decision["action"] else "")
        )
    flow[kind] = flow.get(kind, 0) + 1
    data["attempts"] = data.get("attempts", 0) + 1
    data.update(
        {
            "flow": flow,
            "updated_at": stamp(t),
            "reason": f"charged attempt {data['attempts']} ({kind}); {shown}",
        }
    )
    ok, out = write_ref(
        RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: charge {data['attempts']}"
    )
    if not ok:
        sys.exit(f"not charged (race or push failure); admit nobody:\n{out}")
    print(
        f"charged attempt {data['attempts']} of {max_launches} ({kind}; {shown}): create exactly "
        "one sibling now, told only `take one`; on refusal or doubt, stop recruitment "
        "(never refund or retry)"
    )
    if kind == "repair":
        print(f"- admitted against a pause; the repair it may absorb: {decision['action']}")


def flow_replay(trace, policy="flow", ceiling=None):
    """Replay a frozen trace (frontier/flux/): per-window admissions under `policy`.

    `fixed` is the pre-controller gate: admit while live is below the cap and spare is positive.
    Each admission consumes one unit of the window's spare and live headroom, as a fresh
    observation would show. Conditions are exogenous, so this compares decisions, never throughput.
    """
    ceiling = trace.get("rate_max", FLOW_CEILING_DEFAULT) if ceiling is None else ceiling
    attempts_left = trace["attempts"]
    state, rows = None, []
    for index, w in enumerate(trace["windows"]):
        obs = {k: w.get(k, 0) for k in OBSERVATIONS}
        obs.update({"reliable": w.get("reliable", False), "repair": w.get("repair", 0)})
        spare, live, n, kinds = w["spare"], w["live"], 0, []
        while True:
            hard = [
                (attempts_left - n <= 0, "attempts spent"),
                (live + n >= trace["max_live"], "live cap"),
                (spare - n <= 0, "no spare work"),
            ]
            blocked = [why for bad, why in hard if bad]
            if policy == "fixed":
                if blocked:
                    limit, action = blocked[0], ""
                    break
                n += 1
                continue
            state, d = flow_decide(state, index, obs, max(0, spare - n), ceiling)
            limit, action = (blocked[0], d["action"]) if blocked else (d["limit"], d["action"])
            kind = "ordinary" if d["ordinary"] else "repair" if d["repair"] else None
            if blocked or not kind:
                break
            state[kind] += 1
            kinds.append(kind)
            n += 1
        attempts_left -= n
        row = {"t": w["t"], "admitted": n, "actual": w.get("admitted"), "limit": limit}
        if policy != "fixed":
            row.update({"rate": state["rate"], "repair": kinds.count("repair"), "action": action})
        rows.append(row)
    return rows


# ---------------------------------------------------------------- incidents


def read_text(p):
    """A file's text, or None when it is not UTF-8 (reported, never a crash)."""
    try:
        return p.read_text(encoding="utf-8")
    except (UnicodeDecodeError, OSError):
        return None


def front_matter(text):
    m = re.match(r"---\n(.*?)\n---\n", text, re.S)
    if not m:
        return None
    out = {}
    for line in m[1].splitlines():
        if ":" in line:
            k, v = line.split(":", 1)
            out[k.strip()] = v.strip()
    return out


def incidents(root=ROOT):
    """(reports, problems). Each report: name, kind, reviewed."""
    d = root / "incidents"
    if not d.is_dir():
        return [], []
    reports, problems, receipts = [], [], {}
    for p in sorted(d.iterdir()):
        if (
            p.name != "README.md"
            and not p.name.startswith(".")
            and (p.is_dir() or p.suffix != ".md")
        ):
            problems.append(f"incidents/{p.name}: not read; a report is incidents/<name>.md")
    for p in sorted(d.glob("review-*.md")):
        text = read_text(p)
        if text is None:
            problems.append(f"incidents/{p.name}: not readable as UTF-8")
            continue
        fm = front_matter(text)
        body = re.sub(r"^---\n.*?\n---\n", "", text, count=1, flags=re.S).strip()
        if (
            not fm
            or fm.get("disposition") not in DISPOSITIONS
            or fm.get("report") != p.name[7:]
            or not body
        ):
            problems.append(
                f"incidents/{p.name}: a receipt names its report exactly (report: {p.name[7:]}), "
                f"gives a disposition in {sorted(DISPOSITIONS)} and an explanation; "
                "the observation stays unreviewed"
            )
            continue
        if not (d / fm["report"]).is_file():
            problems.append(
                f"incidents/{p.name}: no report {fm['report']} beside it (orphan receipt)"
            )
            continue
        receipts[fm["report"]] = fm["disposition"]
    for p in sorted(d.glob("*.md")):
        if p.name == "README.md" or p.name.startswith("review-"):
            continue
        text = read_text(p)
        if text is None:
            problems.append(
                f"incidents/{p.name}: not readable as UTF-8; it stays an unreviewed observation"
            )
        fm = front_matter(text or "") or {}
        if not INCIDENT_NAME.fullmatch(p.name) and p.name not in receipts:
            problems.append(f"incidents/{p.name}: name it YYYY-MM-DDTHHMMSSZ-<hex>.md")
        if not fm.get("kind") and p.name not in receipts:
            problems.append(f"incidents/{p.name}: front matter needs kind, by and operation")
        reports.append(
            {"name": p.name, "kind": fm.get("kind", "unknown"), "reviewed": receipts.get(p.name)}
        )
    return reports, problems


def incident_lines(root=ROOT):
    reports, problems = incidents(root)
    open_ = {}
    for r in reports:
        if not r["reviewed"]:
            open_.setdefault(r["kind"], []).append(r["name"])
    out = [
        f"- incident `{kind}`: {len(names)} unreviewed ({', '.join(names[:3])}{', ...' if len(names) > 3 else ''}). "
        "Read the evidence; account for it under the relevant claim and leave a review receipt "
        "(frontier/incidents/README.md). Not an assignment."
        for kind, names in sorted(open_.items())
    ]
    return out + [f"- illegible: {p}" for p in problems]


# ---------------------------------------------------------------- departure feedback


def _fields(text):
    out = {}
    for key in FEEDBACK_FIELDS:
        m = re.search(rf"(?m)^\*\*{re.escape(key)}:\*\*\s*(.+)$", text)
        if m and m[1].strip().lower() not in ("", "none", "n/a"):
            out[key] = m[1].strip()
    return out


def depart(prune=False):
    """custody-recovery (#1435): is every piece of intended work in this checkout preserved?

    Read-only by default. After a fresh fetch, the live origin branches are read with ls-remote; a
    local branch is *redundant* only if its tip is reachable from one of them (a cached tracking
    ref or a squash merge proves nothing). Anything else on a local branch, on a detached HEAD, in
    a stash or uncommitted is unpreserved and is reported, never removed. `--prune` removes
    redundant branches, except the checked-out one, and only with a clean worktree, no stash and a
    single worktree; each deletion is compare-and-swap on the tip just verified. Output is counts
    and ref names only. Exit 0 only when all intended work is preserved.
    """
    rc_f, out_f = git("fetch", "-q", "--no-tags", "--prune", "origin")
    rc_l, live_out = git("ls-remote", "--heads", "origin")
    if rc_f or rc_l:
        print("departure: UNKNOWN (origin could not be fetched or listed; nothing changed)")
        return 1
    live = {line.split()[0] for line in live_out.splitlines() if line.strip()}
    present = {sha for sha in live if git("cat-file", "-e", f"{sha}^{{commit}}")[0] == 0}

    def unique_count(sha):
        """Commits reachable from sha and from no live origin branch (one rev-list call)."""
        rc, n = (
            git("rev-list", "--count", sha, "--not", *present)
            if present
            else git("rev-list", "--count", sha)
        )
        return int(n) if rc == 0 and n.isdigit() else None

    def preserved(sha):
        return unique_count(sha) == 0

    rc, refs = git("for-each-ref", "--format=%(refname:short) %(objectname)", "refs/heads")
    rc_h, current = git("symbolic-ref", "-q", "--short", "HEAD")
    current = current if rc_h == 0 else None
    redundant, local_only = {}, {}
    for line in filter(None, refs.splitlines()):
        name, sha = line.rsplit(" ", 1)
        if preserved(sha):
            redundant[name] = sha
        else:
            local_only[name] = unique_count(sha)
    detached = None
    if current is None:
        rc, head = git("rev-parse", "HEAD")
        if rc == 0 and not preserved(head):
            detached = unique_count(head)
    rc, status = git("status", "--porcelain")
    changed = len([x for x in status.splitlines() if x.strip()])
    rc, stash = git("stash", "list")
    stashes = len([x for x in stash.splitlines() if x.strip()])
    rc, wt = git("worktree", "list", "--porcelain")
    worktrees = len([x for x in wt.splitlines() if x.startswith("worktree ")])
    unpreserved = bool(local_only) or detached is not None or changed or stashes

    pruned = []
    if prune:
        refusal = [
            why
            for bad, why in (
                (changed, "uncommitted changes"),
                (stashes, "a stash"),
                (worktrees > 1, "another worktree"),
                (detached is not None, "an unpreserved detached HEAD"),
            )
            if bad
        ]
        if refusal:
            print("prune refused: " + ", ".join(refusal) + " (nothing changed)")
        else:
            for name, sha in redundant.items():
                if name == current:
                    continue
                if git("update-ref", "-d", f"refs/heads/{name}", sha)[0] == 0:
                    pruned.append(name)
    print(
        f"redundant: {', '.join(sorted(redundant)) or 'none'}"
        + (f" (pruned: {', '.join(pruned)})" if pruned else "")
    )
    for name, n in sorted(local_only.items()):
        print(f"local-only: {name} ({n if n is not None else '?'} commit{'' if n == 1 else 's'})")
    if detached is not None:
        print(f"detached HEAD: {detached} commit on no live remote branch")
    print(f"untracked or changed: {changed}; stashes: {stashes}; worktrees: {worktrees}")
    if unpreserved:
        print(
            "departure: work NOT preserved (nothing was deleted). Commit what you mean to keep; push each"
            " local-only branch, to its own branch or, if that has moved or the work is superseded, to"
            " preserve/<name> without force; never delete a unique commit; then run depart again"
        )
        return 1
    print("departure: work preserved")
    return 0


def feedback(advance=False, init=False):
    """List new deltas' feedback fields and new incidents since the cursor; optionally advance it."""
    rc, shallow = git("rev-parse", "--is-shallow-repository")
    if rc or shallow == "true":
        sys.exit(
            "shallow or unreadable history: `git fetch --unshallow origin` first; cursor unchanged"
        )
    unknown = fetch_master()
    if unknown:
        sys.exit(f"{unknown}; cursor unchanged")
    rc, head = git("rev-parse", "origin/master")
    try:
        sha, cur = read_ref(FEEDBACK_REF, "feedback.json")
    except (RuntimeError, ValueError) as exc:
        sys.exit(f"{exc}; cursor unchanged")
    base = (cur or {}).get("reviewed_through")
    if not base and init:
        ok, msg = write_ref(
            FEEDBACK_REF,
            "feedback.json",
            {"reviewed_through": head},
            "",
            f"feedback cursor initialised at {head[:12]}",
        )
        print(f"cursor initialised at {head[:12]}" if ok else f"cursor NOT initialised:\n{msg}")
        return 0 if ok else 1
    if not base:
        sys.exit(
            "no feedback cursor on origin (swarm/feedback): `feedback --init` sets it to the "
            "current integrated master, whose earlier feedback is then taken as read"
        )
    if git("merge-base", "--is-ancestor", base, head)[0]:
        sys.exit(
            f"cursor {base[:12]} is not an ancestor of origin/master; cursor unchanged, report it"
        )
    rc, added = git(
        "diff",
        "--name-only",
        "--diff-filter=A",
        base,
        head,
        "--",
        "frontier/deltas",
        "frontier/incidents",
    )
    names = [n for n in added.splitlines() if n.endswith(".md") and not n.endswith("README.md")]
    print(f"feedback since {base[:12]} (to {head[:12]}): {len(names)} new file(s)")
    for n in names:
        rc, body = git("show", f"{head}:{n}")
        if "/incidents/" in n:
            fm = front_matter(body) or {}
            print(f"- {n}: incident {fm.get('kind', '?')}")
            continue
        f = _fields(body)
        if f:
            print(f"- {n}: " + " | ".join(f"{k}: {v[:110]}" for k, v in f.items()))
    if advance:
        ok, msg = write_ref(
            FEEDBACK_REF,
            "feedback.json",
            {"reviewed_through": head},
            sha,
            f"feedback reviewed through {head[:12]}",
        )
        print(f"cursor advanced to {head[:12]}" if ok else f"cursor NOT advanced:\n{msg}")
        return 0 if ok else 1
    return 0


# ---------------------------------------------------------------- utility and consolidation
#
# Negative feedback on the production of obligations (asoc-autom AGENTS.md, "Significance, growth
# and consolidation"; its tools/swarm.py utility_feedback, growth_state and sense). Everything here
# makes a condition visible; nothing closes, assigns or gates a claim. Thresholds are provisional
# and derived from this frontier's own settings, not copied from asoc-autom.

ACTIVE = ("open", "idea", "blocked", "review")
RECURRING = ("explore", "synthesise")
FLAG_ACTIONS = ("rest", "merge", "narrow", "defer", "focus")
GROWTH_WINDOW_DAYS = 2
SUCCESSOR_SPRAWL = 3  # live successors of one claim, none yet done
LOW_UTILITY_REPORTS = 2  # reports of utility <= 1 on a claim still active
STALE_LEASE_HOURS = 12


def _one(body, key):
    """One unambiguous single-line field; a missing or repeated field is no value, never zero."""
    found = re.findall(rf"(?m)^\*\*{re.escape(key)}:\*\*[ \t]*(.+)$", body)
    return found[0].strip() if len(found) == 1 else ""


def _score(text):
    m = re.match(r"([0-3])\b", text)
    return int(m[1]) if m else None


def parse_delta(name, body):
    """The departure and critical fields of one delta (frontier/deltas/README.md)."""
    head = dict(re.findall(r"(?m)^(claim|by|outcome):[ \t]*(.+)$", body))
    d = {"name": name, "claim": head.get("claim", "").strip(), "utility": None, "reason": ""}
    u = _one(body, "Utility")
    if u and _score(u) is not None:
        d["utility"], d["reason"] = _score(u), u.split("|", 1)[-1].strip()
    p = _one(body, "Predicted utility")
    d["predicted"] = _score(p) if p else None
    c = [x.strip() for x in _one(body, "Calibration").split("|")]
    if len(c) >= 2 and _score(c[1]) is not None:
        d["calibration"] = (c[0], _score(c[1]), c[2] if len(c) > 2 else "")
    f = [x.strip() for x in _one(body, "Flag").split("|")]
    if len(f) >= 3 and f[0] and f[1] in FLAG_ACTIONS:
        d["flag"] = (f[0], f[1], f[2])
    d["addresses"] = [x.strip() for x in _one(body, "Addresses").split(",") if x.strip()]
    r = [x.strip() for x in _one(body, "Retain obligations").split("|")]
    if len(r) >= 2 and re.fullmatch(r"[0-9a-f]{12}", r[0]) and r[1]:
        d["retain"] = r[0]
    return d


def load_deltas(root=ROOT):
    d = root / "deltas"
    out = []
    for p in sorted(d.glob("*.md")) if d.is_dir() else []:
        text = read_text(p)
        if p.name != "README.md" and text is not None:
            out.append(parse_delta(p.name, text))
    return out


def successors(c, claims):
    """Claims naming `c` as their origin: `links` to its file, or its own successor field."""
    ref = f"frontier/claims/{c['id']}.toml"
    named = c.get("successors") or c.get("successor") or []
    named = [named] if isinstance(named, str) else list(named)
    return [
        o
        for o in claims
        if o["id"] != c["id"]
        and (o["id"] in named or ref in [str(x) for x in (o.get("links") or [])])
    ]


def fingerprint(c, claims):
    """The claim's obligation set: its question, stop test, done-when and live successors."""
    live = sorted(
        f"{o['id']}:{o.get('status')}" for o in successors(c, claims) if o.get("status") in ACTIVE
    )
    text = "\n".join(
        [str(c.get(k, "")) for k in ("status", "question", "stop_test", "done_when")] + live
    )
    return hashlib.sha256(text.encode("utf-8")).hexdigest()[:12]


def release_critical(c, effective_priority=None):
    """Work that turns evidence into shipped software is never rested by consolidation."""
    p = (effective_priority or {}).get(c["id"], c.get("priority"))
    return p == 1 or c["id"].startswith("release-") or c.get("kind") == "run"


def history_facts(claims, ref="origin/master"):
    """(added_at, drifted): when each claim file was first added, and which idea or blocked claims
    have a premise changed on `ref` after the claim file was last changed. Empty when shallow."""
    rc, shallow = git("rev-parse", "--is-shallow-repository")
    if rc or shallow == "true":
        return {}, set()
    rc, log = git(
        "log", ref, "--diff-filter=A", "--format=@%ct", "--name-only", "--", "frontier/claims"
    )
    added, t = {}, None
    for line in log.splitlines() if rc == 0 else []:
        if line.startswith("@"):
            t = int(line[1:])
        elif line.endswith(".toml"):
            added[pathlib.Path(line).stem] = t  # log is newest first: keep the earliest add
    drifted = set()
    for c in claims:
        if c.get("status") not in ("idea", "blocked") or not c.get("premises"):
            continue
        rc, own = git("log", "-1", "--format=%ct", ref, "--", f"frontier/claims/{c['id']}.toml")
        rc2, prem = git("log", "-1", "--format=%ct", ref, "--", *[str(x) for x in c["premises"]])
        if rc == 0 == rc2 and own and prem and int(prem) > int(own):
            drifted.add(c["id"])
    return added, drifted


def consolidation(
    claims,
    deltas,
    held=(),
    max_open=12,
    created=None,
    resolved=None,
    effective_priority=None,
    added_at=None,
    drifted=(),
):
    """(overview lines, candidates). Pure: the caller gathers claims, deltas, holds and history."""
    by_id = {c["id"]: c for c in claims}
    active = [c for c in claims if c.get("status") in ACTIVE]
    counts = {s: sum(c.get("status") == s for c in claims) for s in ACTIVE}
    backlog_target = 2 * max_open
    growth = (
        created is not None and resolved is not None and created >= 5 and created > 2 * resolved
    )
    elevated = counts["idea"] > backlog_target or growth
    flow = (
        f"{created} created, {resolved} resolved in {GROWTH_WINDOW_DAYS} days"
        if created is not None
        else "creation and resolution rates unknown (shallow or unreadable history, not zero)"
    )
    out = [
        f"- active obligations {len(active)} (open {counts['open']}, idea {counts['idea']}, blocked "
        f"{counts['blocked']}, review {counts['review']}); idea backlog target {backlog_target}; {flow}. "
        + (
            "Consolidation pressure is ELEVATED: prefer resting, merging or narrowing to opening new claims."
            if elevated
            else "Growth and consolidation can coexist."
        )
    ]
    reports = [d for d in deltas if d["utility"] is not None and d["claim"] in by_id]
    if reports:
        out.append(
            "- utility (self-assessed marginal value, not a grade): "
            + ", ".join(f"{i}: {sum(d['utility'] == i for d in reports)}" for i in range(4))
            + f" over {len(reports)} reports"
        )
    own = {d["name"]: d for d in reports}
    comps = [
        (own[d["calibration"][0]], d)
        for d in deltas
        if d.get("calibration") and d["calibration"][0] in own and d["calibration"][0] != d["name"]
    ]
    if comps:
        agree = sum(o["utility"] == d["calibration"][1] for o, d in comps)
        out.append(
            f"- independent calibrations {len(comps)}, {agree} agree (assessments, not ground truth)"
        )
        diff = [(o, d) for o, d in comps if o["utility"] != d["calibration"][1]]
        if diff:
            o, d = diff[-1]
            out.append(
                f"  e.g. {o['claim']}: {o['utility']} -> {d['calibration'][1]}/3, "
                f"{d['calibration'][2][:100]} ({d['name']})"
            )
    pred = [
        (c.get("expected_utility"), [d["utility"] for d in reports if d["claim"] == c["id"]])
        for c in claims
        if isinstance(c.get("expected_utility"), int)
    ]
    pred = [(e, sum(r) / len(r)) for e, r in pred if r]
    if pred:
        shift = sum(r - e for e, r in pred) / len(pred)
        out.append(
            f"- predicted vs realised utility on {len(pred)} claim(s): mean shift {shift:+.1f}"
        )
    addressed = {(d["claim"], name) for d in deltas for name in d["addresses"]}
    retained = {(d["claim"], d["retain"]) for d in deltas if d.get("retain")}
    candidates = []
    for c in active:
        cid = c["id"]
        flags = [
            (d["name"], *d["flag"][1:])
            for d in deltas
            if d.get("flag") and d["flag"][0] == cid and (cid, d["name"]) not in addressed
        ]
        why = [f"{a}: {r[:100]} ({n})" for n, a, r in flags]
        fp = fingerprint(c, claims)
        if c.get("kind") not in RECURRING and (cid, fp) not in retained:
            succ = [o for o in successors(c, claims)]
            live = [o["id"] for o in succ if o.get("status") in ACTIVE]
            if len(live) >= SUCCESSOR_SPRAWL and not any(o.get("status") == "done" for o in succ):
                why.append(
                    f"{len(live)} live follow-ons ({', '.join(live[:4])}) and none done: "
                    "is there a credible route to adoption?"
                )
            low = [d for d in reports if d["claim"] == cid and d["utility"] <= 1]
            if len(low) >= LOW_UTILITY_REPORTS:
                why.append(
                    f"{len(low)} reports of utility <= 1 ({low[-1]['name']}): diminishing value?"
                )
            if cid in drifted:
                why.append(
                    "a premise changed on master after this claim was written: still worth doing as stated?"
                )
        if not why:
            continue
        guard = []
        if release_critical(c, effective_priority):
            guard.append(
                "release-critical: narrow or merge with its obligation carried, never rest or drop"
            )
        if c.get("needs_louis"):
            guard.append("waits on Louis: not takeable")
        if cid in held:
            guard.append("held: the holder decides; leave a Flag, not an edit")
        take = not c.get("needs_louis") and cid not in held
        candidates.append(
            {
                "id": cid,
                "status": c.get("status"),
                "why": why,
                "guard": guard,
                "fingerprint": fp,
                "take": take,
                "flags": [n for n, *_ in flags],
            }
        )
    # Under elevated sprawl, the oldest ideas beyond the backlog target also ask for a decision.
    # On shallow history (every cloud session's start) ages are unknown: say so, and still name the
    # excess ideas, lowest priority first, so elevated pressure stays actionable (incident 6cfd07).
    excess = counts["idea"] - backlog_target
    if elevated and excess > 0:
        named = {x["id"] for x in candidates}
        pool = [
            c
            for c in active
            if c.get("status") == "idea"
            and c["id"] not in named
            and c.get("kind") not in RECURRING
            and (not added_at or c["id"] in added_at)
        ]
        if added_at:
            old = sorted(pool, key=lambda c: added_at[c["id"]])
            reason = "among the oldest ideas over the backlog target: admit, narrow, merge or rest"
        else:
            old = sorted(pool, key=lambda c: (-c.get("priority", 3), c["id"]))
            reason = (
                "over the backlog target, lowest priority first (ages unknown on shallow "
                "history): admit, narrow, merge or rest"
            )
            out.append(
                "- history is incomplete (shallow clone): age and premise-drift reasons are "
                "missing; `git fetch --unshallow origin` lists every candidate"
            )
        for c in old[:excess]:
            take = not c.get("needs_louis") and c["id"] not in held
            guard = (
                [
                    "release-critical: narrow or merge with its obligation carried, never rest or drop"
                ]
                if release_critical(c, effective_priority)
                else []
            )
            candidates.append(
                {
                    "id": c["id"],
                    "status": "idea",
                    "fingerprint": fingerprint(c, claims),
                    "why": [reason],
                    "guard": guard + ([] if take else ["not takeable"]),
                    "take": take,
                    "flags": [],
                }
            )
    candidates.sort(key=lambda x: (not x["take"], -len(x["flags"]), -len(x["why"]), x["id"]))
    return out, candidates


def consolidation_lines(overview, candidates, limit=8):
    out = list(overview)
    for x in candidates[:limit]:
        out.append(
            f"- consolidate {x['id']} ({x['status']}{'' if x['take'] else ', not takeable'}): "
            + "; ".join(x["why"])
            + (f" [{'; '.join(x['guard'])}]" if x["guard"] else "")
            + f"; fingerprint {x['fingerprint']}"
        )
    if len(candidates) > limit:
        out.append(f"- ... and {len(candidates) - limit} more (`swarm.py consolidation`)")
    if not candidates:
        out.append("- no consolidation candidates")
    return out


def growth_counts(window_days=GROWTH_WINDOW_DAYS, ref="origin/master"):
    """(created, resolved) claims over the window, or (None, None) when history is incomplete."""
    rc, shallow = git("rev-parse", "--is-shallow-repository")
    if rc or shallow == "true":
        return None, None
    rc, past = git("rev-list", "-1", f"--before={window_days} days ago", ref)
    if rc or not past:
        return None, None
    created = resolved = 0
    for p in sorted((ROOT / "claims").glob("*.toml")):
        try:
            now_c = tomllib.loads(p.read_text(encoding="utf-8"))
        except tomllib.TOMLDecodeError:
            continue
        rc, old = git("show", f"{past}:frontier/claims/{p.name}")
        old_c = tomllib.loads(old) if rc == 0 else None
        created += old_c is None
        closed = ("done", "dropped")
        resolved += now_c.get("status") in closed and (
            old_c is None or old_c.get("status") not in closed
        )
    return created, resolved


# ---------------------------------------------------------------- commands


def main(argv):
    try:
        return _main(argv)
    except (IndexError, ValueError) as exc:
        print(f"usage error ({exc}):\n{__doc__}", file=sys.stderr)
        return 2
    except RuntimeError as exc:  # an unreadable record is not an absent one
        print(f"refused: {exc}", file=sys.stderr)
        return 1


def _main(argv):
    cmd = argv[1] if len(argv) > 1 else "settings"
    opt = lambda name, default=None: argv[argv.index(name) + 1] if name in argv else default  # noqa: E731
    num = lambda name: int(opt(name)) if opt(name) is not None else None  # noqa: E731
    if cmd == "settings":
        unknown = fetch_master()
        if unknown:
            print(f"QUIET: {unknown}")
            return 1
        values, problems = settings()
        print(
            f"launch target: {launch_target(values)} (swarm_size {values.get('swarm_size')}, "
            f"Claude ceiling {values.get('claude_swarm_size', CLAUDE_DEFAULT)})"
        )
        print(
            "flux: " + ", ".join(f"{k[5:]} {values.get(k)}" for k in INTS if k.startswith("flux_"))
        )
        state, words = tempo(values)
        print(words or "open: no quiet time set")
        for p in problems:
            print(f"- {p}")
        return 1 if problems else 0
    if cmd == "incidents":
        print("\n".join(incident_lines()) or "- no unreviewed incidents")
        return 0
    if cmd == "runs":
        for tag, _, d in runs():
            print(
                f"{tag}: {d.get('mode')} {d.get('state')}, attempts {d.get('attempts')}, "
                + ", ".join(f"{k} {d.get(k)}" for k in COUNTS)
                + f"; {d.get('reason')} ({d.get('updated_at')})"
            )
        return 0
    if cmd == "run" and len(argv) > 2:
        sub = argv[2]
        if sub == "start":
            if opt("--mode") not in MODES:
                sys.exit(f"--mode must be one of {MODES}")
            run_start(opt("--mode"), num("--requested"))
        elif sub == "note":
            run_note(
                argv[3],
                {k: num(f"--{k}") for k in COUNTS},
                opt("--state"),
                opt("--reason", "checkpoint"),
            )
        elif sub == "charge":
            obs = {k: num("--" + k.replace("_", "-")) for k in OBSERVATIONS}
            obs.update({"repair": num("--repair") or 0, "reliable": "--unreliable" not in argv})
            run_charge(argv[3], num("--live"), num("--spare"), obs)
        else:
            print(__doc__)
            return 2
        return 0
    if cmd == "flow" and len(argv) > 3 and argv[2] == "replay":
        trace = json.loads(pathlib.Path(argv[3]).read_text(encoding="utf-8"))
        for policy in ("fixed", "flow"):
            rows = flow_replay(trace, policy, num("--rate-max"))
            total = sum(r["admitted"] for r in rows)
            print(f"{policy}: {total} admitted over {len(rows)} window(s)")
            for r in rows:
                print(
                    f"  {r['t']}: {r['admitted']} (actual {r['actual']}"
                    + (f", rate {r['rate']}, repair {r['repair']}" if "rate" in r else "")
                    + f"); {r['limit']}"
                    + (f"; action: {r['action']}" if r.get("action") else "")
                )
        return 0
    if cmd == "consolidation":
        claims = [
            {**tomllib.loads(p.read_text(encoding="utf-8")), "id": p.stem}
            for p in sorted((ROOT / "claims").glob("*.toml"))
        ]
        created, resolved = growth_counts()
        added, drifted = history_facts(claims)
        overview, cands = consolidation(
            claims,
            load_deltas(),
            created=created,
            resolved=resolved,
            added_at=added,
            drifted=drifted,
        )
        print("\n".join(consolidation_lines(overview, cands, limit=len(cands) or 1)))
        return 0
    if cmd == "depart":
        return depart(prune="--prune" in argv)
    if cmd == "feedback":
        return feedback(advance="--advance" in argv, init="--init" in argv)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
