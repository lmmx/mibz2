"""The frontier: claims, holds, blog cards, deltas, flags and the surface.

    frontier.py brief [--can shell,rust,...] [--rules]  the state; the rule when changed (or --rules)
    frontier.py status                              rewrite frontier/STATUS.md from files and open PRs
    frontier.py check                               validate the frontier's files
    frontier.py news                                list unposted default/experimental ledger changes
    frontier.py claim ID --by AGENT [--hours N]     acquire a hold, atomically, on origin
    frontier.py verify ID --session S               exit 0 iff S holds ID live and no open flag names it
    frontier.py renew ID --session S [--hours N]    extend your hold
    frontier.py release ID --session S              end your hold (after your PR has merged)
    frontier.py take-review ID --pr N --head SHA --by AGENT   transfer submitted reservation
    frontier.py yield-review ID --session S          park an unfinished integration
    frontier.py finish-review ID --pr N --head SHA   recover/release verified merged reservation
    frontier.py cancel-review ID --pr N --head SHA   release a verified closed-unmerged reservation
    frontier.py holds                               list the holds on origin
    frontier.py mark ID --status idea|open|review|done|dropped|blocked [--pr N]   edit a claim's state (goes in your PR)
    frontier.py arrive --as FAMILY [--can a,b] [--state S]   opt in to observational presence
    frontier.py touch [--state S] [--claim ID] [--can a,b] [--force]   refresh it (throttled)
    frontier.py depart                              publish a final departed record
    frontier.py population                          observed instances, apart from reservations

A hold is the branch `hold/<id>` on origin: a chain of commits each carrying `lease.toml`. Taking,
renewing, taking over an expired hold and releasing are all pushes guarded by
`--force-with-lease`, so the remote compares and swaps atomically: of two agents claiming at
once, exactly one succeeds. Nothing deletes a branch (some agents' proxies refuse deletions);
a released hold is a commit saying so.

Presence is optional and observational. `arrive` gives this checkout (per Git worktree) a random
opaque instance id for the participant's lifetime, distinct from any lease session, and publishes
one small `presence.toml` on `presence/<family>/<instance>`: self-declared family, capabilities
(for example `workflow-dispatch` where the harness can dispatch workflows), coarse state
(active, idle, integrating, departed), the current claim, and start and last-seen times. Nothing
else: no lease session, hostname, credential or conversation id. Once arrived, `brief`, `claim`,
`renew`, `release` and the review commands refresh it at most every 15 minutes unless something
changed; no background heartbeat. A record seen within 2 hours is "fresh"; older is "stale or
unknown", never dead or available. Arrival and departure prune at most three records departed for
2 hours or unseen for 7 days, each by compare-and-swap on its exact SHA, so a refresh wins a race.
Presence is untrusted: it never grants, reserves, admits or authorises anything, touches neither
hold/* nor the admission epoch, and a failure never fails the command it rides on.
FRONTIER_PRESENCE=off disables the checkpoint refresh. Standard library only (Python 3.11+); nothing here needs
GitHub Actions.
"""

import argparse
import contextlib
import datetime as dt
import hashlib
import io
import json
import math
import os
import pathlib
import re
import secrets
import shutil
import subprocess
import sys
import tarfile
import tomllib
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
REPO = ROOT.parent
MAX_HOURS = 24.0
VALID_CLAIM_ID_RE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,79}")
DELTA_OUTCOMES = {"done", "partial", "blocked", "dropped"}
KINDS = {
    "probe",
    "build",
    "run",
    "review",
    "write",
    "ops",
    "decision",
    "blog",
    "explore",
    "synthesise",
}
ZONES = {"smooth", "striated"}
STATES = {"idea", "open", "review", "done", "dropped", "blocked"}
STAGES = ["idea", "outline", "draft", "review", "revise", "ready", "published"]
# The blog's admission test (Louis, 27 November 2026): a post tells the world a theoretical
# discovery or an advance in the software. Process narration and negative results alone go in
# the lab notebook (docs/notebook/). One post at a time between outline and ready.
NEWS_KINDS = {"discovery", "advance"}
IN_PROGRESS = ["outline", "draft", "review", "revise", "ready"]
REQUIRED = ["id", "title", "kind", "zone", "needs", "priority", "status", "question", "stop_test"]
DELTA_HEAD = ["claim:", "by:", "outcome:", "evidence:"]
FLAG_HEAD = ["flags:", "invariant:", "by:", "status:"]
DEAD_COLS = ["claim", "verdict", "what it showed", "evidence"]
SURFACE_COLS = ["target", "part", "what", "room_1w", "room_8w", "state", "evidence", "claims"]
WORKSTATION_RE = re.compile(r"\b(?:workstation|i9(?:-\d+[a-z]*)?|workstation-queue)\b", re.IGNORECASE)
RECENT_QUEUE_TAIL = 3
PROVENANCE_RUN_KEYS = ("recipe", "head", "commit")
DELTA_VERDICTS = {
    "probe-pass",
    "ci-pass",
    "diagnostic-pass",
    "adoption-pass",
    "preflight-pass",
    "preflight-fail",
    "recalibration-pass",
    "stop",
    "kill",
    "void",
    "incomplete",
    "not-adopted",
}
RECALIBRATION_PATHS = (
    "src/open.rs",
    "src/open/",
    "src/parallel.rs",
    "src/parallel/",
    "src/bwt.rs",
    "src/block.rs",
    "src/runs.rs",
    "src/runs/",
)
PERFORMANCE_INPUT_PATHS = (
    "src",
    "python",
    "Cargo.toml",
    "Cargo.lock",
    "pyproject.toml",
    "build.rs",
    "examples/ab.rs",
)
NON_PERFORMANCE_PREFIXES = (
    "docs/",
    "frontier/",
    "tests/",
    ".github/",
    ".just/",
    "bench/",
)
NON_PERFORMANCE_EXACT = frozenset(
    {
        "CHANGELOG.md",
        "README.md",
        "CLAUDE.md",
        "AGENTS.md",
        "GEMINI.md",
        "Justfile",
        "LICENSE",
        "SECURITY.md",
    }
)
NON_DEFAULT_LEDGER_STATES = {"experimental", "prototype", "target"}


def _parse_quiet_at(value):
    """Parse an optional timezone-aware ISO-8601 UTC timestamp for `quiet_at`."""
    if value is None or value == "":
        return None
    if isinstance(value, dt.datetime):
        parsed = value
    elif isinstance(value, str):
        try:
            parsed = dt.datetime.fromisoformat(value.strip())
        except ValueError as exc:
            raise ValueError(f"invalid quiet_at timestamp: {value!r}") from exc
    else:
        raise ValueError("quiet_at must be an ISO-8601 timestamp string or datetime")
    if parsed.tzinfo is None:
        raise ValueError("quiet_at must include an explicit timezone offset (e.g. Z or +00:00)")
    return parsed.astimezone(dt.timezone.utc).replace(microsecond=0)


def config(ref=None):
    """Read settings, reservation ceiling, and optional quiet_at from one immutable snapshot."""
    if ref:
        rc, sha = git("rev-parse", "--verify", f"{ref}^{{commit}}")
        if rc or not re.fullmatch(r"[0-9a-f]{40}", sha):
            raise ValueError(f"cannot resolve authoritative configuration at {ref}")

        def read(name):
            ok, body = _git_show_utf8(f"{sha}:frontier/{name}")
            if not ok:
                raise ValueError(f"missing authoritative frontier/{name}")
            return tomllib.loads(body)

        def has_file(name):
            rc_f, _ = git("cat-file", "-e", f"{sha}:frontier/{name}")
            return rc_f == 0
    else:

        def read(name):
            return tomllib.loads((ROOT / name).read_text(encoding="utf-8"))

        def has_file(name):
            p = ROOT / name
            return p.exists() or p.is_symlink()

    cfg = read("config.toml")
    quiet_raw = cfg.get("quiet_at")
    if "limits_file" in cfg:
        if cfg["limits_file"] != "limits.toml" or cfg.get("max_live_holds") != 0:
            raise ValueError("invalid operational-limits migration marker")
        limits = read("limits.toml")
        if "max_live_holds" not in limits or not set(limits) <= {"max_live_holds", "quiet_at"}:
            raise ValueError("limits.toml must contain max_live_holds and optional quiet_at only")
        cfg["max_live_holds"] = limits["max_live_holds"]
        quiet_raw = limits.get("quiet_at")
    elif has_file("limits.toml"):
        raise ValueError("config.toml omits limits_file while frontier/limits.toml exists")
    # Legacy config is supported for pre-migration commits and hermetic fixtures.
    cap = cfg.get("max_live_holds")
    if type(cap) is not int or cap < 0:
        raise ValueError("max_live_holds must be a non-negative integer")
    if "max_open_claims" in cfg:
        moc = cfg["max_open_claims"]
        if type(moc) is not int or moc < 1:
            raise ValueError("max_open_claims must be a positive integer")
    if "protected" in cfg:
        prot = cfg["protected"]
        if not isinstance(prot, list) or not all(isinstance(x, str) for x in prot):
            raise ValueError("protected must be a list of path strings")
    cfg["quiet_at"] = _parse_quiet_at(quiet_raw)
    return cfg


def swarm_state(ref="origin/master", at=None):
    """Return authoritative swarm rest state (`open`, `drain`, `closing`, or `quiet`).

    Fails closed to `quiet` whenever `config.toml` or `limits.toml` cannot be read or parsed.
    """
    t = now() if at is None else at
    try:
        cfg = config(ref)
    except (OSError, ValueError) as exc:
        return {
            "state": "quiet",
            "cap": 0,
            "quiet_at": None,
            "minutes_left": 0,
            "draining": True,
            "closing": False,
            "quiet": True,
            "unreadable": True,
            "reason": f"cannot read reservation limit: {exc}",
        }
    cap = cfg["max_live_holds"]
    quiet_at = cfg.get("quiet_at")
    if quiet_at is not None and t >= quiet_at:
        return {
            "state": "quiet",
            "cap": 0,
            "quiet_at": quiet_at,
            "minutes_left": 0,
            "draining": cap == 0,
            "closing": False,
            "quiet": True,
            "unreadable": False,
            "reason": f"quiet_at {quiet_at.isoformat()} has passed",
        }
    closing = quiet_at is not None and t < quiet_at
    mins_left = max(1, int(((quiet_at - t).total_seconds() + 59) // 60)) if closing else None
    draining = cap == 0
    if draining:
        name = "drain"
    elif closing:
        name = "closing"
    else:
        name = "open"
    return {
        "state": name,
        "cap": cap,
        "quiet_at": quiet_at,
        "minutes_left": mins_left,
        "draining": draining,
        "closing": closing,
        "quiet": False,
        "unreadable": False,
        "reason": "",
    }


def _format_swarm_state_lines(rest):
    """Render concise status lines for non-open swarm rest states."""
    if rest["quiet"]:
        return [
            f"- **QUIET** ({rest['reason']}): take nothing new; write a handoff delta "
            "(what was established, what was in progress, what remains), release your hold, and stop.",
        ]
    lines = []
    if rest["draining"]:
        lines.append(
            "- **DRAIN** (`max_live_holds = 0`): take nothing new, finish what you hold, and leave."
        )
    if rest["closing"]:
        lines.append(
            f"- **CLOSING** ({rest['minutes_left']} min left until `quiet_at` "
            f"{rest['quiet_at'].isoformat()}): new claims and renewals clip to `quiet_at`."
        )
    return lines


def reservation_limit():
    """Fail closed to quiet if authoritative operational settings cannot be read."""
    rest = swarm_state("origin/master")
    if rest["quiet"]:
        sys.exit(
            f"swarm is quiet ({rest['reason']}): take nothing new; write a handoff delta, "
            "release any hold, and stop"
        )
    return rest["cap"]


def git(*args, inp=None, env=None):
    """Run git in the repository; return (returncode, stdout)."""
    import os

    r = subprocess.run(
        ["git", "-C", str(REPO), *args],
        input=inp,
        capture_output=True,
        text=True,
        env={**os.environ, **(env or {})},
    )
    return r.returncode, r.stdout.strip() + ("\n" + r.stderr.strip() if r.returncode else "")


def _git_show_utf8(spec):
    """Read a git object as strict UTF-8 text; return (ok, text_or_reason)."""
    r = subprocess.run(
        ["git", "-C", str(REPO), "show", spec],
        capture_output=True,
    )
    if r.returncode != 0:
        err = r.stderr.decode("utf-8", errors="replace").strip()
        return False, err or f"missing object {spec}"
    try:
        return True, r.stdout.decode("utf-8")
    except UnicodeDecodeError as exc:
        return False, f"invalid UTF-8 in {spec}: {exc}"


def _parse_iso_aware(value):
    """Parse a timezone-aware ISO-8601 timestamp string or datetime, or return None."""
    if isinstance(value, bool):
        return None
    if isinstance(value, dt.datetime):
        parsed = value
    elif isinstance(value, str):
        s = value.strip()
        if not s:
            return None
        try:
            parsed = dt.datetime.fromisoformat(s)
        except ValueError:
            return None
    else:
        return None
    if parsed.tzinfo is None:
        return None
    return parsed.astimezone(dt.timezone.utc)


def _str_list(value):
    """Return a list of strings if `value` is a valid list[str], else None."""
    if isinstance(value, list) and all(isinstance(x, str) for x in value):
        return list(value)
    return None


def _toml_value(value):
    """Encode a scalar or list lease value as valid TOML."""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value)
    if isinstance(value, (list, tuple)):
        return "[" + ", ".join(_toml_value(x) for x in value) + "]"
    raise TypeError(f"unsupported TOML lease value type: {type(value).__name__}")


def _validate_lease(data):
    """Return a defect description if `data` is not a well-formed lease dict, else None."""
    if not isinstance(data, dict) or not data:
        return "empty or non-table lease.toml"
    if "released" in data and type(data["released"]) is not bool:
        return f"released must be bool, got {type(data['released']).__name__}"
    if _parse_iso_aware(data.get("expires")) is None:
        return f"missing or invalid timezone-aware expires ({data.get('expires')!r})"
    for key in ("owned_paths", "mechanisms"):
        if key in data and _str_list(data[key]) is None:
            return f"{key} must be a list of strings"
    if "holder" in data and not isinstance(data["holder"], str):
        return "holder must be a string"
    if "session" in data and not isinstance(data["session"], str):
        return "session must be a string"
    return None


def overlaps(a, b):
    """Whether two repository paths contain one another, by path segment."""
    if not isinstance(a, str) or not isinstance(b, str):
        return False
    pa, pb = pathlib.PurePosixPath(a.lstrip("/")), pathlib.PurePosixPath(b.lstrip("/"))
    return pa == pb or pa in pb.parents or pb in pa.parents


def now():
    """The current UTC time, to the second."""
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0)


def load_checked(dirname):
    """Load TOML items in a frontier directory, returning (items, errors) with file names."""
    items, errs = [], []
    base = ROOT / dirname
    if not base.is_dir():
        return items, errs
    for p in sorted(base.glob("*.toml")):
        rel = f"{dirname}/{p.name}"
        if p.is_symlink() and not p.exists():
            errs.append(f"{rel}: broken symlink")
            continue
        try:
            raw = p.read_bytes()
            text = raw.decode("utf-8")
            if text.startswith("\ufeff"):
                errs.append(f"{rel}: UTF-8 BOM is not allowed in TOML")
                continue
            d = tomllib.loads(text)
        except UnicodeDecodeError as exc:
            errs.append(f"{rel}: invalid UTF-8 ({exc})")
            continue
        except (OSError, tomllib.TOMLDecodeError) as exc:
            errs.append(f"{rel}: invalid TOML ({exc})")
            continue
        d["_path"] = p
        items.append(d)
    return items, errs


def load(dirname):
    """Every TOML item in a frontier directory, with its path."""
    items, errs = load_checked(dirname)
    if errs:
        sys.exit("\n".join(f"error: {e}" for e in errs))
    return items


def _parse_head_checked(lines, head):
    """Parse `key: value` headers from a delta/flag Markdown file, returning (headers, dup_keys)."""
    h = {}
    dups = []
    for line in lines[: len(head) + 3]:
        if ":" in line and not line.startswith("**"):
            k, v = line.split(":", 1)
            ks = k.strip()
            if ks in h:
                dups.append(ks)
            h[ks] = v.strip()
    rb_lines = [line for line in lines if line.startswith("resolved_by:")]
    if len(rb_lines) > 1 and "resolved_by" not in dups:
        dups.append("resolved_by")
    if "resolved_by" not in h and rb_lines:
        h["resolved_by"] = rb_lines[0].split(":", 1)[1].strip()
    return h, dups


def _parse_head(lines, head):
    """Parse `key: value` header lines from a delta or flag Markdown file."""
    return _parse_head_checked(lines, head)[0]


