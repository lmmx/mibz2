"""Launch, quiet, run records, incidents and departure feedback: the mechanics of frontier/SWARM.md.
    swarm.py settings                         launch target, Claude ceiling, quiet state, flux bounds
    swarm.py incidents                        unreviewed operational incident reports, by kind
    swarm.py incidents record FILE            publish a passive report or receipt without a PR
    swarm.py incidents show NAME              read an off-master report or receipt
    swarm.py runs                             every run record on origin (swarm/run/*); a stopped
                                              run's valid disposition governs current state
    swarm.py dispositions                     stopped-run dispositions in force and invalid ones
    swarm.py run dispose TAG --file JSON      append a validated disposition (swarm/disposition/TAG)
                                              superseding a stopped snapshot; never edits the run
    swarm.py run start --mode swarm|reswarm|flux|pulse [--requested N]   publish a new run record
    swarm.py run note TAG [--started N] [--archived N] [--unarchived N] [--blocked N]
                          [--state launching|active|draining|stopped] --reason R
    swarm.py run charge TAG --live N --spare N --useful N --pending N --duplicates N
                           --capability-blocked N --reliable 1|0 [--arrivals N] [--can a,b]
                                              flux: one attempt, before each creation
    swarm.py run charge TAG --generation G --attempt N [--spare N --headroom N --arrivals N]
                                              pulse: next lifetime attempt, before creation
    swarm.py regulate [--arrivals N] [--headroom N] [--can a,b]
                                              regulatory swarm: distinct takeable recovery actions
    swarm.py release [--arrivals N] [--headroom N] [--can a,b]
                                              release swarm: the current release's takeable leaves
    swarm.py context [--rev REV] [--declaration FILE] [--json]
                                              mandatory instruction read set per scenario; exit 1 on pressure/unknown
    swarm.py flux replay FILE... [--fixed N] [--ceiling N]   the admission rule over frozen traces
    swarm.py bootstrap TAG --root ROOT --participants N --headroom N --arrivals N
                       --lifecycle native|terminal [--can a,b] [--independent-run TAG@REV]...
                       [--checkpoint | --charge]
                                              bootstrap recovery: verdict, freeze the first
                                              qualifying checkpoint, or charge before creation
    swarm.py bootstrap settle TAG --attempt N --outcome refused|uncertain
    swarm.py bootstrap retire TAG --attempt N --evidence FULL_SHA (--repo DIR | --instance ID --archived)
                                              verified retirement of a charged recovery peer
    swarm.py bootstrap close TAG [--relieved] --reason R      swarm.py bootstrap status
    swarm.py run open TAG --generation G --unarchived N --unhanded N --uncertain N --spare N
                          pulse only: pass the barrier and open generation G (no refill within it)
    swarm.py run start --mode pulse --custody terminal    use independently audited peer clones
    swarm.py run retire TAG --attempt N --peer HANDLE --repo DIR --evidence FULL_SHA --verified-terminal
    swarm.py run recover TAG [--close-expired FULL_RUN_SHA]   diagnose terminal pulse custody; close only a pinned grant
    swarm.py run seal TAG --reason R          pulse only: end the open generation's admission early
    swarm.py run barrier TAG                  pulse only: read-only barrier report for a wakeup
    swarm.py consolidation                    every consolidation candidate (brief shows the first few)
    swarm.py depart [--prune]                 departure check; --prune deletes local branches already on a remote ref
    swarm.py depart --repo DIR                the same check, read-only, on a finished peer's own clone
    swarm.py feedback [--advance | --init]    new deltas and incidents since the feedback cursor

Run records and the feedback cursor live off master, each on its own branch, as `hold/*` does:
`swarm/run/<tag>` is a chain of commits each carrying `run.json`, and `swarm/feedback` one carrying
`feedback.json`. Every write is a push guarded by `--force-with-lease`, so of two writers exactly
one succeeds and a lost race is reported, never retried blindly. A run record is telemetry and
an expenditure ledger, never an authority: only the owner's own command starts a run, and nothing
here creates, archives or messages a session. Standard library only (Python 3.11+).
"""

import argparse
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
    "flux_max_rate",
)
# Pulsed flux (frontier/SWARM.md, "Pulse"): optional keys, validated when present and required
# only to start a pulse run, so ordinary swarm and asynchronous flux read exactly as before.
PULSE_INTS = (
    "pulse_enabled",
    "pulse_generations",
    "pulse_wave_size",
    "pulse_max_launches",
    "pulse_minutes",
    "pulse_reserve_minutes",
    "pulse_check_minutes",
    "pulse_max_concurrent",  # concurrent-run admission cap, not a per-run budget
)
CLAUDE_DEFAULT = 49
FLOW_START_RATE = 2  # admissions per window before any absorption has been observed
FLOW_OBSERVATIONS = ("useful", "pending", "duplicates", "capability_blocked")
# While a congestion or duplicate pause holds, at most this many fresh peers a window may still be
# admitted against distinct remedies sensed by the shared recovery projection (pressure_relief.py),
# never against a custodian's count. Each is told only `take one`.
RECOVERY_PER_WINDOW = 1
# What a regulatory mechanism does, not where it lives: a claim declares the functions it
# repairs or builds with `regulates = [...]` from this closed vocabulary (`frontier.py check`
# validates it). Regulatory demand is an evidenced defect in the swarm's ability to organise,
# regulate, integrate, recover and discharge its own work (owner direction, 2 December 2026).
REGULATORY_FUNCTIONS = (
    "ownership",  # exclusive acquisition, leases, independence of review
    "admission",  # claim admission, open-claim cap, consolidation
    "integration",  # take-review, exact-head merge, review handoff
    "reservation-liveness",  # expiry, parking, stranded or fenced reservations
    "contribution-terminality",  # a contribution's terminal disposition apart from its claim
    "preservation",  # durable preservation of interrupted or unpushed work
    "custody",  # launcher custody, retirement and archive evidence
    "recruitment",  # launch, flux/pulse admission and native capacity
    "pressure-sensing",  # recovery, backpressure and supply projections
    "recovery",  # independent recovery of obstructed obligations
)
REGULATORY_STATUSES = ("idea", "open", "review", "blocked")  # not yet terminal
ADMITTED_STATUSES = ("open", "review", "blocked")
# Legacy inference only, for undeclared cards: a premise on the swarm's own control files.
# Location is evidence of a regulatory function, never the definition; declare `regulates`.
REGULATION_PREMISES = (
    "frontier/sensate-backpressure.md",
    "frontier/SWARM.md",
    "frontier/swarm.toml",
    "frontier/tools/swarm.py",
)
# SWARM.md's command procedures moved here verbatim (13 December 2026); a premise on any of them
# is the same legacy evidence a premise on SWARM.md was.
REGULATION_PREMISE_DIRS = ("frontier/swarm-procedures/",)
SIBLING_CAN = "shell,repo-write"  # what a fresh sibling is assumed to have, unless --can says more
CUSTODY_MINUTES = 120
RUN_PREFIX = "refs/heads/swarm/run/"
FEEDBACK_REF = "refs/heads/swarm/feedback"
INCIDENT_REF = "refs/heads/swarm/incidents"
FLUX_POINTER = "refs/heads/swarm/flux"
MODES = ("swarm", "reswarm", "flux", "pulse")
RECRUITING = ("flux", "pulse")  # modes sharing the CAS recruitment registry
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
        if key not in INTS and key not in PULSE_INTS and key != "quiet_at":
            problems.append(f"{SETTINGS}: unknown key {key!r}")
    for key in PULSE_INTS:
        if key not in raw:
            continue
        v = raw[key]
        if type(v) is not int or v < 0:
            problems.append(f"{SETTINGS}: {key} must be a non-negative integer, not {v!r}")
            values.setdefault("invalid", []).append(key)
            continue
        values[key] = v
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
            problems.append(
                f"{SETTINGS}: quiet_at {raw['quiet_at']!r} is not a UTC time like 2026-11-28T15:05Z"
            )
            values["unreadable"] = True
        else:
            values["quiet_at"] = t
    values.setdefault("pulse_max_concurrent", 1)  # legacy single-pulse configuration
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
    data = json.loads(body)
    if name in ("run.json", "flux.json") and (not isinstance(data, dict) or not data):
        raise RuntimeError(f"invalid {name} at {ref}; shared state unknown")
    return sha, data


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
    refs = [line.split() for line in out.splitlines()]
    if refs:
        rc, why = git(
            "fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", *(sha for sha, _ in refs)
        )
        if rc:
            raise RuntimeError(f"cannot fetch run snapshot: {why}")
    found = []
    for sha, ref in refs:
        rc, body = git("show", f"{sha}:run.json")
        if rc:
            raise RuntimeError(f"cannot read run record at {ref}")
        data = json.loads(body)
        if (
            not isinstance(data, dict)
            or data.get("state") not in RUN_STATES
            or data.get("mode") not in MODES
        ):
            raise RuntimeError(f"invalid run record at {ref}; shared state unknown")
        found.append((ref[len(RUN_PREFIX) :], sha, data))
    return sorted(found, key=lambda r: r[2].get("started_at", ""), reverse=True)


# Stopped-run dispositions (owner direction, 13 December 2026; SWARM.md, run records).
# A stopped snapshot is never rewritten. A later record on `swarm/disposition/<tag>` names the
# exact snapshot revision it disposes and, per original handle, three independent facts. Current
# sensing reads the newest valid disposition over the snapshot; an invalid one changes nothing.
DISPOSITION_PREFIX = "refs/heads/swarm/disposition/"
SHA40 = re.compile(r"[0-9a-f]{40}")
EVIDENCE_PIN = re.compile(r"(swarm/run/[0-9A-Za-z_-]+)@([0-9a-f]{40})")
RETIRE_HOW = ("native-archive", "physical-kill", "verified-terminal")
DISPOSITION_FIELDS = {"run", "revision", "recorded_at", "by", "evidence", "handles"}
FACTS = ("preserved", "retired", "complete")
DEEPEN = 2000  # commits fetched once per tip when a shallow clone hides older ancestry


def _pin_problem(pin, checks):
    """None when `swarm/run/TAG@SHA` exists on origin and SHA is in that record's chain."""
    m = EVIDENCE_PIN.fullmatch(pin) if isinstance(pin, str) else None
    if not m:
        return f"evidence {pin!r} is not swarm/run/TAG@FULL_SHA"
    tip = checks["resolve"](f"refs/heads/{m.group(1)}")
    if tip is None:
        return f"evidence {pin}: record absent on origin"
    if not checks["contains"](m.group(2), tip):
        return f"evidence {pin}: revision not in that record's chain"
    return None


def _full_sha(value):
    return isinstance(value, str) and SHA40.fullmatch(value) is not None


def _fact_problem(handle, fact, value, checks):
    """None when one handle's fact is well formed and its evidence resolves on origin."""
    where = f"handle {handle!r} {fact}"
    if fact == "preserved":
        if value in ("unknown", "not-preserved"):
            return None
        if not isinstance(value, dict) or set(value) != {"ref", "commit", "depart", "evidence"}:
            return f"{where}: expected unknown, not-preserved or {{ref, commit, depart, evidence}}"
        ref, commit = value["ref"], value["commit"]
        if not (isinstance(ref, str) and ref.startswith("refs/heads/")) or not _full_sha(commit):
            return f"{where}: needs a full refs/heads/ ref and a 40-hex commit"
        if value["depart"] != "exit 0":
            return f"{where}: preservation needs a passing `depart --repo` (exit 0)"
        tip = checks["resolve"](ref)
        if tip is None:
            return f"{where}: {ref} absent on origin"
        if not checks["contains"](commit, tip):
            return f"{where}: {commit[:12]} is not in {ref}"
        return _pin_problem(value["evidence"], checks)
    if fact == "retired":
        if value in ("unknown", "not-retired"):
            return None
        if (
            not isinstance(value, dict)
            or set(value) != {"how", "evidence"}
            or value["how"] not in RETIRE_HOW
        ):
            return (
                f"{where}: expected unknown, not-retired or "
                f"{{how: {'|'.join(RETIRE_HOW)}, evidence}}"
            )
        return _pin_problem(value["evidence"], checks)
    if value in ("unknown", "unfinished"):
        return None
    shape = {"merged": {"how", "pr", "commit"}, "stop-verdict": {"how", "path", "commit"}}
    how = value.get("how") if isinstance(value, dict) else None
    if how not in shape or set(value) != shape[how]:
        return (
            f"{where}: expected unknown, unfinished, {{how: merged, pr, commit}} or "
            "{how: stop-verdict, path, commit}"
        )
    if not _full_sha(value["commit"]):
        return f"{where}: needs the 40-hex master commit"
    if how == "merged" and type(value["pr"]) is not int:
        return f"{where}: merged needs an integer pr"
    if how == "stop-verdict" and not isinstance(value["path"], str):
        return f"{where}: stop-verdict needs the verdict's path"
    master = checks["resolve"]("refs/heads/master")
    if master is None or not checks["contains"](value["commit"], master):
        return f"{where}: {value['commit'][:12]} is not on master"
    if how == "stop-verdict" and not checks["has_path"](value["commit"], value["path"]):
        return f"{where}: {value['path']} absent at {value['commit'][:12]}"
    return None


def disposition_problems(tag, revision, record, disposition, checks):
    """Every reason `disposition` cannot supersede snapshot `tag@revision`; [] when valid. Pure.

    `checks` resolves origin state: resolve(ref) -> sha or None, contains(commit, tip) -> bool
    (commit is tip or an ancestor), has_path(commit, path) -> bool. Fails closed on any doubt.
    """
    if not isinstance(record, dict) or record.get("state") != "stopped":
        return [f"{tag}: only a stopped run record can be disposed"]
    if not isinstance(disposition, dict) or set(disposition) != DISPOSITION_FIELDS:
        return [f"{tag}: malformed disposition (fields must be {sorted(DISPOSITION_FIELDS)})"]
    out = []
    if disposition["run"] != tag:
        out.append(f"{tag}: disposition names run {disposition['run']!r}")
    if disposition["revision"] != revision:
        out.append(
            f"{tag}: disposition names revision {str(disposition['revision'])[:12]}, "
            f"snapshot is {str(revision)[:12]}"
        )
    if (
        not isinstance(disposition["recorded_at"], str)
        or _parse_time(disposition["recorded_at"]) is None
        or not valid_custodian(disposition["by"])
    ):
        out.append(f"{tag}: recorded_at must be a timestamp and by a 16-hex instance")
    ev = disposition["evidence"]
    if not isinstance(ev, list) or not ev:
        out.append(f"{tag}: evidence must list at least one swarm/run/TAG@SHA")
    else:
        out += [f"{tag}: {p}" for p in (_pin_problem(pin, checks) for pin in ev) if p]
    handles, started = disposition["handles"], record.get("started")
    if not isinstance(handles, dict) or not handles:
        return out + [f"{tag}: handles must map each original handle to its three facts"]
    if type(started) is not int or len(handles) > started:
        out.append(f"{tag}: {len(handles)} handles exceed the snapshot's started {started}")
    for handle, facts in handles.items():
        if not isinstance(facts, dict) or set(facts) != set(FACTS):
            out.append(f"{tag}: handle {handle!r} must give exactly {', '.join(FACTS)}")
            continue
        out += [
            f"{tag}: {p}" for p in (_fact_problem(handle, k, facts[k], checks) for k in FACTS) if p
        ]
    return out


def stopped_run_view(tag, revision, record, disposition=None, disposition_sha=None, checks=None):
    """Current sensing of one stopped run: the snapshot, or the valid disposition over it. Pure.

    Preserved, retired and complete are counted independently; none is inferred from another.
    Handles a disposition omits stay unknown, never zero. An invalid disposition leaves the
    snapshot governing and is reported.
    """
    view = {
        "tag": tag,
        "revision": revision,
        "source": "snapshot",
        "disposition": None,
        "problems": [],
        "snapshot": {k: (record or {}).get(k) for k in COUNTS},
    }
    if disposition is None:
        return view
    problems = disposition_problems(tag, revision, record, disposition, checks)
    if problems:
        view["problems"] = problems
        return view
    handles = disposition["handles"]
    unaccounted = record["started"] - len(handles)

    def count(fact, value):
        if value is dict:
            return sum(isinstance(f[fact], dict) for f in handles.values())
        return sum(f[fact] == value for f in handles.values())

    facts = {
        "handles": record["started"],
        "preserved": count("preserved", dict),
        "not_preserved": count("preserved", "not-preserved"),
        "preservation_unknown": count("preserved", "unknown") + unaccounted,
        "retired": count("retired", dict),
        "not_retired": count("retired", "not-retired"),
        "retirement_unknown": count("retired", "unknown") + unaccounted,
        "complete": count("complete", dict),
        "unfinished": count("complete", "unfinished"),
        "completion_unknown": count("complete", "unknown") + unaccounted,
    }
    # Every handle not evidenced retired stays in custody, unknown included.
    facts["outstanding_custody"] = facts["not_retired"] + facts["retirement_unknown"]
    view.update(source="disposition", disposition=disposition_sha, facts=facts)
    return view


def view_words(view):
    """A stopped run's current state, naming which record governs."""
    snap = ", ".join(f"{k} {view['snapshot'].get(k)}" for k in COUNTS)
    if view["source"] == "snapshot":
        if view["problems"]:
            return f"disposition INVALID, snapshot governs ({snap}): {view['problems'][0]}"
        return f"snapshot governs ({snap})"
    f = view["facts"]
    return (
        f"disposition {view['disposition'][:12]} supersedes snapshot {view['revision'][:12]} "
        f"({snap}): of {f['handles']} handles preserved {f['preserved']} (not "
        f"{f['not_preserved']}, unknown {f['preservation_unknown']}); retired {f['retired']} "
        f"(not {f['not_retired']}, unknown {f['retirement_unknown']}); complete "
        f"{f['complete']} (unfinished {f['unfinished']}, unknown {f['completion_unknown']}); "
        f"outstanding custody {f['outstanding_custody']}"
    )


def origin_checks():
    """Live resolvers for `disposition_problems`, read-only against origin; failure is not absence."""
    rc, out = git("ls-remote", "origin")
    if rc:
        raise RuntimeError(f"cannot list origin refs: {out}")
    refs = {ref: sha for sha, ref in (line.split() for line in out.splitlines() if line.strip())}
    fetched = set()

    def have(sha):
        if sha not in fetched:
            if git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", sha)[0]:
                return False
            fetched.add(sha)
        return True

    deepened = set()

    def contains(commit, tip):
        if commit == tip:
            return True
        if not have(tip):
            return False
        if git("merge-base", "--is-ancestor", commit, tip)[0] == 0:
            return True
        # A shallow clone cannot see old ancestry: deepen once, boundedly, then decide.
        if tip in deepened or git("rev-parse", "--is-shallow-repository")[1] != "true":
            return False
        deepened.add(tip)
        if git(
            "fetch", "-q", "--no-tags", "--no-write-fetch-head", f"--deepen={DEEPEN}", "origin", tip
        )[0]:
            return False
        return git("merge-base", "--is-ancestor", commit, tip)[0] == 0

    def has_path(commit, path):
        return have(commit) and git("cat-file", "-e", f"{commit}:{path}")[0] == 0

    return {"resolve": refs.get, "contains": contains, "has_path": has_path}


def dispositions():
    """{tag: (sha, data or None)} for every disposition record on origin; unparsable is None."""
    rc, out = git("ls-remote", "origin", f"{DISPOSITION_PREFIX}*")
    if rc:
        raise RuntimeError(f"cannot list disposition records: {out}")
    refs = [line.split() for line in out.splitlines() if line.strip()]
    if refs:
        rc, why = git(
            "fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", *(sha for sha, _ in refs)
        )
        if rc:
            raise RuntimeError(f"cannot fetch disposition records: {why}")
    found = {}
    for sha, ref in refs:
        rc, body = git("show", f"{sha}:disposition.json")
        try:
            data = None if rc else json.loads(body)
        except ValueError:
            data = None
        found[ref[len(DISPOSITION_PREFIX) :]] = (sha, data)
    return found


