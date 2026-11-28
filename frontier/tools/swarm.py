"""Launch, quiet, run records, incidents and departure feedback: the mechanics of frontier/SWARM.md.
    swarm.py settings                         launch target, Claude ceiling, quiet state, flux bounds
    swarm.py incidents                        unreviewed operational incident reports, by kind
    swarm.py runs                             every run record on origin (swarm/run/*)
    swarm.py run start --mode swarm|reswarm|flux [--requested N]   publish a new run record
    swarm.py run note TAG [--started N] [--archived N] [--unarchived N] [--blocked N]
                          [--state launching|active|draining|stopped] --reason R
    swarm.py run charge TAG --live N --spare N   flux only: one attempt, before each creation
    swarm.py feedback [--advance | --init]    new deltas and incidents since the feedback cursor

Run records and the feedback cursor live off master, each on its own branch, as `hold/*` does:
`swarm/run/<tag>` is a chain of commits each carrying `run.json`, and `swarm/feedback` one carrying
`feedback.json`. Every write is a push guarded by `--force-with-lease`, so of two writers exactly
one succeeds and a lost race is reported, never retried blindly. A run record is telemetry and
an expenditure ledger, never an authority: only the owner's own command starts a run, and nothing
here creates, archives or messages a session. Standard library only (Python 3.11+).
"""
import datetime as dt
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
)
CLAUDE_DEFAULT = 49
CUSTODY_MINUTES = 120
RUN_PREFIX = "refs/heads/swarm/run/"
FEEDBACK_REF = "refs/heads/swarm/feedback"
MODES = ("swarm", "reswarm", "flux")
RUN_STATES = ("launching", "active", "draining", "stopped")
COUNTS = ("started", "archived", "unarchived", "blocked")
INCIDENT_NAME = re.compile(r"\d{4}-\d{2}-\d{2}T\d{6}Z-[0-9a-f]{4,}\.md")
DISPOSITIONS = {"transient", "duplicate", "tracked", "resolved"}
FEEDBACK_FIELDS = ("Sensed", "Incidents", "Enjoyment", "Strain", "Most enjoyed", "Friction", "Utility", "Flag")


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
    if isinstance(value, dt.datetime):
        return value if value.tzinfo else value.replace(tzinfo=dt.timezone.utc)
    if isinstance(value, str):
        m = re.fullmatch(r"(\d{4}-\d{2}-\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?Z", value.strip())
        if m:
            return dt.datetime.fromisoformat(
                f"{m[1]}T{m[2]}:{m[3]}:{m[4] or '00'}+00:00"
            )
    return None