def heads_checked(dirname, head):
    """Read Markdown headers in `dirname`, returning ([(path, lines, h, dups)], errors)."""
    out, errs = [], []
    base = ROOT / dirname
    if not base.is_dir():
        return out, errs
    for p in sorted(base.glob("*.md"), reverse=True):
        if p.name == "README.md":
            continue
        rel = f"{dirname}/{p.name}"
        if p.is_symlink() and not p.exists():
            errs.append(f"{rel}: broken symlink")
            continue
        try:
            text = p.read_bytes().decode("utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            errs.append(f"{rel}: unreadable UTF-8 ({exc})")
            continue
        lines = text.splitlines()
        h, dups = _parse_head_checked(lines, head)
        out.append((p, lines, h, dups))
    return out, errs


def heads(dirname, head):
    """The `key: value` header lines of each Markdown file in a directory, newest name first."""
    entries, errs = heads_checked(dirname, head)
    if errs:
        sys.exit("\n".join(f"error: {e}" for e in errs))
    return [(p, lines, h) for p, lines, h, _ in entries]


def _read_tsv_checked(name, expected_cols):
    """Read and validate a TSV file under ROOT, returning (rows, errors)."""
    p = ROOT / name
    if p.is_symlink() and not p.exists():
        return [], [f"{name}: broken symlink"]
    if not p.exists():
        return [], [f"{name}: file does not exist"]
    try:
        text = p.read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        return [], [f"{name}: unreadable UTF-8 ({exc})"]
    lines = text.splitlines()
    if not lines:
        return [], [f"{name}: file is empty; header must be {expected_cols}"]
    rows = [r.split("\t") for r in lines]
    errs = []
    if rows[0] != expected_cols:
        errs.append(f"{name}: header must be {expected_cols}")
    for i, r in enumerate(rows):
        if len(r) != len(expected_cols):
            errs.append(f"{name} line {i + 1}: {len(r)} columns")
    return rows, errs


def _fetch_master(strict=False):
    """Fetch origin's master ref; exit on failure when strict."""
    rc, out = git(
        "fetch", "-q", "--no-tags", "origin", "+refs/heads/master:refs/remotes/origin/master"
    )
    if rc != 0 and strict:
        sys.exit(f"cannot fetch origin/master:\n{out}")
    return rc == 0, out


def holds(fetch=True, strict=True):
    """{id: (sha, lease)} for every hold on origin; fail closed per malformed ref and on fetch error."""
    if fetch:
        rc, out = git(
            "fetch", "-q", "--prune", "origin", "+refs/heads/hold/*:refs/remotes/origin/hold/*"
        )
        if rc != 0:
            if strict:
                sys.exit(f"cannot fetch holds from origin:\n{out}")
            return {}
    rc, out = git("for-each-ref", "--format=%(objectname) %(refname)", "refs/remotes/origin/hold")
    found = {}
    prefix = "refs/remotes/origin/hold/"
    for line in out.splitlines() if rc == 0 else []:
        parts = line.split()
        if len(parts) != 2:
            continue
        sha, ref = parts
        rel = ref[len(prefix) :] if ref.startswith(prefix) else ref.rsplit("/", 1)[-1]
        if "/" in rel:
            found[rel] = (
                sha,
                {
                    "_malformed": f"nested hold ref {ref}",
                    "holder": "<malformed>",
                    "expires": "<malformed>",
                },
            )
            continue
        ok, body = _git_show_utf8(f"{sha}:lease.toml")
        if not ok:
            found[rel] = (
                sha,
                {
                    "_malformed": f"missing or unreadable lease.toml ({body})",
                    "holder": "<malformed>",
                    "expires": "<malformed>",
                },
            )
            continue
        try:
            data = tomllib.loads(body)
        except tomllib.TOMLDecodeError as exc:
            found[rel] = (
                sha,
                {
                    "_malformed": f"invalid TOML ({exc})",
                    "holder": "<malformed>",
                    "expires": "<malformed>",
                },
            )
            continue
        reason = _validate_lease(data)
        if reason is not None:
            found[rel] = (
                sha,
                {
                    **data,
                    "_malformed": reason,
                    "holder": data.get("holder") if isinstance(data.get("holder"), str) else "<malformed>",
                    "expires": data.get("expires") if isinstance(data.get("expires"), str) else "<malformed>",
                },
            )
            continue
        found[rel] = (sha, data)
    return found


def live(lease):
    """Whether a lease is in force: not released and not expired (fail closed on malformed)."""
    if not isinstance(lease, dict) or lease.get("_malformed"):
        return True
    released = lease.get("released", False)
    if type(released) is not bool:
        return True
    if released:
        return False
    exp = _parse_iso_aware(lease.get("expires"))
    if exp is None:
        return True
    return lease.get("phase") in ("integration", "parked") or exp > now()


def _hold_scope(cid_key, lease):
    """Return (owned_paths, mechanisms) for a live hold, falling back to origin/master on damage."""
    paths = _str_list(lease.get("owned_paths"))
    mechs = _str_list(lease.get("mechanisms"))
    need_trunk = (
        paths is None
        or mechs is None
        or (lease.get("_malformed") and not paths and not mechs)
    )
    trunk = {}
    if need_trunk:
        trunk = _trunk_item(cid_key)
        if not trunk and "/" in cid_key:
            trunk = _trunk_item(cid_key.rsplit("/", 1)[-1])
    if paths is None or (lease.get("_malformed") and not paths):
        t_paths = _str_list(trunk.get("owned_paths")) if trunk.get("zone") == "striated" else []
        paths = t_paths or []
    if mechs is None or (lease.get("_malformed") and not mechs):
        mechs = _str_list(trunk.get("mechanisms")) or []
    return paths, mechs


def conflicts(cid, owned_paths, mechanisms, all_holds):
    """Return (other_id, holder, shared) for any other live hold overlapping paths or mechanisms."""
    mechs = set(_str_list(mechanisms) or [])
    paths = _str_list(owned_paths) or []
    found = []
    for k, (_, v) in all_holds.items():
        if k == cid or not live(v):
            continue
        v_paths, v_mechs = _hold_scope(k, v)
        same = sorted(mechs & set(v_mechs))
        clash = [a for a in paths for b in v_paths if overlaps(a, b)]
        if same or clash:
            found.append((k, v.get("holder", "<unknown>"), same + clash))
    return found


ADMISSION_REF = "refs/heads/frontier-admission"


def admission_snapshot():
    """Read the admission epoch before holds; failure is not absence."""
    rc, out = git("ls-remote", "origin", ADMISSION_REF)
    if rc:
        sys.exit(f"cannot read admission epoch: {out}")
    if not out:
        return ""
    fields = out.split()
    if len(fields) != 2 or fields[1] != ADMISSION_REF:
        sys.exit("invalid remote admission epoch")
    epoch = fields[0]
    if not re.fullmatch(r"[0-9a-f]{40}", epoch):
        sys.exit("invalid remote admission SHA")
    rc, out = git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", epoch)
    if rc:
        sys.exit(f"cannot fetch admission epoch: {out}")
    return epoch


def lease_identity():
    """Use the checkout's explicitly configured Git identity only for commit creation."""
    rc_name, name = git("config", "--local", "--get", "user.name")
    rc_email, email = git("config", "--local", "--get", "user.email")
    if rc_name or rc_email or not name or not email:
        return None
    return {
        "GIT_AUTHOR_NAME": name,
        "GIT_AUTHOR_EMAIL": email,
        "GIT_COMMITTER_NAME": name,
        "GIT_COMMITTER_EMAIL": email,
    }


def write_lease(cid, lease, parent, expected, admission=None):
    """Commit `lease` onto hold/<cid> (child of `parent`) and push it, guarded by `expected`."""
    identity = lease_identity()
    if identity is None:
        return False, "repository-local Git identity is not configured; no lease was written"
    body = "".join(
        f"{k} = {_toml_value(v)}\n" for k, v in lease.items() if not k.startswith("_")
    )
    rc, blob = git("hash-object", "-w", "--stdin", inp=body)
    if rc:
        return False, blob
    rc, tree = git("mktree", inp=f"100644 blob {blob}\tlease.toml\n")
    if rc:
        return False, tree
    holder = lease.get("holder", "<unknown>")
    session = lease.get("session", "<unknown>")
    args = ["commit-tree", tree, "-m", f"hold {cid}: {holder} {session}"]
    args += ["-p", parent] if parent else []
    rc, sha = git(*args, env=identity)
    if rc:
        return False, sha
    ref = f"refs/heads/hold/{cid}"
    args = ["push", "--porcelain", f"--force-with-lease={ref}:{expected or ''}"]
    updates = [f"{sha}:{ref}"]
    if admission is not None:
        # Both refs advance or neither does. Distinct IDs share this epoch.
        epoch_args = ["commit-tree", tree, "-m", f"admission {secrets.token_hex(16)}"]
        if admission:
            epoch_args += ["-p", admission]
        rc, epoch = git(*epoch_args, env=identity)
        if rc:
            return False, epoch
        args += ["--atomic", f"--force-with-lease={ADMISSION_REF}:{admission}"]
        updates.append(f"{epoch}:{ADMISSION_REF}")
    rc, out = git(*args, "origin", *updates)
    return rc == 0, out


def item(cid, ref="origin/master", fetch=True, required=True):
    """A claim or card as the shared state has it (origin/master), or the local file."""
    if fetch:
        _fetch_master(strict=False)
    for d in ("claims", "blog"):
        ok, body = _git_show_utf8(f"{ref}:frontier/{d}/{cid}.toml")
        if ok:
            try:
                return tomllib.loads(body)
            except tomllib.TOMLDecodeError as exc:
                sys.exit(f"frontier/{d}/{cid}.toml on {ref} has invalid TOML: {exc}")
        p = ROOT / d / f"{cid}.toml"
        if p.exists():
            try:
                return tomllib.loads(p.read_bytes().decode("utf-8"))
            except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
                sys.exit(f"frontier/{d}/{cid}.toml is unreadable: {exc}")
    if required:
        sys.exit(f"no claim or card named {cid}")
    return {}


def _flag_matches(h, cid, claim_data=None):
    """Whether flag header `h` applies to `cid` by id or by premise/owned path."""
    targets = h.get("flags", "").split()
    if cid in targets:
        return True
    if not claim_data:
        return False
    paths = (_str_list(claim_data.get("premises")) or []) + (
        _str_list(claim_data.get("owned_paths")) or []
    )
    return any(overlaps(tok, p) for tok in targets for p in paths)


def open_flags(cid=None, *, claim_data=None, fetch=False, strict=False):
    """Open flags from origin/master merged with local flags, optionally filtered to a claim."""
    if fetch:
        _fetch_master(strict=strict)
    entries, errs = heads_checked("flags", FLAG_HEAD)
    if errs and strict:
        sys.exit("\n".join(f"error: {e}" for e in errs))
    merged = {p.name: (p, h) for p, _, h, _ in entries}
    rc, listing = git("ls-tree", "-r", "--name-only", "origin/master", "--", "frontier/flags")
    if rc == 0:
        for rel in listing.splitlines():
            name = pathlib.PurePosixPath(rel).name
            if not name.endswith(".md") or name == "README.md":
                continue
            ok, body = _git_show_utf8(f"origin/master:{rel}")
            if ok:
                merged[name] = (ROOT / "flags" / name, _parse_head(body.splitlines(), FLAG_HEAD))
            elif strict:
                sys.exit(f"cannot read flag {rel} from origin/master: {body}")
    elif strict:
        sys.exit(f"cannot read flags from origin/master:\n{listing}")
    found = [
        (p, h) for _, (p, h) in sorted(merged.items(), reverse=True) if h.get("status") == "open"
    ]
    if cid is not None:
        found = [(p, h) for p, h in found if _flag_matches(h, cid, claim_data)]
    return found


def row(c, effective_priority=None):
    """One Markdown line for a claim or card."""
    needs_list = _str_list(c.get("needs")) or []
    needs = ", ".join(needs_list) or "nothing"
    raw_prio = c.get("priority")
    prio_val = raw_prio if type(raw_prio) is int else "?"
    if (
        effective_priority is not None
        and type(raw_prio) is int
        and effective_priority < raw_prio
    ):
        prio = f"P{effective_priority} effective, declared P{raw_prio}"
    else:
        prio = f"P{prio_val}"
    cid = c.get("id") or (c["_path"].stem if "_path" in c else "<missing>")
    return (
        f"- **{cid}** ({prio}, {c.get('kind', '?')}, {c.get('zone', '?')}, "
        f"needs {needs}): {c.get('title', '<untitled>')}"
    )


def table(rows):
    """A Markdown table from rows of strings, the first row the header."""
    if not rows:
        return []
    out = ["| " + " | ".join(rows[0]) + " |", "|" + "---|" * len(rows[0])]
    return out + ["| " + " | ".join(r) + " |" for r in rows[1:]]


def claim_header(body):
    """Read the existing Claim header, not instructions elsewhere in a PR body."""
    lines = (body or "").splitlines()
    m = re.fullmatch(r"Claim: ([a-z0-9][a-z0-9_-]*)", lines[0].strip()) if lines else None
    return m.group(1) if m else None


def github_repository():
    """Identify a GitHub origin, including local GitHub git proxies; never query a test remote."""
    rc, remote = git("remote", "get-url", "origin")
    if rc:
        return None
    if remote.startswith("git@github.com:"):
        name = remote.split(":", 1)[1]
    else:
        url = urllib.parse.urlsplit(remote)
        if url.hostname == "github.com":
            name = url.path.lstrip("/")
        elif url.hostname in ("localhost", "127.0.0.1", "::1", "local_proxy"):
            if not url.path.startswith("/git/"):
                return None
            name = url.path.removeprefix("/git/")
        else:
            return None
    name = name.rstrip("/").removesuffix(".git")
    return name if re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", name) else None


def read_open_prs():
    """Return (open PRs to master, error), using live GitHub data rather than claim status."""
    repo = github_repository()
    if not repo:
        return None, "origin is not a recognised GitHub remote"
    endpoint = f"repos/{repo}/pulls?state=open&base=master&per_page=100"
    # gh can use the session's existing authentication; the standard-library fallback
    # also works for public repositories without gh. Never print credentials or response bodies.
    if shutil.which("gh"):
        try:
            proc = subprocess.run(
                ["gh", "api", "--hostname", "github.com", "--paginate", "--slurp", endpoint],
                cwd=REPO,
                capture_output=True,
                text=True,
                timeout=12,
            )
            if proc.returncode == 0:
                pages = json.loads(proc.stdout)
                if isinstance(pages, list) and all(isinstance(p, list) for p in pages):
                    return [pr for page in pages for pr in page], None
        except (OSError, subprocess.TimeoutExpired, ValueError):
            pass
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "frontier-review"}
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    found = []
    try:
        for page in range(1, 1001):
            req = urllib.request.Request(
                f"https://api.github.com/{endpoint}&page={page}", headers=headers
            )
            with urllib.request.urlopen(req, timeout=8) as response:
                rows = json.load(response)
            if not isinstance(rows, list):
                break
            found.extend(rows)
            if len(rows) < 100:
                return found, None
    except (OSError, ValueError, urllib.error.URLError):
        pass
    return None, "GitHub open-PR query failed or was incomplete"


def read_pr(number):
    """Read a single PR, including merge state; never trust stale local review metadata."""
    repo = github_repository()
    if not repo or not isinstance(number, int) or number < 1:
        sys.exit("cannot identify pull request")
    endpoint = f"repos/{repo}/pulls/{number}"
    if shutil.which("gh"):
        try:
            proc = subprocess.run(
                ["gh", "api", "--hostname", "github.com", endpoint],
                cwd=REPO, capture_output=True, text=True, timeout=12,
            )
            if proc.returncode == 0:
                pr = json.loads(proc.stdout)
                if isinstance(pr, dict):
                    return pr
        except (OSError, subprocess.TimeoutExpired, ValueError):
            pass
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "frontier-review"}
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    try:
        req = urllib.request.Request(f"https://api.github.com/{endpoint}", headers=headers)
        with urllib.request.urlopen(req, timeout=8) as response:
            pr = json.load(response)
        if isinstance(pr, dict):
            return pr
    except (OSError, ValueError):
        pass
    sys.exit(f"cannot read current PR #{number}; refusing integration transition")


def check_review_pr(cid, number, head, *, merged=False):
    """Validate exact PR lineage and state before an integration transition."""
    if not re.fullmatch(r"[0-9a-f]{40}", head or ""):
        sys.exit("integration requires the exact 40-character PR head")
    pr = read_pr(number)
    try:
        valid = (
            pr["number"] == number
            and pr["head"]["sha"] == head
            and pr["base"]["ref"] == "master"
            and claim_header(pr["body"]) == cid
            and (
                (pr["state"] == "closed" and pr["merged"] is True)
                if merged else (pr["state"] == "open" and pr["draft"] is False)
            )
        )
    except (KeyError, TypeError, ValueError):
        valid = False
    if not valid:
        sys.exit(f"PR #{number} is not the expected {'merged' if merged else 'open'} claim/head")
    return pr


def review_card(cid, number, head, *, statuses=("review",)):
    """Fetch the immutable PR head and require the producer's PR card declaration."""
    rc, out = git("fetch", "-q", "--no-tags", "origin", f"refs/pull/{number}/head")
    if rc or git("rev-parse", "FETCH_HEAD")[1] != head:
        sys.exit(f"cannot fetch exact PR #{number} head: {out}")
    for dirname in ("claims", "blog"):
        rc, body = git("show", f"{head}:frontier/{dirname}/{cid}.toml")
        if rc == 0:
            c = tomllib.loads(body)
            if (
                c.get("id") == cid
                and c.get("status") in statuses
                and type(c.get("pr")) is int
                and c.get("pr") == number
            ):
                return c
    sys.exit(f"PR #{number} has not declared this claim ready for handoff")


def _trunk_item(cid):
    """Read a claim or blog card strictly from origin/master (never local files)."""
    if not isinstance(cid, str) or not VALID_CLAIM_ID_RE.fullmatch(cid):
        return {}
    for dirname in ("claims", "blog"):
        ok, body = _git_show_utf8(f"origin/master:frontier/{dirname}/{cid}.toml")
        if ok:
            try:
                return tomllib.loads(body)
            except tomllib.TOMLDecodeError:
                return {}
    return {}


def take_review(cid, number, head, by, hours):
    """Transfer a live claim reservation, or resume a released/expired PR claim into integration."""
    if not isinstance(cid, str) or not re.fullmatch(r"[A-Za-z0-9_-]+", cid):
        sys.exit("invalid claim id")
    if (
        not by
        or by == "unknown"
        or isinstance(hours, bool)
        or not isinstance(hours, (int, float))
        or not math.isfinite(hours)
        or hours <= 0
        or hours > MAX_HOURS
    ):
        sys.exit(
            f"integration requires a named participant and lease duration in (0, {MAX_HOURS:g}] hours"
        )
    check_review_pr(cid, number, head)
    c = review_card(cid, number, head, statuses=("open", "review"))
    _fetch_master(strict=True)
    rest = swarm_state("origin/master")
    if rest["quiet"]:
        sys.exit(
            f"swarm is quiet ({rest['reason']}): cannot start integration; write a handoff delta, "
            "release or yield your hold, and stop"
        )
    trunk = _trunk_item(cid)
    if not trunk or trunk.get("status") not in ("open", "review") or trunk.get("needs_louis"):
        sys.exit(f"{cid} is not an admitted, unreserved integration candidate")
    if c.get("needs_louis"):
        sys.exit(f"{cid} requires an owner decision")
    admission = admission_snapshot()
    all_holds = holds()
    sha, lease = all_holds.get(cid, (None, None))
    if not lease:
        sys.exit(f"{cid} has no existing reservation to transfer")
    if lease.get("_malformed"):
        sys.exit(f"{cid} has a malformed hold ({lease['_malformed']})")
    is_live = live(lease)
    if is_live and lease.get("phase") is None and c.get("status") != "review":
        sys.exit(f"PR #{number} has not declared this claim ready for handoff")
    if not is_live and sum(live(v) for _, v in all_holds.values()) >= rest["cap"]:
        state = "released" if lease.get("released") is True else "expired"
        sys.exit(f"{state} reservation cannot be revived at capacity")
    exp_existing = _parse_iso_aware(lease.get("expires"))
    if (
        is_live
        and lease.get("phase") == "integration"
        and (exp_existing is None or exp_existing > now())
    ):
        sys.exit(f"{cid} already has an integration holder; wait for yield or expiry")
    if lease.get("phase") in ("integration", "parked") and lease.get("pr") != number:
        sys.exit(f"{cid} is reserved for a different PR")
    if lease.get("terminal") and lease.get("pr") != number:
        sys.exit(f"{cid} was already closed for a different PR")
    producer = lease.get("producer", lease.get("holder"))
    if not producer or by == producer:
        sys.exit("integration handoff requires a participant different from the producer")
    if not lease.get("base") or git("merge-base", "--is-ancestor", lease["base"], head)[0]:
        sys.exit("PR head does not descend from the reserved work base")
    trunk_paths = (_str_list(trunk.get("owned_paths")) or []) if trunk.get("zone") == "striated" else []
    card_paths = c.get("owned_paths", []) if c.get("zone") == "striated" else []
    owned_paths = list(
        dict.fromkeys(list(lease.get("owned_paths", [])) + list(trunk_paths) + list(card_paths))
    )
    mechanisms = list(
        dict.fromkeys(
            list(lease.get("mechanisms", []))
            + list(trunk.get("mechanisms", []))
            + list(c.get("mechanisms", []))
        )
    )
    hit = conflicts(cid, owned_paths, mechanisms, all_holds)
    if hit:
        sys.exit(f"{cid} overlaps another live reservation: {hit[0]}")
    check_review_pr(cid, number, head)
    exp_dt = now() + dt.timedelta(hours=hours)
    if rest["closing"]:
        exp_dt = min(exp_dt, rest["quiet_at"])
    updated = {
        **lease,
        "holder": by,
        "producer": producer,
        "session": secrets.token_hex(6),
        "owned_paths": owned_paths,
        "mechanisms": mechanisms,
        "phase": "integration",
        "pr": number,
        "pr_head": head,
        "expires": exp_dt.isoformat(),
        "released": False,
    }
    updated.pop("terminal", None)
    ok, out = write_lease(cid, updated, sha, sha, admission)
    if not ok:
        sys.exit(f"integration not acquired: {out}")
    print(f"acquired integration {cid} for PR #{number}; your session is {updated['session']}")
    if is_live:
        print("Existing reservation transferred; verify exact head and all normal merge gates.")
    else:
        print("Fresh integration reservation acquired; verify exact head and all normal merge gates.")


def yield_review(cid, session):
    """Return an integration reservation to the environment without releasing its paths."""
    sha, lease = mine(cid, session)
    if lease.get("phase") != "integration":
        sys.exit("only an integration holder may yield its review")
    updated = {**lease, "phase": "parked", "session": secrets.token_hex(6)}
    ok, out = write_lease(cid, updated, sha, sha)
    if not ok:
        sys.exit(f"integration not yielded: {out}")
    print(f"{cid}: integration yielded; any independent participant can take it")


# Claim states on origin/master under which a closed-unmerged PR's parked or integration
# reservation is identified by claim + PR number, not by its (possibly rebased) recorded head.
TERMINAL_CLAIM_STATES = ("dropped", "done", "blocked")


def _merged_pr_head_descends(number, recorded_head, actual_head, merge):
    """Return True iff `recorded_head` is a verified git ancestor of `actual_head` or `merge`."""
    if not (isinstance(recorded_head, str) and re.fullmatch(r"[0-9a-f]{40}", recorded_head)):
        return False
    # A merge-commit (non-squash) merge contains the recorded head; for a squash this passes only
    # if the recorded head is already on master. The caller has matched the API head exactly,
    # put the merge on origin/master and required the claim terminal there.
    if git("merge-base", "--is-ancestor", recorded_head, merge)[0] == 0:
        return True
    if git("merge-base", "--is-ancestor", recorded_head, actual_head)[0] == 0:
        return True
    rc, _ = git("fetch", "-q", "--no-tags", "origin", f"refs/pull/{number}/head")
    if rc == 0 and git("rev-parse", "FETCH_HEAD")[1] == actual_head:
        return git("merge-base", "--is-ancestor", recorded_head, actual_head)[0] == 0
    return False


def finish_review(cid, number, head, *, cancelled=False):
    """Release exactly a verified terminal PR reservation, even after session loss."""
    sha, lease = holds().get(cid, (None, None))
    if not lease or lease.get("phase") not in ("integration", "parked") or lease.get("pr") != number:
        sys.exit("no matching integration reservation")
    head_moved = lease.get("pr_head") != head
    if cancelled:
        # A dropped, done or blocked claim's closed-unmerged PR may have been rebased after its
        # reservation recorded a head; the claim's terminal status on origin/master, not the
        # stale head, then identifies the reservation (otherwise a parked lease would hold its
        # paths forever).
        if head_moved and _trunk_item(cid).get("status") not in TERMINAL_CLAIM_STATES:
            sys.exit("no matching integration reservation")
        pr = read_pr(number)
        try:
            valid = (
                pr["number"] == number and pr["head"]["sha"] == head
                and pr["base"]["ref"] == "master" and claim_header(pr["body"]) == cid
                and pr["state"] == "closed" and pr["merged"] is False
            )
        except (KeyError, TypeError):
            valid = False
        if not valid:
            sys.exit("PR is not the exact closed-unmerged reservation")
        terminal = "closed-unmerged"
    else:
        pr = check_review_pr(cid, number, head, merged=True)
        merge = pr.get("merge_commit_sha")
        if not re.fullmatch(r"[0-9a-f]{40}", merge or ""):
            sys.exit("missing exact merge commit")
        _fetch_master(strict=True)
        if git("merge-base", "--is-ancestor", merge, "origin/master")[0]:
            sys.exit("merge commit is not on origin/master")
        if head_moved:
            # The merged bytes are not the head the integration recorded, so the release frees
            # paths without certifying a verified-head merge: it needs the claim terminal on
            # origin/master, a merged head descending from the recorded one, and a record of both.
            if _trunk_item(cid).get("status") not in TERMINAL_CLAIM_STATES:
                sys.exit("moved-head merge needs the claim terminal on origin/master")
            if not _merged_pr_head_descends(number, lease.get("pr_head"), head, merge):
                sys.exit("merged PR head does not descend from recorded integration head")
        terminal = merge
    if lease.get("released"):
        if lease.get("terminal") != terminal:
            sys.exit("release record disagrees with terminal PR")
        print(f"{cid}: already released for PR #{number}")
        return
    updated = {**lease, "released": True, "terminal": terminal}
    if head_moved and not cancelled:
        updated["moved_head"] = [lease.get("pr_head"), head]
    ok, out = write_lease(cid, updated, sha, sha)
    if not ok:
        sys.exit(f"integration not released: {out}")
    print(f"{cid}: terminal PR #{number}; reservation released")


def _release_terminal_ordinary(cid, sha, lease, trunk):
    """Release an ordinary live lease only on verified merged PR state on origin/master."""
    number = trunk.get("pr")
    base = lease.get("base")
    if (
        trunk.get("id") != cid
        or trunk.get("status") not in ("done", "dropped")
        or type(number) is not int
        or number < 1
        or not isinstance(base, str)
        or not re.fullmatch(r"[0-9a-f]{40}", base)
    ):
        return False
    pr = read_pr(number)
    try:
        merge = pr.get("merge_commit_sha")
        body = pr.get("body")
        valid = (
            type(pr["number"]) is int
            and pr["number"] == number
            and pr["base"]["ref"] == "master"
            and isinstance(body, str)
            and claim_header(body) == cid
            and pr["state"] == "closed"
            and pr["merged"] is True
            and isinstance(merge, str)
            and bool(re.fullmatch(r"[0-9a-f]{40}", merge))
        )
    except (AttributeError, KeyError, TypeError, ValueError):
        valid = False
    if not valid:
        sys.exit(f"PR #{number} is not a verified merged PR for {cid}")
    _fetch_master(strict=True)
    if git("merge-base", "--is-ancestor", merge, "origin/master")[0]:
        sys.exit("merge commit is not on origin/master")
    if git("merge-base", "--is-ancestor", base, merge)[0]:
        sys.exit("merge commit does not descend from the reserved work base")
    updated = {**lease, "released": True, "terminal": merge}
    ok, out = write_lease(cid, updated, sha, sha)
    if not ok:
        sys.exit(f"terminal hold not released: {out}")
    print(f"{cid}: terminal PR #{number}; reservation released")
    return True


def reconcile_integrations(all_holds, *, fetch_master=True):
    """Recover terminal reservations before admitting new work; never release on uncertainty."""
    refresh = False
    master_ok = True
    has_ordinary = any(
        not v.get("_malformed") and live(v) and v.get("phase") is None for _, v in all_holds.values()
    )
    if has_ordinary and fetch_master:
        master_ok, _ = _fetch_master(strict=False)
    for cid, (sha, lease) in sorted(all_holds.items()):
        if lease.get("_malformed") or not live(lease):
            continue
        phase = lease.get("phase")
        if phase in ("integration", "parked"):
            refresh = True
            try:
                pr = read_pr(lease["pr"])
                if pr.get("state") == "closed" and isinstance(pr.get("merged"), bool):
                    head = lease["pr_head"]
                    if pr["merged"]:
                        pr_head = pr.get("head", {}).get("sha")
                        if isinstance(pr_head, str) and re.fullmatch(r"[0-9a-f]{40}", pr_head):
                            head = pr_head
                    elif _trunk_item(cid).get("status") in TERMINAL_CLAIM_STATES:
                        head = pr["head"]["sha"]
                    finish_review(cid, lease["pr"], head, cancelled=not pr["merged"])
            except (SystemExit, KeyError, TypeError, ValueError):
                print(
                    f"{cid}: integration reconciliation unavailable; reservation retained",
                    file=sys.stderr,
                )
        elif phase is None and master_ok:
            trunk = _trunk_item(cid)
            if trunk.get("status") not in ("done", "dropped"):
                continue
            try:
                if _release_terminal_ordinary(cid, sha, lease, trunk):
                    refresh = True
            except (SystemExit, KeyError, TypeError, ValueError):
                refresh = True
                print(
                    f"{cid}: terminal hold reconciliation unavailable; reservation retained",
                    file=sys.stderr,
                )
    return holds() if refresh else all_holds