def stopped_run_views(history=None, found=None, checks=None):
    """The current state of every run that carries a disposition record, in history order."""
    history = runs() if history is None else history
    found = dispositions() if found is None else found
    if found and checks is None:
        checks = origin_checks()
    views = []
    for tag, revision, record in history:
        if tag not in found:
            continue
        sha, data = found[tag]
        if data is None:
            view = stopped_run_view(tag, revision, record)
            view["problems"] = [f"{tag}: disposition {sha[:12]} unreadable"]
        else:
            view = stopped_run_view(tag, revision, record, data, sha, checks)
        views.append(view)
    for tag in sorted(set(found) - {t for t, _, _ in history}):
        views.append(
            {
                "tag": tag,
                "revision": None,
                "source": "snapshot",
                "disposition": None,
                "problems": [f"{tag}: disposition names no run record on origin"],
                "snapshot": dict.fromkeys(COUNTS),
            }
        )
    return views


def disposition_lines(views=None):
    """Brief lines: dispositions in force, their totals, and every invalid one. Never raises."""
    try:
        views = stopped_run_views() if views is None else views
    except (RuntimeError, ValueError) as exc:
        return [f"- stopped-run dispositions unreadable (not absent): {str(exc).splitlines()[0]}"]
    valid = [v for v in views if v["source"] == "disposition"]
    out = []
    if valid:
        t = {k: sum(v["facts"][k] for v in valid) for k in valid[0]["facts"]}
        out.append(
            f"- stopped-run dispositions supersede {len(valid)} snapshot(s): of {t['handles']} "
            f"handles preserved {t['preserved']} (unknown {t['preservation_unknown']}), retired "
            f"{t['retired']}, outstanding custody {t['outstanding_custody']} (not retired "
            f"{t['not_retired']}, unknown {t['retirement_unknown']}), complete {t['complete']}, "
            f"unfinished {t['unfinished']}; `swarm.py runs` per run"
        )
    out += [
        f"- stopped-run disposition invalid, snapshot governs: {v['problems'][0]}"
        for v in views
        if v["problems"]
    ]
    return out


def dispose(tag, path):
    """Append one validated disposition for stopped run `tag`; its run record is never touched."""
    if identity() is None:
        raise RuntimeError("repository-local Git identity is not configured; nothing was written")
    sha, record = read_ref(RUN_PREFIX + tag, "run.json")
    if not sha:
        raise RuntimeError(f"no run record {tag} on origin")
    data = json.loads(pathlib.Path(path).read_text())
    checks = origin_checks()
    problems = disposition_problems(tag, sha, record, data, checks)
    if problems:
        raise RuntimeError("disposition refused, nothing written:\n" + "\n".join(problems))
    rc, out = git("ls-remote", "origin", DISPOSITION_PREFIX + tag)
    if rc:
        raise RuntimeError(f"cannot read {DISPOSITION_PREFIX + tag}: {out}")
    parent = out.split()[0] if out else ""
    if parent and git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", parent)[0]:
        raise RuntimeError(f"cannot fetch {DISPOSITION_PREFIX + tag}")
    ok, out = write_ref(
        DISPOSITION_PREFIX + tag,
        "disposition.json",
        data,
        parent,
        f"disposition {tag}@{sha[:12]}: supersedes the stopped snapshot in sensing",
    )
    if not ok:
        raise RuntimeError(
            f"not written (another writer moved it first, or the push failed): {out}"
        )
    new = git("ls-remote", "origin", DISPOSITION_PREFIX + tag)[1].split()[0]
    print(f"{tag}: {view_words(stopped_run_view(tag, sha, record, data, new, checks))}")


def _recruiting_tags(ptr):
    """The legacy primary tag plus additional pulse tags; malformed state is not absence."""
    if ptr is None:
        return []
    if not isinstance(ptr, dict):
        raise RuntimeError("malformed recruitment registry; admit nobody")
    primary, extra = ptr.get("run"), ptr.get("pulses", [])
    if not isinstance(primary, str) or not primary or not isinstance(extra, list):
        raise RuntimeError("malformed recruitment registry; admit nobody")
    tags = [primary, *extra]
    if any(not isinstance(t, str) or not re.fullmatch(r"[a-zA-Z0-9_-]+", t) for t in tags) or len(
        set(tags)
    ) != len(tags):
        raise RuntimeError("malformed or duplicate recruitment registry tags; admit nobody")
    return tags


def _validate_pulse_ledger(tag, record):
    """Refuse ambiguous spend, including a missing lifetime counter on a legacy pulse."""
    generations = record.get("generations")
    generation, attempts = record.get("generation"), record.get("attempts")
    phase = record.get("phase")
    if (
        not isinstance(generations, list)
        or type(generation) is not int
        or generation != len(generations)
        or type(attempts) is not int
        or phase not in ("admitting", "barrier")
        or (not generations and phase != "barrier")
    ):
        raise RuntimeError(f"invalid pulse ledger for {tag}; admit nobody")
    total = 0
    for n, entry in enumerate(generations, start=1):
        if not isinstance(entry, dict):
            raise RuntimeError(f"invalid generation {n} for {tag}; admit nobody")
        planned, charged = entry.get("planned"), entry.get("charged")
        if (
            type(entry.get("n")) is not int
            or entry["n"] != n
            or type(planned) is not int
            or type(charged) is not int
            or planned <= 0
            or not 0 <= charged <= planned
        ):
            raise RuntimeError(f"invalid generation {n} counts for {tag}; admit nobody")
        if n < generation and not entry.get("sealed"):
            raise RuntimeError(f"unsealed prior generation {n} for {tag}; admit nobody")
        total += charged
    if total != attempts:
        raise RuntimeError(f"lifetime and generation charges disagree for {tag}; admit nobody")
    if "custody_mode" in record or "terminal_peers" in record:
        _terminal_peers(record)
    if generations:
        last = generations[-1]
        if bool(last.get("sealed")) != (phase == "barrier"):
            raise RuntimeError(
                f"generation {generation} seal disagrees with phase for {tag}; admit nobody"
            )
        if phase == "admitting" and last["charged"] == last["planned"]:
            raise RuntimeError(f"generation {generation} already spent for {tag}; admit nobody")


def _registered_recruiting(ptr):
    """Read every named record; fail closed on missing or invalid membership."""
    tags = _recruiting_tags(ptr)
    found = {}
    for tag in tags:
        _, record = read_ref(RUN_PREFIX + tag, "run.json")
        if record is None:
            raise RuntimeError(
                f"the flux pointer names {tag}, which has no record; "
                "uncertain state admits nobody (report it in frontier/incidents/)"
            )
        if (
            not isinstance(record, dict)
            or record.get("mode") not in RECRUITING
            or record.get("state") not in RUN_STATES
        ):
            raise RuntimeError(f"invalid recruiting run {tag}; admit nobody")
        if len(tags) > 1 and record.get("mode") != "pulse":
            raise RuntimeError("flux cannot share the recruitment registry; admit nobody")
        if record["mode"] == "pulse" and record["state"] != "stopped":
            _validate_pulse_ledger(tag, record)
        found[tag] = record
    return found


def _stopped_custody(tag, revision, record, owner, independent_runs, headroom, arrivals):
    """A stopped recruitment window can still have charged peers in custody."""
    if record.get("mode") != "pulse" or record.get("custody_mode") != "terminal":
        if "administrative_closure" in record or "terminal_peers" in record:
            raise RuntimeError(f"{tag}: stopped custody ledger is malformed; admit nobody")
        return None
    _validate_pulse_ledger(tag, record)
    outstanding = sum("evidence" not in peer for peer in record["terminal_peers"])
    if not outstanding:
        return None
    pin = f"{tag}@{revision}"
    if owner is None:  # flux does not store a custodian id on its record
        frontier = _frontier()
        owner = frontier.checkout_instance() if frontier else None
    if (
        not valid_custodian(owner)
        or owner == record["custodian"]
        or pin not in independent_runs
        or type(headroom) is not int
        or headroom <= 0
        or type(arrivals) is not int
        or arrivals < 0
    ):
        raise RuntimeError(
            f"{pin}: {outstanding} unresolved custody exception(s); only an "
            "independently observed separate custodian with fresh positive native "
            "headroom, known arrivals and exact --independent-run may recruit"
        )
    return f"independent stopped pulse {pin} with {outstanding} custody exception(s)"


def _pulse_other_runs(tag, data, independent_runs, headroom=None, arrivals=None):
    """Classify unfinished records at this checkpoint. Exact native attestations cover legacy runs."""
    _, ptr = read_ref(FLUX_POINTER, "flux.json")
    registered = _registered_recruiting(ptr)
    if tag not in registered:
        raise RuntimeError(f"pulse {tag} is not registered for recruitment")
    owner = data.get("custodian")
    if "custodian" in data and not valid_custodian(owner):
        raise RuntimeError(f"invalid custodian for {tag}; admit nobody")
    native_owner = owner
    if owner is None and independent_runs:
        frontier = _frontier()
        native_owner = frontier.checkout_instance() if frontier else None
        if not valid_custodian(native_owner):
            raise RuntimeError("cannot corroborate legacy custody from the launcher checkout")
    blocking, concurrent = [], []
    for other, revision, record in runs():
        if other == tag:
            continue
        if record["state"] == "stopped":
            exception = _stopped_custody(
                other, revision, record, native_owner, independent_runs, headroom, arrivals
            )
            if exception:
                concurrent.append(exception)
            continue
        mode = record["mode"]
        row = f"{mode} run {other} is {record['state']}"
        if mode in RECRUITING and (mode != "pulse" or other not in registered):
            blocking.append(f"{row} (exclusive or unregistered recruiter)")
            continue
        other_owner = record.get("custodian")
        if "custodian" in record and not valid_custodian(other_owner):
            blocking.append(f"{row} (invalid custodian)")
        elif other_owner is not None and other_owner == native_owner:
            blocking.append(row)
        elif (owner and other_owner) or f"{other}@{revision}" in independent_runs:
            label = "concurrent" if mode == "pulse" else "independent"
            concurrent.append(f"{label} {row} at {revision}")
        else:
            blocking.append(f"{row} (custody attribution unknown at {revision})")
    return blocking, concurrent


def valid_custodian(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{16}", value) is not None


def run_start(mode, requested, custody=None, *, independent_runs=(), headroom=None, arrivals=None):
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
        "state": "active" if mode in RECRUITING else "launching",
        "started_at": stamp(t),
        "updated_at": stamp(t),
        "custody_deadline": stamp(t + dt.timedelta(minutes=CUSTODY_MINUTES)),
        "requested": None,
        "attempts": 0,
        **{k: None for k in COUNTS},
        "reason": "started",
    }
    if custody is not None:
        if mode != "pulse" or custody != "terminal":
            raise ValueError("--custody terminal applies only to a new pulse")
        record.update(
            custody_mode="terminal",
            terminal_peers=[],
            archived=0,
            custody_key=hashlib.sha256(_terminal_key(create=True)).hexdigest(),
        )
    custodian = None
    if mode != "flux":
        frontier = _frontier()
        custodian = frontier.checkout_instance() if frontier else None
        if not valid_custodian(custodian):
            sys.exit("not started: cannot identify the dedicated custodian checkout")
        record["custodian"] = custodian
    if mode in RECRUITING:
        if mode == "flux":
            if values.get("flux_enabled") != 1:
                sys.exit("not started: flux_enabled is not 1 in frontier/swarm.toml")
            bounds = {
                k[5:]: values.get(k) for k in INTS if k.startswith("flux_") and k != "flux_enabled"
            }
            if not all(isinstance(v, int) and v > 0 for v in bounds.values()):
                sys.exit(f"not started: every flux bound must be a positive integer ({bounds})")
        else:
            if values.get("pulse_enabled") != 1:
                sys.exit("not started: pulse_enabled is not 1 in frontier/swarm.toml")
            bounds = {
                k[6:]: values.get(k)
                for k in PULSE_INTS
                if k not in ("pulse_enabled", "pulse_max_concurrent")
            }
            if not all(isinstance(v, int) and v > 0 for v in bounds.values()):
                sys.exit(f"not started: every pulse bound must be a positive integer ({bounds})")
            if bounds["reserve_minutes"] >= bounds["minutes"]:
                sys.exit("not started: pulse_reserve_minutes must be below pulse_minutes")
        bounds["claude_ceiling"] = values.get("claude_swarm_size", CLAUDE_DEFAULT)
        # One CAS registry serialises recruitment starts, but not their work or generations.
        # Keep the primary legacy pointer so an already-started pulse can migrate without
        # changing its tag, attempts, deadline or custody.
        ptr_sha, ptr = read_ref(FLUX_POINTER, "flux.json")
        registered = _registered_recruiting(ptr)
        for other, revision, current in runs():
            if current["state"] == "stopped":
                _stopped_custody(
                    other, revision, current, custodian, independent_runs, headroom, arrivals
                )
            elif current["mode"] in RECRUITING and other not in registered:
                sys.exit(
                    f"not started: unresolved unregistered {current.get('mode')} run {other}; "
                    "account for its custody before another start"
                )
        active = {
            other: current for other, current in registered.items() if current["state"] != "stopped"
        }
        for other, current in active.items():
            if mode == "flux" or current["mode"] == "flux":
                sys.exit(
                    f"not started: {current['mode']} run {other} is {current['state']}; "
                    "one at a time for flux (exclusive of pulses)"
                )
            if current.get("custodian") == custodian:
                sys.exit(f"not started: this checkout already has pulse {other} in custody")
        cap = values.get("pulse_max_concurrent", 1)
        if mode == "pulse" and len(active) >= cap:
            sys.exit(f"not started: {len(active)} unfinished pulse run(s), concurrent cap {cap}")
        record["bounds"] = bounds
        if mode == "flux":
            record["deadline"] = stamp(t + dt.timedelta(minutes=bounds["minutes"]))
        else:
            # One fixed window: the custody deadline is the end of the run, drain included; the
            # recruitment cutoff keeps the reserve before it. Nothing extends either.
            end = t + dt.timedelta(minutes=bounds["minutes"])
            record["custody_deadline"] = stamp(end)
            record["deadline"] = stamp(end - dt.timedelta(minutes=bounds["reserve_minutes"]))
            record.update(generation=0, phase="barrier", generations=[])
    else:
        target = launch_target(values)
        if requested is None:
            requested = target
        if not 0 < requested <= target:
            sys.exit(f"not started: requested {requested}, launch target {target}")
        record["requested"] = requested
    tag = f"{t.strftime('%Y%m%dT%H%M%SZ')}-{secrets.token_hex(3)}"
    # The record first, then the registry: it never names a record that is not there.
    ok, out = write_ref(RUN_PREFIX + tag, "run.json", record, "", f"run {tag}: {mode} started")
    if not ok:
        sys.exit(f"not published:\n{out}")
    if mode in RECRUITING:
        members = [*active, tag]
        pointer = {"run": members[0]}
        if len(members) > 1:
            pointer["pulses"] = members[1:]
        ok, out = write_ref(FLUX_POINTER, "flux.json", pointer, ptr_sha, f"{mode} run {tag}")
        if not ok:
            _, latest = read_ref(FLUX_POINTER, "flux.json")
            if tag in _recruiting_tags(latest):
                sys.exit(
                    f"registry write acknowledgement uncertain for {tag}; admit nobody, "
                    "inspect this same run at a fresh checkpoint"
                )
            rsha, rec = read_ref(RUN_PREFIX + tag, "run.json")
            if rec != record:
                sys.exit(
                    f"start outcome uncertain and run {tag} changed; preserve custody, admit nobody"
                )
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
                f"not started: another custodian moved the recruitment registry first, or the push failed:\n{out}"
            )
    print(f"run {tag} published ({mode}); tag every session and wakeup with it")
    if mode in RECRUITING:
        print(
            f"recruitment deadline {record['deadline']}; custody deadline {record['custody_deadline']}"
        )
    if mode == "pulse":
        b = record["bounds"]
        print(
            f"pulse: at most {b['generations']} generation(s) of {b['wave_size']}, {b['max_launches']} "
            f"attempts in all; open generation 1 with `swarm.py run open {tag} --generation 1 ...`"
        )


def _mine(tag, *, readonly=False):
    sha, data = read_ref(RUN_PREFIX + tag, "run.json")
    if not data:
        sys.exit(f"no run record {tag} on origin")
    if data.get("mode") == "pulse":
        _validate_pulse_ledger(tag, data)
    if not readonly and "custodian" in data:
        frontier = _frontier()
        owner = data["custodian"]
        if not valid_custodian(owner) or not frontier or frontier.checkout_instance() != owner:
            sys.exit(f"run {tag} belongs to another or unknown custodian; record unchanged")
    return sha, data


def run_note(tag, counts, state, reason, *, busy_headroom=None, generation=None):
    sha, data = _mine(tag)
    if data["state"] == "stopped":
        sys.exit(f"run {tag} is stopped; a stopped run is final")
    if state and state not in RUN_STATES:
        sys.exit(f"state must be one of {RUN_STATES}")
    if state == "active" and data["state"] == "draining":
        sys.exit("a draining run cannot become active again")
    if data.get("custody_mode") == "terminal":
        peers = _terminal_peers(data)
        if counts.get("archived") not in (None, 0):
            raise RuntimeError("terminal retirement cannot be counted as native archival")
        started = (
            counts.get("started") if counts.get("started") is not None else data.get("started")
        )
        raw = (
            counts.get("unarchived")
            if counts.get("unarchived") is not None
            else data.get("unarchived")
        )
        if started != raw or (started is not None and not 0 <= started <= len(peers)):
            raise RuntimeError(
                "started and raw unarchived counts must agree within charged attempts"
            )
        if state == "stopped" and any("evidence" not in peer for peer in peers):
            deadline = _parse_time(data.get("custody_deadline", ""))
            if deadline is None or now() < deadline:
                raise RuntimeError(
                    "outstanding terminal custody; drain until verified or the custody deadline"
                )
        if busy_headroom is not None:
            if not data["generations"] or generation != data["generation"] or busy_headroom < 0:
                raise RuntimeError(
                    "native occupied-slot observation requires the current generation"
                )
            gen = data["generations"][-1]
            first = len(peers) - gen["charged"]
            if (
                "busy_headroom" in gen
                or started is None
                or started <= first
                or all("evidence" in peer for peer in peers[first:started])
            ):
                raise RuntimeError(
                    "capacity baseline needs a freshly observed running generation peer"
                )
            gen["busy_headroom"] = busy_headroom
    elif busy_headroom is not None:
        raise ValueError("busy-headroom observations require terminal pulse custody")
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


def congested(pending, useful):
    """Integration congestion: more awaiting review or merge than two, and than were just resolved."""
    return pending > max(2, useful)