def settings(ref="origin/master"):
    """Read swarm.toml from `ref` (falling back to the checkout). Return (values, problems).

    A missing file is legacy, not a stop: launch target 0, no quiet. A present file that cannot be
    read, or any malformed value, is reported; `tempo` turns an unreadable file into quiet.
    """
    body = None
    if ref:
        rc, out = git("show", f"{ref}:frontier/{SETTINGS}")
        body = out if rc == 0 else None
    if body is None and (ROOT / SETTINGS).exists():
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
            if key != "claude_swarm_size":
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
            problems.append(f"{SETTINGS}: quiet_at {raw['quiet_at']!r} is not a UTC time like 2026-11-28T15:05Z")
            values["unreadable"] = True
        else:
            values["quiet_at"] = t
    return values, problems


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
        return "quiet", f"QUIET: frontier/{SETTINGS} cannot be read; pencils down (SWARM.md, going quiet)"
    q = values.get("quiet_at")
    if q is None:
        return "open", ""
    if t >= q:
        return "quiet", f"QUIET since {stamp(q)}: pencils down. Hand off, delta, release, stop (SWARM.md)"
    minutes = int((q - t).total_seconds() // 60)
    return "closing", f"CLOSING: quiet at {stamp(q)}, {minutes} minute(s) from now; land your contribution before then"


def refuse_if_quiet():
    """For `claim`: return a refusal message when the swarm is quiet, else None."""
    values, _ = settings()
    state, words = tempo(values)
    return words if state == "quiet" else None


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
    rc, blob = git("hash-object", "-w", "--stdin", inp=json.dumps(data, indent=2, sort_keys=True) + "\n")
    if rc:
        return False, blob
    rc, tree = git("mktree", inp=f"100644 blob {blob}\t{name}\n")
    if rc:
        return False, tree
    rc, sha = git("commit-tree", tree, "-m", message, *(["-p", parent] if parent else []), env=env)
    if rc:
        return False, sha
    rc, out = git("push", "--porcelain", f"--force-with-lease={ref}:{parent}", "origin", f"{sha}:{ref}")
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
            found.append((ref[len(RUN_PREFIX):], sha, data))
    return sorted(found, key=lambda r: r[2].get("started_at", ""), reverse=True)


def run_start(mode, requested):
    values, problems = settings()
    if problems:
        sys.exit("not started; settings are not clean:\n- " + "\n- ".join(problems))
    state, words = tempo(values)
    if state == "quiet":
        sys.exit(f"not started: {words}")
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
        bounds = {k[5:]: values.get(k) for k in INTS if k.startswith("flux_") and k != "flux_enabled"}
        if not all(isinstance(v, int) and v > 0 for v in bounds.values()):
            sys.exit(f"not started: every flux bound must be a positive integer ({bounds})")
        bounds["claude_ceiling"] = values.get("claude_swarm_size", CLAUDE_DEFAULT)
        live_runs = [r for r in runs() if r[2].get("mode") == "flux" and r[2].get("state") != "stopped"]
        if live_runs:
            sys.exit(f"not started: flux run {live_runs[0][0]} is {live_runs[0][2]['state']}; one at a time")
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
    ok, out = write_ref(RUN_PREFIX + tag, "run.json", record, "", f"run {tag}: {mode} started")
    if not ok:
        sys.exit(f"not published:\n{out}")
    print(f"run {tag} published ({mode}); tag every session and wakeup with it")
    if mode == "flux":
        print(f"recruitment deadline {record['deadline']}; custody deadline {record['custody_deadline']}")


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
    ok, out = write_ref(RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: {data['state']}, {reason}")
    if not ok:
        sys.exit(f"not recorded (someone moved the record first, or the push failed):\n{out}")
    print(f"run {tag}: {data['state']}; " + ", ".join(f"{k} {data.get(k)}" for k in ("attempts", *COUNTS)))


def run_charge(tag, live_count, spare):
    """Charge one creation attempt, before calling the harness. Refuse unless every gate is open."""
    sha, data = _mine(tag)
    values, problems = settings()
    t = now()
    deadline = _parse_time(data.get("deadline", ""))
    state, words = tempo(values)
    bounds = data.get("bounds") or {}
    max_live = min(bounds.get("max_live", 0), values.get("flux_max_live", 0))
    max_launches = min(bounds.get("max_launches", 0), values.get("flux_max_launches", 0))
    reasons = [
        (data.get("mode") != "flux", "not a flux run"),
        (data.get("state") != "active", f"run is {data.get('state')}"),
        (bool(problems), "settings are not clean: " + "; ".join(problems)),
        (values.get("flux_enabled") != 1, "flux_enabled is not 1"),
        (state == "quiet", words),
        (deadline is None or t >= deadline, "the recruitment deadline has passed"),
        (data.get("attempts", 0) >= max_launches, f"attempts {data.get('attempts')} of {max_launches} spent"),
        (live_count is None or live_count >= max_live, f"live {live_count} is not below {max_live}"),
        (spare is None or spare <= 0, f"spare eligible work {spare} is not positive"),
    ]
    refused = [why for bad, why in reasons if bad]
    if refused:
        sys.exit("not charged; admit nobody:\n- " + "\n- ".join(refused))
    data["attempts"] = data.get("attempts", 0) + 1
    data.update({"updated_at": stamp(t), "reason": f"charged attempt {data['attempts']}"})
    ok, out = write_ref(RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: charge {data['attempts']}")
    if not ok:
        sys.exit(f"not charged (race or push failure); admit nobody:\n{out}")
    print(f"charged attempt {data['attempts']} of {max_launches}: create exactly one sibling now, "
          "told only `take one`; on refusal or doubt, stop recruitment (never refund or retry)")


# ---------------------------------------------------------------- incidents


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
    for p in sorted(d.glob("review-*.md")):
        fm = front_matter(p.read_text(encoding="utf-8"))
        if not fm or fm.get("disposition") not in DISPOSITIONS or not fm.get("report"):
            problems.append(f"incidents/{p.name}: a receipt needs report and a disposition in {sorted(DISPOSITIONS)}")
            continue
        receipts[fm["report"]] = fm["disposition"]
    for p in sorted(d.glob("*.md")):
        if p.name == "README.md" or p.name.startswith("review-"):
            continue
        fm = front_matter(p.read_text(encoding="utf-8")) or {}
        if not INCIDENT_NAME.fullmatch(p.name) and p.name not in receipts:
            problems.append(f"incidents/{p.name}: name it YYYY-MM-DDTHHMMSSZ-<hex>.md")
        if not fm.get("kind") and p.name not in receipts:
            problems.append(f"incidents/{p.name}: front matter needs kind, by and operation")
        reports.append({"name": p.name, "kind": fm.get("kind", "unknown"), "reviewed": receipts.get(p.name)})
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


def feedback(advance=False, init=False):
    """List new deltas' feedback fields and new incidents since the cursor; optionally advance it."""
    rc, shallow = git("rev-parse", "--is-shallow-repository")
    if rc or shallow == "true":
        sys.exit("shallow or unreadable history: `git fetch --unshallow origin` first; cursor unchanged")
    rc, out = git("fetch", "-q", "origin", "master")
    if rc:
        sys.exit(f"cannot fetch master: {out}")
    rc, head = git("rev-parse", "origin/master")
    try:
        sha, cur = read_ref(FEEDBACK_REF, "feedback.json")
    except RuntimeError as exc:
        sys.exit(f"{exc}; cursor unchanged")
    base = (cur or {}).get("reviewed_through")
    if not base and init:
        ok, msg = write_ref(FEEDBACK_REF, "feedback.json", {"reviewed_through": head}, "",
                            f"feedback cursor initialised at {head[:12]}")
        print(f"cursor initialised at {head[:12]}" if ok else f"cursor NOT initialised:\n{msg}")
        return 0 if ok else 1
    if not base:
        sys.exit("no feedback cursor on origin (swarm/feedback): `feedback --init` sets it to the "
                 "current integrated master, whose earlier feedback is then taken as read")
    if git("merge-base", "--is-ancestor", base, head)[0]:
        sys.exit(f"cursor {base[:12]} is not an ancestor of origin/master; cursor unchanged, report it")
    rc, added = git("diff", "--name-only", "--diff-filter=A", base, head, "--",
                    "frontier/deltas", "frontier/incidents")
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
        ok, msg = write_ref(FEEDBACK_REF, "feedback.json", {"reviewed_through": head}, sha,
                            f"feedback reviewed through {head[:12]}")
        print(f"cursor advanced to {head[:12]}" if ok else f"cursor NOT advanced:\n{msg}")
        return 0 if ok else 1
    return 0


# ---------------------------------------------------------------- commands


def main(argv):
    cmd = argv[1] if len(argv) > 1 else "settings"
    opt = lambda name, default=None: argv[argv.index(name) + 1] if name in argv else default  # noqa: E731
    num = lambda name: int(opt(name)) if opt(name) is not None else None  # noqa: E731
    if cmd == "settings":
        values, problems = settings()
        print(f"launch target: {launch_target(values)} (swarm_size {values.get('swarm_size')}, "
              f"Claude ceiling {values.get('claude_swarm_size', CLAUDE_DEFAULT)})")
        print("flux: " + ", ".join(f"{k[5:]} {values.get(k)}" for k in INTS if k.startswith("flux_")))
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
            print(f"{tag}: {d.get('mode')} {d.get('state')}, attempts {d.get('attempts')}, "
                  + ", ".join(f"{k} {d.get(k)}" for k in COUNTS) + f"; {d.get('reason')} ({d.get('updated_at')})")
        return 0
    if cmd == "run" and len(argv) > 2:
        sub = argv[2]
        if sub == "start":
            if opt("--mode") not in MODES:
                sys.exit(f"--mode must be one of {MODES}")
            run_start(opt("--mode"), num("--requested"))
        elif sub == "note":
            run_note(argv[3], {k: num(f"--{k}") for k in COUNTS}, opt("--state"), opt("--reason", "checkpoint"))
        elif sub == "charge":
            run_charge(argv[3], num("--live"), num("--spare"))
        else:
            print(__doc__)
            return 2
        return 0
    if cmd == "feedback":
        return feedback(advance="--advance" in argv, init="--init" in argv)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