def review_projection(items, prs, error):
    """Project review candidates from open PRs; this is visibility, never merge authority."""
    by_id = {c["id"]: c for c in items}
    linked, unclaimed, unlinked = {}, [], []
    # A partial or malformed response must not be reported as an empty queue.
    if prs is not None:
        try:
            for pr in prs:
                if (
                    not isinstance(pr["number"], int)
                    or pr["number"] < 1
                    or not re.fullmatch(r"[0-9a-f]{40}", pr["head"]["sha"])
                    or pr["state"] != "open"
                    or pr["base"]["ref"] != "master"
                    or not isinstance(pr["draft"], bool)
                    or (pr["body"] is not None and not isinstance(pr["body"], str))
                ):
                    raise ValueError("malformed PR metadata")
                cid = claim_header(pr["body"])
                if cid == "none":
                    unclaimed.append(pr["number"])
                elif cid is None:
                    unlinked.append(pr["number"])
                else:
                    linked.setdefault(cid, {})[pr["number"]] = pr
        except (KeyError, TypeError, ValueError):
            prs, error = None, "GitHub returned incomplete or malformed PR metadata"
            linked, unclaimed, unlinked = {}, [], []
    lines = []
    if prs is None:
        lines.append(f"- UNAVAILABLE: {error}; stored review pointers below are unverified.")
    else:
        for cid, group in sorted(
            linked.items(), key=lambda x: (by_id.get(x[0], {}).get("priority", 999), x[0])
        ):
            for number, pr in sorted(group.items()):
                state = "draft, not ready" if pr["draft"] else "open; integration gates apply"
                notes = []
                if cid not in by_id:
                    notes.append("claim not in this checkout")
                if len(group) > 1:
                    notes.append("multiple open PRs for claim")
                suffix = "; " + "; ".join(notes) if notes else ""
                lines.append(f"- {cid}: PR #{number} at {pr['head']['sha'][:12]} ({state}{suffix})")
        if unclaimed:
            refs = ", ".join(f"#{n}" for n in sorted(set(unclaimed)))
            lines.append(f"- Unclaimed contributions (Claim: none): {refs}")
        if unlinked:
            refs = ", ".join(f"#{n}" for n in sorted(set(unlinked)))
            lines.append(f"- Unclassified open PRs (no valid Claim header; may be legacy): {refs}")
    for cid, c in sorted(by_id.items()):
        if c.get("status") != "review":
            continue
        number = c.get("pr", "?")
        if prs is None:
            lines.append(f"- {cid}: stored PR #{number} (unverified)")
        elif number not in linked.get(cid, {}):
            lines.append(f"- {cid}: stored PR #{number} is not a linked open PR (stale pointer)")
    return lines or ["- none"], set(linked)


def check_pr_lineage(event_path, items):
    """Check the existing Claim header convention for PRs that change frontier data."""
    try:
        pr = json.loads(pathlib.Path(event_path).read_text())["pull_request"]
        base = pr["base"]["sha"]
        if not re.fullmatch(r"[0-9a-f]{40}", base):
            raise ValueError("invalid base SHA")
        rc, changed = git("diff", "--name-only", base, "HEAD", "--", "frontier/")
        if rc:
            return "cannot inspect PR's frontier diff for claim lineage"
        if not changed:
            return None
        cid = claim_header(pr.get("body"))
        if cid is None:
            return "frontier PR needs its existing Claim: <id> or Claim: none first line"
        if cid != "none" and cid not in {c["id"] for c in items}:
            return f"PR Claim: {cid} has no claim or blog card in the checked tree"
        for c in items:
            if (
                c.get("status") == "review"
                and c.get("pr") == pr["number"]
                and c["id"] != cid
            ):
                return f"PR Claim: {cid} does not match its review pointer for {c['id']}"
    except (OSError, KeyError, TypeError, ValueError):
        return "cannot read PR event for claim lineage"
    return None


def _dead_end_ids():
    """Claim IDs with a terminal verdict in frontier/dead-ends.tsv."""
    dead = set()
    path = ROOT / "dead-ends.tsv"
    if not path.exists():
        return dead
    for line in path.read_text(encoding="utf-8").splitlines()[1:]:
        parts = line.split("\t")
        if len(parts) >= 2 and parts[1].strip().upper() in (
            "KILL",
            "STOP",
            "CLOSED",
            "REFUTED",
            "LOST",
        ):
            dead.add(parts[0].strip())
    return dead


def _bundle_inspect(ev_sha, rel_path, tree_files=None):
    """Extract commits and verify optional `.sha256` sidecar for an origin/evidence tarball."""
    res = subprocess.run(
        ["git", "-C", str(REPO), "cat-file", "blob", f"{ev_sha}:{rel_path}"],
        capture_output=True,
    )
    if res.returncode != 0:
        raise ValueError(f"cannot read evidence bundle {rel_path}")
    raw = res.stdout
    digest = hashlib.sha256(raw).hexdigest()
    sidecar_status = "missing"
    sc_path = f"{rel_path}.sha256"
    if tree_files is None or sc_path in tree_files:
        sc = subprocess.run(
            ["git", "-C", str(REPO), "cat-file", "blob", f"{ev_sha}:{sc_path}"],
            capture_output=True,
        )
        if sc.returncode == 0:
            found = re.findall(r"\b[0-9a-f]{64}\b", sc.stdout.decode("utf-8", errors="replace").lower())
            if found and found[0] == digest:
                sidecar_status = "ok"
            else:
                sidecar_status = "mismatch"
    commits = set()
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for member in tf.getmembers():
            if not member.isfile():
                continue
            name = pathlib.PurePosixPath(member.name).name
            if name in ("commit.txt", "commits.txt"):
                fh = tf.extractfile(member)
                if fh is not None:
                    text = fh.read().decode("utf-8", errors="replace").lower()
                    commits.update(re.findall(r"\b[0-9a-f]{40}\b", text))
            elif name == "provenance.json":
                fh = tf.extractfile(member)
                if fh is not None:
                    data = json.loads(fh.read().decode("utf-8", errors="replace"))
                    if isinstance(data, dict):
                        for key in PROVENANCE_RUN_KEYS:
                            val = data.get(key)
                            if isinstance(val, str) and re.fullmatch(r"[0-9a-f]{40}", val.lower()):
                                commits.add(val.lower())
    return {"commits": commits, "sha256": digest, "sidecar": sidecar_status}


def _bundle_commits(ev_sha, rel_path):
    """Extract 40-hex commit SHAs from commit(s).txt or provenance.json inside an evidence tarball."""
    return _bundle_inspect(ev_sha, rel_path)["commits"]


def _evidence_bundle_commit(ev_sha, rel_path):
    """Return the commit SHA on origin/evidence that added `rel_path`, or ev_sha on fallback."""
    rc, out = git("log", "-n", "1", "--format=%H", ev_sha, "--", rel_path)
    if rc == 0 and re.fullmatch(r"[0-9a-f]{40}", out.strip()):
        return out.strip()
    return ev_sha


def read_workstation_queue_state(fetch=True):
    """Inspect repository-local workstation queue starvation vs origin/evidence; fail closed."""
    if fetch:
        ok_m, _ = _fetch_master(strict=False)
        if not ok_m:
            return {
                "state": "unknown",
                "reason": "cannot fetch origin/master",
                "runnable": [],
                "ready_count": 0,
                "held_tags": [],
            }
        rc_ev, _ = git(
            "fetch",
            "-q",
            "--no-tags",
            "origin",
            "+refs/heads/evidence:refs/remotes/origin/evidence",
        )
        if rc_ev != 0:
            return {
                "state": "unknown",
                "reason": "cannot fetch origin/evidence",
                "runnable": [],
                "ready_count": 0,
                "held_tags": [],
            }
    rc_q, queue_body = git("show", "origin/master:bench/workstation-queue.txt")
    if rc_q != 0:
        return {
            "state": "unknown",
            "reason": "cannot read origin/master:bench/workstation-queue.txt",
            "runnable": [],
            "ready_count": 0,
            "held_tags": [],
        }
    entries = []
    entry_lines = []
    for raw in queue_body.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        if len(parts) >= 2:
            entries.append((parts[0], parts[1]))
            entry_lines.append((parts[0], parts[1], line))
    rc_t, tag_out = git("ls-remote", "--tags", "origin")
    if rc_t != 0:
        return {
            "state": "unknown",
            "reason": "cannot list tags on origin",
            "runnable": [],
            "ready_count": 0,
            "held_tags": [],
        }
    ready_tags, hold_tags = {}, set()
    for line in tag_out.splitlines():
        fields = line.split()
        if len(fields) != 2:
            continue
        sha, ref = fields
        if not re.fullmatch(r"[0-9a-f]{40}", sha):
            continue
        peeled = ref.endswith("^{}")
        clean = ref[:-3] if peeled else ref
        if clean.startswith("refs/tags/ready/"):
            recipe = clean.removeprefix("refs/tags/ready/")
            if peeled or recipe not in ready_tags:
                ready_tags[recipe] = sha
        elif clean.startswith("refs/tags/hold/"):
            hold_tags.add(clean.removeprefix("refs/tags/hold/"))
    rc_e, ev_sha = git("rev-parse", "--verify", "refs/remotes/origin/evidence^{commit}")
    if rc_e != 0 or not re.fullmatch(r"[0-9a-f]{40}", ev_sha):
        return {
            "state": "unknown",
            "reason": "origin/evidence ref is missing or invalid",
            "runnable": [],
            "ready_count": 0,
            "held_tags": [],
        }
    rc_ls, tree_out = git("ls-tree", "-r", "--name-only", ev_sha)
    if rc_ls != 0:
        return {
            "state": "unknown",
            "reason": "cannot list origin/evidence tree",
            "runnable": [],
            "ready_count": 0,
            "held_tags": [],
        }
    tree_files = set(tree_out.splitlines())
    bundles_by_dir = {}
    for rel in tree_files:
        if rel.endswith(".tar.gz") and "/" in rel:
            top = rel.split("/", 1)[0]
            bundles_by_dir.setdefault(top, []).append(rel)
    for rels in bundles_by_dir.values():
        rels.sort(reverse=True)
    held_tags = [recipe for recipe, _ in entries if recipe in ready_tags and recipe in hold_tags]
    ready_list = [
        (recipe, branch, ready_tags[recipe])
        for recipe, branch in entries
        if recipe in ready_tags and recipe not in hold_tags
    ]
    extra = {
        "entries": entry_lines,
        "ready_tags": ready_tags,
        "hold_tags": hold_tags,
        "ev_sha": ev_sha,
        "tree_files": tree_files,
        "bundles_by_dir": bundles_by_dir,
        "bundle_cache": {},
    }
    if not ready_list:
        return {
            "state": "starved",
            "reason": "0 runnable ready/* entries in bench/workstation-queue.txt",
            "runnable": [],
            "ready_count": 0,
            "held_tags": held_tags,
            **extra,
        }
    bundle_cache = extra["bundle_cache"]

    def has_evidence(recipe, sha):
        dirs = list(dict.fromkeys([recipe, recipe.removeprefix("bench-")]))
        for d in dirs:
            for rel in bundles_by_dir.get(d, []):
                if rel not in bundle_cache:
                    bundle_cache[rel] = _bundle_inspect(ev_sha, rel, tree_files)
                if sha in bundle_cache[rel]["commits"]:
                    return True
        return False

    try:
        watermark = -1
        for pos in range(len(ready_list) - 1, -1, -1):
            recipe, _, sha = ready_list[pos]
            if has_evidence(recipe, sha):
                watermark = pos
                break
        runnable = []
        tail_start = max(0, len(ready_list) - RECENT_QUEUE_TAIL)
        for pos in range(tail_start, max(tail_start, watermark)):
            recipe, _, sha = ready_list[pos]
            if not has_evidence(recipe, sha):
                runnable.append((recipe, sha))
        for pos in range(watermark + 1, len(ready_list)):
            recipe, _, sha = ready_list[pos]
            runnable.append((recipe, sha))
    except (OSError, tarfile.TarError, EOFError, ValueError) as exc:
        return {
            "state": "unknown",
            "reason": f"cannot inspect evidence bundle: {exc}",
            "runnable": [],
            "ready_count": len(ready_list),
            "held_tags": held_tags,
            **extra,
        }
    if runnable:
        return {
            "state": "replenished",
            "reason": f"{len(runnable)} runnable ready entry(ies) without archived evidence",
            "runnable": runnable,
            "ready_count": len(ready_list),
            "held_tags": held_tags,
            **extra,
        }
    return {
        "state": "starved",
        "reason": f"all {len(ready_list)} ready/* queue entries already have archived evidence",
        "runnable": [],
        "ready_count": len(ready_list),
        "held_tags": held_tags,
        **extra,
    }


def _eligible_ws_base(c, dead, flags):
    """Whether claim `c` can participate in derived workstation replenishment pressure."""
    return (
        c.get("status") in ("open", "review")
        and c.get("kind") in ("run", "build")
        and not c.get("needs_louis")
        and c["id"] not in dead
        and not any(_flag_matches(h, c["id"], c) for _, h in flags)
    )


def _mentions_workstation(c):
    """Whether a claim directly produces or queues a workstation validation recipe."""
    if c.get("kind") == "run":
        return True
    if any(overlaps(p, "bench/") for p in c.get("owned_paths", []) or []):
        return True
    blob = " ".join(str(c.get(k, "")) for k in ("title", "question", "stop_test", "done_when"))
    return bool(WORKSTATION_RE.search(blob))


def workstation_pressure(
    claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, can=None
):
    """Derive ephemeral effective P1 priority for shortest eligible workstation validation path."""
    result = {
        "queue_state": queue_state,
        "active": False,
        "status_note": "",
        "effective_priority": {},
        "tiers": {},
        "review_ready": [],
        "actionable": [],
        "capability_blocked": [],
        "in_progress": [],
    }
    if queue_state["state"] == "unknown":
        result["status_note"] = f"inactive (fail-closed: {queue_state['reason']})"
        return result
    if prs is None or (review_lines and review_lines[0].startswith("- UNAVAILABLE:")):
        reason = pr_error or "open PR discovery unavailable"
        result["status_note"] = f"inactive (fail-closed: {reason})"
        return result
    if queue_state["state"] == "replenished":
        result["status_note"] = "inactive (queue replenished; declared priorities govern)"
        return result
    dead = _dead_end_ids()
    direct = {
        c["id"]
        for c in claims
        if _eligible_ws_base(c, dead, flags) and _mentions_workstation(c)
    }
    linked_upstream = set()
    for c in claims:
        if c["id"] in direct and c.get("kind") == "run":
            for link in c.get("links", []) or []:
                m = re.fullmatch(r"frontier/claims/([a-z0-9][a-z0-9_-]*)\.toml", str(link))
                if m:
                    linked_upstream.add(m.group(1))
    candidates = [
        c
        for c in claims
        if _eligible_ws_base(c, dead, flags)
        and (c["id"] in direct or c["id"] in linked_upstream)
    ]
    if not candidates:
        result["status_note"] = (
            "inactive (no eligible unfinished workstation-validation candidates; declared priorities govern)"
        )
        return result
    ready_prs, draft_prs = {}, {}
    for pr in prs:
        cid = claim_header(pr.get("body"))
        if not cid or cid == "none":
            continue
        target = draft_prs if pr.get("draft") else ready_prs
        target.setdefault(cid, []).append(pr["number"])
    live_holds = {k: v for k, (_, v) in all_holds.items() if live(v)}
    for c in candidates:
        cid = c["id"]
        if cid in ready_prs:
            result["review_ready"].append((c, sorted(ready_prs[cid])))
        elif cid in draft_prs:
            refs = ", ".join(f"#{n}" for n in sorted(draft_prs[cid]))
            result["in_progress"].append((c, f"draft PR {refs}"))
        elif c.get("status") == "review" or cid in pending:
            result["in_progress"].append((c, "awaiting review pointer verification"))
        elif cid in live_holds:
            holder = live_holds[cid].get("holder", "unknown")
            result["in_progress"].append((c, f"leased by {holder}"))
        else:
            paths = c.get("owned_paths", []) if c.get("zone") == "striated" else []
            hit = conflicts(cid, paths, c.get("mechanisms", []), all_holds)
            if hit:
                other_id, holder, shared = hit[0]
                result["in_progress"].append(
                    (c, f"blocked by live hold {other_id} ({holder}) on {', '.join(shared)}")
                )
            else:
                tier = 1 if c.get("kind") == "run" else 2
                missing = sorted(set(c.get("needs", [])) - can) if can else []
                if missing:
                    result["capability_blocked"].append((tier, c, missing))
                else:
                    result["actionable"].append((tier, c))
                    result["effective_priority"][cid] = 1
                    result["tiers"][cid] = tier
    result["review_ready"].sort(key=lambda x: (x[0]["priority"], x[0]["id"]))
    result["actionable"].sort(key=lambda x: (x[0], x[1]["priority"], x[1]["id"]))
    result["capability_blocked"].sort(key=lambda x: (x[0], x[1]["priority"], x[1]["id"]))
    result["in_progress"].sort(key=lambda x: (x[0]["priority"], x[0]["id"]))
    if result["review_ready"] or result["actionable"]:
        result["active"] = True
        result["status_note"] = (
            "active (derived effective P1 for shortest eligible path; declared claim priorities unchanged)"
        )
    elif result["capability_blocked"]:
        result["status_note"] = (
            "inactive for this worker's capabilities (capability-blocked handoff only; requires a capable participant)"
        )
    else:
        result["status_note"] = (
            "inactive (all eligible workstation-validation candidates are currently held or blocked)"
        )
    return result


def format_pressure_lines(pressure):
    """Render concise repository-local queue and derived replenishment pressure lines."""
    qs = pressure["queue_state"]
    if qs["state"] == "replenished":
        names = ", ".join(r for r, _ in qs["runnable"])
        q_line = f"- Repository queue: replenished ({qs['reason']}: {names})"
    elif qs["state"] == "starved":
        held_note = f"; held tags: {', '.join(qs['held_tags'])}" if qs["held_tags"] else ""
        q_line = f"- Repository queue: starved ({qs['reason']}{held_note})"
    else:
        q_line = f"- Repository queue: unknown ({qs['reason']})"
    lines = [
        q_line,
        "- Physical i9 state: unknown (runner state is local to the workstation and shared across other repositories; an empty repository queue never implies physical i9 idleness)",
        f"- Replenishment pressure: {pressure['status_note']}",
    ]
    for c, nums in pressure["review_ready"]:
        refs = ", ".join(f"#{n}" for n in nums)
        lines.append(
            f"- Shortest path (review PR): **{c['id']}** (PR {refs}, declared P{c['priority']}, {c['kind']}): {c['title']}"
        )
    for tier, c in pressure["actionable"]:
        label = "run" if tier == 1 else "upstream build"
        needs = ", ".join(c.get("needs", []))
        needs_note = f", needs {needs}" if needs else ""
        lines.append(
            f"- Shortest path ({label}): **{c['id']}** (P1 effective, declared P{c['priority']}, {c['kind']}{needs_note}): {c['title']}"
        )
    for _, c, missing in pressure["capability_blocked"]:
        lines.append(
            f"- Capability-blocked handoff (needs {', '.join(missing)}; requires capable participant): **{c['id']}** (declared P{c['priority']}, {c['kind']}): {c['title']}"
        )
    for c, note in pressure["in_progress"]:
        lines.append(
            f"- In progress / held: **{c['id']}** ({note}, declared P{c['priority']}, {c['kind']})"
        )
    return lines


def _read_delta_records():
    """Parse delta headers including optional structured `verdict:` (never inferred from prose)."""
    records = []
    d = ROOT / "deltas"
    if not d.is_dir():
        return records
    for p in sorted(d.glob("*.md"), reverse=True):
        if p.name == "README.md":
            continue
        lines = p.read_text(encoding="utf-8", errors="replace").splitlines()
        head = _parse_head(lines, DELTA_HEAD)
        verdict = ""
        for line in lines[:10]:
            if not line.strip():
                break
            if line.startswith("verdict:"):
                val = line.split(":", 1)[1].strip().lower()
                if val in DELTA_VERDICTS:
                    verdict = val
                break
        head["verdict"] = verdict
        records.append((p, head))
    return records


def _claim_recipe(c, entries):
    """Join claim `c` to a single workstation recipe name, or fail closed on ambiguity."""
    explicit = str(c.get("recipe", "")).strip()
    if explicit:
        return explicit, None
    cid = c["id"]
    pr = c.get("pr") if isinstance(c.get("pr"), int) and c.get("pr") > 0 else None
    matches = []
    for recipe, _branch, raw in entries:
        if recipe == f"bench-{cid}" or re.search(rf"\b{re.escape(cid)}\b", raw):
            matches.append(recipe)
        elif pr is not None and re.search(rf"#{pr}\b", raw):
            matches.append(recipe)
    unique = list(dict.fromkeys(matches))
    if len(unique) == 1:
        return unique[0], None
    if len(unique) > 1:
        return None, f"ambiguous recipe join ({', '.join(unique)})"
    return None, None


def _is_ordinary_ci_claim(c, recipe):
    """Whether a build claim follows ordinary CI/native acceptance rather than an i9 run."""
    vk = str(c.get("validation_kind", "")).strip().lower()
    if vk == "ci":
        return True
    if vk in ("diagnostic", "adoption") or recipe is not None:
        return False
    if c.get("kind") != "build":
        return False
    blob = " ".join(str(c.get(k, "")) for k in ("stop_test", "done_when")).lower()
    if "no separate workstation run" in blob or "no separate i9" in blob:
        return True
    return not _mentions_workstation(c)


def _claim_successors(c, claims_by_id):
    """Find concrete downstream successor claims linked from or to `c`."""
    found = []
    for key in ("successor", "successors"):
        val = c.get(key)
        if isinstance(val, str) and val.strip():
            found.append(val.strip())
        elif isinstance(val, list):
            found.extend(str(x).strip() for x in val if str(x).strip())
    ref = f"frontier/claims/{c['id']}.toml"
    for other_id, other in claims_by_id.items():
        if other_id == c["id"]:
            continue
        if other.get("kind") not in ("build", "run", "ops"):
            continue
        links = [str(x) for x in (other.get("links") or [])]
        if ref in links:
            found.append(other_id)
    out = []
    for sid in dict.fromkeys(found):
        if sid in claims_by_id:
            out.append(claims_by_id[sid])
    return out


def _conflicting_successors(succs):
    """Return True if >=2 active/idea successors claim overlapping mechanisms or paths."""
    live_succs = [s for s in succs if s.get("status") not in ("done", "dropped")]
    if len(live_succs) < 2:
        return False
    for i, a in enumerate(live_succs):
        a_mechs = set(a.get("mechanisms") or [])
        a_paths = a.get("owned_paths") or []
        for b in live_succs[i + 1 :]:
            if a_mechs & set(b.get("mechanisms") or []):
                return True
            if any(overlaps(pa, pb) for pa in a_paths for pb in (b.get("owned_paths") or [])):
                return True
    return False


def _inspect_recipe_evidence(recipe, pin_sha, queue_state):
    """Inspect archived bundles for `recipe` against `pin_sha`; fail closed on corruption."""
    ev_sha = queue_state.get("ev_sha")
    bundles_by_dir = queue_state.get("bundles_by_dir") or {}
    tree_files = queue_state.get("tree_files")
    cache = queue_state.setdefault("bundle_cache", {})
    if not ev_sha:
        return {"error": "origin/evidence unavailable", "matched": [], "superseded": []}
    dirs = list(dict.fromkeys([recipe, recipe.removeprefix("bench-")]))
    matched, superseded = [], []
    for d in dirs:
        for rel in bundles_by_dir.get(d, []):
            try:
                if rel not in cache:
                    cache[rel] = _bundle_inspect(ev_sha, rel, tree_files)
                info = cache[rel]
            except (OSError, tarfile.TarError, EOFError, ValueError) as exc:
                return {"error": f"corrupt/unreadable evidence {rel}: {exc}", "matched": [], "superseded": []}
            if pin_sha and pin_sha in info["commits"]:
                if info["sidecar"] == "mismatch":
                    return {
                        "error": f"SHA-256 sidecar mismatch for {rel}",
                        "matched": [],
                        "superseded": [],
                    }
                ev_commit = info.get("ev_commit")
                if not ev_commit:
                    ev_commit = _evidence_bundle_commit(ev_sha, rel)
                    info["ev_commit"] = ev_commit
                stamp = pathlib.PurePosixPath(rel).name.removesuffix(".tar.gz")
                matched.append(
                    {
                        "rel": rel,
                        "stamp": stamp,
                        "ev_commit": ev_commit,
                        "sha256": info["sha256"],
                        "sidecar": info["sidecar"],
                    }
                )
            elif info["commits"]:
                superseded.append(rel)
    return {"error": None, "matched": matched, "superseded": superseded}


def _delta_disposes_bundle(claim_deltas, bundle):
    """Return matching delta record if a delta for this claim cites this bundle's commit/stamp/sha."""
    tokens = {
        bundle["ev_commit"][:8].lower(),
        bundle["ev_commit"].lower(),
        bundle["stamp"].lower(),
        bundle["sha256"][:12].lower(),
    }
    for p, h in claim_deltas:
        ev = h.get("evidence", "").lower()
        if any(tok in ev for tok in tokens):
            return p, h
    return None