def flow_decide(flow, obs, window, ceiling):
    """One admission decision for flux recruitment. Pure and deterministic: (flow', admit, why).

    Units: `rate` is admissions per window, a window being `flux_check_minutes` from the run's
    start. `flow` is the run record's carried state: {window, rate, admitted, paused}. `obs` is one
    fresh observation: live, max_live, spare, useful (dispositions since the last checkpoint),
    pending (integrations awaiting review or merge), duplicates (unreviewed duplicated-work
    incidents), capability_blocked. `ceiling` is the owner's per-window maximum, `flux_max_rate`.

    On entering a new window the rate adapts once, from the last window's admissions against the
    dispositions now observed: +1 when fully absorbed, held when partly absorbed, halved (never
    below 1) when nothing was absorbed, unchanged with no admissions to judge, and 1 after a pause
    (hysteresis: recovery restarts slow). Admissions never carry over: unused budget is lost at the
    window's end and skipped windows earn nothing, so no burst exceeds the rate. An unreviewed
    duplicate or integration congestion pauses the rate to 0 for the rest of the window; while it
    holds, at most RECOVERY_PER_WINDOW peers may still enter against `recovery`, the number of
    distinct eligible remedies the shared recovery projection senses less pending arrivals (counted
    in `recovery`, not `admitted`, and judged for absorption with them). Each
    reason for admitting nobody names the constructive action that would remove it, or says that
    none exists here; the decision never assigns that action to anyone.
    """
    flow = dict(flow or {})
    if flow.get("window") != window:
        prev, rate = flow.get("admitted", 0) + flow.get("recovery", 0), flow.get("rate")
        if rate is None:
            rate = FLOW_START_RATE
        elif flow.get("paused"):
            rate = 1
        elif prev > 0:
            useful = obs["useful"]
            rate = rate + 1 if useful >= prev else (rate if useful > 0 else max(1, rate // 2))
        flow = {"window": window, "rate": rate, "admitted": 0, "recovery": 0, "paused": False}
    flow.setdefault("recovery", 0)
    flow["rate"] = max(0, min(flow["rate"], ceiling))  # a lowered ceiling applies at once
    restraints = []
    if obs["duplicates"] > 0:
        restraints.append(
            f"duplicated work: {obs['duplicates']} unreviewed incident(s); review them and repair "
            "the ownership or availability signal they show (frontier/incidents/README.md)"
        )
    if congested(obs["pending"], obs["useful"]):
        restraints.append(
            f"integration congestion: {obs['pending']} pending against {obs['useful']} resolved; "
            "exact-head review, evidence readback or integration of the pending work"
        )
    if restraints:
        flow.update(rate=0, paused=True)
        why = "paused: " + "; ".join(restraints) + "; resumes at 1 in a later clear window"
        supply = obs.get("recovery") or 0
        if (
            ceiling > 0
            and supply > 0
            and obs["live"] < obs["max_live"]
            and flow["recovery"] < min(RECOVERY_PER_WINDOW, supply)
        ):
            flow["recovery"] += 1
            return (
                flow,
                True,
                f"{why}; recovery admission {flow['recovery']} of {RECOVERY_PER_WINDOW} this window "
                f"against {supply} sensed takeable remed(ies) (brief, Sensed first priority)",
            )
        if supply <= 0 and obs.get("recovery_note"):
            why += f"; no recovery admission: {obs['recovery_note']}"
        return flow, False, why
    if obs["live"] >= obs["max_live"]:
        return (
            flow,
            False,
            f"capacity: live {obs['live']} of {obs['max_live']}; sweep custody, wait for departures",
        )
    if obs["spare"] <= 0:
        if obs["capability_blocked"] > 0:
            return (
                flow,
                False,
                (
                    f"no spare eligible work; {obs['capability_blocked']} item(s) need a capability "
                    "no fresh sibling adds; report the unmet capability"
                ),
            )
        return flow, False, "no spare eligible work; nothing to repair here (supply depleted)"
    if flow["admitted"] >= flow["rate"]:
        return (
            flow,
            False,
            (
                f"window budget spent: {flow['admitted']} of rate {flow['rate']} (ceiling {ceiling}); "
                "next admission in the next window"
            ),
        )
    flow["admitted"] += 1
    return flow, True, f"admitted {flow['admitted']} of rate {flow['rate']} this window"


def run_charge(
    tag, live_count, spare, obs=None, *, generation=None, attempt=None, independent_runs=()
):
    """Charge one creation attempt, before calling the harness. Refuse unless every gate is open.

    Exit 1 with "not charged; admit nobody" is a refusal: stop recruitment. Exit 3 with "deferred"
    is the flow rule admitting nobody *now*: charge nothing, try again at a later checkpoint.
    """
    obs = obs or {}
    unknown = fetch_master()
    if unknown:
        sys.exit(f"not charged; admit nobody: {unknown}")
    sha, data = _mine(tag)
    if data.get("mode") == "pulse":
        return pulse_charge(tag, sha, data, generation, attempt, spare, obs, independent_runs)
    _, ptr = read_ref(FLUX_POINTER, "flux.json")
    if _recruiting_tags(ptr) != [tag]:
        sys.exit(
            f"not charged; admit nobody: the flux pointer names {(ptr or {}).get('run')}, not {tag} exclusively"
        )
    for other, revision, record in runs():
        if record["state"] == "stopped":
            _stopped_custody(
                other,
                revision,
                record,
                None,
                independent_runs,
                obs.get("headroom"),
                obs.get("arrivals"),
            )
        if other != tag and record["mode"] in RECRUITING and record["state"] != "stopped":
            sys.exit(
                f"not charged; admit nobody: unresolved {record['mode']} run {other}; "
                "asynchronous flux requires exclusive recruitment"
            )
    values, problems = settings()
    t = now()
    deadline = _parse_time(data.get("deadline", ""))
    started = _parse_time(data.get("started_at", ""))
    state, words = tempo(values)
    bounds = data.get("bounds") or {}
    max_live = min(bounds.get("max_live", 0), values.get("flux_max_live", 0))
    max_launches = min(
        bounds.get("max_launches", 0),
        values.get("flux_max_launches", 0),
        bounds.get("claude_ceiling", CLAUDE_DEFAULT),
        values.get("claude_swarm_size", CLAUDE_DEFAULT),
    )
    ceiling = values.get("flux_max_rate")
    if "max_rate" in bounds:
        ceiling = None if ceiling is None else min(ceiling, bounds["max_rate"])
    check = bounds.get("check_minutes")
    missing = [k for k in FLOW_OBSERVATIONS if obs.get(k) is None]
    negative = [k for k in FLOW_OBSERVATIONS if obs.get(k) is not None and obs[k] < 0]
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
        (live_count is None or live_count < 0, "live is unknown or negative"),
        (spare is None or spare < 0, "spare eligible work is unknown or negative"),
        (bool(missing), "unknown observation(s): " + ", ".join(missing)),
        (bool(negative), "negative observation(s): " + ", ".join(negative)),
        (obs.get("reliable") != 1, "the observation is not affirmed reliable (--reliable 1)"),
        (ceiling is None, "flux_max_rate is unknown"),
        (ceiling == 0, "flux_max_rate is 0: the owner has stopped recruitment"),
        (
            started is None or not isinstance(check, int) or check <= 0,
            "the run's windows are unknown",
        ),
    ]
    refused = [why for bad, why in reasons if bad]
    if refused:
        sys.exit("not charged; admit nobody:\n- " + "\n- ".join(refused))
    window = int((t - started).total_seconds() // (check * 60))
    full = {**obs, "live": live_count, "max_live": max_live, "spare": spare}
    if obs["duplicates"] > 0 or congested(obs["pending"], obs["useful"]):
        # Only a pause can open the recovery lane, so only then is the (slower) projection read.
        remaining = min(max_live - live_count, max_launches - data.get("attempts", 0))
        full["recovery"], full["recovery_note"] = recovery_admissions(
            obs.get("arrivals"), remaining, obs.get("can")
        )
    flow, admit, why = flow_decide(data.get("flow"), full, window, ceiling)
    nxt = stamp(started + dt.timedelta(minutes=check * (window + 1)))
    if not admit:
        reason = f"deferred: {why}"
        if (flow, reason) != (data.get("flow"), data.get("reason")):  # write only on a change
            data.update({"flow": flow, "reason": reason, "updated_at": stamp(t)})
            ok, _ = write_ref(RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: {reason[:60]}")
            if not ok:
                why += " (record not updated: moved first or push failed)"
        print(
            f"deferred; admit nobody now: {why}\nnext window opens {nxt}; charge nothing, retry then"
        )
        return 3
    data["attempts"] = data.get("attempts", 0) + 1
    data.update(
        {
            "flow": flow,
            "updated_at": stamp(t),
            "reason": f"charged attempt {data['attempts']}; {why}",
        }
    )
    ok, out = write_ref(
        RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: charge {data['attempts']}"
    )
    if not ok:
        sys.exit(f"not charged (race or push failure); admit nobody:\n{out}")
    print(
        f"charged attempt {data['attempts']} of {max_launches} ({why}): create exactly one sibling "
        "now, told only `take one`; on refusal or doubt, stop recruitment (never refund or retry)"
    )
    return 0


def _tool(name):
    """Import frontier/tools/<name>.py as the module `name` (pressure_relief imports `frontier`)."""
    tools = str(ROOT / "tools")
    if tools not in sys.path:
        sys.path.insert(0, tools)
    import importlib

    return importlib.import_module(name)


def sense_recovery(can=SIBLING_CAN):
    """The sensed first-priority recovery frontier, read exactly as `frontier.py brief` reads it.

    Returns (projected, f, prs, signals) from pressure_relief.sensed_frontier over fresh shared
    state, or (None, reason) pairs as (None, None, None, reason) when anything is unknown, stale or
    not installed. Unknown is never an empty frontier, and never admission authority.
    """
    try:
        pr = _tool("pressure_relief")
        if not hasattr(pr, "sensed_frontier"):
            return None, None, None, "the live recovery adapter (sensed_frontier) is not installed"
        f = _tool("frontier")
        claims, cards = f.load("claims"), f.load("blog")
        all_holds = f.holds(strict=True)
        flags = f.open_flags(fetch=True, strict=True)
        prs, pr_error = f.read_open_prs()
        if prs is None:
            return None, None, None, f"open PRs unknown: {pr_error}"
        review_lines, pending = f.review_projection(claims + cards, prs, pr_error)
        queue_state = f.read_workstation_queue_state(fetch=True)
        caps = set((can or "").split(",")) - {""}  # as `brief --can` passes it
        pressure = f.workstation_pressure(
            claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, can=caps
        )
        r2r = f.result_to_release(
            claims,
            all_holds,
            flags,
            prs,
            pr_error,
            review_lines,
            pending,
            queue_state,
            pressure,
            can=caps,
        )
        projected, _claims, _holds, prs, signals = pr.live_projection(
            f,
            claims=claims,
            all_holds=all_holds,
            prs=prs,
            pressure=pressure,
            release_ids=r2r["release_state"].get("release_critical_ids") or (),
            queue_state=queue_state,
            can=caps,
        )
        projected["observation"] = {"claims": list(_claims.values()), "holds": _holds}
        return projected, f, prs, signals
    except SystemExit as exc:  # frontier's strict readers exit on unknown state
        return None, None, None, f"shared state unknown ({exc})"
    except Exception as exc:  # the sensor must never authorise on failure
        return None, None, None, f"recovery sensor failed ({type(exc).__name__}: {exc})"


def recovery_admissions(arrivals, remaining, can=None):
    """(supply, note) for flux's recovery lane: distinct sensed remedies less pending arrivals.

    Pending arrivals (siblings started but not yet holding) consume supply; unknown arrivals or an
    unknown projection supply nothing. The bound is pressure_relief.recovery_supply's.
    """
    if arrivals is None or arrivals < 0:
        return 0, "pending arrivals unknown or negative (pass --arrivals N)"
    projected, _f, _prs, why = sense_recovery(can or SIBLING_CAN)
    if projected is None:
        return 0, why
    supply = _tool("pressure_relief").recovery_supply(
        projected, ordinary=0, pending=arrivals, remaining=max(0, remaining)
    )
    return supply, "" if supply else "no distinct takeable remedy beyond pending arrivals"


def regulatory_class(claim):
    """{"functions", "source", "error"}: whether, and why, a claim is regulatory.

    `source` is "declared" (its `regulates` names functions from REGULATORY_FUNCTIONS),
    "inferred" (undeclared, but premised on the swarm's control files: legacy evidence), or
    None. An explicit empty `regulates = []` opts out. An unknown or malformed declaration is
    reported as `error` and treated as regulatory, so a typo fails visible, not silent.
    """
    declared = claim.get("regulates")
    if declared is not None:
        if not (isinstance(declared, list) and all(isinstance(x, str) for x in declared)):
            return {
                "functions": (),
                "source": "declared",
                "error": f"regulates must be a list of strings, not {declared!r}",
            }
        unknown = sorted(set(declared) - set(REGULATORY_FUNCTIONS))
        if unknown:
            return {
                "functions": tuple(sorted(set(declared))),
                "source": "declared",
                "error": f"unknown regulatory function(s): {', '.join(unknown)} "
                f"(known: {', '.join(REGULATORY_FUNCTIONS)})",
            }
        if not declared:
            return {"functions": (), "source": None, "error": None}
        return {"functions": tuple(sorted(set(declared))), "source": "declared", "error": None}
    premises = set(claim.get("premises") or ())
    if premises & set(REGULATION_PREMISES) or any(
        p.startswith(REGULATION_PREMISE_DIRS) for p in premises if isinstance(p, str)
    ):
        return {"functions": (), "source": "inferred", "error": None}
    return {"functions": (), "source": None, "error": None}


def _is_regulatory(claim):
    cls = regulatory_class(claim)
    return cls["source"] is not None or cls["error"] is not None


def regulation_ids(claims):
    """Admitted regulatory claims (open, review or blocked): the scope peers may take."""
    return sorted(
        c["id"] for c in claims if c.get("status") in ADMITTED_STATUSES and _is_regulatory(c)
    )


def regulatory_demand(claims):
    """Every unterminated regulatory claim, admitted or not: demand, not eligibility."""
    return sorted(
        c["id"] for c in claims if c.get("status") in REGULATORY_STATUSES and _is_regulatory(c)
    )


_PR_LINK = re.compile(r"github\.com/[^/\s]+/[^/\s]+/pull/(\d+)/?$")


def regulation_frontier(
    pr,
    signals,
    *,
    claims,
    all_holds,
    live,
    prs,
    can,
    fresh=True,
    conflicts=None,
    max_open=None,
    open_count=None,
    deltas=(),
):
    """The recovery subset restricted to regulation, through the same projection and actions.

    Demand is every unterminated regulatory claim (`regulatory_demand`). Its roots follow
    dependencies through registration, admission, implementation, review, integration and
    operational verification: an unadmitted claim without a PR waits on `admit:` (its
    consolidation, within max_open_claims); a claim's PR on its integration; and an open PR its
    card links (done_when's verification, such as a parked integration the repair must free)
    on that PR's integration. Leaves are classified only by the existing atomic acquisition
    paths, so held, external and unknown actions supply nothing; shared dependencies count
    once. Zero eligible actions with nonzero demand is a set of exact blockers, not health.

    A `**Retain obligations:**` delta (`deltas`, parsed by `load_deltas`) that is the claim's
    latest delta and matches its current fingerprint obstructs only its `admit:` root, naming
    the delta: the retention said the next take waits on an absent lever, so re-admitting it
    recruits a peer only to retain it again. A changed fingerprint or any later delta on the
    claim restores admission; a live hold on the claim keeps the ordinary
    classification; a release-critical (P1) claim is never suppressed, as consolidation never
    rests one; integration and verification roots are never suppressed.
    """
    by_id = {c["id"]: c for c in claims}
    latest = {}
    for d in sorted(deltas or (), key=lambda d: d.get("name", "")):  # names sort by date
        if d.get("claim"):
            latest[d["claim"]] = d
    # Only a retention that is still the claim's latest delta counts: any later decision or
    # report on the claim supersedes it (fail toward admission).
    retains = {(cid, d["retain"]): d["name"] for cid, d in latest.items() if d.get("retain")}
    retained = []
    demand = regulatory_demand(claims)
    ready_prs = [p for p in prs if not p.get("draft") and pr._pin((p.get("head") or {}).get("sha"))]
    heads = {p.get("number"): (p.get("head") or {}).get("sha") for p in ready_prs}
    headers = {p.get("number"): pr.claim_header(p.get("body")) for p in ready_prs}
    reg = set(demand)
    roots = [
        sig
        for sig in signals
        if sig.action.startswith("integration:")
        and headers.get(int(sig.action.split(":")[1])) in reg
    ]
    used = set()
    for cid in demand:
        c = by_id[cid]
        prn = sorted(n for n, h in headers.items() if h == cid)
        for n in prn:
            roots.append(
                pr.Signal(
                    f"regulation:{cid}",
                    f"integration:{n}:{heads[n]}",
                    f"regulatory mechanism awaiting integration (#{n})",
                )
            )
        used.update(prn)
        linked = []
        for link in c.get("links") or ():
            m = _PR_LINK.search(str(link))
            n = int(m.group(1)) if m else None
            if n in heads and n not in prn:
                linked.append(n)
        for n in sorted(set(linked)):
            roots.append(
                pr.Signal(
                    f"regulation:{cid}",
                    f"integration:{n}:{heads[n]}",
                    f"operational verification dependency (#{n})",
                )
            )
        used.update(linked)
        if prn:
            continue
        if c.get("status") in ("idea", "blocked") and not c.get("needs_louis"):
            kept = retains.get((cid, fingerprint(c, claims)))
            lease = pr._lease(cid, all_holds)
            if kept and not release_critical(c) and not (lease is not None and live(lease)):
                retained.append(
                    (
                        f"regulation:{cid}",
                        f"retained pending named lever ({kept}); a changed question, "
                        "stop test, done_when or successor restores admission",
                    )
                )
                continue
            roots.append(
                pr.Signal(
                    f"regulation:{cid}", f"admit:{cid}", "regulatory mechanism not yet admitted"
                )
            )
        else:
            roots.append(
                pr.Signal(
                    f"regulation:{cid}", f"claim:{cid}", "regulatory mechanism not yet operational"
                )
            )
    out = pr.sensed_frontier(
        roots,
        claims=by_id,
        all_holds=all_holds,
        live=live,
        prs=[row for row in ready_prs if headers[row["number"]] in reg or row["number"] in used],
        can=can,
        fresh=fresh,
        conflicts=conflicts,
        open_count=open_count,
        max_open=max_open,
    )
    if retained:
        out["blocked"] = tuple(sorted(set(out.get("blocked") or ()) | set(retained)))
    out["demand"] = demand
    out["classes"] = {cid: regulatory_class(by_id[cid]) for cid in demand}
    out["status"] = {cid: by_id[cid].get("status") for cid in demand}
    out["admission"] = (open_count, max_open)
    return out


def regulation_report(reg, arrivals, bound=None):
    """Lines distinguishing regulatory demand, eligible actions and supply.

    Demand: every unterminated regulatory claim, its functions and how it was recognised.
    Eligibility: the distinct takeable actions, each with its atomic acquisition. Blockers:
    each obstructed root with its exact reason and legitimate remedy. Supply: the launch bound.
    Zero eligible actions with nonzero demand is reported as unmet demand, never as health.
    """
    demand = reg.get("demand") or []
    open_count, max_open = reg.get("admission") or (None, None)
    cap = (
        f"open claims {open_count}/{max_open}"
        if type(open_count) is int and type(max_open) is int
        else "open-claim count unknown"
    )
    lines = [f"Regulatory demand: {len(demand)} unterminated regulatory claim(s); {cap}"]
    for cid in demand:
        cls = reg["classes"][cid]
        what = ", ".join(cls["functions"]) or "undeclared function"
        how = cls["source"] or "malformed"
        err = f"; MALFORMED: {cls['error']}" if cls["error"] else ""
        lines.append(f"- {cid} [{reg['status'][cid]}; {what}; {how}{err}]")
    eligible = reg.get("eligible") or {}
    lines.append(f"Eligible regulatory actions: {len(eligible)}")
    for key, origins in eligible.items():
        lines.append(f"- **{key}**: {reg['actions'][key].reason} <- {', '.join(origins)}")
    admits, free = admit_slots(eligible, reg.get("admission"))
    if free is not None and len(admits) > free:
        lines.append(
            f"- {len(admits)} admit actions share {free} free open-claim slot(s): at "
            f"most {free} count toward supply; each command above stays listed and the "
            "first acquisitions take the slots"
        )
    blocked = reg.get("blocked") or ()
    if blocked:
        lines.append(f"Obstructed (visible, not takeable; do not duplicate): {len(blocked)}")
        for root, why in blocked:
            lines.append(f"- {root}: {why}")
    if bound is not None:
        n, bounds = bound
        lines.append("Supply bound: " + ", ".join(f"{k} {v}" for k, v in bounds.items()))
    if not demand:
        lines.append("no regulatory demand: launch nobody")
    elif not eligible:
        lines.append(
            f"launch nobody: {len(demand)} regulatory obligation(s) unmet and no "
            "eligible action; the blockers above are the work (not a healthy "
            "regulatory system)"
        )
    return lines


def admit_slots(eligible, admission):
    """(admits, free): eligible `admit:` keys and the free open-claim slots they share.

    `free` is `max_open_claims - open` (floor zero), or None when either count is unknown. Each
    admission that succeeds opens a claim, so k free slots admit at most k of the n eligible
    `admit:` actions however many are advertised; the slots are charged once across all of them.
    """
    admits = sorted(k for k in eligible if k.startswith("admit:"))
    open_count, max_open = admission or (None, None)
    if type(open_count) is not int or type(max_open) is not int:
        return admits, None
    return admits, max(0, max_open - open_count)


def regulatory_bound(eligible, arrivals, target, free_holds, headroom=None, free_slots=None):
    """(n, bounds): at most one launch per distinct eligible action, less pending arrivals.

    `claim:`, `admit:` and `consolidate:` actions each need a new budgeted live hold; an
    integration's `take-review` transfers an existing reservation, so it needs none. When
    `admit:` actions are eligible and `free_slots` (`admit_slots`) is known, they count toward
    supply at most once per free open-claim slot. Every bound is a ceiling, never a target; the
    floor is zero.
    """
    need_hold = sum(1 for k in eligible if k.startswith(("claim:", "admit:", "consolidate:")))
    bounds = {
        "eligible less arrivals": max(0, len(eligible) - max(0, arrivals)),
        "launch target": max(0, target),
        "free holds": min(need_hold, max(0, free_holds)) + (len(eligible) - need_hold),
    }
    admits = sum(1 for k in eligible if k.startswith("admit:"))
    if admits and type(free_slots) is int:
        bounds["free open slots"] = min(admits, max(0, free_slots)) + (len(eligible) - admits)
    if headroom is not None:
        bounds["native headroom"] = max(0, headroom)
    return min(bounds.values()), bounds


def regulate(arrivals, headroom, can):
    """Print the regulatory swarm's distinct takeable actions and its launch bound. 0, or 1 if unknown.

    The bound is min(eligible actions - pending arrivals, launch target, native headroom when given,
    free live holds for actions that need a new hold); floor zero. It is a ceiling, never a target.
    """
    unknown = fetch_master()
    if unknown:
        print(f"unavailable; launch nobody: {unknown}")
        return 1
    values, problems = settings()
    state, words = tempo(values)
    if problems or state == "quiet":
        print("unavailable; launch nobody: " + ("; ".join(problems) or words))
        return 1
    drain = drained()
    if drain:
        print(f"launch nobody: {drain}")
        return 1
    if arrivals is None or arrivals < 0:
        print(
            "unavailable; launch nobody: "
            "pending arrivals unknown or negative (pass --arrivals N, 0 if none)"
        )
        return 1
    if headroom is not None and headroom < 0:
        print("unavailable; launch nobody: native headroom cannot be negative")
        return 1
    caps = set((can or SIBLING_CAN).split(",")) - {""}
    projected, f, prs, signals = sense_recovery(",".join(sorted(caps)))
    if projected is None:
        print(f"unavailable; launch nobody: {signals}")
        return 1
    pr = _tool("pressure_relief")
    try:
        claims = projected["observation"]["claims"]
        all_holds = projected["observation"]["holds"]
        limit = f.reservation_limit()
    except SystemExit as exc:
        print(f"unavailable; launch nobody: shared state unknown ({exc})")
        return 1
    try:
        max_open = f.max_open_claims(f.config())
    except (OSError, ValueError, AttributeError):
        max_open = None  # unknown: admissions are reported unknown, never eligible
    open_count = sum(1 for c in claims if c.get("status") == "open")
    reg = regulation_frontier(
        pr,
        signals,
        claims=claims,
        all_holds=all_holds,
        live=f.live,
        prs=prs,
        can=caps,
        conflicts=getattr(f, "conflicts", None),
        max_open=max_open,
        open_count=open_count,
        deltas=load_deltas(),
    )
    eligible = reg["eligible"]
    free = max(0, limit - sum(1 for _, v in all_holds.values() if f.budgeted(v)))
    n, bounds = regulatory_bound(
        eligible,
        arrivals,
        launch_target(values),
        free,
        headroom,
        free_slots=admit_slots(eligible, reg.get("admission"))[1],
    )
    print(f"Admitted regulatory scope: {', '.join(regulation_ids(claims)) or 'none'}")
    for line in regulation_report(reg, arrivals, (n, bounds)):
        print(line)
    if headroom is None:
        print("(native headroom not given: launches are also bounded by it)")
    if n == 0:
        if eligible:
            print(
                "launch nobody: eligible actions are consumed by pending arrivals, the launch "
                "target, free holds or native headroom"
            )
    else:
        print(
            f"launch at most {n} fresh sibling(s), each told only: take one, within regulation "
            "(the actions above; acquire atomically before substantive work; a lost acquisition "
            "means choose another in scope or depart)"
        )
    return 0


# ---------------------------------------------------------------- bootstrap recovery
# frontier/SWARM.md "Bootstrap recovery": one bounded exception to recruitment exclusion, for an
# evidenced regulatory obstruction to an already authorised operation. The read-only diagnostic
# and the enforcing charge call the same `bootstrap_verdict`, so they cannot disagree. Every
# charge is a CAS write to one repository-wide ledger, keyed by the original operation: a new PR
# head, launcher, harness or reworded root finds the same episode and can never open another.

BOOTSTRAP_REF = "refs/heads/swarm/bootstrap"
BOOTSTRAP_MINUTES = 120  # at most two hours from the first qualifying recorded checkpoint,
# never beyond the original operation's custody deadline
BOOTSTRAP_RESERVE_MINUTES = 30  # no charge in the final reserve
BOOTSTRAP_CHARGES = 2  # at most two charged creation attempts per episode
BOOTSTRAP_OUTCOMES = ("refused", "uncertain", "retired")
BOOTSTRAP_LIFECYCLES = ("native", "terminal")  # verified archive, or verified terminal retirement
_HEAD = re.compile(r":[0-9a-f]{40}(?=:|$)")


def bootstrap_identity(key):
    """An obligation's identity without exact heads: `integration:7:<sha>` is `integration:7`."""
    return _HEAD.sub("", str(key))


def _needs_independence(key):
    """Only take-review's integration gate requires a participant other than the producer."""
    return str(key).startswith("integration:")


def recruitment_block(tag, record, registry):
    """The exact regulatory predicate obstructing the operation's own recruitment, or None.

    `registry` maps every registered recruiting tag to its record, or is None when unread.
    A plain swarm (no refill), an exhausted budget or a closed window is not a regulatory
    obstruction: the allowance never extends an operation's budgets or deadlines.
    """
    if record.get("mode") not in RECRUITING:
        return None
    if record.get("state") == "draining":
        return f"recruiting record {tag} is draining"
    if registry is None:
        return None
    holders = sorted(o for o, r in registry.items() if o != tag and r.get("state") != "stopped")
    if tag not in registry and holders:
        return f"recruitment registry held by {', '.join(holders)}"
    return None


def _bootstrap_receipt_ok(ch, custodian):
    """A retired charge carries a complete verified receipt bound to a separate peer checkout."""
    return (
        re.fullmatch(r"[0-9a-f]{40}", str(ch.get("evidence", ""))) is not None
        and valid_custodian(ch.get("instance"))
        and ch["instance"] != custodian
        and ch.get("lifecycle") in BOOTSTRAP_LIFECYCLES
        and _parse_time(ch.get("retired_at", "")) is not None
        and _parse_time(ch.get("evidence_at", "")) is not None
        and _parse_time(ch.get("charged_at", "")) is not None
        and _parse_time(ch["evidence_at"]) >= _parse_time(ch["charged_at"])
    )


def _bootstrap_episodes(ledger):
    """Validated episodes; anything malformed is unknown state and admits nobody."""
    if ledger is None:
        return []
    eps = ledger.get("episodes") if isinstance(ledger, dict) else None
    if not isinstance(eps, list):
        raise RuntimeError("malformed bootstrap ledger; admit nobody")
    seen, peers = set(), set()
    for ep in eps:
        ok = (
            isinstance(ep, dict)
            and isinstance(ep.get("operation"), str)
            and ep["operation"] not in seen
            and ep.get("state") in ("open", "closed")
            and isinstance(ep.get("charges"), list)
            and len(ep["charges"]) <= BOOTSTRAP_CHARGES
            and _parse_time(ep.get("opened_at", "")) is not None
            and _parse_time(ep.get("custody_deadline", "")) is not None
            and _parse_time(ep.get("original_deadline", "")) is not None
            and _parse_time(ep["custody_deadline"]) <= _parse_time(ep["original_deadline"])
            and _parse_time(ep["custody_deadline"]) - _parse_time(ep["opened_at"])
            <= dt.timedelta(minutes=BOOTSTRAP_MINUTES)
            and isinstance(ep.get("root"), str)
            and valid_custodian(ep.get("custodian"))
            and (ep["state"] == "open" or type(ep.get("relieved")) is bool)
        )
        for n, ch in enumerate(ep.get("charges") or [] if ok else [], 1):
            ok = ok and (
                isinstance(ch, dict)
                and ch.get("attempt") == n
                and ch.get("state") in ("charged", *BOOTSTRAP_OUTCOMES)
                and isinstance(ch.get("dependency"), str)
                and (ch["state"] != "retired" or _bootstrap_receipt_ok(ch, ep["custodian"]))
            )
            if ok and ch["state"] == "retired":
                ok = ch["instance"] not in peers  # one checkout retires one attempt, repo-wide
                peers.add(ch["instance"])
        if not ok:
            raise RuntimeError("malformed bootstrap episode; admit nobody")
        seen.add(ep["operation"])
    return eps


def _outstanding(ep):
    """Charges whose peer may exist and is not verified retired: charged or uncertain."""
    return [ch for ch in ep["charges"] if ch["state"] in ("charged", "uncertain")]


def bootstrap_custody(tag, record, history, custodian, independent_runs=()):
    """Unresolved or unknown run custody barring this custodian; [] when none. Pure; fails closed.

    The original operation and every recorded run, stopped historical ones included, pass the
    existing terminal-custody ledger validation; unreadable custody is unknown. A run with
    outstanding peers bars its own custodian (uncertainty is never headroom) and any other
    custodian without the exact `--independent-run TAG@REVISION` attestation of separate custody,
    as `_stopped_custody` requires of an ordinary start.
    """
    if history is None:
        return ["run history unknown: custody cannot be established"]
    rows = list(history)
    if not any(t == tag for t, _, _ in rows):
        rows.append((tag, None, record))
    blocks = []
    for other, revision, r in rows:
        pin = f"{other}@{revision}"
        if not isinstance(r, dict):
            blocks.append(f"{pin}: unreadable run record; unknown custody refuses")
            continue
        owner = r.get("custodian")
        if "custodian" in r and not valid_custodian(owner):
            blocks.append(f"{pin}: invalid custodian; unknown custody refuses")
            continue
        if "custody_mode" not in r and "terminal_peers" not in r:
            continue
        try:
            outstanding = sum("evidence" not in peer for peer in _terminal_peers(r))
        except (RuntimeError, KeyError, TypeError, ValueError):
            blocks.append(f"{pin}: terminal custody ledger unreadable; unknown custody refuses")
            continue
        if not outstanding:
            continue
        if owner == custodian:
            blocks.append(
                f"{pin}: {outstanding} unresolved custody exception(s) of this custodian; "
                "uncertainty is not headroom"
            )
        elif revision is None or pin not in independent_runs:
            blocks.append(
                f"{pin}: {outstanding} unresolved custody exception(s); another custodian "
                "needs the exact --independent-run attestation of separate custody"
            )
    return blocks


def bootstrap_verdict(
    reg,
    *,
    tag,
    record,
    registry,
    root,
    participants,
    headroom,
    arrivals,
    lifecycle,
    free_holds,
    ledger,
    custodian,
    t,
    pr=None,
    history=None,
    independent_runs=(),
):
    """{"admit", "reason", ...}: may one recovery peer be charged now? Pure; fails closed.

    Order: unknown state, the original operation and its bounds, existing run custody, the
    episode ledger (one outstanding peer repo-wide, two charges, a window frozen at the first
    qualifying checkpoint inside the original deadline, no rearm, no restart of an unrelieved
    root or its spent dependency under another tag), the exact recruitment obstruction, then
    the projection (nonzero demand, an eligible remedy for this root whose gate needs an
    independent participant), then actual capacity (no existing eligible participant, a
    qualified lifecycle, positive headroom less pending arrivals, a free hold).
    """

    def no(reason, **kw):
        return {"admit": False, "reason": reason, **kw}

    if not valid_custodian(custodian):
        return no("cannot identify this custodian checkout")
    if reg is None or any(r == "snapshot" for r, _ in reg.get("blocked") or ()):
        return no("regulatory projection unknown or stale; refresh, never empty demand")
    if not isinstance(record, dict):
        return no(f"no run record {tag}: an episode binds to an authorised operation")
    end = _parse_time(record.get("custody_deadline", ""))
    if record.get("state") == "stopped" or end is None or t >= end:
        return no(f"operation {tag} is stopped or past its custody deadline; nothing is revived")
    custody = bootstrap_custody(tag, record, history, custodian, independent_runs)
    if custody:
        return no(custody[0])
    try:
        eps = _bootstrap_episodes(ledger)
    except RuntimeError as exc:
        return no(str(exc))
    rid = bootstrap_identity(root)
    mine = next((ep for ep in eps if ep["operation"] == tag), None)
    elsewhere = [ep for ep in eps if ep is not mine and _outstanding(ep)]
    if elsewhere:
        return no(
            f"a recovery peer is outstanding for {elsewhere[0]['operation']}: one repository-wide"
        )
    if mine is None and any(ep["state"] == "open" for ep in eps):
        return no(
            "another episode is still open; a distinct episode needs its relief and discharge"
        )
    unrelieved = [
        ep for ep in eps if ep is not mine and ep["state"] == "closed" and not ep["relieved"]
    ]
    spent = next((ep for ep in unrelieved if ep["root"] == rid), None)
    if spent is not None:
        return no(
            f"{rid} closed unrelieved under {spent['operation']}; a new operation tag never "
            "resets its spent budget"
        )
    spent_deps = {ch["dependency"] for ep in unrelieved for ch in ep["charges"]}
    first = None
    if mine is not None:
        if mine["state"] == "closed":
            return no(f"episode for {tag} is closed; it never rearms")
        if mine["root"] != rid:
            return no(f"episode for {tag} is bound to {mine['root']}, not {rid}")
        if custodian != mine["custodian"]:
            return no("episode belongs to another custodian; a launcher change opens nothing")
        deadline = _parse_time(mine["custody_deadline"])
        if t >= deadline - dt.timedelta(minutes=BOOTSTRAP_RESERVE_MINUTES):
            return no(f"episode for {tag} is inside its final reserve or past its deadline")
        if any(ch["state"] in ("refused", "uncertain") for ch in mine["charges"]):
            return no("a refused or uncertain creation consumed its attempt and stopped admission")
        if len(mine["charges"]) >= BOOTSTRAP_CHARGES:
            return no(f"both charged attempts of {tag}'s episode are spent")
        if _outstanding(mine):
            return no("the first recovery peer is not verified retired")
        if mine["charges"]:
            first = mine["charges"][0]
        window = None
    else:
        if t >= end - dt.timedelta(minutes=BOOTSTRAP_RESERVE_MINUTES):
            return no(
                f"operation {tag} is inside its final reserve; the allowance never extends "
                "its deadline"
            )
        window = {
            "opened_at": stamp(t),
            "original_deadline": stamp(end),
            "custody_deadline": stamp(min(t + dt.timedelta(minutes=BOOTSTRAP_MINUTES), end)),
        }
    block = recruitment_block(tag, record, registry)
    if block is None:
        return no(
            f"ordinary recruitment for {tag} is not verified blocked by a regulatory predicate"
        )
    if not reg.get("demand"):
        return no("no regulatory demand")
    remedies = sorted(
        k
        for k, origins in (reg.get("eligible") or {}).items()
        if rid in {bootstrap_identity(o) for o in origins}
    )
    if not remedies:
        why = [w for r, w in reg.get("blocked") or () if bootstrap_identity(r) == rid]
        return no(
            f"no eligible remedy for {rid}"
            + (f" ({why[0]})" if why else "")
            + ": held, external and unknown remedies supply nothing",
            predicate=block,
        )
    independent = [k for k in remedies if _needs_independence(k)]
    if not independent:
        return no(
            f"{remedies[0]} is takeable by ordinary acquisition: an existing participant takes it",
            predicate=block,
        )
    independent = [k for k in independent if bootstrap_identity(k) not in spent_deps]
    if not independent:
        return no(
            "its dependency was spent by an unrelieved closed episode; a new operation tag "
            "or reworded root never resets it",
            predicate=block,
        )
    if first is not None:
        independent = [
            k
            for k in independent
            if bootstrap_identity(k) != bootstrap_identity(first["dependency"])
        ]
        if not independent:
            return no(
                "a second attempt needs a newly necessary dependency, not a retry", predicate=block
            )
    if type(participants) is not int or participants < 0:
        return no(
            "existing eligible participants unobserved; absent presence is not an empty inventory",
            predicate=block,
        )
    if participants:
        return no(f"{participants} existing eligible participant(s): they take it", predicate=block)
    if lifecycle not in BOOTSTRAP_LIFECYCLES:
        return no(
            "no qualified native lifecycle (archive or verified terminal retirement)",
            predicate=block,
        )
    if type(arrivals) is not int or arrivals < 0:
        return no("pending arrivals unknown", predicate=block)
    if type(headroom) is not int or headroom <= 0:
        return no("native headroom zero or unknown", predicate=block)
    if type(free_holds) is not int or free_holds <= 0:
        return no("shared hold capacity exhausted or unknown", predicate=block)
    supply = (pr or _tool("pressure_relief")).recovery_supply(
        {"eligible": {k: () for k in independent}}, ordinary=0, pending=arrivals, remaining=headroom
    )
    if supply < 1:
        return no("pending arrivals already cover the remedy", predicate=block)
    dep = bootstrap_identity(independent[0])
    return {
        "admit": True,
        "reason": f"{block}; independent remedy {independent[0]}",
        "predicate": block,
        "remedy": independent[0],
        "dependency": dep,
        "root": rid,
        "lifecycle": lifecycle,
        "window": window,
        "scope": f"recovery root {rid}; necessary dependency {dep} (remedy {independent[0]})",
        "attempt": (len(mine["charges"]) if mine else 0) + 1,
    }


def bootstrap_apply(ledger, verdict, *, tag, custodian, t, nonce, checkpoint=False):
    """The ledger after recording `verdict`: append-only.

    The first qualifying recorded checkpoint opens the episode and freezes its window: a
    `--checkpoint` records it without a charge; otherwise the first charge does. A later charge
    never moves the window.
    """
    data = json.loads(json.dumps(ledger)) if ledger else {"episodes": []}
    eps = _bootstrap_episodes(data)
    ep = next((e for e in eps if e["operation"] == tag), None)
    if ep is None:
        window = verdict.get("window")
        if not isinstance(window, dict):
            raise RuntimeError("verdict carries no frozen window for a new episode")
        ep: dict = {
            "operation": tag,
            "root": verdict["root"],
            "custodian": custodian,
            **window,
            "predicate": verdict["predicate"],
            "state": "open",
            "charges": [],
        }
        data["episodes"].append(ep)
    elif checkpoint:
        raise RuntimeError(
            f"episode for {tag} already recorded its first checkpoint at {ep['opened_at']}"
        )
    if not checkpoint:
        ep["charges"].append(
            {
                "attempt": verdict["attempt"],
                "dependency": verdict["dependency"],
                "remedy": verdict["remedy"],
                "scope": verdict["scope"],
                "lifecycle": verdict["lifecycle"],
                "charged_at": stamp(t),
                "state": "charged",
                "nonce": nonce,
            }
        )
    return data


def bootstrap_settle_ledger(
    ledger, *, tag, attempt, outcome, custodian, evidence=None, receipt=None
):
    """Record a charged attempt's outcome. Nothing is refunded; only an outstanding peer moves.

    `retired` needs the receipt `bootstrap_verify_retirement` returns, bound to the attempt's
    lifecycle, charge time and a checkout other than the custodian's; a digest alone is refused.
    """
    data = json.loads(json.dumps(ledger)) if ledger else None
    ep = next((e for e in _bootstrap_episodes(data) if e["operation"] == tag), None)
    if ep is None or not 0 < (attempt or 0) <= len(ep["charges"]):
        raise ValueError(f"no charged attempt {attempt} for {tag}")
    if custodian != ep["custodian"]:
        raise RuntimeError("only the episode's custodian settles its attempts")
    if outcome not in BOOTSTRAP_OUTCOMES:
        raise ValueError(f"--outcome must be one of {BOOTSTRAP_OUTCOMES}")
    ch = ep["charges"][attempt - 1]
    allowed = {"charged": BOOTSTRAP_OUTCOMES, "uncertain": ("retired",)}.get(ch["state"], ())
    if outcome not in allowed:
        raise RuntimeError(f"attempt {attempt} is {ch['state']}; it cannot become {outcome}")
    if outcome == "retired":
        if not isinstance(receipt, dict):
            raise ValueError(
                "retirement needs a verified receipt (`swarm.py bootstrap retire`); "
                "an evidence digest alone is never accepted"
            )
        if receipt.get("lifecycle") != ch.get("lifecycle"):
            raise RuntimeError(
                f"attempt {attempt} was charged for {ch.get('lifecycle')} custody, "
                f"not {receipt.get('lifecycle')}"
            )
        candidate = {
            **ch,
            **{
                k: receipt.get(k)
                for k in ("evidence", "evidence_at", "instance", "retired_at", "lifecycle")
            },
        }
        if not _bootstrap_receipt_ok(candidate, ep["custodian"]):
            raise RuntimeError(
                "retirement receipt is incomplete, predates the charge or names the "
                "custodian's own checkout"
            )
        ch.update(candidate)
    ch["state"] = outcome
    _bootstrap_episodes(data)  # a reused peer checkout across attempts is refused here
    return data


def bootstrap_close_ledger(ledger, *, tag, reason, relieved, custodian, t):
    """Close an episode: only with no outstanding peer, on verified relief or its deadline.

    The relief fact is recorded: an unrelieved root stays spent for every later operation tag.
    """
    data = json.loads(json.dumps(ledger)) if ledger else None
    ep = next((e for e in _bootstrap_episodes(data) if e["operation"] == tag), None)
    if ep is None or ep["state"] == "closed":
        raise ValueError(f"no open episode for {tag}")
    if custodian != ep["custodian"]:
        raise RuntimeError("only the episode's custodian closes it")
    if _outstanding(ep):
        raise RuntimeError("an outstanding recovery peer remains; custody stays open")
    if not relieved and t < _parse_time(ep["custody_deadline"]):
        raise RuntimeError("neither relief at a fresh checkpoint nor the deadline: still open")
    ep.update(state="closed", closed_at=stamp(t), reason=reason, relieved=bool(relieved))
    return data


def bootstrap_relieved(reg, root):
    """True only when a fresh projection no longer senses the root at all; unknown is False."""
    if reg is None or any(r == "snapshot" for r, _ in reg.get("blocked") or ()):
        return False
    rid = bootstrap_identity(root)
    sensed = {
        bootstrap_identity(o) for origins in (reg.get("eligible") or {}).values() for o in origins
    }
    sensed |= {bootstrap_identity(r) for r, _ in reg.get("blocked") or ()}
    return rid not in sensed


def _evidence_on_live_origin(path, evidence):
    """The commit time of `evidence` if it is reachable from a live origin head in `path`, else None."""
    rc, refs = git(
        "-C",
        str(path),
        "for-each-ref",
        "--contains",
        evidence,
        "--format=%(objectname) %(refname:strip=3)",
        "refs/remotes/origin",
    )
    rc_live, live = git("-C", str(path), "ls-remote", "--heads", "origin")
    live_tips = {tuple(row.split()) for row in live.splitlines()}
    if (
        rc
        or rc_live
        or not any(
            (sha, f"refs/heads/{name}") in live_tips
            for sha, name in (row.split() for row in refs.splitlines())
        )
    ):
        return None
    rc, when = git("-C", str(path), "show", "-s", "--format=%ct", evidence)
    try:
        return None if rc else dt.datetime.fromtimestamp(int(when.strip()), dt.timezone.utc)
    except ValueError:
        return None


def _verify_peer_disposition(path, instance, evidence):
    """The finite-run checks pulse retirement uses: preserved clone, reachable evidence, no live work.

    Returns the evidence commit time; raises when anything is unknown or incomplete.
    """
    if not re.fullmatch(r"[0-9a-f]{40}", evidence or ""):
        raise RuntimeError("retirement needs the full verified integration or handoff commit")
    checked = subprocess.run([sys.executable, __file__, "depart", "--repo", str(path)], check=False)
    if checked.returncode:
        raise RuntimeError("peer checkout preservation unknown or incomplete")
    when = _evidence_on_live_origin(path, evidence)
    if when is None:
        raise RuntimeError("retirement evidence is not reachable from the peer's fetched origin")
    _verify_terminal_ownership(_frontier(), instance)
    return when


def bootstrap_verify_retirement(*, lifecycle, evidence, repo=None, instance=None, archived=False):
    """Independently verify one recovery peer's retirement and return its receipt; raise otherwise.

    terminal: the peer's own separate clone passes the finite-run checks (`depart --repo`,
    evidence reachable from its fetched live origin, no live hold of its checkout). native: the
    custodian attests the native archive (`--archived`) of the named peer checkout; the evidence
    must be reachable from a live origin head after a fresh fetch here, and that checkout must
    hold no live work. Either way the evidence commit is dated, so it can be bound after the charge.
    """
    if lifecycle == "terminal":
        if repo is None:
            raise RuntimeError("terminal custody retires through the peer's own clone (--repo)")
        path, instance = _peer_checkout(repo, readonly=True)
        when = _verify_peer_disposition(path, instance, evidence)
    elif lifecycle == "native":
        if not archived or not valid_custodian(instance):
            raise RuntimeError(
                "native retirement needs the peer checkout --instance and the "
                "custodian's verified --archived observation"
            )
        if not re.fullmatch(r"[0-9a-f]{40}", evidence or ""):
            raise RuntimeError("retirement needs the full verified integration or handoff commit")
        unknown = fetch_master()
        if unknown or git("fetch", "-q", "--no-tags", "--prune", "origin")[0]:
            raise RuntimeError(f"origin could not be fetched: {unknown or 'fetch failed'}")
        when = _evidence_on_live_origin(REPO, evidence)
        if when is None:
            raise RuntimeError("retirement evidence is not reachable from a live origin head")
        _verify_terminal_ownership(_frontier(), instance)
    else:
        raise RuntimeError(f"unknown lifecycle {lifecycle!r}; nothing retires")
    return {
        "evidence": evidence,
        "evidence_at": stamp(when),
        "instance": instance,
        "retired_at": stamp(now()),
        "lifecycle": lifecycle,
    }


def _bootstrap_registry():
    _, ptr = read_ref(FLUX_POINTER, "flux.json")
    return _registered_recruiting(ptr)


def _bootstrap_inputs(tag, root, can):
    """Fresh shared state for one verdict, or a refusal string. Unknown is never empty."""
    unknown = fetch_master()
    if unknown:
        return f"shared state unknown: {unknown}"
    values, problems = settings()
    state, words = tempo(values)
    if problems or state == "quiet":
        return "; ".join(problems) or words
    drain = drained()
    if drain:
        return drain
    caps = set((can or SIBLING_CAN).split(",")) - {""}
    projected, f, prs, signals = sense_recovery(",".join(sorted(caps)))
    if projected is None:
        return signals
    pr = _tool("pressure_relief")
    claims = projected["observation"]["claims"]
    all_holds = projected["observation"]["holds"]
    try:
        limit, max_open = f.reservation_limit(), f.max_open_claims(f.config())
    except (SystemExit, OSError, ValueError, AttributeError) as exc:
        return f"limits unknown ({exc})"
    reg = regulation_frontier(
        pr,
        signals,
        claims=claims,
        all_holds=all_holds,
        live=f.live,
        prs=prs,
        can=caps,
        conflicts=getattr(f, "conflicts", None),
        max_open=max_open,
        open_count=sum(1 for c in claims if c.get("status") == "open"),
    )
    try:
        history = runs()
        registry = _bootstrap_registry()
    except (RuntimeError, ValueError) as exc:
        return f"run custody unknown ({exc})"
    record = next((r for t, _, r in history if t == tag), None)
    free = limit - sum(1 for _, v in all_holds.values() if f.budgeted(v))
    return {
        "reg": reg,
        "record": record,
        "registry": registry,
        "free_holds": free,
        "history": history,
        "custodian": f.checkout_instance(),
        "pr": pr,
    }


def bootstrap_prompt(tag, verdict):
    """The exact text for the one recovery peer: `take one`, bounded to the evidenced scope."""
    return (
        f"take one\n\nBootstrap recovery scope ({tag}, attempt {verdict['attempt']}): "
        f"{verdict['scope']}. Choose and acquire independently within this root and its "
        "necessary dependencies, or depart; no unrelated work. A recovery peer never launches "
        "a recovery peer."
    )


def bootstrap_charge(tag, verdict, sha, ledger, custodian, t, *, checkpoint=False):
    """(0, words) once recorded on origin; (1, words) when lost or uncertain. Never refunds.

    Charge before creation. A lost CAS race wrote nothing; an unacknowledged push whose charge
    is (or might be) on origin is consumed, and admits nobody at this checkpoint.
    """
    nonce = secrets.token_hex(8)
    data = bootstrap_apply(
        ledger, verdict, tag=tag, custodian=custodian, t=t, nonce=nonce, checkpoint=checkpoint
    )
    what = "first qualifying checkpoint" if checkpoint else f"attempt {verdict['attempt']} charged"
    ok, out = write_ref(BOOTSTRAP_REF, "bootstrap.json", data, sha, f"bootstrap {tag}: {what}")
    if ok and checkpoint:
        window = verdict["window"]
        return 0, (
            f"recorded the first qualifying checkpoint for {tag}: window {window['opened_at']} "
            f"to {window['custody_deadline']}; nobody was charged or created"
        )
    if ok:
        return 0, (
            f"charged attempt {verdict['attempt']} for {tag} ({verdict['remedy']}). Create "
            "exactly one peer with this prompt, then settle or retire it:\n"
            + bootstrap_prompt(tag, verdict)
        )
    if checkpoint:
        return 1, f"checkpoint not recorded ({out.strip()}); refresh and re-run the diagnostic"
    try:
        _, latest = read_ref(BOOTSTRAP_REF, "bootstrap.json")
        landed = any(
            ch.get("nonce") == nonce for ep in _bootstrap_episodes(latest) for ch in ep["charges"]
        )
    except (RuntimeError, ValueError):
        landed = None
    if landed is False:
        return 1, f"refused; admit nobody: another writer moved the ledger first ({out.strip()})"
    return 1, (
        f"charge acknowledgement uncertain for {tag}; the attempt counts as consumed: create "
        "nobody now, inspect `swarm.py bootstrap status` at a fresh checkpoint"
    )


def bootstrap(
    tag,
    root,
    *,
    participants,
    headroom,
    arrivals,
    lifecycle,
    can=None,
    charge=False,
    checkpoint=False,
    independent_runs=(),
):
    """Print the verdict (read-only), or record it: `checkpoint` freezes the first qualifying
    checkpoint without a charge; `charge` writes the charge before any creation. 0 = admit."""
    got = _bootstrap_inputs(tag, root, can)
    if isinstance(got, str):
        print(f"refused; admit nobody: {got}")
        return 1
    sha, ledger = read_ref(BOOTSTRAP_REF, "bootstrap.json")
    t = now()
    verdict = bootstrap_verdict(
        got["reg"],
        tag=tag,
        record=got["record"],
        registry=got["registry"],
        root=root,
        participants=participants,
        headroom=headroom,
        arrivals=arrivals,
        lifecycle=lifecycle,
        free_holds=got["free_holds"],
        ledger=ledger,
        custodian=got["custodian"],
        t=t,
        pr=got["pr"],
        history=got["history"],
        independent_runs=independent_runs,
    )
    if not verdict["admit"]:
        print(f"refused; admit nobody: {verdict['reason']}")
        return 1
    if not charge and not checkpoint:
        print(
            f"would admit attempt {verdict['attempt']} for {tag}: {verdict['reason']}; scope: "
            f"{verdict['scope']} (read-only; `--checkpoint` freezes the window, `--charge` "
            "records the charge before creation)"
        )
        return 0
    rc, words = bootstrap_charge(
        tag, verdict, sha, ledger, got["custodian"], t, checkpoint=checkpoint and not charge
    )
    print(words)
    return rc


def bootstrap_write(tag, change, message):
    """Apply a settle/retire/close transition to the ledger by CAS; a lost race changes nothing."""
    unknown = fetch_master()
    if unknown:
        raise RuntimeError(unknown)
    f = _frontier()
    custodian = f.checkout_instance() if f else None
    sha, ledger = read_ref(BOOTSTRAP_REF, "bootstrap.json")
    data = change(ledger, custodian)
    ok, out = write_ref(BOOTSTRAP_REF, "bootstrap.json", data, sha, f"bootstrap {tag}: {message}")
    if not ok:
        sys.exit(f"not recorded (someone moved the ledger first, or the push failed):\n{out}")
    print(f"bootstrap {tag}: {message}")
    return 0


def bootstrap_retire(tag, attempt, *, evidence, repo=None, instance=None, archived=False):
    """Verify, then record, one charged attempt's retirement against its charged lifecycle."""
    _, ledger = read_ref(BOOTSTRAP_REF, "bootstrap.json")
    ep = next((e for e in _bootstrap_episodes(ledger) if e["operation"] == tag), None)
    if ep is None or not 0 < (attempt or 0) <= len(ep["charges"]):
        raise ValueError(f"no charged attempt {attempt} for {tag}")
    receipt = bootstrap_verify_retirement(
        lifecycle=ep["charges"][attempt - 1].get("lifecycle"),
        evidence=evidence,
        repo=repo,
        instance=instance,
        archived=archived,
    )
    return bootstrap_write(
        tag,
        lambda led, me: bootstrap_settle_ledger(
            led, tag=tag, attempt=attempt, outcome="retired", custodian=me, receipt=receipt
        ),
        f"attempt {attempt} verified retired ({receipt['lifecycle']}, {evidence[:12]})",
    )


def bootstrap_status():
    """Print every episode: state, root, window, relief, outstanding peers and each charge."""
    _, ledger = read_ref(BOOTSTRAP_REF, "bootstrap.json")
    eps = _bootstrap_episodes(ledger)
    if not eps:
        print("no bootstrap recovery episodes")
    for ep in eps:
        states = ", ".join(
            f"#{c['attempt']} {c['state']} ({c['dependency']})" for c in ep["charges"]
        )
        relief = (
            "" if ep["state"] == "open" else (", relieved" if ep["relieved"] else ", unrelieved")
        )
        print(
            f"{ep['operation']}: {ep['state']}{relief}, root {ep['root']}, window {ep['opened_at']} "
            f"to {ep['custody_deadline']} (original {ep['original_deadline']}), outstanding "
            f"{len(_outstanding(ep))}; {states or 'no charges'}"
        )
    return 0


def replay(trace, ceiling, fixed=None):
    """Decisions over one frozen trace (frontier/flux/): rows of (t, admitted, rate, reason).

    Each window charges as the custodian would: until the rule defers, or the trace's attempts run
    out, with each admission consuming one spare item and one live place. An unreliable window
    stops recruitment, as a refusal does. `fixed` replaces the rule with a constant per-window rate
    gated only by capacity, supply and attempts: the baseline. Conditions are exogenous, so a
    replay compares decisions, never throughput.
    """
    flow, left, rows = None, trace["attempts"], []
    for w, o in enumerate(trace["windows"]):
        if not o.get("reliable", False):
            rows.append((o["t"], 0, None, "refused: observation unreliable; recruitment stops"))
            break
        live, spare, n, why = o["live"], o["spare"], 0, ""
        while left > 0:
            if fixed is not None:
                if n >= fixed or live >= trace["max_live"] or spare <= 0:
                    why = "fixed-rate bound"
                    break
                admit = True
            else:
                obs = {**o, "live": live, "spare": spare, "max_live": trace["max_live"]}
                flow, admit, why = flow_decide(flow, obs, w, ceiling)
                if not admit:
                    break
            n, live, spare, left = n + 1, live + 1, spare - 1, left - 1
        rows.append((o["t"], n, None if fixed is not None else flow["rate"], why))
    return rows


# ---------------------------------------------------------------- pulsed flux


def _frontier():
    """frontier.py as a module (its whole-queue ledger), or None in a checkout without it."""
    import importlib.util

    path = ROOT / "tools" / "frontier.py"
    if not path.exists():
        return None
    spec = importlib.util.spec_from_file_location("swarm_frontier", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.REPO, mod.ROOT = REPO, ROOT
    return mod


def workstation_barrier():
    """The repository queue's exact-pin ledger (frontier.py), fresh; `unknown` on any failure.

    Only the queue, its ready/hold tags and origin/evidence are read. An outstanding pin is
    occupied capacity whether or not it is observed running; physical state stays unknown.
    """
    blank = {"outstanding": [], "evidenced": [], "held": [], "unsignalled": [], "orphans": []}
    mod = _frontier()
    if mod is None:
        return {**blank, "state": "unknown", "reason": "frontier/tools/frontier.py is missing"}
    try:
        return mod.workstation_ledger(mod.read_workstation_queue_state(fetch=True))
    except Exception as exc:  # noqa: BLE001 - an unreadable barrier is never a clear one
        return {**blank, "state": "unknown", "reason": f"ledger failed: {exc}"}


def _pulse_limits(data, values):
    """(generations, wave size, attempts) ceilings: the run's bounds or lower current settings."""
    b = data.get("bounds") or {}
    gens = min(b.get("generations", 0), values.get("pulse_generations", 0))
    wave = min(b.get("wave_size", 0), values.get("pulse_wave_size", 0))
    attempts = min(
        b.get("max_launches", 0),
        values.get("pulse_max_launches", 0),
        b.get("claude_ceiling", CLAUDE_DEFAULT),
        values.get("claude_swarm_size", CLAUDE_DEFAULT),
    )
    return gens, wave, attempts


def _pulse_gates(tag, data, t):
    """(stops, pauses, values): stop conditions drain the run; pauses only refuse this call."""
    _, ptr = read_ref(FLUX_POINTER, "flux.json")
    members = _recruiting_tags(ptr)
    if tag in members:
        _registered_recruiting(ptr)
    values, problems = settings()
    state, words = tempo(values)
    _, _, max_attempts = _pulse_limits(data, values)
    cutoff = _parse_time(data.get("deadline", ""))
    pauses = [
        why
        for bad, why in [
            (
                tag not in members,
                f"the flux pointer names {(ptr or {}).get('run')}, not {tag} (unregistered)",
            ),
            (data.get("mode") != "pulse", "not a pulse run"),
            (data.get("state") != "active", f"run is {data.get('state')}"),
            (bool(problems), "settings are not clean: " + "; ".join(problems)),
            (bool(drained()), str(drained())),
        ]
        if bad
    ]
    stops = [
        why
        for bad, why in [
            (values.get("pulse_enabled") != 1, "pulse_enabled is not 1 (owner stop)"),
            (state == "quiet", words),
            (cutoff is None or t >= cutoff, "the recruitment cutoff has passed"),
            (
                data.get("attempts", 0) >= max_attempts,
                f"attempts {data.get('attempts')} of {max_attempts} spent",
            ),
        ]
        if bad
    ]
    return stops, pauses, values


def _pulse_write(tag, sha, data, message):
    ok, out = write_ref(RUN_PREFIX + tag, "run.json", data, sha, f"run {tag}: {message}")
    if not ok:
        sys.exit(f"not recorded (race or push failure); admit nobody:\n{out}")


def _pulse_drain(tag, sha, data, reason):
    data.update(state="draining", phase="barrier", reason=reason, updated_at=stamp(now()))
    _pulse_write(tag, sha, data, f"draining, {reason}")
    print(
        f"run {tag}: draining ({reason}); admit nobody, keep custody until every sibling is "
        f"archived or the custody deadline {data.get('custody_deadline')}, then `run note "
        f"{tag} --state stopped`"
    )


def _pulse_capacity(concurrent, spare, headroom, arrivals, transfers=0):
    """Net takeable supply, after native/provider headroom and already pending demand."""
    if spare is not None and spare < 0:
        return 0, ["eligible supply cannot be negative"]
    if not concurrent and headroom is None and arrivals is None:
        return spare, []
    if None in (spare, headroom, arrivals) or min(headroom, arrivals) < 0:
        return 0, ["shared admission unknown: supply fresh --spare, --headroom and --arrivals"]
    if headroom == 0:
        return 0, ["no native or shared admission headroom"]
    if arrivals and arrivals >= spare:
        return 0, ["pending arrivals already consume the eligible supply"]
    if not 0 <= transfers <= spare:
        return 0, ["reserved transfer count must be within eligible supply"]
    frontier = _frontier()
    if frontier is None:
        return 0, ["shared reservation state unknown"]
    limit = frontier.reservation_limit()
    held = sum(frontier.budgeted(lease) for _, lease in frontier.holds(strict=True).values())
    admissible = min(spare, max(0, limit - held) + transfers)
    if spare and admissible <= arrivals:
        return 0, ["shared reservation headroom exhausted after pending arrivals"]
    return min(headroom, max(0, admissible - arrivals)), []


def _terminal_peers(data):
    """Validate the one-to-one binding of charged attempts, native handles and private clones."""
    peers = data.get("terminal_peers")
    if data.get("custody_mode") != "terminal" or not isinstance(peers, list):
        raise RuntimeError("invalid terminal custody ledger")
    if (
        not valid_custodian(data.get("custodian"))
        or len(peers) != data["attempts"]
        or type(data.get("archived")) is not int
        or data["archived"] != 0
    ):
        raise RuntimeError("terminal custody ledger disagrees with attempts or native archives")
    handles, instances = set(), set()
    for peer in peers:
        if not isinstance(peer, dict):
            raise RuntimeError("unreadable terminal peer binding")
        handle, instance = peer.get("handle_digest"), peer.get("instance")
        if (
            not isinstance(handle, str)
            or not re.fullmatch(r"[0-9a-f]{64}", handle)
            or not valid_custodian(instance)
            or handle in handles
            or instance in instances
            or instance == data["custodian"]
        ):
            raise RuntimeError("invalid or reused terminal peer binding")
        if "retired_at" in peer or "evidence" in peer:
            if (
                not isinstance(peer.get("evidence"), str)
                or not re.fullmatch(r"[0-9a-f]{40}", peer["evidence"])
                or _parse_time(peer.get("retired_at")) is None
            ):
                raise RuntimeError("incomplete or invalid terminal retirement receipt")
        handles.add(handle)
        instances.add(instance)
    return peers


def _private_path(repo, name):
    rc, filename = git("-C", str(repo), "rev-parse", "--path-format=absolute", "--git-path", name)
    if rc:
        raise RuntimeError("cannot locate private terminal custody metadata")
    return pathlib.Path(filename)


def _terminal_key(create=False):
    path = _private_path(REPO, "pulse-terminal-key")
    try:
        if create:
            try:
                fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            except FileExistsError:
                pass
            else:
                with os.fdopen(fd, "wb") as stream:
                    stream.write(secrets.token_bytes(32))
        key = path.read_bytes()
    except OSError as exc:
        raise RuntimeError("private custody key unavailable") from exc
    if len(key) != 32:
        raise RuntimeError("invalid private custody key")
    return key


def _handle_digest(tag, data, handle):
    if not handle:
        raise ValueError("native peer handle required")
    key = _terminal_key()
    if hashlib.sha256(key).hexdigest() != data.get("custody_key"):
        raise RuntimeError("launcher custody key changed")
    return hashlib.blake2b(
        f"{tag}:{handle}".encode(), key=key, digest_size=32, person=b"pulse-handle"
    ).hexdigest()


def _bind_clone(path, tag, attempt, digest, create=False):
    """A fresh clone can be charged just once, even by competing launcher checkouts."""
    marker = _private_path(path, "pulse-terminal-binding")
    expected = f"{tag} {attempt} {digest}\n"
    try:
        if create:
            with marker.open("x", encoding="ascii") as stream:
                stream.write(expected)
        elif marker.read_text(encoding="ascii") != expected:
            raise RuntimeError("peer clone belongs to a different charge")
    except (OSError, UnicodeError) as exc:
        raise RuntimeError("peer clone binding is unavailable or already taken") from exc


def _existing_instance(repo):
    try:
        return _private_path(repo, "frontier-instance").read_text(encoding="ascii").strip()
    except FileNotFoundError:
        return None
    except (OSError, UnicodeError) as exc:
        raise RuntimeError("private checkout identity is unreadable") from exc


def _peer_checkout(repo, *, readonly=False):
    """Identify a separate own-clone checkout on the same remote using the trusted controller."""
    if not repo:
        raise RuntimeError("supply the independent peer's --repo")
    path = pathlib.Path(repo).resolve()
    rc, root = git("-C", str(path), "rev-parse", "--show-toplevel")
    if rc or pathlib.Path(root).resolve() != path:
        raise RuntimeError("peer path is not a checkout root")
    local = git("rev-parse", "--path-format=absolute", "--git-common-dir")
    other = git("-C", str(path), "rev-parse", "--path-format=absolute", "--git-common-dir")
    remote = git("remote", "get-url", "origin")
    if (
        local[0]
        or other[0]
        or pathlib.Path(local[1]).resolve() == pathlib.Path(other[1]).resolve()
        or remote[0]
        or git("-C", str(path), "remote", "get-url", "origin") != remote
    ):
        raise RuntimeError("terminal peer needs a separate clone of the same origin")
    rc, trees = git("-C", str(path), "worktree", "list", "--porcelain")
    if rc or sum(line.startswith("worktree ") for line in trees.splitlines()) != 1:
        raise RuntimeError("peer checkout has additional or unreadable worktrees")
    if readonly:
        instance = _existing_instance(path)
    else:
        f = _frontier()
        f.REPO = path
        instance = f.checkout_instance()
    if not valid_custodian(instance):
        raise RuntimeError("cannot identify the peer checkout")
    return path, instance


def _verify_terminal_ownership(frontier, instance):
    """Prove the peer has no live work, including when auditing a legacy lease."""
    for claim, (_, lease) in frontier.holds(strict=True).items():
        if lease.get("_malformed"):
            raise RuntimeError(f"cannot verify release or transfer of malformed hold {claim}")
        if not frontier.live(lease) or lease.get("phase") == "parked":
            continue
        owner = lease.get("instance")
        if not valid_custodian(owner):
            raise RuntimeError(f"cannot attribute live hold {claim} to a checkout")
        if owner == instance:
            raise RuntimeError(f"peer still owns {claim}; release or transfer it before retirement")


def pulse_retire(tag, attempt, handle, repo, evidence, verified):
    """Record independent native verification only after rechecking preservation and ownership."""
    sha, data = _mine(tag)
    peers = _terminal_peers(data)
    if data["state"] == "stopped" or not verified or not attempt or not 1 <= attempt <= len(peers):
        raise RuntimeError(
            "retirement needs an outstanding charged attempt and verified terminal observation"
        )
    peer = peers[attempt - 1]
    path, instance = _peer_checkout(repo)
    digest = _handle_digest(tag, data, handle)
    _bind_clone(path, tag, attempt, digest)
    if digest != peer["handle_digest"] or instance != peer["instance"] or "evidence" in peer:
        raise RuntimeError("retirement does not match an outstanding native handle and checkout")
    _verify_peer_disposition(path, instance, evidence)
    peer.update(evidence=evidence, retired_at=stamp(now()))
    data["updated_at"] = stamp(now())
    _pulse_write(tag, sha, data, f"verified terminal retirement for attempt {attempt}")
    print(f"attempt {attempt}: verified terminal retirement of {handle}; native archives 0")


def _terminal_barrier(data, unarchived, outstanding, headroom):
    peers = _terminal_peers(data)
    retired = sum("evidence" in peer for peer in peers)
    blocked = []
    if unarchived != len(peers) or retired != len(peers) or outstanding != 0:
        blocked.append(
            f"terminal custody: {len(peers)} charged, {retired} independently retired; "
            "fresh --unarchived must account for every creation and --outstanding must be zero"
        )
    if headroom is None or headroom <= 0:
        blocked.append("fresh positive native headroom required")
    recovered = None
    if data["generations"]:
        busy = data["generations"][-1].get("busy_headroom")
        if type(busy) is not int or busy < 0 or headroom is None or headroom <= busy:
            blocked.append("native recruitment capacity has not demonstrably recovered")
        else:
            recovered = headroom - busy
    return blocked, recovered


def _validate_pulse_birth(tag, root, record):
    # A shallow boundary can look like a root to rev-list. Inspect the actual object.
    rc, commit = git("cat-file", "-p", root)
    headers, _, message = commit.partition("\n\n")
    start = _parse_time(record.get("started_at"))
    if (
        rc
        or any(h.startswith("parent ") for h in headers.splitlines())
        or message != f"run {tag}: pulse started"
        or not start
        or tag.split("-")[0] != start.strftime("%Y%m%dT%H%M%SZ")
        or record.get("state") != "active"
        or record["generation"]
        or record["attempts"]
    ):
        raise RuntimeError("original tagged pulse creation could not be established")
    bounds = record.get("bounds")
    required = (
        "minutes",
        "reserve_minutes",
        "check_minutes",
        "max_launches",
        "generations",
        "wave_size",
        "claude_ceiling",
    )
    if (
        not isinstance(bounds, dict)
        or any(type(bounds.get(k)) is not int or bounds[k] <= 0 for k in required)
        or bounds["reserve_minutes"] >= bounds["minutes"]
        or not re.fullmatch(r"[0-9a-f]{64}", str(record.get("custody_key", "")))
    ):
        raise RuntimeError("invalid original pulse bounds or key binding")
    end = _parse_time(record.get("custody_deadline"))
    cutoff = _parse_time(record.get("deadline"))
    if (
        not end
        or not cutoff
        or (end - start).total_seconds() != 60 * bounds["minutes"]
        or (end - cutoff).total_seconds() != 60 * bounds["reserve_minutes"]
    ):
        raise RuntimeError("original custody deadline disagrees with the launch window")


def _recovery_lineage(tag, head):
    """Walk the fetched record chain back to the controller's original, tagged creation."""
    rc, history = git("rev-list", "--reverse", "--parents", head)
    if rc or not history:
        raise RuntimeError("cannot read pulse lineage")
    fixed = (
        "mode",
        "custody_mode",
        "custody_key",
        "custodian",
        "bounds",
        "started_at",
        "deadline",
        "custody_deadline",
    )
    previous = None
    parent = None
    root = None
    for line in history.splitlines():
        revision, *parents = line.split()
        if parents != ([parent] if parent else []):
            raise RuntimeError("pulse lineage is not a single record chain")
        rc, body = git("show", f"{revision}:run.json")
        record = json.loads(body) if not rc else None
        if (
            not isinstance(record, dict)
            or record.get("mode") != "pulse"
            or record.get("custody_mode") != "terminal"
        ):
            raise RuntimeError("recovery requires the original terminal pulse ledger")
        _validate_pulse_ledger(tag, record)
        if previous is None:
            root = revision
            _validate_pulse_birth(tag, root, record)
        else:
            if (
                any(record.get(k) != previous.get(k) for k in fixed)
                or previous.get("state") == "stopped"
                or record["attempts"] < previous["attempts"]
            ):
                raise RuntimeError(
                    "pulse authority, deadline, final state or charge lineage changed"
                )
            for old, new in zip(previous["terminal_peers"], record["terminal_peers"]):
                if any(
                    new.get(k) != old[k]
                    for k in old.keys() & {"instance", "handle_digest", "evidence", "retired_at"}
                ):
                    raise RuntimeError("a charged peer binding or completed receipt changed")
        if "administrative_closure" in record:
            audit = record["administrative_closure"]
            remaining = [
                n for n, p in enumerate(record["terminal_peers"], 1) if "evidence" not in p
            ]
            if (
                record.get("state") != "stopped"
                or not isinstance(audit, dict)
                or not parent
                or audit.get("source_head") != parent
                or audit.get("root") != root
                or audit.get("outstanding_attempts") != remaining
                or audit.get("outstanding") != len(remaining)
                or audit.get("retired") != record["attempts"] - len(remaining)
            ):
                raise RuntimeError(
                    "administrative closure disagrees with its parent or custody ledger"
                )
        previous, parent = record, revision
    return root, previous


def _recovery_binding(record):
    """Inspect, never mint, private launcher identity and key. Never publish either."""
    if _existing_instance(REPO) != record["custodian"]:
        return "other checkout"
    try:
        if hashlib.sha256(_terminal_key()).hexdigest() == record["custody_key"]:
            return "original checkout and key"
    except RuntimeError:
        pass
    return "original checkout without matching key"


def pulse_recover(tag, close_head=None, *, attempt=None, handle=None, repo=None):
    """Diagnose without taking custody. Only the owner-granted run revision may be closed."""
    if not re.fullmatch(r"[0-9]{8}T[0-9]{6}Z-[0-9a-f]{6}", tag):
        raise ValueError("supply the exact pulse tag")
    head, _ = read_ref(RUN_PREFIX + tag, "run.json")
    if not head:
        raise RuntimeError(f"no run record for {tag}")
    root, record = _recovery_lineage(tag, head)
    state = record.get("state")
    total, started, raw, blocked = (
        record.get(k) for k in ("attempts", "started", "unarchived", "blocked")
    )
    if (
        state not in ("active", "draining", "stopped")
        or any(k not in record for k in COUNTS)
        or raw != started
        or any(
            v is not None and (type(v) is not int or not 0 <= v <= total)
            for v in (started, raw, blocked)
        )
        or (blocked is not None and started is not None and blocked > started)
    ):
        raise RuntimeError("malformed pulse state or custody counts")
    registry, pointer = read_ref(FLUX_POINTER, "flux.json")
    members = _registered_recruiting(pointer)
    registered = tag in members
    if registered and members[tag] != record:
        raise RuntimeError("run changed during registry read; repeat diagnosis")
    outstanding = [
        n for n, peer in enumerate(record["terminal_peers"], 1) if "evidence" not in peer
    ]
    receipts = total - len(outstanding)
    current_time = now()
    expired = current_time >= _parse_time(record["custody_deadline"])
    report = {
        "tag": tag,
        "head": head,
        "root": root,
        "state": state,
        "registered": registered,
        "unfinished_member": registered and state != "stopped",
        "registry_head": registry,
        "custody_deadline": record["custody_deadline"],
        "deadline": record["deadline"],
        "expired": expired,
        "local_binding": _recovery_binding(record),
        "attempts": total,
        "started": started,
        "archived": record["archived"],
        "unarchived": raw,
        "blocked": blocked,
        "retired": receipts,
        "outstanding": len(outstanding),
        "outstanding_attempts": outstanding,
        "native_headroom": None,
        "charges": [
            {
                "attempt": n,
                "instance": peer["instance"],
                "handle_digest": peer["handle_digest"],
                "receipt": peer.get("evidence"),
                "retired_at": peer.get("retired_at"),
            }
            for n, peer in enumerate(record["terminal_peers"], 1)
        ],
    }
    if any(value is not None for value in (attempt, handle, repo)):
        if (
            close_head is not None
            or report["local_binding"] != "original checkout and key"
            or not handle
            or not repo
            or attempt is None
            or not 1 <= attempt <= total
        ):
            raise RuntimeError(
                "checking a clone requires its original launcher, key, attempt, handle and checkout"
            )
        path, instance = _peer_checkout(repo, readonly=True)
        digest = _handle_digest(tag, record, handle)
        _bind_clone(path, tag, attempt, digest)
        peer = record["terminal_peers"][attempt - 1]
        if instance != peer["instance"] or digest != peer["handle_digest"]:
            raise RuntimeError("private checkout or handle does not match the charged attempt")
        report["verified_clone_attempt"] = attempt
    if close_head is None:
        return report
    if (
        state == "stopped"
        and record.get("administrative_closure", {}).get("source_head") == close_head
    ):
        return report  # acknowledged late or delivered twice
    if close_head != head or state == "stopped":
        raise RuntimeError("stale run head or already final; repeat diagnosis")
    if not expired:
        raise RuntimeError(
            f"original custody deadline {record['custody_deadline']} has not elapsed"
        )
    orphan = not registered and head == root and total == 0
    if not orphan and not (registered and state == "draining" and record["phase"] == "barrier"):
        raise RuntimeError(
            "requires a sealed registered draining pulse or its exact unregistered birth"
        )
    if receipts and started is not None and receipts > started:
        raise RuntimeError(
            "receipt count exceeds recorded starts; custody counts need reconciliation"
        )
    unknown = fetch_master()
    if unknown:
        raise RuntimeError(unknown)
    rc, master = git("rev-parse", "refs/remotes/origin/master")
    if rc:
        raise RuntimeError("cannot pin the owner authorisation")
    rc, card = git("show", f"{master}:frontier/claims/pulse-reconnect-drain-recovery.toml")
    if rc or tomllib.loads(card).get("expired_pulse_closure") != f"{tag}@{head}":
        raise RuntimeError(
            "no matching owner authorisation on current master for this tag and head"
        )
    starts = "unknown" if started is None else str(started)
    summary = (
        f"expired pulse administratively closed: {total} charged, {starts} recorded starts, "
        f"0 native archives, {receipts} verified terminal retirements, {len(outstanding)} "
        "outstanding custody; native headroom unknown"
    )
    record.update(
        state="stopped",
        updated_at=stamp(current_time),
        reason=summary,
        administrative_closure={
            "source_head": head,
            "authority_master": master,
            "root": root,
            "registry_head": registry,
            "retired": receipts,
            "outstanding": len(outstanding),
            "outstanding_attempts": outstanding,
        },
    )
    _pulse_write(tag, head, record, summary)
    return pulse_recover(tag)  # read the durable result, including its exact new head


def pulse_open(
    tag,
    generation,
    unarchived,
    unhanded,
    uncertain,
    spare,
    *,
    headroom=None,
    arrivals=None,
    transfers=0,
    independent_runs=(),
    outstanding=None,
):
    """Pass the barrier and open the next generation, by compare-and-swap. No other path opens one.

    Every observation is the custodian's fresh native count; None is unknown and admits nobody.
    A satisfied barrier with no takeable work finishes the run early rather than admitting.
    """
    unknown = fetch_master()
    if unknown:
        sys.exit(f"not opened; admit nobody: {unknown}")
    sha, data = _mine(tag)
    t = now()
    stops, pauses, values = _pulse_gates(tag, data, t)
    if pauses:
        sys.exit("not opened; admit nobody (pause, not a stop):\n- " + "\n- ".join(pauses))
    gens, wave, max_attempts = _pulse_limits(data, values)
    current = data.get("generation", 0)
    if generation != current + 1:
        sys.exit(
            f"not opened: generation {generation} requested, but the record is at generation "
            f"{current}; a duplicate or stale wakeup opens nothing"
        )
    if data.get("phase") != "barrier":
        sys.exit(f"not opened: generation {current} is still admitting; seal it first")
    if current >= gens:
        stops.append(f"{current} of {gens} generation(s) complete")
    if stops:
        return _pulse_drain(tag, sha, data, "; ".join(stops))
    seen = {"unarchived": unarchived, "unhanded": unhanded, "uncertain": uncertain, "spare": spare}
    terminal = data.get("custody_mode") == "terminal"
    recovered = None
    if terminal:
        retirement, recovered = _terminal_barrier(data, unarchived, outstanding, headroom)
        seen.update(outstanding=outstanding)
    blocked = [f"{k} is unknown" for k, v in seen.items() if v is None]
    blocked += [
        f"{k} {v} is not 0"
        for k, v in seen.items()
        if k != "spare" and not (terminal and k == "unarchived") and isinstance(v, int) and v != 0
    ]
    others, concurrent = _pulse_other_runs(tag, data, independent_runs, headroom, arrivals)
    blocked += [f"prior custody unfinished: {o}" for o in others]
    spare, limits = _pulse_capacity(concurrent, spare, headroom, arrivals, transfers)
    blocked.extend(limits)
    if terminal:
        blocked.extend(retirement)
        if recovered is not None and spare is not None:
            spare = min(spare, recovered)
        seen["recovered"] = recovered
    seen.update(headroom=headroom, arrivals=arrivals, transfers=transfers)
    ws = workstation_barrier()
    if ws["state"] == "unknown":
        blocked.append(f"workstation barrier unknown: {ws['reason']}")
    elif ws["outstanding"]:
        pins = ", ".join(f"{r}@{p[:12]}" for r, p in ws["outstanding"])
        blocked.append(f"workstation barrier: outstanding exact pin(s) {pins}")
    if blocked:
        sys.exit(
            f"not opened; generation {generation} waits at the barrier:\n- " + "\n- ".join(blocked)
        )
    if spare == 0:
        return _pulse_drain(tag, sha, data, "barrier clear but no independently takeable work")
    planned = min(wave, spare, max_attempts - data.get("attempts", 0))
    if planned <= 0:
        return _pulse_drain(tag, sha, data, f"no admissible start (wave size {wave})")
    _, master = git("rev-parse", "refs/remotes/origin/master")
    gens_list = data.setdefault("generations", [])
    if gens_list:
        gens_list[-1].setdefault("closed_at", stamp(t))
    gens_list.append(
        {
            "n": generation,
            "opened_at": stamp(t),
            "master": master,
            "planned": planned,
            "charged": 0,
            "barrier": {**seen, "workstation": ws["reason"], "concurrent": concurrent},
            "observed_pins": [[r, p] for r, p in ws["evidenced"]],
            "held": ws["held"],
            "orphan_tags": len(ws["orphans"]),
        }
    )
    data.update(
        generation=generation,
        phase="admitting",
        updated_at=stamp(t),
        reason=f"generation {generation} open: up to {planned} start(s)",
    )
    _pulse_write(tag, sha, data, f"open generation {generation}")
    print(
        f"generation {generation} of {gens} open at master {master[:12]}: up to {planned} start(s). "
        f"Charge each with `swarm.py run charge {tag} --generation {generation} --attempt N` before creating it, told only `take one`; "
        "no refill within the generation"
    )
    if ws["held"]:
        print(f"held recipes, excluded from the barrier: {', '.join(ws['held'])}")


def pulse_charge(tag, sha, data, generation, attempt, spare, obs, independent_runs):
    """One attempt inside the open generation; the generation seals itself when it is spent."""
    t = now()
    stops, pauses, values = _pulse_gates(tag, data, t)
    gens, wave, max_attempts = _pulse_limits(data, values)
    refused = pauses + stops
    gen = (data.get("generations") or [{}])[-1]
    if data.get("phase") != "admitting":
        refused.append(f"generation {data.get('generation')} is not admitting (no refill)")
    elif gen.get("charged", 0) >= gen.get("planned", 0):
        refused.append(
            f"generation {gen.get('n')} spent {gen.get('charged')} of {gen.get('planned')}"
        )
    if data.get("generation", 0) > gens or gen.get("charged", 0) >= wave:
        refused.append("current generation or wave ceiling reached")
    if (generation, attempt) != (data.get("generation"), data.get("attempts", 0) + 1):
        refused.append("stale or missing --generation and --attempt; no retry")
    if not refused:
        blocking, concurrent = _pulse_other_runs(
            tag, data, independent_runs, obs.get("headroom"), obs.get("arrivals")
        )
        refused.extend(blocking)
        available, why = _pulse_capacity(
            concurrent, spare, obs.get("headroom"), obs.get("arrivals"), obs.get("transfers", 0)
        )
        refused.extend(why)
        if available == 0 and not why:
            refused.append("no independently takeable work")
    if refused:
        sys.exit("not charged; admit nobody:\n- " + "\n- ".join(refused))
    if data.get("custody_mode") == "terminal":
        if obs.get("headroom") is None or obs["headroom"] <= 0:
            raise RuntimeError("terminal pulse charges require fresh positive native headroom")
        handle = obs.get("peer")
        if not handle or not re.fullmatch(r"[a-zA-Z0-9_./-]{1,160}", handle):
            raise ValueError("charge needs the intended fresh native --peer handle")
        path, instance = _peer_checkout(obs.get("repo"))
        digest = _handle_digest(tag, data, handle)
        if any(peer["handle_digest"] == digest for peer in data["terminal_peers"]):
            raise RuntimeError("native handle already charged")
        _bind_clone(path, tag, attempt, digest, create=True)
        data["terminal_peers"].append({"handle_digest": digest, "instance": instance})
    data["attempts"] = data.get("attempts", 0) + 1
    gen["charged"] = gen.get("charged", 0) + 1
    if gen["charged"] >= gen["planned"]:
        data["phase"] = "barrier"
        gen["sealed"] = "spent"
    data.update(updated_at=stamp(t), reason=f"charged attempt {data['attempts']}")
    _validate_pulse_ledger(tag, data)
    _pulse_write(tag, sha, data, f"charge {data['attempts']}")
    print(
        f"charged attempt {data['attempts']} of {max_attempts} (generation {gen['n']}: "
        f"{gen['charged']} of {gen['planned']}): create exactly one sibling now, told only "
        "`take one`; on refusal or doubt, seal or drain (never refund or retry)"
    )


def pulse_seal(tag, reason):
    """End the open generation's admission early (a harness refusal, doubt): no refill after."""
    sha, data = _mine(tag)
    if (
        data.get("mode") != "pulse"
        or data.get("state") == "stopped"
        or data.get("phase") != "admitting"
    ):
        sys.exit(f"nothing to seal: run {tag} is not a pulse run with an admitting generation")
    gen = data["generations"][-1]
    gen["sealed"] = reason
    data.update(
        phase="barrier", reason=f"generation {gen['n']} sealed: {reason}", updated_at=stamp(now())
    )
    _pulse_write(tag, sha, data, f"seal generation {gen['n']}")
    print(
        f"run {tag}: generation {gen['n']} sealed at {gen['charged']} of {gen['planned']} ({reason})"
    )


def pulse_words(d):
    """' generation G/N (phase)' for a pulse record, else ''."""
    if d.get("mode") != "pulse":
        return ""
    return f" generation {d.get('generation')}/{(d.get('bounds') or {}).get('generations')} ({d.get('phase')})"


def pulse_barrier(
    tag,
    independent_runs=(),
    spare=None,
    headroom=None,
    arrivals=None,
    transfers=0,
    *,
    unarchived=None,
    outstanding=None,
    unhanded=None,
    uncertain=None,
):
    """Read-only: the run's position and the shared parts of the next barrier. Changes nothing."""
    unknown = fetch_master()
    if unknown:
        print(f"barrier unknown: {unknown}")
        return 1
    _, data = _mine(tag, readonly=True)
    values, _ = settings()
    gens, wave, attempts = _pulse_limits(data, values)
    print(
        f"run {tag}: {data.get('state')}, generation {data.get('generation')} of {gens} "
        f"({data.get('phase')}), attempts {data.get('attempts')} of {attempts}; recruitment cutoff "
        f"{data.get('deadline')}, custody deadline {data.get('custody_deadline')}"
    )
    _, ptr = read_ref(FLUX_POINTER, "flux.json")
    if tag not in _recruiting_tags(ptr):
        print("- run is not registered for recruitment")
        return 1
    others, concurrent = _pulse_other_runs(tag, data, independent_runs, headroom, arrivals)
    for other in others:
        print(f"- prior custody unfinished: {other}")
    for other in concurrent:
        print(f"- independent custody: {other}")
    limits = []
    if concurrent or any(value is not None for value in (spare, headroom, arrivals)):
        available, limits = _pulse_capacity(concurrent, spare, headroom, arrivals, transfers)
        for reason in limits:
            print(f"- shared admission: {reason}")
        if not limits:
            print(f"- shared admission: {available} available")
    ws = workstation_barrier()
    print(f"- workstation: {ws['state']} ({ws['reason']}); physical state unknown")
    for r, p in ws["outstanding"]:
        print(f"  - outstanding: {r} @ {p}")
    if ws["held"]:
        print(f"  - held, excluded: {', '.join(ws['held'])}")
    if data.get("custody_mode") == "terminal":
        reasons, recovered = _terminal_barrier(data, unarchived, outstanding, headroom)
        reasons += [
            f"{key} must be observed zero"
            for key, value in (("unhanded", unhanded), ("uncertain", uncertain))
            if value != 0
        ]
        if arrivals is None or spare is None:
            reasons.append("fresh eligible supply and pending arrivals required")
        limits.extend(reasons)
        retired = sum("evidence" in p for p in data["terminal_peers"])
        print(
            f"- native archives 0; verified terminal retirements {retired}; "
            f"observed recovered capacity {recovered}"
        )
        for reason in reasons:
            print(f"- {reason}")
    else:
        print(
            "- sessions: fresh unarchived, unhanded and uncertain counts must each be 0, "
            "and spare work known, for `run open`"
        )
    return 0 if ws["state"] == "clear" and not others and not limits else 1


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


def incident_snapshot():
    """One guarded off-master record surface; failed reads are not empty state."""
    sha, data = read_ref(INCIDENT_REF, "incidents.json")
    if data is None and not sha:
        return sha, {}
    if not isinstance(data, dict) or any(
        not isinstance(body, str) or not INCIDENT_NAME.fullmatch(name.removeprefix("review-"))
        for name, body in data.items()
    ):
        raise RuntimeError("malformed incident snapshot; shared state unknown")
    return sha, data


def record_incident(path):
    """Append an immutable report or receipt, with no PR or claim."""
    name = path.name
    if not INCIDENT_NAME.fullmatch(name.removeprefix("review-")):
        raise ValueError("invalid incident filename")
    body = path.read_text(encoding="utf-8")
    fm = front_matter(body) or {}
    if not re.sub(r"^---\n.*?\n---\n", "", body, count=1, flags=re.S).strip():
        raise ValueError("incident needs front matter and nonempty explanation")
    sha, data = incident_snapshot()
    if name.startswith("review-"):
        report = name[7:]
        if fm.get("report") != report or fm.get("disposition") not in DISPOSITIONS:
            raise ValueError("invalid incident receipt")
        if report not in data and git("show", f"origin/master:frontier/incidents/{report}")[0]:
            raise ValueError("receipt needs an existing published report")
    elif not all(fm.get(k) for k in ("kind", "by", "operation")):
        raise ValueError("incident needs kind, by and operation")
    rc, _ = git("show", f"origin/master:frontier/incidents/{name}")
    if rc == 0:
        raise ValueError("incident name already on master; do not duplicate it")
    if name in data:
        if data[name] == body:
            print(f"already published: {name}")
            return 0
        raise ValueError("immutable incident name already published")
    ok, why = write_ref(
        INCIDENT_REF,
        "incidents.json",
        {**data, name: body},
        sha,
        f"record incident {name}",
    )
    print(f"published: {name}" if ok else f"incident NOT published: {why}")
    return 0 if ok else 1


def incidents(root=ROOT, remote=None):
    """(reports, problems). Each report: name, kind, reviewed."""
    d = root / "incidents"
    reports, problems, receipts = [], [], {}
    records = {}
    for p in sorted(d.iterdir()) if d.is_dir() else []:
        if (
            p.name != "README.md"
            and not p.name.startswith(".")
            and (p.is_dir() or p.suffix != ".md")
        ):
            problems.append(f"incidents/{p.name}: not read; a report is incidents/<name>.md")
    for p in sorted(d.glob("*.md")):
        if p.name != "README.md":
            records[p.name] = read_text(p)
    conflicts = set()
    for name, body in (remote or {}).items():
        if name in records and records[name] != body:
            problems.append(f"incidents/{name}: conflicting local and remote records")
            # A conflicting receipt cannot extinguish pressure.
            records[name] = None
            conflicts.add(name)
        else:
            records[name] = body
    for name in sorted(records):
        if not name.startswith("review-"):
            continue
        text = records[name]
        if text is None:
            problems.append(f"incidents/{name}: not readable as UTF-8")
            continue
        fm = front_matter(text)
        body = re.sub(r"^---\n.*?\n---\n", "", text, count=1, flags=re.S).strip()
        if (
            not fm
            or fm.get("disposition") not in DISPOSITIONS
            or fm.get("report") != name[7:]
            or not body
        ):
            problems.append(
                f"incidents/{name}: a receipt names its report exactly (report: {name[7:]}), "
                f"gives a disposition in {sorted(DISPOSITIONS)} and an explanation; "
                "the observation stays unreviewed"
            )
            continue
        if fm["report"] not in records:
            problems.append(
                f"incidents/{name}: no report {fm['report']} beside it (orphan receipt)"
            )
            continue
        if fm["report"] not in conflicts:
            receipts[fm["report"]] = fm["disposition"]
    for name in sorted(records):
        if name.startswith("review-"):
            continue
        text = records[name]
        if text is None:
            problems.append(
                f"incidents/{name}: not readable as UTF-8; it stays an unreviewed observation"
            )
        fm = front_matter(text or "") or {}
        if not INCIDENT_NAME.fullmatch(name) and name not in receipts:
            problems.append(f"incidents/{name}: name it YYYY-MM-DDTHHMMSSZ-<hex>.md")
        if not fm.get("kind") and name not in receipts:
            problems.append(f"incidents/{name}: front matter needs kind, by and operation")
        reports.append(
            {"name": name, "kind": fm.get("kind", "unknown"), "reviewed": receipts.get(name)}
        )
    return reports, problems


def incident_lines(root=ROOT):
    try:
        _, remote = incident_snapshot()
    except (RuntimeError, ValueError) as exc:
        remote = {}
        unavailable = [f"- incidents off-master unavailable (not absent): {exc}"]
    else:
        unavailable = []
    reports, problems = incidents(root, remote)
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
    return out + [f"- illegible: {p}" for p in problems] + unavailable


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
    if rc:
        print("departure: UNKNOWN (local refs unreadable)")
        return 1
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
        if rc or rc_h != 1:
            print("departure: UNKNOWN (HEAD unreadable)")
            return 1
        detached = unique_count(head)
        if detached is None:
            print("departure: UNKNOWN (detached history unreadable)")
            return 1
        if detached == 0:
            detached = None
    rc_status, status = git("status", "--porcelain", "--untracked-files=all")
    rc_stash, stash = git("stash", "list")
    rc_wt, wt = git("worktree", "list", "--porcelain")
    if rc_status or rc_stash or rc_wt:
        print("departure: UNKNOWN (checkout status, stash or worktrees unreadable)")
        return 1
    changed = len(status.splitlines())
    stashes = len(stash.splitlines())
    worktrees = sum(line.startswith("worktree ") for line in wt.splitlines())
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
    try:
        incident_head, incident_data = incident_snapshot()
        incident_base = (cur or {}).get("incidents_reviewed_through", "")
        previous = {}
        if incident_base:
            if (
                not incident_head
                or git("merge-base", "--is-ancestor", incident_base, incident_head)[0]
            ):
                raise RuntimeError("incident feedback cursor is not an ancestor")
            rc, previous_body = git("show", f"{incident_base}:incidents.json")
            if rc:
                raise RuntimeError("cannot read incident feedback cursor")
            previous = json.loads(previous_body)
            if not isinstance(previous, dict) or any(
                incident_data.get(name) != body for name, body in previous.items()
            ):
                raise RuntimeError("incident history changed")
    except (RuntimeError, ValueError) as exc:
        sys.exit(f"{exc}; cursor unchanged")
    base = (cur or {}).get("reviewed_through")
    if not base and init:
        ok, msg = write_ref(
            FEEDBACK_REF,
            "feedback.json",
            {"reviewed_through": head, "incidents_reviewed_through": incident_head},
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
    for name in sorted(incident_data.keys() - previous.keys()):
        fm = front_matter(incident_data[name]) or {}
        print(f"- swarm/incidents:{name}: incident {fm.get('kind', fm.get('disposition', '?'))}")
    if advance:
        ok, msg = write_ref(
            FEEDBACK_REF,
            "feedback.json",
            {"reviewed_through": head, "incidents_reviewed_through": incident_head},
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


def retain_rebinds(claims, deltas, ref="origin/master"):
    """{(claim, fingerprint)}: retain receipts bound to the obligation their own change landed.

    A receipt names the fingerprint its author computed, which can miss the obligation the same
    change wrote (computed before the edit, on an older base, or mistyped), so the unchanged
    retained claim re-attracts consolidation. Where the commit that added the receipt on `ref`
    also edited the claim's card, the receipt binds to the claim's fingerprint at that commit
    (successor statuses as they stood then). A later change to the obligation still differs
    from it and re-attracts. Empty on shallow or unreadable history: names stay as written."""
    rc, shallow = git("rev-parse", "--is-shallow-repository")
    if rc or shallow == "true":
        return set()
    by_id = {c["id"]: c for c in claims}
    stale = [
        d
        for d in deltas
        if d.get("retain")
        and d["claim"] in by_id
        and d["retain"] != fingerprint(by_id[d["claim"]], claims)
    ]
    if not stale:
        return set()
    rc, log = git(
        "log",
        ref,
        "--first-parent",
        "--diff-filter=A",
        "--format=@%H",
        "--name-only",
        "--",
        "frontier/deltas",
    )
    if rc:
        return set()
    added, sha = {}, None
    for line in log.splitlines():
        if line.startswith("@"):
            sha = line[1:]
        elif line.endswith(".md"):
            added.setdefault(pathlib.Path(line).name, sha)
    wants, plan = [], []
    for d in stale:
        a = added.get(d["name"])
        if not a:
            continue
        c = by_id[d["claim"]]
        ids = [d["claim"]] + [o["id"] for o in successors(c, claims)]
        plan.append((d["claim"], a, ids))
        wants += [f"{a}^:frontier/claims/{d['claim']}.toml"]
        wants += [f"{a}:frontier/claims/{i}.toml" for i in ids]
    blobs = _cat_blobs(wants)
    out = set()
    for cid, a, ids in plan:
        own = blobs.get(f"{a}:frontier/claims/{cid}.toml")
        if own is None or own == blobs.get(f"{a}^:frontier/claims/{cid}.toml"):
            continue  # the receipt's change did not edit the card: its name stands as written
        then = []
        try:
            for i in ids:  # a successor added later is absent then, so live now it differs
                body = blobs.get(f"{a}:frontier/claims/{i}.toml")
                if body is not None:
                    then.append({**tomllib.loads(body), "id": i})
        except tomllib.TOMLDecodeError:
            continue  # unreadable then: fail closed, the name stands as written
        out.add((cid, fingerprint(then[0], then)))
    return out


def _cat_blobs(specs):
    """{rev:path: text} for those that exist, read in one `git cat-file --batch`."""
    if not specs:
        return {}
    r = subprocess.run(
        ["git", "-C", str(REPO), "cat-file", "--batch"],
        input="\n".join(specs).encode() + b"\n",
        capture_output=True,
    )
    if r.returncode:
        return {}
    out, buf, pos = {}, r.stdout, 0
    for spec in specs:
        nl = buf.index(b"\n", pos)
        head = buf[pos:nl].split()
        pos = nl + 1
        if len(head) == 3 and head[1] == b"blob":
            size = int(head[2])
            out[spec] = buf[pos : pos + size].decode("utf-8", "replace")
            pos += size + 1
    return out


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
    rebound=(),
):
    """(overview lines, candidates). Pure: the caller gathers claims, deltas, holds and history.

    `rebound` holds (claim, fingerprint) retentions bound from history (`retain_rebinds`)."""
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
    retained = {(d["claim"], d["retain"]) for d in deltas if d.get("retain")} | set(rebound)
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
            # A Retain line at the current fingerprint quiets this automatic reason too (SWARM.md).
            and (c["id"], fingerprint(c, claims)) not in retained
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


# Standing-instruction context budget (frontier/SWARM.md, "Read by operation"). The
# declaration names each instruction node (a file or one heading's section), the conditions
# under which it applies (empty: always) and its mandatory imports; each scenario names its
# conditions, mandatory roots and word budget. The measure is the deduplicated transitive
# mandatory read set in cheap deterministic units (UTF-8 bytes, whitespace words): document
# size, never observed model tokens or actual reads. Pressure is derived and read-only.
APPLICABILITY = "swarm-procedures/applicability.toml"
DUPLICATE_MIN_WORDS = 25


def _heading_slug(text):
    text = re.sub(r"[`*_]", "", text).strip().lower()
    return re.sub(r"[^\w\- ]", "", text).replace(" ", "-")


def _section(text, anchor):
    """Return one heading's section of a Markdown text.

    The section runs from the heading whose GitHub slug is `anchor` to the next heading at
    its level or above; None when no heading has that slug.
    """
    lines, start, level, seen = text.split("\n"), None, 0, {}
    for i, line in enumerate(lines):
        m = re.match(r"(#+) (.*)", line)
        if not m:
            continue
        if start is not None and len(m.group(1)) <= level:
            return "\n".join(lines[start:i])
        slug = _heading_slug(m.group(2))
        n = seen.get(slug, 0)
        seen[slug] = n + 1
        if start is None and (slug if n == 0 else f"{slug}-{n}") == anchor:
            start, level = i, len(m.group(1))
    return None if start is None else "\n".join(lines[start:])


def _paragraphs(text):
    return [p.strip() for p in re.split(r"\n\s*\n", text) if p.strip()]


def instruction_context(declaration, read):
    """Each scenario's mandatory read closure, its size and its pressures.

    `declaration` is the parsed applicability table; `read(path)` returns a file's text or
    None. Returns {"scenarios": [...], "unknown": [...]}. A malformed declaration, missing
    file or section, unknown node or import cycle makes the affected scenario `unknown`:
    visible, never in budget and never a pressure that implies a remedy is eligible.
    """
    unknown = []
    nodes = declaration.get("nodes")
    scenarios = declaration.get("scenarios")
    if (
        declaration.get("version") != 1
        or not isinstance(nodes, dict)
        or not isinstance(scenarios, list)
    ):
        return {
            "scenarios": [],
            "unknown": ["declaration: version 1 with [nodes] and [[scenarios]] required"],
        }
    texts, node_problem = {}, {}
    for nid, node in nodes.items():
        if not isinstance(node, dict) or not isinstance(node.get("path"), str):
            node_problem[nid] = "malformed node (path required)"
            continue
        when, imports = node.get("when", []), node.get("imports", [])
        if not (
            isinstance(when, list)
            and all(isinstance(w, str) for w in when)
            and isinstance(imports, list)
            and all(isinstance(i, str) for i in imports)
        ):
            node_problem[nid] = "malformed `when` or `imports`"
            continue
        body = read(node["path"])
        if body is None:
            node_problem[nid] = f"missing source {node['path']}"
            continue
        if node.get("section") is not None:
            body = _section(body, node["section"])
            if body is None:
                node_problem[nid] = f"missing section {node['path']}#{node['section']}"
                continue
        texts[nid] = body
    out = []
    for sc in scenarios:
        sid = sc.get("id") if isinstance(sc, dict) else None
        conds, roots, budget = (
            (sc.get("conditions", []), sc.get("roots"), sc.get("budget_words"))
            if sid
            else (None, None, None)
        )
        if not (
            isinstance(sid, str)
            and isinstance(conds, list)
            and isinstance(roots, list)
            and roots
            and isinstance(budget, int)
            and budget > 0
        ):
            unknown.append(
                f"scenario {sid!r}: id, conditions, non-empty roots and a positive budget_words required"
            )
            continue
        closure, problems, state = [], [], {}

        def visit(nid, trail):
            if state.get(nid) == "done":
                return
            if nid in trail:
                problems.append("import cycle " + " -> ".join(trail + [nid]))
                return
            if nid not in nodes:
                problems.append(
                    f"unknown node {nid!r}" + (f" (imported by {trail[-1]})" if trail else "")
                )
                return
            if nid in node_problem:
                problems.append(f"{nid}: {node_problem[nid]}")
                return
            for child in nodes[nid].get("imports", []):
                visit(child, trail + [nid])
            state[nid] = "done"
            closure.append(nid)

        for root in roots:
            visit(root, [])
        rec = {"id": sid, "conditions": conds, "budget_words": budget, "closure": closure}
        if problems:
            rec.update(state="unknown", problems=problems)
            out.append(rec)
            continue
        units, owners = {}, {}
        for nid in closure:
            path = nodes[nid]["path"]
            for para in _paragraphs(texts[nid]):
                # One physical paragraph counts once however many nodes include it.
                units.setdefault((path, para), nid)
        for (path, para), nid in units.items():
            owners.setdefault(" ".join(para.split()), set()).add((path, nid))
        words = sum(len(p.split()) for _, p in units)
        size = sum(len(p.encode()) for _, p in units)
        pressures = []
        for nid in closure:
            when = nodes[nid].get("when", [])
            if when and not set(when) & set(conds):
                pressures.append(
                    f"irrelevant mandatory: {nid} applies only when "
                    f"{' or '.join(when)}, not to {sid}"
                )
        for para, where in sorted(owners.items()):
            if len(where) > 1 and len(para.split()) >= DUPLICATE_MIN_WORDS:
                pressures.append(
                    "duplicated rule in "
                    + ", ".join(sorted(n for _, n in where))
                    + f": {para[:60]!r}"
                )
        if words > budget:
            pressures.append(
                f"over budget: {words} words > {budget} without a reviewed budget change"
            )
        rec.update(
            state="pressure" if pressures else "ok", words=words, bytes=size, pressures=pressures
        )
        out.append(rec)
    return {"scenarios": out, "unknown": unknown}


def instruction_context_at(rev=None, declaration_path=None):
    """instruction_context over the working tree, or over git revision `rev`."""

    def read(rel):
        if rev is None:
            p = REPO / rel
            return p.read_text() if p.is_file() else None
        r = subprocess.run(
            ["git", "-C", str(REPO), "show", f"{rev}:{rel}"], capture_output=True, text=True
        )
        return r.stdout if r.returncode == 0 else None

    rel = declaration_path or f"frontier/{APPLICABILITY}"
    # An explicit declaration file is read from the working tree, even with --rev.
    raw = (
        read(rel)
        if declaration_path is None
        else (
            pathlib.Path(declaration_path).read_text()
            if pathlib.Path(declaration_path).is_file()
            else None
        )
    )
    if raw is None:
        return {"scenarios": [], "unknown": [f"declaration {rel} unreadable"]}
    try:
        declaration = tomllib.loads(raw)
    except tomllib.TOMLDecodeError as exc:
        return {"scenarios": [], "unknown": [f"declaration {rel} malformed: {exc}"]}
    return instruction_context(declaration, read)


CONTEXT_REMEDY = (
    "restore conditional applicability in frontier/"
    + APPLICABILITY
    + " (or the routing it declares), retire the redundancy, or review a justified "
    "budget change, through ordinary claim and integration of the owning paths"
)


def instruction_context_lines(report, *, quiet_when_ok=False):
    """Display lines; with quiet_when_ok, nothing at all while every scenario is in budget."""
    bad = [s for s in report["scenarios"] if s["state"] != "ok"]
    if quiet_when_ok and not bad and not report["unknown"]:
        return []
    lines = []
    for s in report["scenarios"]:
        if s["state"] == "unknown":
            lines.append(f"- UNKNOWN {s['id']}: " + "; ".join(s["problems"]))
        elif not quiet_when_ok or s["state"] != "ok":
            lines.append(
                f"- {s['id']}: {s['words']} words, {s['bytes']} bytes "
                f"(budget {s['budget_words']}) {s['state']}"
            )
            lines.extend(f"    {p}" for p in s["pressures"])
    lines.extend(f"- UNKNOWN {u}" for u in report["unknown"])
    if bad or report["unknown"]:
        lines.append(f"- remedy: {CONTEXT_REMEDY}. Unknown is not in budget and is not a waiver.")
    return lines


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
        print("pulse: " + ", ".join(f"{k[6:]} {values.get(k)}" for k in PULSE_INTS))
        state, words = tempo(values)
        print(words or "open: no quiet time set")
        for p in problems:
            print(f"- {p}")
        return 1 if problems else 0
    if cmd == "incidents":
        if len(argv) == 4 and argv[2] == "record":
            unknown = fetch_master()
            if unknown:
                raise RuntimeError(unknown)
            return record_incident(pathlib.Path(argv[3]))
        if len(argv) == 4 and argv[2] == "show":
            _, records = incident_snapshot()
            if argv[3] not in records:
                raise ValueError("no such off-master incident")
            print(records[argv[3]], end="")
            return 0
        if len(argv) != 2:
            raise ValueError("invalid incidents command")
        lines = incident_lines()
        print("\n".join(lines) or "- no unreviewed incidents")
        return int(any("unavailable (not absent)" in line for line in lines))
    if cmd == "runs":
        history = runs()
        views = {v["tag"]: v for v in stopped_run_views(history)}
        for tag, _, d in history:
            print(
                f"{tag}: {d.get('mode')} {d.get('state')}{pulse_words(d)}, attempts {d.get('attempts')}, "
                + ", ".join(f"{k} {d.get(k)}" for k in COUNTS)
                + f"; {d.get('reason')} ({d.get('updated_at')})"
            )
            if tag in views:
                print(f"  now: {view_words(views[tag])}")
        return int(any(v["problems"] for v in views.values()))
    if cmd == "dispositions":
        views = stopped_run_views()
        for v in views:
            print(f"{v['tag']}: {view_words(v)}")
            for p in v["problems"][1:]:
                print(f"  also: {p}")
        print("\n".join(disposition_lines(views)) or "- no stopped-run dispositions")
        return int(any(v["problems"] for v in views))
    if cmd == "run" and len(argv) > 2:
        sub = argv[2]
        independent_runs = [
            argv[n + 1] for n, word in enumerate(argv) if word == "--independent-run"
        ]
        if sub == "start":
            if opt("--mode") not in MODES:
                sys.exit(f"--mode must be one of {MODES}")
            run_start(
                opt("--mode"),
                num("--requested"),
                opt("--custody"),
                independent_runs=independent_runs,
                headroom=num("--headroom"),
                arrivals=num("--arrivals"),
            )
        elif sub == "recover":
            parser = argparse.ArgumentParser(prog="swarm.py run recover", allow_abbrev=False)
            parser.add_argument("tag")
            parser.add_argument("--close-expired", metavar="FULL_RUN_SHA")
            parser.add_argument("--attempt", type=int)
            parser.add_argument("--peer")
            parser.add_argument("--repo")
            args = parser.parse_args(argv[3:])
            print(
                json.dumps(
                    pulse_recover(
                        args.tag,
                        args.close_expired,
                        attempt=args.attempt,
                        handle=args.peer,
                        repo=args.repo,
                    ),
                    indent=2,
                )
            )
        elif sub == "dispose":
            if len(argv) != 6 or argv[4] != "--file":
                raise ValueError("usage: swarm.py run dispose TAG --file DISPOSITION.json")
            dispose(argv[3], argv[5])
        elif sub == "note":
            run_note(
                argv[3],
                {k: num(f"--{k}") for k in COUNTS},
                opt("--state"),
                opt("--reason", "checkpoint"),
                busy_headroom=num("--busy-headroom"),
                generation=num("--generation"),
            )
        elif sub == "charge":
            obs = {k: num("--" + k.replace("_", "-")) for k in FLOW_OBSERVATIONS}
            obs.update(reliable=num("--reliable"), arrivals=num("--arrivals"), can=opt("--can"))
            obs.update(
                peer=opt("--peer"),
                repo=opt("--repo"),
                headroom=num("--headroom"),
                transfers=num("--transfers") or 0,
            )
            return run_charge(
                argv[3],
                num("--live"),
                num("--spare"),
                obs,
                generation=num("--generation"),
                attempt=num("--attempt"),
                independent_runs=independent_runs,
            )
        elif sub == "open":
            if num("--generation") is None:
                raise ValueError("--generation is required")
            pulse_open(
                argv[3],
                num("--generation"),
                num("--unarchived"),
                num("--unhanded"),
                num("--uncertain"),
                num("--spare"),
                headroom=num("--headroom"),
                arrivals=num("--arrivals"),
                independent_runs=independent_runs,
                transfers=num("--transfers") or 0,
                outstanding=num("--outstanding"),
            )
        elif sub == "retire":
            pulse_retire(
                argv[3],
                num("--attempt"),
                opt("--peer"),
                opt("--repo"),
                opt("--evidence"),
                "--verified-terminal" in argv,
            )
        elif sub == "seal":
            pulse_seal(argv[3], opt("--reason", "sealed by the custodian"))
        elif sub == "barrier":
            return pulse_barrier(
                argv[3],
                independent_runs,
                num("--spare"),
                num("--headroom"),
                num("--arrivals"),
                num("--transfers") or 0,
                unarchived=num("--unarchived"),
                outstanding=num("--outstanding"),
                unhanded=num("--unhanded"),
                uncertain=num("--uncertain"),
            )
        else:
            print(__doc__)
            return 2
        return 0
    if cmd == "flux" and len(argv) > 3 and argv[2] == "replay":
        values, _ = settings(ref=None)  # analysis only: the checkout's ceiling, or --ceiling
        ceiling = num("--ceiling") if opt("--ceiling") else values.get("flux_max_rate")
        if ceiling is None:
            sys.exit("flux_max_rate is unknown; nothing to replay against")
        flags = {opt("--fixed"), opt("--ceiling")} - {None}
        files = [a for a in argv[3:] if not a.startswith("--") and a not in flags]
        for f in files:
            trace = json.loads(pathlib.Path(f).read_text(encoding="utf-8"))
            arms = [("rule", None)] + ([("fixed", num("--fixed"))] if opt("--fixed") else [])
            print(f"{trace['name']} (ceiling {ceiling}, max_live {trace['max_live']})")
            actual = [o.get("admitted") for o in trace["windows"]]
            for arm, fixed in arms:
                rows = replay(trace, ceiling, fixed)
                print(f"  {arm}: total {sum(r[1] for r in rows)}")
                for (t, n, rate, why), a in zip(rows, actual):
                    shown = "" if a is None else f", actual {a}"
                    rr = "" if rate is None else f", rate {rate}"
                    print(f"    {t}: admitted {n}{rr}{shown}; {why}")
        return 0
    if cmd == "regulate":
        return regulate(num("--arrivals"), num("--headroom"), opt("--can"))
    if cmd == "release":
        # The release scope is release_scope.py's read-only projection (one source of truth for
        # the launcher and for peers told `take one within release`); this only forwards to it.
        return _tool("release_scope").main(argv[2:])
    if cmd == "context":
        report = instruction_context_at(opt("--rev"), opt("--declaration"))
        if "--json" in argv:
            print(json.dumps(report, indent=2))
        else:
            print("\n".join(instruction_context_lines(report)))
        return int(any(s["state"] != "ok" for s in report["scenarios"]) or bool(report["unknown"]))
    if cmd == "bootstrap" and len(argv) > 2:
        sub = argv[2]
        t = now()
        if sub == "status":
            return bootstrap_status()
        if sub == "retire":
            return bootstrap_retire(
                argv[3],
                num("--attempt"),
                evidence=opt("--evidence"),
                repo=opt("--repo"),
                instance=opt("--instance"),
                archived="--archived" in argv,
            )
        if sub == "settle":
            tag = argv[3]
            if opt("--outcome") == "retired":
                raise RuntimeError(
                    "retirement is verified, never asserted: use `swarm.py bootstrap retire`"
                )
            return bootstrap_write(
                tag,
                lambda led, me: bootstrap_settle_ledger(
                    led, tag=tag, attempt=num("--attempt"), outcome=opt("--outcome"), custodian=me
                ),
                f"attempt {num('--attempt')} {opt('--outcome')}",
            )
        if sub == "close":
            tag, relieved = argv[3], False
            if "--relieved" in argv:  # verified at this fresh checkpoint, never asserted
                _, led = read_ref(BOOTSTRAP_REF, "bootstrap.json")
                ep = next((e for e in _bootstrap_episodes(led) if e["operation"] == tag), None)
                got = _bootstrap_inputs(tag, ep["root"] if ep else "", opt("--can"))
                relieved = (
                    ep is not None
                    and not isinstance(got, str)
                    and bootstrap_relieved(got["reg"], ep["root"])
                )
                if not relieved:
                    raise RuntimeError("relief not observed at a fresh checkpoint; still open")
            return bootstrap_write(
                tag,
                lambda led, me: bootstrap_close_ledger(
                    led,
                    tag=tag,
                    reason=opt("--reason", "closed"),
                    relieved=relieved,
                    custodian=me,
                    t=t,
                ),
                "closed",
            )
        if opt("--root") is None:
            raise ValueError("--root is required")
        return bootstrap(
            sub,
            opt("--root"),
            participants=num("--participants"),
            headroom=num("--headroom"),
            arrivals=num("--arrivals"),
            lifecycle=opt("--lifecycle"),
            can=opt("--can"),
            charge="--charge" in argv,
            checkpoint="--checkpoint" in argv,
            independent_runs=[
                argv[n + 1] for n, w in enumerate(argv[:-1]) if w == "--independent-run"
            ],
        )
    if cmd == "consolidation":
        claims = [
            {**tomllib.loads(p.read_text(encoding="utf-8")), "id": p.stem}
            for p in sorted((ROOT / "claims").glob("*.toml"))
        ]
        created, resolved = growth_counts()
        added, drifted = history_facts(claims)
        deltas = load_deltas()
        overview, cands = consolidation(
            claims,
            deltas,
            created=created,
            resolved=resolved,
            added_at=added,
            drifted=drifted,
            rebound=retain_rebinds(claims, deltas),
        )
        print("\n".join(consolidation_lines(overview, cands, limit=len(cands) or 1)))
        return 0
    if cmd == "depart":
        target = opt("--repo")
        if target is None:
            return depart(prune="--prune" in argv)
        # A custodian's check of a finished peer's own clone (SWARM.md, "Shared-filesystem
        # runtimes"): the peer's work is the peer's to prune, so --repo is diagnosis only.
        if "--prune" in argv:
            print("departure: --prune refused with --repo; a custodian never deletes a peer's refs")
            return 2
        global REPO
        path = pathlib.Path(target).resolve()
        rc = subprocess.run(
            ["git", "-C", str(path), "rev-parse", "--show-toplevel"], capture_output=True, text=True
        )
        if rc.returncode or pathlib.Path(rc.stdout.strip()).resolve() != path:
            print("departure: UNKNOWN (--repo is not the top of a git checkout; nothing changed)")
            return 1
        REPO = path
        return depart()
    if cmd == "feedback":
        return feedback(advance="--advance" in argv, init="--init" in argv)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