def _commits_since_tag():
    """Return (tag, commits, default_commits, experimental_only, recalibration_needed) or None."""
    rc, tag = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", "origin/master")
    if rc != 0 or not tag:
        return None
    rc, log = git(
        "log", "--first-parent", "--format=%h %s", f"{tag}..origin/master", "--", *RELEASE_PATHS
    )
    commits = [line for line in log.splitlines() if line.strip()] if rc == 0 else []
    ledger = _ledger_rows() or []
    by_pr = {r["pr"]: r.get("state", "") for r in ledger}
    default_commits = []
    exp_commits = []
    for line in commits:
        prs_in_line = [int(m) for m in PR_SUBJECT_RE.findall(line)]
        if prs_in_line and all(
            pr in by_pr and by_pr[pr] in NON_DEFAULT_LEDGER_STATES for pr in prs_in_line
        ):
            exp_commits.append(line)
        else:
            default_commits.append(line)
    experimental_only = bool(commits) and not default_commits
    recal = False
    if default_commits:
        rc_d, changed = git("diff", "--name-only", f"{tag}..origin/master", "--", *RELEASE_PATHS)
        if rc_d == 0:
            recal = any(
                any(overlaps(p, rp) for rp in RECALIBRATION_PATHS)
                for p in changed.splitlines()
                if p.strip()
            )
    return {
        "tag": tag,
        "commits": commits,
        "default_commits": default_commits,
        "exp_commits": exp_commits,
        "experimental_only": experimental_only,
        "recalibration": recal,
    }


def _load_preflight_classifier():
    """Dynamically reuse bench/release_preflight.py's classify_paths when present."""
    mod_path = REPO / "bench" / "release_preflight.py"
    if not mod_path.is_file():
        return None
    try:
        import importlib.util

        spec = importlib.util.spec_from_file_location("_mibz2_release_preflight", mod_path)
        if spec is None or spec.loader is None:
            return None
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        fn = getattr(mod, "classify_paths", None)
        return fn if callable(fn) else None
    except Exception:
        return None


def classify_release_paths(paths):
    """Classify changed paths into performance inputs, worker-cost (§5c), and safe metadata."""
    norm = [str(p).strip().lstrip("./") for p in paths if str(p).strip()]
    fn = _load_preflight_classifier()
    if fn is not None:
        try:
            res = fn(norm)
            if isinstance(res, dict):
                perf = list(
                    res.get("performance_relevant")
                    or res.get("performance_paths")
                    or res.get("performance")
                    or []
                )
                worker = list(res.get("worker_cost_paths") or res.get("worker_cost") or [])
                non_perf = list(res.get("non_performance_paths") or res.get("non_performance") or [])
                if perf or worker or non_perf or not norm:
                    return {
                        "performance_inputs": perf,
                        "worker_cost": worker,
                        "non_performance": non_perf,
                        "source": "bench/release_preflight.py",
                    }
        except Exception:
            pass
    perf, worker, non_perf = [], [], []
    for p in norm:
        if any(overlaps(p, rp) for rp in PERFORMANCE_INPUT_PATHS):
            perf.append(p)
            if any(overlaps(p, wp) for wp in RECALIBRATION_PATHS):
                worker.append(p)
        elif p in NON_PERFORMANCE_EXACT or any(p.startswith(pref) for pref in NON_PERFORMANCE_PREFIXES):
            non_perf.append(p)
        else:
            # Fail closed: unknown top-level paths count as performance-relevant.
            perf.append(p)
    return {
        "performance_inputs": perf,
        "worker_cost": worker,
        "non_performance": non_perf,
        "source": "frontier-builtin",
    }


def performance_input_fingerprint(ref="origin/master"):
    """Compute a stable SHA-256 fingerprint of performance-input files at `ref`."""
    rc_c, commit = git("rev-parse", "--verify", "-q", f"{ref}^{{commit}}")
    if rc_c != 0 or not commit:
        return {
            "fingerprint": None,
            "full_sha256": None,
            "ref": ref,
            "commit": None,
            "scope": list(PERFORMANCE_INPUT_PATHS),
            "error": f"cannot resolve commit for {ref}",
        }
    rc_t, tree = git("ls-tree", "-r", "--full-tree", commit, "--", *PERFORMANCE_INPUT_PATHS)
    if rc_t != 0:
        return {
            "fingerprint": None,
            "full_sha256": None,
            "ref": ref,
            "commit": commit,
            "scope": list(PERFORMANCE_INPUT_PATHS),
            "error": f"git ls-tree failed for {ref}: {tree}",
        }
    lines = sorted(line for line in tree.splitlines() if line.strip())
    digest = hashlib.sha256("\n".join(lines).encode("utf-8")).hexdigest()
    return {
        "fingerprint": digest[:16],
        "full_sha256": digest,
        "ref": ref,
        "commit": commit,
        "scope": list(PERFORMANCE_INPUT_PATHS),
        "error": None,
    }


def candidate_invalidation_check(pinned_commit, current_ref="origin/master"):
    """Check whether `current_ref` invalidates a candidate validated at `pinned_commit`."""
    pin_fp = performance_input_fingerprint(pinned_commit)
    cur_fp = performance_input_fingerprint(current_ref)
    if pin_fp["error"] or cur_fp["error"]:
        return {
            "invalidated": None,
            "safe_metadata_only": False,
            "changed_perf_paths": [],
            "changed_non_perf_paths": [],
            "pinned_fp": pin_fp["fingerprint"],
            "current_fp": cur_fp["fingerprint"],
            "error": pin_fp["error"] or cur_fp["error"],
        }
    if pin_fp["commit"] == cur_fp["commit"]:
        return {
            "invalidated": False,
            "safe_metadata_only": True,
            "changed_perf_paths": [],
            "changed_non_perf_paths": [],
            "pinned_fp": pin_fp["fingerprint"],
            "current_fp": cur_fp["fingerprint"],
            "error": None,
        }
    rc, diff = git("diff", "--name-only", pin_fp["commit"], cur_fp["commit"])
    if rc != 0:
        return {
            "invalidated": None,
            "safe_metadata_only": False,
            "changed_perf_paths": [],
            "changed_non_perf_paths": [],
            "pinned_fp": pin_fp["fingerprint"],
            "current_fp": cur_fp["fingerprint"],
            "error": f"git diff failed between {pinned_commit} and {current_ref}: {diff}",
        }
    changed = [line.strip() for line in diff.splitlines() if line.strip()]
    classified = classify_release_paths(changed)
    invalidated = pin_fp["full_sha256"] != cur_fp["full_sha256"] or bool(
        classified["performance_inputs"]
    )
    return {
        "invalidated": invalidated,
        "safe_metadata_only": not invalidated,
        "changed_perf_paths": classified["performance_inputs"],
        "changed_non_perf_paths": classified["non_performance"],
        "pinned_fp": pin_fp["fingerprint"],
        "current_fp": cur_fp["fingerprint"],
        "error": None,
    }


def _is_optional_experimental_claim(c):
    """Whether `c` is an optional experimental/adoption candidate, not a release gate."""
    cid = c.get("id", "")
    if cid.startswith("release-"):
        return False
    vk = str(c.get("validation_kind", "")).strip().lower()
    if vk in ("adoption", "diagnostic"):
        return True
    if c.get("kind") in ("probe", "explore", "synthesise"):
        return True
    mechs = " ".join(str(m).lower() for m in (c.get("mechanisms") or []))
    if any(tok in mechs for tok in ("release", "preflight", "recalibration", "regression-gate")):
        return False
    if "forward-anchor-lanes" in mechs or "bounded-slab" in cid or "experimental" in mechs:
        return True
    return False


def _is_release_gate_claim(c):
    """Whether a linked claim is an actual release gate / recalibration dependency."""
    if _is_optional_experimental_claim(c):
        return False
    if c.get("kind") == "ops":
        return True
    cid = str(c.get("id", "")).lower()
    mechs = " ".join(str(m).lower() for m in (c.get("mechanisms") or []))
    gate_tokens = ("release", "preflight", "recalibrat", "regression-gate", "crossover")
    return any(tok in cid or tok in mechs for tok in gate_tokens)


def _release_dependency_ids(rel, claims_by_id):
    """Return (dep_ids, missing_dep_ids) from explicit `depends_on` or release-gate `links`."""
    explicit = rel.get("depends_on")
    if isinstance(explicit, list) and explicit:
        present, missing = [], []
        for raw in explicit:
            dep_id = str(raw).strip()
            if not dep_id or dep_id == rel["id"]:
                continue
            if dep_id in claims_by_id:
                present.append(dep_id)
            else:
                missing.append(dep_id)
        return list(dict.fromkeys(present)), list(dict.fromkeys(missing))
    found = []
    for link in rel.get("links") or []:
        s = str(link).strip()
        m = re.match(r"^frontier/claims/([a-z0-9._-]+)\.toml$", s)
        if not m:
            continue
        dep_id = m.group(1)
        if dep_id == rel["id"] or dep_id not in claims_by_id:
            continue
        if _is_release_gate_claim(claims_by_id[dep_id]):
            found.append(dep_id)
    return list(dict.fromkeys(found)), []


def _claim_touches_performance_inputs(c):
    """Whether a claim's `owned_paths` intersect candidate performance inputs."""
    paths = c.get("owned_paths") or []
    if not paths:
        return False
    return bool(classify_release_paths(paths)["performance_inputs"])


def release_completion_state(
    claims,
    all_holds,
    flags,
    prs,
    pr_error,
    review_lines,
    pending,
    queue_state,
    can=None,
    *,
    deltas_by_claim=None,
    prs_by_claim=None,
):
    """Compute persistent P1 release completion state across all RELEASING §2a stages."""
    result = {
        "stage": "no-releasable-work",
        "derived_p1": False,
        "items": [],
        "effective_priority": {},
        "release_critical_ids": set(),
        "candidate_validation": None,
        "summary_lines": [],
        "fail_closed": None,
    }
    info = _commits_since_tag()
    claims_by_id = {c["id"]: c for c in claims}
    live_releases = [
        c
        for c in sorted(claims, key=lambda x: x["id"])
        if c["id"].startswith("release-") and c.get("status") not in ("done", "dropped")
    ]
    done_releases = [
        c
        for c in sorted(claims, key=lambda x: x["id"])
        if c["id"].startswith("release-") and c.get("status") == "done"
    ]
    live_holds = {k: v for k, (_, v) in all_holds.items() if live(v)}
    try:
        local_cfg = config()
        max_open = local_cfg.get("max_open_claims", 12)
    except (OSError, ValueError):
        local_cfg = {}
        max_open = 12
    hold_cap = swarm_state("origin/master")["cap"]
    n_open = sum(c.get("status") == "open" for c in claims)
    live_cap_reached = len(live_holds) >= hold_cap

    if deltas_by_claim is None:
        deltas_by_claim = {}
        for p, h in _read_delta_records():
            cid = h.get("claim", "").strip()
            if cid and cid != "none":
                deltas_by_claim.setdefault(cid, []).append((p, h))

    pr_unavailable = prs is None or bool(
        review_lines and review_lines[0].startswith("- UNAVAILABLE:")
    )
    queue_unavailable = queue_state.get("state") == "unknown"
    dispatch_err = str(queue_state.get("workflow_dispatch_error") or "").strip()
    if prs_by_claim is None:
        prs_by_claim = {}
        if prs is not None:
            for pr in prs:
                cid = claim_header(pr.get("body"))
                if cid and cid != "none":
                    prs_by_claim.setdefault(cid, []).append(pr)

    def dep_blockers(c, *, allow_parked=False):
        cid = c["id"]
        b = []
        if c.get("needs_louis"):
            b.append(f"needs_louis: {c['needs_louis']}")
        if any(_flag_matches(h, cid, c) for _, h in flags):
            b.append("open flag")
        if cid in live_holds:
            holder = live_holds[cid].get("holder", "unknown")
            if not (allow_parked and live_holds[cid].get("phase") == "parked"):
                b.append(f"held by {holder}")
        else:
            paths = c.get("owned_paths", []) if c.get("zone") == "striated" else []
            hit = conflicts(cid, paths, c.get("mechanisms", []), all_holds)
            if hit:
                other_id, holder, shared = hit[0]
                b.append(f"blocked by live hold {other_id} ({holder}) on {', '.join(shared)}")
            elif live_cap_reached and c.get("status") == "open":
                b.append(f"live-hold cap ({len(live_holds)}/{hold_cap})")
        if can:
            missing = sorted(set(c.get("needs", [])) - can)
            if missing:
                b.append(f"capability-blocked (needs {', '.join(missing)})")
        return b

    # Fail-closed git tag lookup: never silently drop pressure if git describe fails.
    if info is None:
        reason = "cannot determine last release tag on origin/master"
        result["stage"] = "unknown"
        result["derived_p1"] = bool(live_releases)
        result["fail_closed"] = f"unknown ({reason})"
        rel_note = (
            f"; unresolved release claim(s): {', '.join(r['id'] for r in live_releases)}"
            if live_releases
            else ""
        )
        result["summary_lines"] = [f"- Release completion: unknown ({reason}{rel_note})"]
        result["items"].append(
            {
                "id": live_releases[0]["id"] if live_releases else "release-state",
                "stage": "unknown",
                "derived_p1": bool(live_releases),
                "action": f"unknown ({reason}{rel_note})",
                "blockers": ["release tag unavailable"],
                "evidence": "",
            }
        )
        return result

    tag = info["tag"]
    fp_info = performance_input_fingerprint("origin/master")
    fp_note = f"perf-fp {fp_info['fingerprint']}" if fp_info["fingerprint"] else "perf-fp unknown"
    entries = queue_state.get("entries") or []
    queued_recipes = {r for r, _, _ in entries}
    ready_tags = queue_state.get("ready_tags") or {}
    hold_tags = queue_state.get("hold_tags") or set()

    # Case A: No live release claims
    if not live_releases:
        if info["default_commits"]:
            recal_note = (
                "; check pre-release worker-count recalibration / crossover (docs/RELEASING.md §5c)"
                if info["recalibration"]
                else ""
            )
            action = (
                f"{len(info['default_commits'])} default-path software commit(s) on master since "
                f"{tag} ({fp_note}); open release-<version> at P1 and run docs/RELEASING.md{recal_note}"
            )
            result["stage"] = "release-due-unclaimed"
            result["derived_p1"] = True
            result["summary_lines"] = [
                f"- [release-due-unclaimed] (P1 persistent): {action}"
            ]
            result["items"].append(
                {
                    "id": f"release-after-{tag}",
                    "stage": "merged-default",
                    "completion_stage": "release-due-unclaimed",
                    "derived_p1": True,
                    "action": action,
                    "blockers": [],
                    "evidence": tag,
                }
            )
            return result
        if info["experimental_only"]:
            result["stage"] = "no-releasable-work"
            result["derived_p1"] = False
            result["summary_lines"] = ["- nothing"]
            result["items"].append(
                {
                    "id": f"experimental-since-{tag}",
                    "stage": "experimental-only",
                    "completion_stage": "no-releasable-work",
                    "derived_p1": False,
                    "action": (
                        f"{len(info['exp_commits'])} experimental-only software commit(s) since {tag}; "
                        "does not by itself imply a production performance release"
                    ),
                    "blockers": [],
                    "evidence": tag,
                }
            )
            return result
        if done_releases:
            result["stage"] = "complete"
        else:
            result["stage"] = "no-releasable-work"
        result["derived_p1"] = False
        result["summary_lines"] = ["- nothing"]
        return result

    # Case B: One or more live release claims -> persistent P1 completion pressure until done!
    primary_stage = None
    for rel in live_releases:
        rel_id = rel["id"]
        rel_status = rel.get("status", "open")
        own_tag = "v" + rel_id.removeprefix("release-").replace("-", ".")
        result["release_critical_ids"].add(rel_id)
        rc_t, tag_sha = git("rev-parse", "--verify", "-q", f"refs/tags/{own_tag}^{{commit}}")

        # B1. Published tag exists -> published-awaiting-reporting until claim is done
        if rc_t == 0 and tag_sha:
            scaling_note = "awaiting post-tag release-scaling/crossover recording"
            blockers = dep_blockers(rel, allow_parked=True)
            needs_scaling_dispatch = False
            if queue_unavailable:
                scaling_note = f"unknown ({queue_state.get('reason', 'queue unavailable')}); verify bench-release-scaling at {tag_sha[:8]}"
            else:
                ev = _inspect_recipe_evidence("bench-release-scaling", tag_sha, queue_state)
                scaling_ready = ready_tags.get("bench-release-scaling")
                if ev["error"]:
                    scaling_note = f"unknown ({ev['error']})"
                    blockers.append(f"unverified scaling evidence: {ev['error']}")
                elif ev["matched"]:
                    b = ev["matched"][0]
                    scaling_note = (
                        f"release-scaling evidence archived at origin/evidence {b['ev_commit'][:8]}; "
                        "verify SHA-256 and record in CHANGELOG, then mark release done"
                    )
                elif scaling_ready == tag_sha:
                    scaling_note = f"bench-release-scaling pinned at {tag_sha[:8]} awaiting i9 bundle"
                elif scaling_ready and scaling_ready != tag_sha:
                    needs_scaling_dispatch = True
                    blockers.append(
                        f"stale ready/bench-release-scaling tag ({scaling_ready[:8]} != {tag_sha[:8]})"
                    )
                    scaling_note = (
                        f"stale ready/bench-release-scaling tag ({scaling_ready[:8]} != {tag_sha[:8]}); "
                        f"re-dispatch run-signal.yml for bench-release-scaling at {tag_sha[:8]}"
                    )
                else:
                    needs_scaling_dispatch = True
                    sup_s = " (prior scaling receipt is stale/for older commit)" if ev["superseded"] else ""
                    scaling_note = (
                        f"queue/confirm bench-release-scaling at {tag_sha[:8]}{sup_s} and record in CHANGELOG"
                    )
            if needs_scaling_dispatch:
                if dispatch_err:
                    blockers.append(f"inaccessible workflow-dispatch ({dispatch_err})")
                elif can is not None and "workflow-dispatch" not in can and not any(
                    "workflow-dispatch" in b for b in blockers
                ):
                    blockers.append("capability-blocked (needs workflow-dispatch)")
            if not blockers and rel_status == "open":
                result["effective_priority"][rel_id] = 1
            stage_key = "unknown" if queue_unavailable else "published-awaiting-reporting"
            if primary_stage is None:
                primary_stage = stage_key
            result["derived_p1"] = True
            action = f"tagged {own_tag} ({stage_key}): {scaling_note}"
            b_str = f" [blocked: {'; '.join(blockers)}]" if blockers else ""
            result["summary_lines"].append(
                f"- **{rel_id}** [`{stage_key}`] (P1 persistent): {action}{b_str}"
            )
            result["items"].append(
                {
                    "id": rel_id,
                    "stage": "released",
                    "completion_stage": stage_key,
                    "derived_p1": True,
                    "action": action,
                    "blockers": blockers,
                    "evidence": own_tag,
                }
            )
            continue

        # B2. Untagged live release -> inspect dependencies, recalibration, preflight pin & evidence
        rel_blockers = dep_blockers(rel, allow_parked=True)
        rel_deltas = deltas_by_claim.get(rel_id, [])
        rel_prs = prs_by_claim.get(rel_id, [])
        if len(rel_prs) > 1:
            dup_refs = ", ".join(f"#{p['number']}" for p in rel_prs)
            rel_blockers.append(f"duplicate open PRs for {rel_id} ({dup_refs})")
        rel_pr_failed = any(
            p.get("checks_failed") is True or p.get("checks_state") in ("failure", "error")
            for p in rel_prs
        )
        dep_ids, missing_dep_ids = _release_dependency_ids(rel, claims_by_id)
        unmet_deps = []
        done_deps = []
        next_eligible_actions = []

        for mid in missing_dep_ids:
            rel_blockers.append(f"unknown dependency claim: {mid}")
            next_eligible_actions.append(f"reconcile missing release dependency {mid}")

        for dep_id in dep_ids:
            dep = claims_by_id[dep_id]
            dstatus = dep.get("status")
            if dstatus == "done":
                done_deps.append(dep_id)
                continue
            if dstatus == "dropped":
                continue
            unmet_deps.append(dep)
            result["release_critical_ids"].add(dep_id)
            d_prs = prs_by_claim.get(dep_id, [])
            d_blockers = dep_blockers(dep, allow_parked=True)
            d_failed = any(
                p.get("checks_failed") is True or p.get("checks_state") in ("failure", "error")
                for p in d_prs
            )
            if len(d_prs) > 1:
                dup_refs = ", ".join(f"#{p['number']}" for p in d_prs)
                next_eligible_actions.append(
                    f"reconcile duplicate open PRs for {dep_id} ({dup_refs}) before taking another session"
                )
            elif d_prs:
                pr0 = d_prs[0]
                pr_num = pr0["number"]
                pr_sha = pr0["head"]["sha"][:12]
                if d_failed:
                    next_eligible_actions.append(
                        f"fix failing checks on release dependency {dep_id} (PR #{pr_num})"
                    )
                elif pr0.get("draft"):
                    next_eligible_actions.append(
                        f"finish draft PR #{pr_num} for {dep_id} (or use reviewed equivalent harness)"
                    )
                else:
                    # Independent review transfer is eligible even when parked/unheld!
                    if not dep.get("needs_louis") and not any(
                        _flag_matches(h, dep_id, dep) for _, h in flags
                    ):
                        result["effective_priority"][dep_id] = 1
                    transfer = f"take-review {dep_id} --pr {pr_num} --head {pr_sha} --by AGENT"
                    held_note = (
                        f" (currently held by {live_holds[dep_id].get('holder')})"
                        if dep_id in live_holds and live_holds[dep_id].get("phase") != "parked"
                        else ""
                    )
                    next_eligible_actions.append(
                        f"review/integrate {dep_id} PR #{pr_num} ({transfer}){held_note}"
                    )
            elif dstatus == "review":
                pr_num = dep.get("pr", "?")
                next_eligible_actions.append(
                    f"reconcile review state for {dep_id} (stored PR #{pr_num})"
                )
            elif dstatus == "open":
                if not d_blockers:
                    result["effective_priority"][dep_id] = 1
                    next_eligible_actions.append(f"claim and complete release dependency {dep_id}")
                else:
                    next_eligible_actions.append(
                        f"dependency {dep_id} blocked ({'; '.join(d_blockers)})"
                    )
            elif dstatus == "idea":
                if n_open >= max_open:
                    next_eligible_actions.append(
                        f"dependency {dep_id} blocked by admission cap ({n_open}/{max_open})"
                    )
                else:
                    next_eligible_actions.append(f"admit release dependency {dep_id} (currently idea)")
            else:
                next_eligible_actions.append(
                    f"unblock release dependency {dep_id} (status {dstatus})"
                )

        # Check resumability if release claim itself is marked blocked
        resumable = (
            rel_status == "blocked"
            and not unmet_deps
            and not missing_dep_ids
            and not rel.get("needs_louis")
            and not any(_flag_matches(h, rel_id, rel) for _, h in flags)
        )
        # Also actionable for preparation while release claim is blocked
        prep_resumable = rel_status == "blocked" and bool(next_eligible_actions) and not rel.get("needs_louis")

        # Preflight recipe & candidate pin inspection
        preflight_recipe = str(rel.get("preflight_recipe") or "bench-release-preflight").strip()
        explicit_pin = str(rel.get("candidate_pin") or "").strip()
        ready_pin = ready_tags.get(preflight_recipe)
        stale_ready_pin = bool(explicit_pin and ready_pin and ready_pin != explicit_pin)
        active_pin = explicit_pin or ready_pin or ""
        pin_invalidation = (
            candidate_invalidation_check(active_pin, "origin/master") if active_pin else None
        )

        # Fail-closed when queue or PR discovery is unavailable: retain visible release pressure!
        if queue_unavailable or pr_unavailable:
            missing_src = []
            if queue_unavailable:
                missing_src.append(queue_state.get("reason", "queue unavailable"))
            if pr_unavailable:
                missing_src.append(pr_error or "PR discovery unavailable")
            why_unk = "; ".join(missing_src)
            stage_key = "unknown"
            action = (
                f"release-in-progress: {own_tag} not yet tagged ({len(info['default_commits'])} default "
                f"commit(s) since {tag}, {fp_note}); fail-closed on consequential actions ({why_unk})"
            )
            blockers = list(rel_blockers) + [f"unknown state: {why_unk}"]
            if rel_status == "blocked":
                blockers.insert(0, "claim blocked")
            if primary_stage is None:
                primary_stage = stage_key
            result["derived_p1"] = True
            result["fail_closed"] = f"unknown ({why_unk})"
            result["summary_lines"].append(
                f"- **{rel_id}** [`{stage_key}`] (P1 persistent): {action}"
            )
            result["items"].append(
                {
                    "id": rel_id,
                    "stage": stage_key,
                    "completion_stage": stage_key,
                    "derived_p1": True,
                    "action": action,
                    "blockers": blockers,
                    "evidence": tag,
                }
            )
            continue

        # Inspect preflight evidence if we have an active pin
        ev_info = None
        if active_pin:
            ev_info = _inspect_recipe_evidence(preflight_recipe, active_pin, queue_state)

        # Determine exact release completion stage
        stage_key = "preparing"
        action_parts = []
        blockers = list(rel_blockers)
        if rel_pr_failed:
            blockers.append("failed checks on release PR")
        if stale_ready_pin:
            blockers.append(
                f"stale ready/{preflight_recipe} tag ({ready_pin[:8]} != candidate_pin {explicit_pin[:8]})"
            )

        # Record candidate_validation lock info when a valid candidate is pinned
        if active_pin and pin_invalidation and pin_invalidation["error"] is None:
            result["candidate_validation"] = {
                "release_id": rel_id,
                "tag": own_tag,
                "pin_sha": active_pin,
                "fingerprint": pin_invalidation["pinned_fp"],
                "current_fingerprint": pin_invalidation["current_fp"],
                "invalidated": bool(pin_invalidation["invalidated"]),
                "changed_perf_paths": pin_invalidation["changed_perf_paths"],
                "scope": list(PERFORMANCE_INPUT_PATHS),
            }

        if missing_dep_ids:
            stage_key = "unknown"
            action_parts.append(
                f"release-in-progress: {own_tag} not yet tagged; missing dependency claim(s): {', '.join(missing_dep_ids)}"
            )
        elif ev_info is not None and ev_info["error"]:
            stage_key = "unknown"
            blockers.append(f"unverified preflight evidence: {ev_info['error']}")
            action_parts.append(
                f"release-in-progress: {own_tag} not yet tagged; preflight evidence invalid/unreadable ({ev_info['error']}); fix/verify before advancing"
            )
        elif pin_invalidation is not None and pin_invalidation["error"]:
            stage_key = "unknown"
            blockers.append(pin_invalidation["error"])
            action_parts.append(
                f"release-in-progress: {own_tag} not yet tagged; candidate pin {active_pin[:8]} unverifiable ({pin_invalidation['error']})"
            )
        elif pin_invalidation is not None and pin_invalidation["invalidated"]:
            stage_key = "gate-failed"
            changed_s = ", ".join(pin_invalidation["changed_perf_paths"][:4]) or "performance inputs"
            blockers.append(
                f"candidate pin {active_pin[:8]} invalidated by {changed_s} "
                f"(fp {pin_invalidation['pinned_fp']} -> {pin_invalidation['current_fp']})"
            )
            action_parts.append(
                f"release-in-progress: {own_tag} candidate pin {active_pin[:8]} invalidated by {changed_s}; "
                f"re-pin {preflight_recipe} at current master ({fp_note})"
            )
        elif rel_pr_failed:
            stage_key = "gate-failed"
            action_parts.append(
                f"release-in-progress: {own_tag} release PR has failing checks; fix before publishing"
            )
        elif ev_info is not None and ev_info["matched"]:
            bundle = ev_info["matched"][0]
            disp = _delta_disposes_bundle(rel_deltas, bundle)
            ev_ref = f"origin/evidence {bundle['ev_commit'][:8]} ({bundle['stamp']})"
            if disp is None:
                stage_key = "returned-unread"
                if not blockers and rel_status == "open":
                    result["effective_priority"][rel_id] = 1
                action_parts.append(
                    f"release-in-progress: {own_tag} preflight bundle returned unread ({ev_ref}); "
                    f"read, verify SHA-256, and record explicit verdict for {preflight_recipe} (never infer pass from arrival)"
                )
            else:
                _dp, dh = disp
                verdict = dh.get("verdict", "")
                if verdict in ("preflight-pass", "adoption-pass", "ci-pass"):
                    if dispatch_err:
                        blockers.append(f"inaccessible workflow-dispatch ({dispatch_err})")
                    elif can is not None and "workflow-dispatch" not in can and not any(
                        "workflow-dispatch" in b for b in blockers
                    ):
                        blockers.append("capability-blocked (needs workflow-dispatch)")
                    if unmet_deps or blockers:
                        stage_key = "blocked-on-named-gate"
                        action_parts.append(
                            f"release-in-progress: {own_tag} preflight passed ({ev_ref}) but blocked on remaining gate(s)"
                        )
                    else:
                        stage_key = "ready-to-publish"
                        if rel_status == "open":
                            result["effective_priority"][rel_id] = 1
                        action_parts.append(
                            f"release-in-progress: {own_tag} verified ready to publish "
                            f"(candidate {active_pin[:8]}, {fp_note}, {ev_ref}); run docs/RELEASING.md §4"
                        )
                elif verdict in ("preflight-fail", "stop", "kill", "not-adopted", "void", "incomplete"):
                    stage_key = "gate-failed"
                    if not blockers and rel_status == "open":
                        result["effective_priority"][rel_id] = 1
                    action_parts.append(
                        f"release-in-progress: {own_tag} preflight {verdict} ({ev_ref}); "
                        "fix regression/defect and re-pin candidate"
                    )
                else:
                    stage_key = "unknown"
                    blockers.append(f"disposing delta lacks structured verdict ({ev_ref})")
                    action_parts.append(
                        f"release-in-progress: {own_tag} bundle {ev_ref} lacks structured verdict; record explicit verdict"
                    )
        elif active_pin and ready_pin == active_pin and preflight_recipe in queued_recipes:
            stage_key = "queued-exact-candidate"
            sup_note = (
                f"; prior evidence superseded by pin {active_pin[:8]}"
                if ev_info and ev_info["superseded"]
                else ""
            )
            hold_note = f"; hold/{preflight_recipe} set" if preflight_recipe in hold_tags else ""
            action_parts.append(
                f"release-in-progress: {own_tag} exact candidate {active_pin[:8]} ({fp_note}) queued via "
                f"{preflight_recipe} awaiting i9 bundle{sup_note}{hold_note}; defer unrelated performance-input merges (branch/metadata work OK)"
            )
        else:
            # Preparing or blocked on named gate(s)
            if dispatch_err and not unmet_deps:
                blockers.append(f"inaccessible workflow-dispatch ({dispatch_err})")
            elif (
                not unmet_deps
                and preflight_recipe in queued_recipes
                and ready_pin != active_pin
                and can is not None
                and "workflow-dispatch" not in can
                and not any("workflow-dispatch" in b for b in blockers)
            ):
                blockers.append("capability-blocked (needs workflow-dispatch)")
            if rel_status == "blocked" or unmet_deps or blockers:
                stage_key = "blocked-on-named-gate"
            else:
                stage_key = "preparing"
            if rel_status == "blocked" and "claim blocked" not in blockers:
                blockers.insert(0, "claim blocked")
            if not blockers and rel_status == "open":
                result["effective_priority"][rel_id] = 1
            commit_summary = (
                f"{len(info['default_commits'])} default commit(s) since {tag}"
                if info["default_commits"]
                else f"last tag {tag}"
            )
            action_parts.append(
                f"release-in-progress: {own_tag} not yet tagged ({commit_summary}, {fp_note})"
            )
            if stale_ready_pin:
                action_parts.append(
                    f"stale ready/{preflight_recipe} tag ({ready_pin[:8]} != {explicit_pin[:8]}); re-dispatch at {explicit_pin[:8]}"
                )
            elif ev_info and ev_info["superseded"]:
                action_parts.append(
                    f"stale receipt: prior {preflight_recipe} evidence superseded by {active_pin[:8]}; queue/re-pin current candidate"
                )
            if resumable:
                action_parts.append(
                    f"resumable now (dependencies done: {', '.join(done_deps) or 'none'}): "
                    f"reopen via normal transition `frontier.py mark {rel_id} --status open` (never force lease)"
                )
            elif next_eligible_actions:
                action_parts.append("next gate: " + "; ".join(next_eligible_actions))
                if prep_resumable:
                    action_parts.append(
                        f"preparation actionable while {rel_id} is blocked; resume {rel_id} on dependency completion"
                    )
            if info["recalibration"]:
                action_parts.append("§5c worker-count recalibration required before pinning")
            if not unmet_deps and not resumable:
                action_parts.append(
                    f"pin candidate and queue {preflight_recipe} (or reviewed equivalent harness) with queue priority over discretionary runs"
                )

        if primary_stage is None:
            primary_stage = stage_key
        result["derived_p1"] = True
        action = "; ".join(action_parts)
        b_str = f" [blocked: {'; '.join(blockers)}]" if blockers else ""
        result["summary_lines"].append(
            f"- **{rel_id}** [`{stage_key}`] (P1 persistent): {action}{b_str}"
        )
        result["items"].append(
            {
                "id": rel_id,
                "stage": stage_key,
                "completion_stage": stage_key,
                "derived_p1": True,
                "resumable": resumable,
                "action": action,
                "blockers": blockers,
                "evidence": active_pin[:8] if active_pin else tag,
            }
        )

    result["stage"] = primary_stage or "preparing"
    return result


def format_release_completion_lines(rel_state):
    """Render persistent P1 release completion lines for `brief` and `STATUS.md`."""
    lines = list(rel_state.get("summary_lines") or ["- nothing"])
    cv = rel_state.get("candidate_validation")
    if cv:
        if cv.get("invalidated"):
            lines.append(
                f"- Candidate validation INVALIDATED: pin {cv['pin_sha'][:8]} "
                f"(perf-fp {cv['fingerprint']} -> {cv['current_fingerprint']}); "
                f"changed: {', '.join(cv['changed_perf_paths'][:5])}"
            )
        else:
            lines.append(
                f"- Candidate validation active for {cv['tag']} at {cv['pin_sha'][:8]} "
                f"(perf-fp {cv['fingerprint']}, scope: {', '.join(cv['scope'])}): "
                "defer unrelated performance-input merges until published; "
                "independent branch work, required fixes, and metadata-only merges continue"
            )
    return lines


def order_review_lines(review_lines, release_critical_ids):
    """Order release-critical PRs ahead of ordinary PRs in the review list."""
    if not review_lines or review_lines[0].startswith("- UNAVAILABLE:") or not release_critical_ids:
        return review_lines
    rel_lines, other_lines = [], []
    for line in review_lines:
        matched_cid = None
        if line.startswith("- ") and ": " in line:
            cid = line[2:].split(": ", 1)[0].strip()
            if cid in release_critical_ids:
                matched_cid = cid
        if matched_cid:
            rel_lines.append(f"{line} [P1 release-critical]")
        else:
            other_lines.append(line)
    return rel_lines + other_lines


def release_pipeline_state(claims, queue_state):
    """Backward-compatible wrapper returning release pipeline items from release_completion_state."""
    rel = release_completion_state(
        claims, {}, [], [], None, ["- none"], set(), queue_state, can=None
    )
    return rel["items"]


def result_to_release(
    claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, pressure, can=None
):
    """Derive continuous result-to-release next actions, blockers, and effective P1 priority."""
    rel_state = release_completion_state(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, can=can
    )
    out = {
        "items": [],
        "effective_priority": dict(rel_state["effective_priority"]),
        "release_state": rel_state,
        "fail_closed": None,
    }
    if queue_state.get("state") == "unknown":
        out["fail_closed"] = f"unknown (fail-closed: {queue_state.get('reason', 'queue unavailable')})"
        # Retain visible unresolved release pressure even when failing closed!
        if rel_state["derived_p1"]:
            out["items"].extend(rel_state["items"])
        return out
    if prs is None or (review_lines and review_lines[0].startswith("- UNAVAILABLE:")):
        reason = pr_error or "open PR discovery unavailable"
        out["fail_closed"] = f"unknown (fail-closed: {reason})"
        if rel_state["derived_p1"]:
            out["items"].extend(rel_state["items"])
        return out

    claims_by_id = {c["id"]: c for c in claims}
    dead = _dead_end_ids()
    deltas = _read_delta_records()
    deltas_by_claim = {}
    for p, h in deltas:
        cid = h.get("claim", "").strip()
        if cid and cid != "none":
            deltas_by_claim.setdefault(cid, []).append((p, h))
    live_holds = {k: v for k, (_, v) in all_holds.items() if live(v)}
    try:
        cfg = config()
        max_open = cfg.get("max_open_claims", 12)
    except (OSError, ValueError):
        max_open = 12
    hold_cap = swarm_state("origin/master")["cap"]
    n_open = sum(c.get("status") == "open" for c in claims)
    live_cap_reached = len(live_holds) >= hold_cap
    prs_by_claim = {}
    for pr in prs:
        cid = claim_header(pr.get("body"))
        if cid and cid != "none":
            prs_by_claim.setdefault(cid, []).append(pr)

    entries = queue_state.get("entries") or []
    queued_recipes = {r for r, _, _ in entries}
    ready_tags = queue_state.get("ready_tags") or {}
    hold_tags = queue_state.get("hold_tags") or set()

    def common_blockers(c, *, allow_parked=False):
        cid = c["id"]
        blockers = []
        if c.get("needs_louis"):
            blockers.append(f"needs_louis: {c['needs_louis']}")
        if any(_flag_matches(h, cid, c) for _, h in flags):
            blockers.append("open flag")
        if cid in live_holds:
            holder = live_holds[cid].get("holder", "unknown")
            if not (allow_parked and live_holds[cid].get("phase") == "parked"):
                blockers.append(f"held by {holder}")
        else:
            paths = c.get("owned_paths", []) if c.get("zone") == "striated" else []
            hit = conflicts(cid, paths, c.get("mechanisms", []), all_holds)
            if hit:
                other_id, holder, shared = hit[0]
                blockers.append(f"blocked by live hold {other_id} ({holder}) on {', '.join(shared)}")
            elif live_cap_reached and c.get("status") == "open":
                blockers.append(f"live-hold cap ({len(live_holds)}/{hold_cap})")
        if can:
            missing = sorted(set(c.get("needs", [])) - can)
            if missing:
                blockers.append(f"capability-blocked (needs {', '.join(missing)})")
        return blockers

    for c in sorted(claims, key=lambda x: (x["priority"], x["id"])):
        cid = c["id"]
        status = c.get("status")
        cdeltas = deltas_by_claim.get(cid, [])
        verdicts = [(p, h) for p, h in cdeltas if h.get("verdict")]
        latest_verdict = verdicts[0][1]["verdict"] if verdicts else ""
        latest_verdict_ev = verdicts[0][1].get("evidence", "") if verdicts else ""

        # 1. Promising probes -> planned / successor admission
        if c.get("kind") in ("probe", "explore") and latest_verdict == "probe-pass":
            succs = _claim_successors(c, claims_by_id)
            if _conflicting_successors(succs):
                names = ", ".join(s["id"] for s in succs if s.get("status") not in ("done", "dropped"))
                out["items"].append(
                    {
                        "id": cid,
                        "stage": "unknown",
                        "derived_p1": False,
                        "action": f"conflicting successors ({names}); reconcile before admitting",
                        "blockers": ["conflicting successors"],
                        "evidence": latest_verdict_ev,
                    }
                )
                continue
            if not succs:
                out["items"].append(
                    {
                        "id": cid,
                        "stage": "planned",
                        "derived_p1": False,
                        "action": "open concrete successor claim (smallest build/validation step)",
                        "blockers": [],
                        "evidence": latest_verdict_ev,
                    }
                )
                continue
            idea_succs = [s for s in succs if s.get("status") == "idea"]
            active_or_done = [s for s in succs if s.get("status") in ("open", "review", "done")]
            if idea_succs and not active_or_done:
                succ = idea_succs[0]
                if n_open >= max_open:
                    out["items"].append(
                        {
                            "id": succ["id"],
                            "stage": "planned",
                            "derived_p1": False,
                            "action": f"successor of {cid} ready to admit",
                            "blockers": [f"admission cap ({n_open}/{max_open})"],
                            "evidence": latest_verdict_ev,
                        }
                    )
                else:
                    out["items"].append(
                        {
                            "id": succ["id"],
                            "stage": "planned",
                            "derived_p1": False,
                            "action": f"admit {succ['id']} (successor of {cid})",
                            "blockers": [],
                            "evidence": latest_verdict_ev,
                        }
                    )
            continue

        if status in ("done", "dropped", "idea"):
            continue
        if cid.startswith("release-"):
            continue

        # 2. Recipe-backed workstation validation claims (including parked/blocked claims!)
        recipe, recipe_err = _claim_recipe(c, entries)
        if recipe_err:
            out["items"].append(
                {
                    "id": cid,
                    "stage": "unknown",
                    "derived_p1": False,
                    "action": recipe_err,
                    "blockers": ["ambiguous recipe join"],
                    "evidence": "",
                }
            )
            continue

        if recipe is not None:
            in_queue = recipe in queued_recipes
            pin_sha = ready_tags.get(recipe)
            on_hold_tag = recipe in hold_tags
            blockers = common_blockers(c, allow_parked=True)
            if not in_queue or not pin_sha:
                missing_parts = []
                if not in_queue:
                    missing_parts.append("missing queue row")
                if not pin_sha:
                    missing_parts.append(f"missing ready/{recipe} pin")
                all_b = blockers + missing_parts
                eligible = not blockers
                if eligible and status == "open":
                    out["effective_priority"][cid] = 1
                out["items"].append(
                    {
                        "id": cid,
                        "stage": "prepared",
                        "derived_p1": eligible,
                        "action": f"queue {recipe} and confirm ready/{recipe} pin under standing authorisation",
                        "blockers": all_b,
                        "evidence": recipe,
                    }
                )
                continue

            ev = _inspect_recipe_evidence(recipe, pin_sha, queue_state)
            if ev["error"]:
                out["items"].append(
                    {
                        "id": cid,
                        "stage": "unknown",
                        "derived_p1": False,
                        "action": ev["error"],
                        "blockers": ["unverified evidence"],
                        "evidence": recipe,
                    }
                )
                continue

            if ev["matched"]:
                bundle = ev["matched"][0]
                disp = _delta_disposes_bundle(cdeltas, bundle)
                ev_ref = f"origin/evidence {bundle['ev_commit'][:8]} ({bundle['stamp']})"
                if disp is None and cid not in dead:
                    eligible = not blockers
                    if eligible and status == "open":
                        out["effective_priority"][cid] = 1
                    out["items"].append(
                        {
                            "id": cid,
                            "stage": "returned-unread",
                            "derived_p1": eligible,
                            "action": f"read, verify SHA-256, and record verdict for {recipe} ({ev_ref})",
                            "blockers": blockers,
                            "evidence": ev_ref,
                        }
                    )
                    continue
                if disp is not None:
                    _dp, dh = disp
                    v = dh.get("verdict", "")
                    if v == "diagnostic-pass":
                        out["items"].append(
                            {
                                "id": cid,
                                "stage": "diagnostic-pass",
                                "derived_p1": False,
                                "action": "diagnostic PASS (not adoption); open/review C6 adoption registration and default-promotion build",
                                "blockers": blockers,
                                "evidence": ev_ref,
                            }
                        )
                        continue
                    if v == "adoption-pass":
                        c_prs = prs_by_claim.get(cid, [])
                        pr_nums = [p["number"] for p in c_prs] or (
                            [c["pr"]] if isinstance(c.get("pr"), int) and c["pr"] > 0 else []
                        )
                        failed = any(
                            p.get("checks_failed") is True
                            or p.get("checks_state") in ("failure", "error")
                            for p in c_prs
                        )
                        b_list = list(blockers)
                        if failed:
                            b_list.append("failed checks")
                        eligible = not b_list and bool(pr_nums)
                        if eligible and status == "open":
                            out["effective_priority"][cid] = 1
                        refs = ", ".join(f"#{n}" for n in pr_nums) if pr_nums else "PR"
                        out["items"].append(
                            {
                                "id": cid,
                                "stage": "adoption-passed",
                                "derived_p1": eligible,
                                "action": f"integrate {refs} under exact-head / O2 gates",
                                "blockers": b_list,
                                "evidence": ev_ref,
                            }
                        )
                        continue
                    if v in ("stop", "kill", "not-adopted"):
                        if cid not in dead:
                            out["items"].append(
                                {
                                    "id": cid,
                                    "stage": f"disposed ({v})",
                                    "derived_p1": False,
                                    "action": "record scoped dead-ends.tsv row or open explicit distinct rescue (never auto-promote or repeat)",
                                    "blockers": blockers,
                                    "evidence": ev_ref,
                                }
                            )
                        continue
                    if v in ("void", "incomplete"):
                        out["items"].append(
                            {
                                "id": cid,
                                "stage": f"disposed ({v})",
                                "derived_p1": False,
                                "action": "fix harness defect and re-pin (never promote)",
                                "blockers": blockers,
                                "evidence": ev_ref,
                            }
                        )
                        continue
                continue

            # Queued current pin without matching archived evidence
            sup_note = (
                f"; prior evidence superseded by pin {pin_sha[:8]}"
                if ev["superseded"]
                else ""
            )
            hold_note = f"; hold/{recipe} set" if on_hold_tag else ""
            out["items"].append(
                {
                    "id": cid,
                    "stage": "queued",
                    "derived_p1": False,
                    "action": f"{recipe} pinned at {pin_sha[:8]} awaiting i9 bundle{sup_note}{hold_note}",
                    "blockers": [],
                    "evidence": f"ready/{recipe}@{pin_sha[:8]}",
                }
            )
            continue

        # 3. Ordinary CI-accepted default builds (requiring no separate i9 adoption run)
        if _is_ordinary_ci_claim(c, recipe):
            blockers = common_blockers(c)
            c_prs = prs_by_claim.get(cid, [])
            if any(
                p.get("checks_failed") is True or p.get("checks_state") in ("failure", "error")
                for p in c_prs
            ):
                blockers.append("failed checks")
            out["items"].append(
                {
                    "id": cid,
                    "stage": "ordinary-ci",
                    "derived_p1": False,
                    "action": "ordinary CI/native acceptance route (no separate i9 adoption run required)",
                    "blockers": blockers,
                    "evidence": f"PR #{c_prs[0]['number']}" if c_prs else "",
                }
            )

    # 4. Release pipeline entries (persistent P1 completion state)
    out["items"].extend(rel_state["items"])
    return out


def format_result_to_release_lines(r2r):
    """Render compact plain-language result-to-release lines for brief and status."""
    lines = []
    if r2r.get("fail_closed"):
        lines.append(f"- Pipeline state: {r2r['fail_closed']}")
        for item in r2r.get("items") or []:
            p1_note = " (P1 effective)" if item.get("derived_p1") else ""
            b_note = f" [blocked: {'; '.join(item['blockers'])}]" if item.get("blockers") else ""
            lines.append(
                f"- **{item['id']}** [`{item['stage']}`]{p1_note}: {item['action']}{b_note}"
            )
        return lines
    items = r2r.get("items") or []
    if not items:
        return ["- none"]
    for item in items:
        p1_note = " (P1 effective)" if item.get("derived_p1") else ""
        b_note = f" [blocked: {'; '.join(item['blockers'])}]" if item.get("blockers") else ""
        lines.append(
            f"- **{item['id']}** [`{item['stage']}`]{p1_note}: {item['action']}{b_note}"
        )
    return lines


def _item_id(c):
    """Best-effort string id for a claim or blog card, falling back to its filename stem."""
    cid = c.get("id")
    if isinstance(cid, str) and cid:
        return cid
    p = c.get("_path")
    return p.stem if p is not None else "<missing>"


def _item_priority(c, default=9):
    """Exact integer priority for sorting, or `default` when missing/malformed."""
    p = c.get("priority")
    return p if type(p) is int else default


def render():
    """STATUS.md from files and live PRs (live holds are in `brief` and `holds`)."""
    claims, cards = load("claims"), load("blog")
    every = claims + cards
    queue_state = read_workstation_queue_state(fetch=True)
    all_holds = holds(strict=False)
    flags = open_flags()
    prs, pr_error = read_open_prs()
    review_lines, pending = review_projection(every, prs, pr_error)
    pressure = workstation_pressure(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state
    )
    r2r = result_to_release(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, pressure
    )
    rel_state = r2r["release_state"]
    eff_p = {**pressure["effective_priority"], **r2r["effective_priority"]}
    ordered_reviews = order_review_lines(review_lines, rel_state["release_critical_ids"])
    _, head = git("rev-parse", "--short", "HEAD")
    out = ["# Frontier status", ""]
    out += [
        f"*Generated by `python3 frontier/tools/frontier.py status` at commit {head}. A local, uncommitted page; the review queue uses live PRs. For live holds run `frontier.py holds` or `brief`.*",
        "",
    ]
    louis = [
        c for c in every if c.get("needs_louis") and c.get("status") not in ("done", "dropped")
    ]
    out += ["## Needs Louis", ""] + (
        [f"- **{_item_id(c)}**: {c['needs_louis']}" for c in louis] or ["- nothing"]
    )
    out += ["", "## Release due (P1)", ""] + format_release_completion_lines(rel_state)
    out += ["", "## Open flags", ""] + (
        [f"- `{p.name}`: {h.get('flags')} ({h.get('invariant')})" for p, h in flags] or ["- none"]
    )
    out += ["", "## Population (observed presence, not reservations)", ""]
    out += presence_population(all_holds)
    out += ["", "## Awaiting review or merge", ""] + ordered_reviews
    out += ["", "## Workstation replenishment pressure", ""] + format_pressure_lines(pressure)
    out += ["", "## Result-to-release", ""] + format_result_to_release_lines(r2r)
    cv = rel_state.get("candidate_validation")
    cv_active = bool(cv and not cv.get("invalidated"))
    for state, title in (
        ("open", "Open claims, by priority"),
        ("blocked", "Blocked"),
        ("idea", "Ideas, not yet admitted"),
    ):
        sel = sorted(
            [
                c
                for c in claims
                if c.get("status") == state and (state != "open" or _item_id(c) not in pending)
            ],
            key=lambda c: (
                eff_p.get(_item_id(c), _item_priority(c)) if state == "open" else _item_priority(c),
                _item_priority(c),
                _item_id(c),
            ),
        )
        rows = []
        for c in sel:
            cid = _item_id(c)
            ep = eff_p.get(cid) if state == "open" else None
            line = row(c, ep)
            if (
                cv_active
                and state == "open"
                and cid not in rel_state["release_critical_ids"]
                and _claim_touches_performance_inputs(c)
            ):
                line += (
                    f" [defer merge until {cv['tag']} publishes: touches pinned perf-fp "
                    f"{cv['fingerprint']}; branch work OK]"
                )
            rows.append(line)
        out += ["", f"## {title}", ""] + (rows or ["- none"])
    cols = [[_item_id(c) for c in cards if c.get("stage") == s] for s in STAGES]
    out += ["", "## The blog board", ""]
    out += table(
        [STAGES]
        + [
            [x[i] if i < len(x) else "" for x in cols]
            for i in range(max(map(len, cols), default=0))
        ]
    )
    out += ["", "## Recent deltas", ""]
    out += [
        f"- `{p.name}`: {h.get('claim')}, {h.get('outcome')} ({h.get('by')})"
        for p, _, h in heads("deltas", DELTA_HEAD)[:12]
    ] or ["- none"]
    dead_rows, dead_errs = _read_tsv_checked("dead-ends.tsv", DEAD_COLS)
    if dead_errs:
        sys.exit("\n".join(f"error: {e}" for e in dead_errs))
    surf_rows, surf_errs = _read_tsv_checked("surface.tsv", SURFACE_COLS)
    if surf_errs:
        sys.exit("\n".join(f"error: {e}" for e in surf_errs))
    out += ["", "## Dead ends (`dead-ends.tsv`)", ""]
    out += table(dead_rows)
    out += ["", "## The surface (`surface.tsv`)", ""]
    out += table(surf_rows)
    done = [_item_id(c) for c in every if c.get("status") in ("done", "dropped")]
    return "\n".join(out + ["", f"Closed: {', '.join(done) or 'none'}.", ""])


def _merge_base():
    """Return (base_sha, err) for origin/master...HEAD, fetching origin/master if absent."""
    rc, _ = git("rev-parse", "--verify", "--quiet", "refs/remotes/origin/master")
    if rc != 0:
        ok, out = _fetch_master(strict=False)
        if not ok:
            return (
                None,
                f"origin/master is absent and fetch failed (refusing to skip diff checks): {out}",
            )
    rc, base = git("merge-base", "origin/master", "HEAD")
    if rc != 0 or not base:
        git("fetch", "-q", "--unshallow", "origin")
        rc, base = git("merge-base", "origin/master", "HEAD")
    if rc != 0 or not base:
        return None, "cannot compute merge-base with origin/master (refusing to skip diff checks)"
    return base, None


RELEASE_PATHS = ["src", "python", "Cargo.toml", "Cargo.lock", "pyproject.toml", "build.rs"]


def release_due(claims):
    """Default-path software merged to master since the last release tag, with no live release claim.

    Experimental-only merges (every commit's PR explicitly non-default in frontier/ledger.tsv)
    do not by themselves trigger a production performance release.
    """
    info = _commits_since_tag()
    if info is None or not info["default_commits"]:
        return None
    live_release = any(
        _item_id(c).startswith("release-") and c.get("status") not in ("done", "dropped")
        for c in claims
    )
    return (info["tag"], info["default_commits"]) if not live_release else None


LEDGER_STATES = {"default", "experimental", "awaiting-review", "prototype", "target"}
POST_DATE_RE = re.compile(r"^(\d{4}-\d{2}-\d{2})-")
PR_SUBJECT_RE = re.compile(r"\(#(\d+)\)")


def _ledger_rows():
    """Return parsed rows of frontier/ledger.tsv, or None if the file is absent."""
    p = ROOT / "ledger.tsv"
    if not p.is_file():
        return None
    lines = p.read_text(encoding="utf-8").splitlines()
    if not lines:
        return []
    cols = lines[0].split("\t")
    rows = []
    for raw in lines[1:]:
        if not raw.strip():
            continue
        parts = raw.split("\t")
        if len(parts) != len(cols):
            continue
        rec = dict(zip(cols, (x.strip() for x in parts)))
        pr_str = rec.get("pr", "")
        if not re.fullmatch(r"\d+", pr_str):
            continue
        rec["pr"] = int(pr_str)
        rows.append(rec)
    return rows


def _merged_prs_on_master():
    """Return (pr_set, err) for PR numbers merged on origin/master (first-parent)."""
    rc, _ = git("rev-parse", "--verify", "--quiet", "refs/remotes/origin/master")
    if rc != 0:
        ok, out = _fetch_master(strict=False)
        if not ok:
            return None, f"cannot verify merged PRs without origin/master: {out}"
    rc, log = git("log", "--first-parent", "--format=%s", "origin/master")
    if rc != 0:
        return None, f"git log origin/master failed: {log}"
    prs = set()
    for subject in log.splitlines():
        for m in PR_SUBJECT_RE.findall(subject):
            prs.add(int(m))
    return prs, None


def _newest_published_post_date(cards):
    """Return the newest YYYY-MM-DD date among published blog posts, or None."""
    dates = []
    blog_dir = REPO / "docs" / "site" / "blog"
    if blog_dir.is_dir():
        for entry in blog_dir.iterdir():
            if entry.is_file() and entry.suffix == ".md":
                m = POST_DATE_RE.match(entry.name)
                if m:
                    dates.append(m.group(1))
    for c in cards:
        if c.get("stage") == "published" and c.get("post"):
            m = POST_DATE_RE.match(pathlib.Path(c["post"]).name)
            if m:
                dates.append(m.group(1))
    return max(dates) if dates else None


def news():
    """List default/experimental ledger changes merged since the newest published post."""
    rows = _ledger_rows()
    if rows is None:
        print("error: frontier/ledger.tsv not found", file=sys.stderr)
        return 1
    cards = load("blog")
    since = _newest_published_post_date(cards)
    named = {
        pr
        for c in cards
        if c.get("status") != "dropped"
        for pr in c.get("changes", [])
        if type(pr) is int
    }
    fresh = [
        r
        for r in rows
        if r.get("state") in ("default", "experimental")
        and (since is None or r.get("merged", "") >= since)
        and r["pr"] not in named
    ]
    header = (
        f"Unposted ledger changes (default/experimental, merged >= {since}):"
        if since
        else "Unposted ledger changes (default/experimental, no published posts yet):"
    )
    print(header)
    if not fresh:
        print("- none")
        return 0
    for r in fresh:
        print(
            f"- #{r['pr']} ({r.get('merged', '?')}, {r.get('state', '?')}): "
            f"{r.get('effect', '')} [measured: {r.get('measured', 'not measured')}]"
        )
    return 0


def _agent_base(value):
    """Normalise an agent provenance string to its leading token (before any parenthetical note)."""
    return (value or "").split("(", 1)[0].strip()


def _flag_work_authors(flag_path, h, delta_entries):
    """Identify the flagged work's author(s) from explicit `flagged_author:` or earliest claim delta."""
    explicit = (h.get("flagged_author") or "").strip()
    if explicit:
        return {_agent_base(tok) for tok in explicit.split() if _agent_base(tok)}
    flag_by = _agent_base(h.get("by", ""))
    flag_date_m = POST_DATE_RE.match(flag_path.name)
    flag_date = flag_date_m.group(1) if flag_date_m else None
    targets = set(h.get("flags", "").split())
    authors = set()
    # delta_entries is newest-first; scan oldest-first to find the original work author per target.
    seen_targets = set()
    for dp, _, dh, _ in reversed(delta_entries):
        dcid = (dh.get("claim") or "").strip()
        if dcid not in targets or dcid in seen_targets:
            continue
        d_date_m = POST_DATE_RE.match(dp.name)
        if flag_date and d_date_m and d_date_m.group(1) > flag_date:
            continue
        d_by = _agent_base(dh.get("by", ""))
        if not d_by or (flag_by and d_by == flag_by):
            continue
        authors.add(d_by)
        seen_targets.add(dcid)
    return authors


def check(pr_event=None):
    """Validate the frontier's files (five checks); return 1 on any error."""
    errs, warn = [], []
    claims, claim_errs = load_checked("claims")
    cards, card_errs = load_checked("blog")
    errs.extend(claim_errs)
    errs.extend(card_errs)
    ledger_rows = None
    merged_prs = None
    merged_err = None
    card_ids = {id(c) for c in cards}
    # 1. claims and cards: fields, types, enums, and premises
    for c in claims + cards:
        n = c["_path"].name
        is_card = id(c) in card_ids
        errs += [f"{n}: missing {k}" for k in REQUIRED if k not in c]
        cid_val = c.get("id")
        if "id" in c:
            if not isinstance(cid_val, str) or not VALID_CLAIM_ID_RE.fullmatch(cid_val):
                errs.append(f"{n}: id {cid_val!r} must be a valid ref-safe identifier")
            elif cid_val != c["_path"].stem:
                errs.append(f"{n}: id must equal the file name")
        for key, allowed in (("kind", KINDS), ("zone", ZONES), ("status", STATES)):
            if c.get(key) not in allowed:
                errs.append(f"{n}: {key} {c.get(key)!r} not in {sorted(allowed)}")
        if "priority" in c:
            prio = c.get("priority")
            if type(prio) is not int or not (1 <= prio <= 5):
                errs.append(f"{n}: priority {prio!r} must be an integer in 1..5")
        for text_key in ("title", "question", "stop_test"):
            if text_key in c:
                tv = c.get(text_key)
                if not isinstance(tv, str) or not tv.strip():
                    errs.append(f"{n}: {text_key} must be a non-empty string")
        if "needs_louis" in c and not isinstance(c.get("needs_louis"), str):
            errs.append(f"{n}: needs_louis must be a string")
        for list_key in ("needs", "owned_paths", "mechanisms", "premises"):
            if list_key in c and _str_list(c.get(list_key)) is None:
                errs.append(f"{n}: {list_key} must be a list of strings")
        if "pr" in c:
            pr_val = c.get("pr")
            if type(pr_val) is not int or pr_val < 0:
                errs.append(f"{n}: pr {pr_val!r} must be a non-negative integer")
        if c.get("status") == "review":
            pr_val = c.get("pr")
            if type(pr_val) is not int or pr_val <= 0:
                errs.append(f"{n}: status 'review' requires a positive integer pr")
        for prem in _str_list(c.get("premises")) or []:
            if not (REPO / prem).exists():
                errs.append(f"{n}: premise path does not exist: {prem}")
        stage = c.get("stage")
        if is_card and stage not in STAGES:
            errs.append(f"{n}: stage {stage!r} not in {STAGES}")
        if is_card and not c.get("legacy") and stage in STAGES and stage != "idea":
            if not str(c.get("news", "")).strip():
                errs.append(
                    f"{n}: past idea, a blog card needs news: one plain sentence saying what a "
                    "reader outside the project learns (process and negative results go in docs/notebook/)"
                )
            kind = c.get("news_kind")
            if kind not in NEWS_KINDS:
                errs.append(
                    f"{n}: news_kind {kind!r} not in {sorted(NEWS_KINDS)}; "
                    "anything else is a lab-notebook entry, not a post"
                )
            elif kind == "advance":
                changes = c.get("changes")
                if (
                    not isinstance(changes, list)
                    or not changes
                    or not all(type(x) is int and x > 0 for x in changes)
                ):
                    errs.append(
                        f"{n}: news_kind 'advance' past idea requires non-empty changes = [<PR numbers>]"
                    )
                else:
                    if ledger_rows is None:
                        ledger_rows = _ledger_rows()
                    if ledger_rows is None:
                        errs.append(
                            f"{n}: cannot verify advance changes without frontier/ledger.tsv"
                        )
                    else:
                        ledger_prs = {r["pr"] for r in ledger_rows}
                        if merged_prs is None and merged_err is None:
                            merged_prs, merged_err = _merged_prs_on_master()
                        if merged_err is not None:
                            errs.append(f"{n}: {merged_err}")
                        for pr_num in changes:
                            if pr_num not in ledger_prs:
                                errs.append(
                                    f"{n}: change #{pr_num} has no row in frontier/ledger.tsv"
                                )
                            if merged_prs is not None and pr_num not in merged_prs:
                                errs.append(
                                    f"{n}: change #{pr_num} has no merge commit on origin/master"
                                )
            elif kind == "discovery":
                evidence = c.get("evidence")
                if (
                    not isinstance(evidence, list)
                    or not evidence
                    or not all(isinstance(p, str) and p.strip() for p in evidence)
                ):
                    errs.append(
                        f"{n}: news_kind 'discovery' past idea requires non-empty evidence = [paths]"
                    )
                else:
                    for ev_path in evidence:
                        if not (REPO / ev_path).exists():
                            errs.append(f"{n}: evidence path does not exist: {ev_path}")
        late = is_card and stage in STAGES and STAGES.index(stage) > STAGES.index("review")
        if late and (not c.get("reviewed_by") or c.get("reviewed_by") == c.get("drafted_by")):
            errs.append(
                f"{n}: past review, it needs reviewed_by, by a different agent from drafted_by"
            )
    for c in claims:
        if (
            _item_id(c).startswith("release-")
            and c.get("status") not in ("done", "dropped")
            and c.get("priority") != 1
        ):
            errs.append(f"{c['_path'].name}: a release claim is P1 (priority = 1), always")
    due = release_due(claims)
    if due:
        warn.append(
            f"release due: {len(due[1])} software commit(s) on master since {due[0]} and no live "
            "release claim; open release-<version> at priority 1 (docs/RELEASING.md section 1)"
        )
    busy = [_item_id(c) for c in cards if not c.get("legacy") and c.get("stage") in IN_PROGRESS]
    if len(busy) > 1:
        errs.append(
            f"blog: {len(busy)} posts in progress ({', '.join(busy)}); one at a time between "
            "outline and ready: publish or drop one first"
        )
    if pr_event:
        error = check_pr_lineage(pr_event, claims + cards)
        if error:
            errs.append(error)
    # 2. deltas and flags: fixed headers, 40-line cap, and independent flag resolution
    delta_entries, delta_errs = heads_checked("deltas", DELTA_HEAD)
    flag_entries, flag_errs = heads_checked("flags", FLAG_HEAD)
    errs.extend(delta_errs)
    errs.extend(flag_errs)
    delta_by_name = {p.name: h for p, _, h, _ in delta_entries}
    for d, head, entries in (
        ("deltas", DELTA_HEAD, delta_entries),
        ("flags", FLAG_HEAD, flag_entries),
    ):
        for p, lines, h, dups in entries:
            if dups:
                errs.append(
                    f"{d}/{p.name}: duplicate header key(s): {', '.join(sorted(set(dups)))}"
                )
            if not all(any(line.startswith(k) for line in lines[: len(head) + 2]) for k in head):
                errs.append(f"{d}/{p.name}: the first lines must be {' / '.join(head)}")
            else:
                for k in head:
                    rk = k[:-1]
                    if not (h.get(rk) or "").strip():
                        errs.append(f"{d}/{p.name}: blank required header `{k}`")
            if d == "deltas" and len(lines) > 40:
                errs.append(f"deltas/{p.name}: {len(lines)} lines, over 40")
            if d == "flags":
                if "," in (h.get("flags") or ""):
                    errs.append(
                        f"flags/{p.name}: `flags:` must be space-separated, not comma-separated"
                    )
                st = h.get("status")
                if st not in ("open", "resolved"):
                    errs.append(f"flags/{p.name}: status {st!r} must be 'open' or 'resolved'")
                elif st == "resolved":
                    rb = (h.get("resolved_by") or "").strip()
                    rb_base = _agent_base(rb)
                    work_authors = _flag_work_authors(p, h, delta_entries)
                    if not rb or not rb_base:
                        errs.append(
                            f"flags/{p.name}: resolved flag needs `resolved_by:` by a different agent"
                        )
                    elif work_authors:
                        if rb_base in work_authors:
                            errs.append(
                                f"flags/{p.name}: resolved flag needs `resolved_by:` by a different "
                                f"agent from the flagged work's author ({', '.join(sorted(work_authors))})"
                            )
                    elif rb_base == _agent_base(h.get("by", "")):
                        errs.append(
                            f"flags/{p.name}: resolved flag needs `resolved_by:` by a different agent from `by:`"
                        )
    # 3. evidence is conserved: append-only deltas/flags/dead-ends and frozen stop_test vs origin/master
    base, base_err = _merge_base()
    if base_err:
        errs.append(base_err)
    else:
        rc, diff = git(
            "diff",
            "--name-status",
            "--no-renames",
            base,
            "--",
            "frontier/deltas",
            "frontier/flags",
            "frontier/claims",
            "frontier/blog",
        )
        if rc != 0:
            errs.append(f"git diff against merge-base {base[:8]} failed: {diff}")
        new_deltas = set()
        for line in diff.splitlines() if rc == 0 else []:
            st, path = line.split("\t", 1)
            if path.endswith("README.md"):
                continue
            if "/deltas/" in path or "/flags/" in path:
                if st.startswith("D") or (st.startswith("M") and "/deltas/" in path):
                    errs.append(
                        f"{path}: deltas are append-only and flags are never deleted ({st})"
                    )
                elif "/deltas/" in path and st.startswith("A"):
                    new_deltas.add(pathlib.PurePosixPath(path).name)
                elif "/flags/" in path and st.startswith("M"):
                    ok_old, old_body = _git_show_utf8(f"{base}:{path}")
                    cur_file = REPO / path
                    if ok_old and cur_file.exists():
                        try:
                            cur_text = cur_file.read_bytes().decode("utf-8")
                        except (OSError, UnicodeDecodeError):
                            cur_text = None
                        if cur_text is not None:
                            old_h = _parse_head(old_body.splitlines(), FLAG_HEAD)
                            cur_h = _parse_head(cur_text.splitlines(), FLAG_HEAD)
                            if old_h.get("by") and cur_h.get("by") != old_h.get("by"):
                                errs.append(f"{path}: flag provenance `by:` cannot be rewritten")
                            if old_h.get("invariant") and cur_h.get("invariant") != old_h.get(
                                "invariant"
                            ):
                                errs.append(f"{path}: flag `invariant:` cannot be rewritten")
                            if old_h.get("flagged_author") and cur_h.get(
                                "flagged_author"
                            ) != old_h.get("flagged_author"):
                                errs.append(f"{path}: flag `flagged_author:` cannot be rewritten")
                            old_targets = set(old_h.get("flags", "").split())
                            cur_targets = set(cur_h.get("flags", "").split())
                            if old_targets and not old_targets <= cur_targets:
                                errs.append(
                                    f"{path}: flag scope `flags:` cannot be removed or narrowed"
                                )
            elif path.endswith(".toml") and st.startswith("M"):
                ok_old, old_body = _git_show_utf8(f"{base}:{path}")
                cur_file = REPO / path
                if ok_old and cur_file.exists():
                    try:
                        old_data = tomllib.loads(old_body)
                        cur_data = tomllib.loads(cur_file.read_bytes().decode("utf-8"))
                    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError):
                        old_data = cur_data = None
                    if old_data is not None and cur_data is not None:
                        old_stop = old_data.get("stop_test")
                        cur_stop = cur_data.get("stop_test")
                        if (
                            isinstance(old_stop, str)
                            and isinstance(cur_stop, str)
                            and old_stop.strip() != cur_stop.strip()
                        ):
                            errs.append(f"{path}: stop_test is frozen once committed (C2)")
        rc_u_d, untracked_deltas = git(
            "ls-files", "--others", "--exclude-standard", "--", "frontier/deltas"
        )
        if rc_u_d == 0:
            for rel in untracked_deltas.splitlines():
                name = pathlib.PurePosixPath(rel).name
                if name.endswith(".md") and name != "README.md":
                    new_deltas.add(name)
        for name in sorted(new_deltas):
            dh = delta_by_name.get(name)
            if dh is not None:
                oc = (dh.get("outcome") or "").strip()
                if oc and oc not in DELTA_OUTCOMES:
                    errs.append(
                        f"deltas/{name}: outcome {oc!r} not in {sorted(DELTA_OUTCOMES)}"
                    )
        ok_dead, old_dead = _git_show_utf8(f"{base}:frontier/dead-ends.tsv")
        dead_file = ROOT / "dead-ends.tsv"
        if ok_dead and dead_file.exists():
            try:
                cur_dead_lines = dead_file.read_bytes().decode("utf-8").splitlines()
            except (OSError, UnicodeDecodeError):
                cur_dead_lines = None
            if cur_dead_lines is not None:
                cur_dead = {line for line in cur_dead_lines[1:] if line.strip()}
                for row_line in old_dead.splitlines()[1:]:
                    if row_line.strip() and row_line not in cur_dead:
                        errs.append(
                            f"frontier/dead-ends.tsv: existing verdict {row_line.split(chr(9), 1)[0]!r} was removed or rewritten"
                        )
    # 4. the surface's shape and README brief markers
    _, surf_errs = _read_tsv_checked("surface.tsv", SURFACE_COLS)
    errs.extend(surf_errs)
    _, dead_errs = _read_tsv_checked("dead-ends.tsv", DEAD_COLS)
    errs.extend(dead_errs)
    readme_p = ROOT / "README.md"
    if readme_p.is_symlink() and not readme_p.exists():
        errs.append("README.md: broken symlink")
    elif not readme_p.exists():
        errs.append("README.md: file does not exist")
    else:
        try:
            readme_text = readme_p.read_bytes().decode("utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            errs.append(f"README.md: unreadable UTF-8 ({exc})")
        else:
            if re.search(r"<!-- brief -->(.*?)<!-- /brief -->", readme_text, re.S) is None:
                errs.append("README.md: missing <!-- brief -->...<!-- /brief --> markers")
    # 5. the admission budget and protected files (warnings, using origin/master config)
    base_cfg = local_cfg = None
    try:
        base_cfg = config("origin/master") if base else config()
        local_cfg = config()
    except (OSError, ValueError) as exc:
        errs.append(f"invalid frontier configuration: {exc}")
    if base_cfg is not None and local_cfg is not None:
        n_open = sum(c.get("status") == "open" for c in claims)
        if n_open > base_cfg.get("max_open_claims", 12):
            warn.append(f"{n_open} open claims, over max_open_claims: leave new ones at status idea")
        if base:
            rc, touched = git("diff", "--name-only", base)
            rc_u, untracked = git("ls-files", "--others", "--exclude-standard")
            changed = (touched.splitlines() if rc == 0 else []) + (
                untracked.splitlines() if rc_u == 0 else []
            )
            protected = list(
                dict.fromkeys(base_cfg.get("protected", []) + local_cfg.get("protected", []))
            )
            hit = [t for t in changed if any(overlaps(t, p) for p in protected)]
            if hit:
                warn.append(
                    f"protected files changed ({', '.join(hit)}): check actual authority and substantive review requirements; RULES D needs Louis"
                )
    for w in warn:
        print("warning:", w)
    for e in errs:
        print("error:", e)
    print(f"{len(errs)} errors, {len(warn)} warnings")
    return 1 if errs else 0


def brief_cursor():
    """This checkout's local record of the last brief rule it printed (in the git dir, never committed)."""
    rc, out = git("rev-parse", "--absolute-git-dir")
    return pathlib.Path(out.splitlines()[0]) / "frontier-brief-rule" if rc == 0 and out else None


def brief_rule(rules=False):
    """The brief section of README.md, or one line naming its digest when this checkout already printed it.

    The rule is printed in full on a checkout's first brief, on `--rules`, and whenever any byte of the
    section differs from what this checkout last printed (with a note saying so). The cursor is a local,
    disposable file: deleting it, or an unreadable one, only means the rule is printed again.
    """
    try:
        readme_text = (ROOT / "README.md").read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        sys.exit(f"error: cannot read frontier/README.md: {exc}")
    m = re.search(r"<!-- brief -->(.*?)<!-- /brief -->", readme_text, re.S)
    if m is None:
        sys.exit("error: frontier/README.md is missing <!-- brief -->...<!-- /brief --> markers")
    text = m.group(1).strip()
    digest = hashlib.sha256(text.encode()).hexdigest()[:12]
    cursor = brief_cursor()
    try:
        seen = cursor.read_text().strip() if cursor else ""
    except OSError:
        seen = ""
    if seen == digest and not rules:
        return (
            f"## The loop: unchanged since this checkout last printed it (rule {digest})\n"
            "`frontier.py brief --rules` prints it again; the text is frontier/README.md's brief section."
        )
    if cursor:
        try:
            cursor.write_text(digest + "\n")
        except OSError:
            pass
    if seen and seen != digest:
        return f"**The loop changed since your last checkpoint** (rule {seen} -> {digest}): read it again.\n\n{text}"
    return text


def brief(can, rules=False):
    """Print the loop, Needs Louis, flags, live holds, what can be taken, and recent deltas."""
    print(brief_rule(rules))
    _fetch_master(strict=False)
    rest = swarm_state("origin/master")
    claims, cards = load("claims"), load("blog")
    all_holds = holds(strict=False)
    held = {k: v for k, (_, v) in all_holds.items() if live(v)}
    flags = open_flags(fetch=True, strict=False)
    prs, pr_error = read_open_prs()
    review_lines, pending = review_projection(claims + cards, prs, pr_error)
    queue_state = read_workstation_queue_state(fetch=True)
    pressure = workstation_pressure(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, can=can
    )
    r2r = result_to_release(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, pressure, can=can
    )
    rel_state = r2r["release_state"]
    ordered_reviews = order_review_lines(review_lines, rel_state["release_critical_ids"])
    louis = [
        c
        for c in claims + cards
        if c.get("needs_louis") and c.get("status") not in ("done", "dropped")
    ]
    print(
        "\n## Needs Louis\n"
        + ("\n".join(f"- {_item_id(c)}: {c['needs_louis']}" for c in louis) or "- nothing")
    )
    rest_lines = _format_swarm_state_lines(rest)
    if rest_lines:
        print("\n## Swarm state\n" + "\n".join(rest_lines))
    print("\n## Release due (P1)\n" + "\n".join(format_release_completion_lines(rel_state)))
    print(
        "\n## Open flags\n"
        + ("\n".join(f"- {p.name}: {h.get('flags')}" for p, h in flags) or "- none")
    )
    held_lines = []
    for k, v in held.items():
        if v.get("_malformed"):
            held_lines.append(f"- {k}: malformed ({v['_malformed']})")
        else:
            held_lines.append(
                f"- {k}: {v.get('holder', '<unknown>')} until {v.get('expires', '<missing>')}"
            )
    print("\n## Held now (live leases on origin)\n" + ("\n".join(held_lines) or "- nothing"))
    print(
        "\n## Population (observed presence, not reservations; `frontier.py arrive` to appear)\n"
        + "\n".join(presence_population(all_holds))
    )
    print("\n## Awaiting review or merge (finish before starting)\n" + "\n".join(ordered_reviews))
    print(
        "Independent integration: take-review ID --pr N --head SHA --by AGENT; "
        "yield-review or finish-review. No additional work slot required."
    )
    rc, ev = git("log", "-5", "--format=%h %cs %s", "origin/evidence")
    print(
        "\n## Recent workstation evidence (origin/evidence)\n"
        + (ev if rc == 0 and ev else "- unavailable")
    )
    print("\n## Workstation replenishment pressure\n" + "\n".join(format_pressure_lines(pressure)))
    print("\n## Result-to-release\n" + "\n".join(format_result_to_release_lines(r2r)))
    eff_p = {**pressure["effective_priority"], **r2r["effective_priority"]}
    tiers = pressure["tiers"]
    cv = rel_state.get("candidate_validation")
    cv_active = bool(cv and not cv.get("invalidated"))
    rel_crit = rel_state["release_critical_ids"]

    def _is_deferred_perf(c):
        return (
            cv_active
            and _item_id(c) not in rel_crit
            and _claim_touches_performance_inputs(c)
        )

    def _needs_satisfied(c):
        if not can:
            return True
        needs = _str_list(c.get("needs"))
        return needs is not None and set(needs) <= can

    take = [
        c
        for c in claims + cards
        if c.get("status") == "open"
        and _item_id(c) not in held
        and _item_id(c) not in pending
        and not c.get("needs_louis")
        and _needs_satisfied(c)
        and not any(_flag_matches(h, _item_id(c), c) for _, h in flags)
    ]
    take.sort(
        key=lambda c: (
            eff_p.get(_item_id(c), _item_priority(c)),
            0 if _item_id(c) in rel_crit else 1,
            1 if _is_deferred_perf(c) else 0,
            0 if _item_priority(c) == 1 else 1,
            tiers.get(_item_id(c), 9),
            _item_priority(c),
            _item_id(c),
        )
    )
    delta_list = heads("deltas", DELTA_HEAD)
    latest_delta = {}
    for dp, _, dh in delta_list:
        dcid = (dh.get("claim") or "").strip()
        if dcid and dcid != "none" and dcid not in latest_delta:
            latest_delta[dcid] = (dp, dh)
    print("\n## What you can take (highest priority first)")
    if rest["quiet"]:
        print(
            f"- Swarm is quiet ({rest['reason']}): take nothing new; write a handoff delta "
            "(what was established, what was in progress, what remains), release your hold, and stop."
        )
    elif rest["draining"]:
        print(
            "- Swarm is draining (max_live_holds = 0): take nothing new, finish what you hold, and leave."
        )
    else:
        if rest["closing"]:
            print(
                f"- Swarm is closing ({rest['minutes_left']} min left until "
                f"{rest['quiet_at'].isoformat()}): new claims and renewals clip to quiet_at."
            )
        if review_lines[0].startswith("- UNAVAILABLE:"):
            print("- Review discovery unavailable: these local suggestions are not a verified queue.")
        for c in take:
            cid = _item_id(c)
            suffix = f", stage {c['stage']}" if "stage" in c else ""
            if _is_deferred_perf(c):
                suffix += (
                    f" [defer merge until {cv['tag']} publishes: touches pinned perf-fp "
                    f"{cv['fingerprint']}; branch work OK]"
                )
            hand = latest_delta.get(cid)
            if hand and (hand[1].get("outcome") or "").strip() == "partial":
                suffix += f" [resume from frontier/deltas/{hand[0].name}]"
            print(row(c, eff_p.get(cid)) + suffix)
        other = [c for c in take if c.get("kind") in ("explore", "synthesise")]
        if other:
            print(
                f"\n## Or explore or synthesise (about one session in five): {', '.join(_item_id(c) for c in other)}"
            )
    dead_rows, dead_errs = _read_tsv_checked("dead-ends.tsv", DEAD_COLS)
    n_dead = max(0, len(dead_rows) - 1) if not dead_errs else 0
    print(
        f"\n## Dead ends: {n_dead} in frontier/dead-ends.tsv. Read it before proposing a direction."
    )
    print("\n## Recent deltas")
    for p, _, h in delta_list[:6]:
        print(f"- {p.name}: {h.get('claim')}, {h.get('outcome')} ({h.get('by')})")


def claim(cid, by, hours):
    """Acquire a hold on `cid`, atomically, on origin."""
    if not by or not isinstance(by, str) or not by.strip() or by == "unknown":
        sys.exit("claim requires a named --by AGENT")
    if (
        isinstance(hours, bool)
        or not isinstance(hours, (int, float))
        or not math.isfinite(hours)
        or hours <= 0
        or hours > MAX_HOURS
    ):
        sys.exit(f"--hours must be finite and in (0, {MAX_HOURS:g}]")
    _fetch_master(strict=True)
    rest = swarm_state("origin/master")
    if rest["quiet"]:
        sys.exit(
            f"swarm is quiet ({rest['reason']}): take nothing new; write a handoff delta, "
            "release any hold, and stop"
        )
    if rest["draining"]:
        extra = (
            f" ({rest['minutes_left']} min left until quiet_at {rest['quiet_at'].isoformat()})"
            if rest["closing"]
            else ""
        )
        sys.exit(
            f"swarm is draining (max_live_holds = 0){extra}: take nothing new, finish what you hold, and leave"
        )
    c = item(cid, fetch=False)
    if c.get("id") != cid:
        sys.exit(f"{cid}: malformed claim (missing or mismatched id {c.get('id')!r})")
    if c.get("zone") not in ZONES:
        sys.exit(f"{cid}: malformed claim (zone {c.get('zone')!r} not in {sorted(ZONES)})")
    if not isinstance(c.get("stop_test"), str) or not c["stop_test"].strip():
        sys.exit(f"{cid}: malformed claim (missing or empty stop_test)")
    for list_key in ("needs", "owned_paths", "mechanisms", "premises"):
        if list_key in c and _str_list(c.get(list_key)) is None:
            sys.exit(f"{cid}: malformed claim ({list_key} must be a list of strings)")
    if c.get("status") != "open":
        sys.exit(f"{cid} is {c.get('status')}, not open")
    if c.get("needs_louis"):
        sys.exit(f"{cid} needs Louis: {c['needs_louis']}")
    if open_flags(cid, claim_data=c, fetch=False, strict=True):
        sys.exit(f"{cid} has an open flag; resolve it first")
    if github_repository():
        prs, error = read_open_prs()
        lines, pending = review_projection([c], prs, error)
        if lines[0].startswith("- UNAVAILABLE:"):
            sys.exit("cannot verify pending work before acquisition")
        if cid in pending:
            sys.exit(f"{cid} already has a pending PR; finish it before starting again")
    admission = admission_snapshot()
    all_holds = holds()
    if any(live(v) for _, v in all_holds.values()):
        all_holds = reconcile_integrations(all_holds, fetch_master=False)
    if sum(live(v) for _, v in all_holds.values()) >= rest["cap"]:
        sys.exit(
            "the live-hold budget is full (max_live_holds); take nothing, or help finish something held"
        )
    sha, lease = all_holds.get(cid, (None, None))
    if lease and live(lease):
        if lease.get("_malformed"):
            sys.exit(
                f"{cid} has a malformed hold ({lease['_malformed']}); repair or clear hold/{cid} before claiming"
            )
        sys.exit(
            f"{cid} is held by {lease.get('holder', '<unknown>')} until {lease.get('expires', '<missing>')}"
        )
    paths = (_str_list(c.get("owned_paths")) or []) if c.get("zone") == "striated" else []
    mechs = _str_list(c.get("mechanisms")) or []
    hit = conflicts(cid, paths, mechs, all_holds)
    if hit:
        k, holder, shared = hit[0]
        sys.exit(f"{cid} would share {shared} with {k}, held by {holder}")
    t = now()
    exp_dt = t + dt.timedelta(hours=hours)
    clipped = False
    if rest["closing"] and exp_dt > rest["quiet_at"]:
        exp_dt = rest["quiet_at"]
        clipped = True
    new = {
        "id": cid,
        "holder": by,
        "session": secrets.token_hex(6),
        "claimed_at": t.isoformat(),
        "expires": exp_dt.isoformat(),
        "owned_paths": paths,
        "mechanisms": mechs,
        "base": git("rev-parse", "origin/master")[1],
        "released": False,
    }
    ok, out = write_lease(cid, new, sha, sha, admission)
    if not ok:
        sys.exit(f"not acquired (someone else moved hold/{cid} first, or the push failed):\n{out}")
    print(f"acquired {cid} until {new['expires']}; your session is {new['session']}")
    print(f"keep it: `verify`, `renew` and `release` need --session {new['session']}")
    if rest["closing"]:
        note = " (clipped to quiet_at)" if clipped else ""
        print(
            f"closing: {rest['minutes_left']} min left until quiet_at "
            f"{rest['quiet_at'].isoformat()}{note}"
        )
    premises = _str_list(c.get("premises")) or []
    if premises:
        print(f"premises to re-read first: {', '.join(premises)}")


def mine(cid, session, all_holds=None):
    """(sha, lease) if `session` holds `cid` live; exit otherwise."""
    src = holds() if all_holds is None else all_holds
    sha, lease = src.get(cid, (None, None))
    if not lease:
        sys.exit(f"{cid} is not held by session {session}")
    if lease.get("_malformed"):
        sys.exit(f"{cid}'s hold is malformed ({lease['_malformed']})")
    if lease.get("session") != session:
        sys.exit(f"{cid} is not held by session {session}")
    if lease.get("released") is True:
        sys.exit(
            f"{cid}'s hold by {session} was already released: re-claim it before any consequential action"
        )
    exp = _parse_iso_aware(lease.get("expires"))
    if exp is None:
        sys.exit(f"{cid}'s hold has malformed expires ({lease.get('expires')!r})")
    if not live(lease) or lease.get("phase") == "parked" or exp <= now():
        sys.exit(
            f"{cid}'s hold by {session} has lapsed: re-claim it before any consequential action"
        )
    return sha, lease


# ---------------------------------------------------------------------------------------------
# Presence: optional, observational, self-declared. Never a credential, a lease or a slot.
#
# Each independent participant instance may publish one small `presence.toml` on its own ref,
# refs/heads/presence/<participant>/<instance>, outside master. The instance id is random and
# opaque, kept in the checkout's (per-worktree) Git directory for the participant's lifetime,
# and distinct from any per-claim lease session. Writes are throttled, compare-and-swapped per
# ref, never touch the admission epoch or hold/*, and never fail the command they ride on.
# Counts of observed instances are reported separately from live reservations; age past the
# TTL means "stale/unknown", never "dead" or "available".
# ---------------------------------------------------------------------------------------------

PRESENCE_PREFIX = "refs/heads/presence"
PRESENCE_FILE = "frontier-presence.toml"
PRESENCE_TTL = dt.timedelta(hours=2)  # seen within this: "fresh"; older: "stale/unknown"
PRESENCE_THROTTLE = dt.timedelta(minutes=15)  # an unchanged record is re-pushed at most this often
PRESENCE_PRUNE_AFTER = dt.timedelta(days=7)  # records this old (or departed past the TTL) may be pruned
PRESENCE_PRUNE_MAX = 3  # at most this many CAS deletions per write
PRESENCE_MAX_RECORDS = 256  # records read; the rest are counted as truncated
PRESENCE_MAX_BYTES = 2048
PRESENCE_MAX_CAPS = 16
PRESENCE_SKEW = dt.timedelta(minutes=10)
PRESENCE_STATES = ("active", "idle", "integrating", "departed")
PRESENCE_TIMEOUT = 30
_TOKEN = re.compile(r"[a-z0-9][a-z0-9-]{0,31}")
_INSTANCE = re.compile(r"[0-9a-f]{16}")
_CLAIM_ID = re.compile(r"[a-z0-9][a-z0-9._-]{0,79}")
_PRESENCE_KEYS = {
    "schema", "participant", "instance", "state", "claim", "capabilities", "started", "last_seen"
}


def _pgit(*args, inp=None, env=None, binary=False):
    """Run git for presence: bounded in time, never raising, never prompting."""
    try:
        r = subprocess.run(
            ["git", "-C", str(REPO), *args],
            input=inp,
            capture_output=True,
            text=not binary,
            timeout=PRESENCE_TIMEOUT,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0", **(env or {})},
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return 1, f"git {args[0]} failed: {exc}"
    if binary:
        return r.returncode, r.stdout
    return r.returncode, r.stdout.strip() + ("\n" + r.stderr.strip() if r.returncode else "")


def _presence_token(value, what):
    """A safe ref/record token, or ValueError."""
    if not isinstance(value, str) or not _TOKEN.fullmatch(value):
        raise ValueError(f"{what} must match {_TOKEN.pattern}: {value!r}")
    return value


def _presence_caps(caps):
    """Sorted unique capability tokens, bounded."""
    out = sorted({_presence_token(c, "capability") for c in caps})
    if len(out) > PRESENCE_MAX_CAPS:
        raise ValueError(f"at most {PRESENCE_MAX_CAPS} capabilities")
    return out


def _presence_time(value):
    """An aware ISO timestamp, or ValueError."""
    t = dt.datetime.fromisoformat(value) if isinstance(value, str) and len(value) <= 40 else None
    if t is None or t.tzinfo is None:
        raise ValueError(f"bad timestamp {value!r}")
    return t


def presence_validate(rec, participant=None, instance=None):
    """Return the record if it is a well-formed presence snapshot (optionally for this ref)."""
    if not isinstance(rec, dict) or set(rec) != _PRESENCE_KEYS or type(rec["schema"]) is not int \
            or rec["schema"] != 1:
        raise ValueError("unexpected keys or schema")
    _presence_token(rec["participant"], "participant")
    if not isinstance(rec["instance"], str) or not _INSTANCE.fullmatch(rec["instance"]):
        raise ValueError("bad instance")
    if rec["state"] not in PRESENCE_STATES:
        raise ValueError("bad state")
    if not isinstance(rec["claim"], str) or (rec["claim"] and not _CLAIM_ID.fullmatch(rec["claim"])):
        raise ValueError("bad claim")
    if not isinstance(rec["capabilities"], list) or rec["capabilities"] != _presence_caps(
        rec["capabilities"]
    ):
        raise ValueError("bad capabilities")
    if _presence_time(rec["last_seen"]) < _presence_time(rec["started"]):
        raise ValueError("last_seen precedes started")
    if participant is not None and (rec["participant"], rec["instance"]) != (participant, instance):
        raise ValueError("record does not match its ref")
    return rec


def presence_body(rec):
    """Serialise a validated record as TOML."""
    presence_validate(rec)
    lines = []
    for k in ("schema", "participant", "instance", "state", "claim", "capabilities", "started",
              "last_seen"):
        v = rec[k]
        if isinstance(v, int):
            lines.append(f"{k} = {v}")
        elif isinstance(v, list):
            lines.append(f"{k} = [" + ", ".join(f'"{x}"' for x in v) + "]")
        else:
            lines.append(f'{k} = "{v}"')
    return "\n".join(lines) + "\n"


def _presence_local_path():
    """The per-worktree file holding this checkout's instance; None if unavailable."""
    rc, out = _pgit("rev-parse", "--git-path", PRESENCE_FILE)
    if rc or not out:
        return None
    p = pathlib.Path(out)
    return p if p.is_absolute() else REPO / p


def presence_local():
    """Return the checkout's local presence state, or None (no arrival, or departed)."""
    p = _presence_local_path()
    if not p or not p.exists():
        return None
    try:
        d = tomllib.loads(p.read_text(encoding="utf-8"))
        presence_validate(d["record"])
    except (OSError, ValueError, KeyError, TypeError, tomllib.TOMLDecodeError):
        return None
    return None if d["record"]["state"] == "departed" else d


def _presence_save_local(record, pushed_at, sha):
    """Persist the instance, the last pushed record and the ref's last known SHA."""
    p = _presence_local_path()
    if not p:
        return
    text = f'pushed_at = "{pushed_at}"\nsha = "{sha}"\n\n[record]\n' + presence_body(record)
    tmp = p.with_name(p.name + ".tmp")
    tmp.write_text(text, encoding="utf-8")
    tmp.replace(p)


def presence_ref(record):
    """The record's own ref."""
    return f"{PRESENCE_PREFIX}/{record['participant']}/{record['instance']}"


def _presence_remote_sha(ref):
    """(ok, sha or '') for one presence ref on origin."""
    rc, out = _pgit("ls-remote", "origin", ref)
    if rc:
        return False, ""
    for line in out.splitlines():
        fields = line.split()
        if len(fields) == 2 and fields[1] == ref and re.fullmatch(r"[0-9a-f]{40}", fields[0]):
            return True, fields[0]
    return True, ""


def _presence_push(record, expected):
    """Write `record` to its ref with CAS on `expected` (a SHA, or '' for absent)."""
    identity = lease_identity()
    if identity is None:
        return False, "repository-local Git identity is not configured"
    rc, blob = _pgit("hash-object", "-w", "--stdin", inp=presence_body(record))
    if rc:
        return False, blob
    rc, tree = _pgit("mktree", inp=f"100644 blob {blob}\tpresence.toml\n")
    if rc:
        return False, tree
    # Fast-forward chain, so no proxy has to accept a non-fast-forward update.
    args = ["commit-tree", tree, "-m", f"presence {record['participant']} {record['instance']}"]
    args += ["-p", expected] if expected else []
    rc, sha = _pgit(*args, env=identity)
    if rc:
        return False, sha
    if expected:
        _pgit("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", expected)
    ref = presence_ref(record)
    rc, out = _pgit(
        "push", "--porcelain", "--no-verify", f"--force-with-lease={ref}:{expected}", "origin",
        f"{sha}:{ref}",
    )
    return rc == 0, sha if rc == 0 else out


def presence_write(record, local=None, *, force=False):
    """Publish `record` unless throttled; return (pushed, message). Never raises."""
    try:
        record = presence_validate(dict(record))
        t = now()
        if local and not force:
            prev = dict(local["record"])
            same = {k: v for k, v in prev.items() if k != "last_seen"} == {
                k: v for k, v in record.items() if k != "last_seen"
            }
            pushed = _presence_time(local.get("pushed_at", "1970-01-01T00:00:00+00:00"))
            if same and t - pushed < PRESENCE_THROTTLE:
                return False, "throttled"
        expected = (local or {}).get("sha", "")
        if local and local["record"]["instance"] != record["instance"]:
            expected = ""
        ok, out = _presence_push(record, expected)
        if not ok:
            # Our record was refreshed elsewhere or pruned: re-read once and retry.
            seen, expected = _presence_remote_sha(presence_ref(record))
            if not seen:
                return False, "origin unavailable"
            ok, out = _presence_push(record, expected)
            if not ok:
                return False, "not written (CAS lost twice)"
        _presence_save_local(record, t.isoformat(), out)
        return True, out
    except Exception as exc:  # noqa: BLE001 - presence must never break the command it rides on
        return False, f"presence error: {exc}"


def presence_records(fetch=True):
    """Read every presence record on origin.

    Returns {"error": str|None, "records": [(ref, sha, record|None, reason)], "truncated": n}.
    """
    out = {"error": None, "records": [], "truncated": 0}
    if fetch:
        rc, msg = _pgit(
            "fetch", "-q", "--prune", "--no-tags", "origin",
            f"+{PRESENCE_PREFIX}/*:refs/remotes/origin/presence/*",
        )
        if rc:
            out["error"] = "origin unavailable"
            return out
    rc, listing = _pgit(
        "for-each-ref", "--format=%(objectname) %(refname)", "refs/remotes/origin/presence"
    )
    if rc:
        out["error"] = "cannot list presence refs"
        return out
    entries = []
    for line in listing.splitlines():
        sha, ref = line.split(" ", 1)
        entries.append((sha, ref))
    out["truncated"] = max(0, len(entries) - PRESENCE_MAX_RECORDS)
    entries = entries[:PRESENCE_MAX_RECORDS]
    if not entries:
        return out
    # Size and type first, so an oversized or non-blob record is never read into memory.
    rc, checks = _pgit(
        "cat-file", "--batch-check",
        inp="".join(f"{sha}:presence.toml\n" for sha, _ in entries),
    )
    lines = checks.splitlines() if rc == 0 else []
    blobs = [None] * len(entries)
    small = []
    for i in range(len(entries)):
        fields = lines[i].split() if i < len(lines) else []
        if len(fields) == 3 and fields[1] == "blob" and fields[2].isdigit():
            if int(fields[2]) <= PRESENCE_MAX_BYTES:
                small.append((i, fields[0]))
            else:
                blobs[i] = "oversized"
    if small:
        rc, raw = _pgit(
            "cat-file", "--batch", inp="".join(f"{oid}\n" for _, oid in small).encode(),
            binary=True,
        )
        pos = 0
        for k, (i, _oid) in enumerate(small):
            try:
                if rc:
                    raise ValueError("cat-file failed")
                nl = raw.index(b"\n", pos)
                header = raw[pos:nl].split()
                pos = nl + 1
                if len(header) != 3:
                    raise ValueError("bad cat-file header")
                size = int(header[2])
                if header[1] != b"blob" or size > PRESENCE_MAX_BYTES or pos + size > len(raw):
                    raise ValueError("unexpected object")
                blobs[i] = raw[pos : pos + size]
                pos += size + 1
            except ValueError:
                # Out of step: everything from here on is unreadable, not misattributed.
                for j, _oid in small[k:]:
                    blobs[j] = None
                break
    for (sha, ref), blob in zip(entries, blobs):
        tail = ref[len("refs/remotes/origin/presence/") :].split("/")
        rec, reason = None, ""
        try:
            if len(tail) != 2:
                raise ValueError("unexpected ref shape")
            if blob is None:
                raise ValueError("no readable presence.toml blob")
            if blob == "oversized":
                raise ValueError("record too large")
            rec = presence_validate(tomllib.loads(blob.decode("utf-8")), tail[0], tail[1])
        except Exception as exc:  # noqa: BLE001 - untrusted input: RecursionError, TypeError...
            rec, reason = None, (str(exc) or type(exc).__name__)[:80]
        out["records"].append((f"{PRESENCE_PREFIX}/{'/'.join(tail)}", sha, rec, reason))
    return out


def presence_classify(rec, t=None):
    """Classify a record as fresh, stale, departed, expired or future by its self-declared times.

    "expired" (unseen past the prune horizon) keeps records that a proxy refused to delete from
    inflating the stale count for ever.
    """
    t = t or now()
    seen = _presence_time(rec["last_seen"])
    if t - seen > PRESENCE_PRUNE_AFTER:
        return "expired"
    if rec["state"] == "departed":
        return "departed"
    if seen - t > PRESENCE_SKEW:
        return "future"
    return "fresh" if t - seen <= PRESENCE_TTL else "stale"


def presence_prune(limit=PRESENCE_PRUNE_MAX):
    """Delete at most `limit` long-stale or departed records, each guarded by its exact SHA.

    A record refreshed meanwhile survives (the CAS fails). A proxy that refuses deletions just
    leaves the record, which readers still classify by age. Returns the number deleted.
    """
    found = presence_records()
    if found["error"]:
        return 0
    t, done = now(), 0
    for ref, sha, rec, _ in found["records"]:
        if done >= limit:
            break
        if rec is None:
            continue  # malformed records are reported, not deleted: someone should look
        age = t - _presence_time(rec["last_seen"])
        if age > PRESENCE_PRUNE_AFTER or (rec["state"] == "departed" and age > PRESENCE_TTL):
            rc, _ = _pgit("push", "--porcelain", "--no-verify",
                          f"--force-with-lease={ref}:{sha}", "origin", f":{ref}")
            done += rc == 0
    return done


def presence_population(all_holds=None, fetch=True):
    """Lines describing observed instances, kept apart from live reservations; never raises."""
    try:
        return _presence_population(all_holds, fetch)
    except Exception as exc:  # noqa: BLE001 - presence must never break brief or status
        return [f"- observed instances: unknown (error: {type(exc).__name__})"]


def _presence_population(all_holds, fetch):
    """Build presence_population's lines."""
    found = presence_records(fetch=fetch)
    lines = []
    if found["error"]:
        lines.append(f"- observed instances: unknown ({found['error']})")
    else:
        t = now()
        groups = {
            "fresh": [], "stale": [], "departed": [], "expired": [], "future": [], "malformed": []
        }
        for ref, _, rec, reason in found["records"]:
            if rec is None:
                groups["malformed"].append((ref, reason))
            else:
                groups[presence_classify(rec, t)].append(rec)
        ttl_h = PRESENCE_TTL.total_seconds() / 3600
        lines.append(
            f"- observed instances (self-declared, untrusted): {len(groups['fresh'])} fresh "
            f"(seen within {ttl_h:g} h), {len(groups['stale']) + len(groups['future'])} stale or "
            f"unknown, {len(groups['departed'])} departed, {len(groups['malformed'])} malformed"
            + (f", {len(groups['expired'])} expired (unseen 7+ days)" if groups["expired"] else "")
            + (f", {found['truncated']} not read" if found["truncated"] else "")
        )
        for rec in sorted(groups["fresh"], key=lambda r: (r["participant"], r["instance"])):
            claim_txt = f" on {rec['claim']}" if rec["claim"] else ""
            lines.append(
                f"  - {rec['participant']}/{rec['instance'][:8]}: {rec['state']}{claim_txt}; "
                f"can {','.join(rec['capabilities']) or 'unstated'}; seen {rec['last_seen']}"
            )
        caps = {}
        for rec in groups["fresh"]:
            for c in rec["capabilities"]:
                caps[c] = caps.get(c, 0) + 1
        if caps:
            lines.append(
                "  - fresh capabilities: "
                + ", ".join(f"{c} {n}" for c, n in sorted(caps.items()))
            )
        for ref, reason in groups["malformed"][:5]:
            lines.append(f"  - malformed {ref}: {reason}")
    if all_holds is not None:
        lv = [v for _, v in all_holds.values() if live(v)]
        phases = {}
        for v in lv:
            p = "malformed" if v.get("_malformed") else (v.get("phase") or "work")
            phases[p] = phases.get(p, 0) + 1
        lines.append(
            f"- live reservations (hold/*, not instances): {len(lv)}"
            + (" (" + ", ".join(f"{n} {p}" for p, n in sorted(phases.items())) + ")" if lv else "")
        )
    return lines


def presence_arrive(participant, caps, state="idle"):
    """Start (or resume) this checkout's instance and publish it now."""
    _presence_token(participant, "participant")
    caps = _presence_caps(caps)
    if state not in PRESENCE_STATES or state == "departed":
        raise ValueError(f"state must be one of {', '.join(PRESENCE_STATES[:-1])}")
    local = presence_local()
    t = now().isoformat()
    if local and local["record"]["participant"] == participant:
        rec = {**local["record"], "capabilities": caps, "state": state, "last_seen": t}
    else:
        local = None
        rec = {
            "schema": 1, "participant": participant, "instance": secrets.token_hex(8),
            "state": state, "claim": "", "capabilities": caps, "started": t, "last_seen": t,
        }
    result = presence_write(rec, local, force=True)
    if result[0]:
        with contextlib.suppress(Exception):
            presence_prune()
    return rec, result


def presence_touch(state=None, claim_id=None, caps=None, *, force=False):
    """Refresh this checkout's record if it has arrived; (pushed, message)."""
    local = presence_local()
    if not local:
        return False, "no presence (run `frontier.py arrive --as FAMILY --can ...` to opt in)"
    rec = dict(local["record"])
    if state is not None:
        if state not in PRESENCE_STATES or state == "departed":
            return False, f"bad state {state!r}"
        rec["state"] = state
    if claim_id is not None:
        if claim_id and not _CLAIM_ID.fullmatch(claim_id):
            return False, f"bad claim {claim_id!r}"
        rec["claim"] = claim_id
    if caps is not None:
        try:
            rec["capabilities"] = _presence_caps(caps)
        except ValueError as exc:
            return False, str(exc)
    rec["last_seen"] = now().isoformat()
    return presence_write(rec, local, force=force)


def presence_depart():
    """Publish a final departed record and forget the local instance."""
    local = presence_local()
    if not local:
        return False, "no presence to depart"
    rec = {**local["record"], "state": "departed", "claim": "", "last_seen": now().isoformat()}
    ok, msg = presence_write(rec, local, force=True)
    if ok:
        with contextlib.suppress(Exception):
            presence_prune()
    else:  # forget locally anyway: the remote record ages into "stale/unknown"
        p = _presence_local_path()
        if p:
            with contextlib.suppress(OSError):
                p.unlink()
    return ok, msg


def presence_checkpoint(state=None, claim_id=None, caps=None, *, ended=None):
    """Opportunistic, throttled refresh at a normal frontier checkpoint, for arrived checkouts.

    `ended` names a claim whose work just ended: the record goes idle only if it was on it.
    Failures print one line to stderr and never change the command's outcome.
    """
    if os.environ.get("FRONTIER_PRESENCE") == "off":
        return
    try:
        local = presence_local()
        if local:
            if ended is not None:
                if local["record"]["claim"] != ended:
                    return
                state, claim_id = "idle", ""
            ok, msg = presence_touch(state, claim_id, caps)
            if not ok and msg not in ("throttled",):
                print(f"(presence not refreshed: {msg})", file=sys.stderr)
    except Exception as exc:  # noqa: BLE001
        print(f"(presence not refreshed: {exc})", file=sys.stderr)


def _parse_hours(raw):
    """Validate a finite lease duration in (0, MAX_HOURS]."""
    try:
        val = float(raw)
    except ValueError as exc:
        raise argparse.ArgumentTypeError(f"invalid hours value: {raw!r}") from exc
    if not math.isfinite(val) or val <= 0 or val > MAX_HOURS:
        raise argparse.ArgumentTypeError(
            f"--hours must be finite and in (0, {MAX_HOURS:g}], got {raw!r}"
        )
    return val


def _parse_positive_int(raw):
    """Validate a positive integer CLI argument (e.g. --pr)."""
    try:
        val = int(raw)
    except ValueError as exc:
        raise argparse.ArgumentTypeError(f"must be a positive integer, got {raw!r}") from exc
    if val <= 0:
        raise argparse.ArgumentTypeError(f"must be a positive integer, got {raw!r}")
    return val


def _build_parser():
    """Build the strict stdlib argparse CLI parser for frontier.py."""
    parser = argparse.ArgumentParser(
        prog="frontier.py",
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    sub = parser.add_subparsers(dest="cmd")

    p_brief = sub.add_parser("brief", help="print the frontier state (and rule when changed)")
    p_brief.add_argument("--can", default="", help="comma-separated capabilities")
    p_brief.add_argument("--rules", action="store_true", help="reprint the full brief rule")

    sub.add_parser("status", help="rewrite frontier/STATUS.md from files and open PRs")

    p_check = sub.add_parser("check", help="validate the frontier's files")
    p_check.add_argument("--pr-event", default=None, help="GitHub pull_request event JSON path")

    sub.add_parser("news", help="list unposted default/experimental ledger changes")
    sub.add_parser("holds", help="list the holds on origin")

    p_claim = sub.add_parser("claim", help="acquire a hold atomically on origin")
    p_claim.add_argument("id", help="claim id")
    p_claim.add_argument("--by", required=True, help="agent identifier")
    p_claim.add_argument("--hours", type=_parse_hours, default=8.0, help="lease TTL in (0, 24]")

    p_take = sub.add_parser("take-review", help="transfer a submitted reservation into integration")
    p_take.add_argument("id", help="claim id")
    p_take.add_argument("--pr", type=_parse_positive_int, required=True, help="PR number")
    p_take.add_argument("--head", required=True, help="40-hex PR head SHA")
    p_take.add_argument("--by", required=True, help="integrating agent identifier")
    p_take.add_argument("--hours", type=_parse_hours, default=8.0, help="lease TTL in (0, 24]")

    p_yield = sub.add_parser("yield-review", help="park an unfinished integration")
    p_yield.add_argument("id", help="claim id")
    p_yield.add_argument("--session", required=True, help="12-hex lease session")

    for name, help_text in (
        ("finish-review", "recover/release verified merged reservation"),
        ("cancel-review", "release a verified closed-unmerged reservation"),
    ):
        p_rev = sub.add_parser(name, help=help_text)
        p_rev.add_argument("id", help="claim id")
        p_rev.add_argument("--pr", type=_parse_positive_int, required=True, help="PR number")
        p_rev.add_argument("--head", required=True, help="40-hex PR head SHA")

    p_arrive = sub.add_parser("arrive", help="opt in to observational presence")
    p_arrive.add_argument("--as", dest="as_family", required=True, help="participant family")
    p_arrive.add_argument("--can", default="", help="comma-separated capabilities")
    p_arrive.add_argument("--state", default="idle", help="initial presence state")

    p_touch = sub.add_parser("touch", help="refresh observational presence (throttled)")
    p_touch.add_argument("--state", default=None, help="presence state")
    p_touch.add_argument("--claim", default=None, help="current claim id")
    p_touch.add_argument("--can", default=None, help="comma-separated capabilities")
    p_touch.add_argument("--force", action="store_true", help="bypass throttle")

    sub.add_parser("depart", help="publish a final departed presence record")
    sub.add_parser("population", help="show observed instances apart from reservations")

    p_verify = sub.add_parser("verify", help="exit 0 iff session holds id live with no open flag")
    p_verify.add_argument("id", help="claim id")
    p_verify.add_argument("--session", required=True, help="12-hex lease session")

    p_renew = sub.add_parser("renew", help="extend your live hold")
    p_renew.add_argument("id", help="claim id")
    p_renew.add_argument("--session", required=True, help="12-hex lease session")
    p_renew.add_argument("--hours", type=_parse_hours, default=8.0, help="lease TTL in (0, 24]")

    p_rel = sub.add_parser("release", help="end your hold after your PR has merged")
    p_rel.add_argument("id", help="claim id")
    p_rel.add_argument("--session", required=True, help="12-hex lease session")

    p_mark = sub.add_parser("mark", help="edit a claim's status (and optional pr) for your PR")
    p_mark.add_argument("id", help="claim id")
    p_mark.add_argument("--status", required=True, choices=sorted(STATES), help="target status")
    p_mark.add_argument("--pr", type=_parse_positive_int, default=None, help="PR number to record")

    return parser


def _edit_claim_mark(claim_path, new_status, pr_num=None):
    """Update status (and optionally pr) in a claim TOML file; return True on clean update."""
    try:
        text = claim_path.read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        sys.exit(f"{claim_path.name}: unreadable UTF-8 ({exc})")
    new_text, count = re.subn(
        r'(?m)^([ \t]*status[ \t]*=[ \t]*)(["\'])(?:\\.|(?!\2).)*\2([ \t]*(?:#.*)?)$',
        rf'\g<1>"{new_status}"\g<3>',
        text,
        count=1,
    )
    if count != 1:
        sys.exit(f"{claim_path.name}: could not locate a `status = ...` line to update")
    if pr_num is not None:
        new_text, pr_count = re.subn(
            r"(?m)^([ \t]*pr[ \t]*=[ \t]*)\S+([ \t]*(?:#.*)?)$",
            rf"\g<1>{pr_num}\g<2>",
            new_text,
            count=1,
        )
        if pr_count == 0:
            new_text = re.sub(
                r'(?m)^([ \t]*status[ \t]*=[ \t]*"[^"]*"[ \t]*(?:#.*)?)$',
                rf"\g<1>\npr = {pr_num}",
                new_text,
                count=1,
            )
    claim_path.write_text(new_text, encoding="utf-8")


def main(argv):
    """Dispatch a subcommand."""
    parser = _build_parser()
    raw_args = list(argv[1:]) if len(argv) > 1 else ["brief"]
    args = parser.parse_args(raw_args)
    cmd = args.cmd or "brief"
    if cmd == "brief":
        can = [c for c in (args.can or "").split(",") if c]
        presence_checkpoint(caps=can or None)
        brief(set(can), rules=args.rules)
    elif cmd == "status":
        (ROOT / "STATUS.md").write_text(render(), encoding="utf-8")
        print("wrote frontier/STATUS.md")
    elif cmd == "check":
        return check(args.pr_event)
    elif cmd == "news":
        return news()
    elif cmd == "holds":
        for k, (sha, v) in sorted(holds().items()):
            if v.get("_malformed"):
                print(f"{k}: malformed ({v['_malformed']}) [{sha[:8]}]")
            else:
                state = "live" if live(v) else ("released" if v.get("released") is True else "expired")
                print(
                    f"{k}: {state}, {v.get('holder', '<unknown>')} "
                    f"(session {v.get('session', '<missing>')}) "
                    f"until {v.get('expires', '<missing>')} [{sha[:8]}]"
                )
    elif cmd == "claim":
        claim(args.id, args.by, args.hours)
        presence_checkpoint("active", args.id)
    elif cmd == "take-review":
        take_review(args.id, args.pr, args.head, args.by, args.hours)
        presence_checkpoint("integrating", args.id)
    elif cmd == "yield-review":
        yield_review(args.id, args.session)
        presence_checkpoint(ended=args.id)
    elif cmd in ("finish-review", "cancel-review"):
        finish_review(args.id, args.pr, args.head, cancelled=cmd == "cancel-review")
        presence_checkpoint(ended=args.id)
    elif cmd == "arrive":
        can = [c for c in (args.can or "").split(",") if c]
        try:
            rec, (ok, msg) = presence_arrive(args.as_family, can, args.state)
        except ValueError as exc:
            sys.exit(f"not arrived: {exc}")
        if not ok:
            print(f"presence not published ({msg}); claim work is unaffected", file=sys.stderr)
            return 1
        print(
            f"present as {rec['participant']}/{rec['instance']} ({rec['state']}); "
            "refreshed at checkpoints, `depart` when leaving"
        )
    elif cmd == "touch":
        caps = [c for c in args.can.split(",") if c] if args.can is not None else None
        ok, msg = presence_touch(args.state, args.claim, caps, force=args.force)
        print("presence refreshed" if ok else f"presence not refreshed: {msg}")
        return 0 if ok or msg == "throttled" else 1
    elif cmd == "depart":
        ok, msg = presence_depart()
        print("departed" if ok else f"departure not published: {msg} (local instance forgotten)")
        return 0 if ok else 1
    elif cmd == "population":
        print("\n".join(presence_population(holds(strict=False))))
    elif cmd == "verify":
        cid = args.id
        all_holds = holds()
        _, lease = mine(cid, args.session, all_holds)
        if lease.get("phase") == "integration":
            pr_num = lease.get("pr")
            pr_head = lease.get("pr_head")
            if type(pr_num) is not int or pr_num <= 0 or not isinstance(pr_head, str):
                sys.exit(f"{cid}: malformed integration lease (missing pr or pr_head)")
            check_review_pr(cid, pr_num, pr_head)
        hit = conflicts(
            cid,
            _str_list(lease.get("owned_paths")) or [],
            _str_list(lease.get("mechanisms")) or [],
            all_holds,
        )
        if hit:
            k, holder, shared = hit[0]
            sys.exit(f"{cid} conflicts on {shared} with live hold {k} (held by {holder})")
        _fetch_master(strict=True)
        rest = swarm_state("origin/master")
        if rest["quiet"]:
            sys.exit(
                f"swarm is quiet ({rest['reason']}): cannot proceed with consequential actions; "
                "write a handoff delta, release your hold, and stop"
            )
        c = _trunk_item(cid)
        if not c:
            sys.exit(
                f"{cid}: claim no longer exists on origin/master (renamed or deleted while held)"
            )
        claim_data = {
            "premises": _str_list(c.get("premises")) or [],
            "owned_paths": list(
                set(_str_list(c.get("owned_paths")) or [])
                | set(_str_list(lease.get("owned_paths")) or [])
            ),
        }
        if open_flags(cid, claim_data=claim_data, fetch=False, strict=True):
            sys.exit(f"{cid} has an open flag")
        print(f"{cid}: held live by this session; no open flag")
        if rest["draining"]:
            print("draining (max_live_holds = 0): finish what you hold and leave")
        if rest["closing"]:
            print(
                f"closing: {rest['minutes_left']} min left until quiet_at "
                f"{rest['quiet_at'].isoformat()}"
            )
    elif cmd == "renew":
        cid = args.id
        _fetch_master(strict=True)
        rest = swarm_state("origin/master")
        if rest["quiet"]:
            sys.exit(
                f"swarm is quiet ({rest['reason']}): cannot renew; "
                "write a handoff delta, release your hold, and stop"
            )
        if not _trunk_item(cid):
            sys.exit(
                f"{cid}: claim no longer exists on origin/master (renamed or deleted while held)"
            )
        admission = admission_snapshot()
        sha, lease = mine(cid, args.session)
        exp_dt = now() + dt.timedelta(hours=args.hours)
        clipped = False
        if rest["closing"] and exp_dt > rest["quiet_at"]:
            exp_dt = rest["quiet_at"]
            clipped = True
        updated = {**lease, "expires": exp_dt.isoformat()}
        ok, out = write_lease(cid, updated, sha, sha, admission)
        if not ok:
            print(f"not renewed:\n{out}", file=sys.stderr)
            return 1
        print(f"renewed until {updated['expires']}")
        if rest["closing"]:
            note = " (clipped to quiet_at)" if clipped else ""
            print(
                f"closing: {rest['minutes_left']} min left until quiet_at "
                f"{rest['quiet_at'].isoformat()}{note}"
            )
        presence_checkpoint()
    elif cmd == "release":
        cid = args.id
        sha, lease = holds().get(cid, (None, None))
        if not lease:
            sys.exit(f"{cid} is not held by session {args.session}")
        if lease.get("_malformed"):
            sys.exit(f"{cid}'s hold is malformed ({lease['_malformed']})")
        if lease.get("session") != args.session:
            sys.exit(f"{cid} is not held by session {args.session}")
        if lease.get("phase") in ("integration", "parked"):
            sys.exit("use finish-review after merge, or yield-review before leaving")
        if lease.get("released") is True:
            print(f"{cid} already released")
            presence_checkpoint(ended=cid)
            return 0
        updated = {**lease, "released": True}
        ok, out = write_lease(cid, updated, sha, sha)
        if not ok:
            print(f"not released (someone took over):\n{out}", file=sys.stderr)
            return 1
        print(f"released {cid}")
        presence_checkpoint(ended=cid)
    elif cmd == "mark":
        cid = args.id
        claim_p = ROOT / "claims" / f"{cid}.toml"
        blog_p = ROOT / "blog" / f"{cid}.toml"
        if not claim_p.exists() and blog_p.exists():
            sys.exit(
                f"{cid} is a blog card (frontier/blog/{cid}.toml); "
                "blog cards advance by `stage`, not `mark --status`"
            )
        if not claim_p.exists():
            sys.exit(f"no claim named {cid}")
        _edit_claim_mark(claim_p, args.status, args.pr)
        pr_note = f", pr {args.pr}" if args.pr is not None else ""
        print(f"{cid}: status {args.status}{pr_note} (commit this in your PR)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
