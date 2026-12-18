"""The frontier: claims, holds, blog cards, deltas, flags and the surface.

    frontier.py brief [--can shell,rust,...] [--rules] [--full]  the state; the rule when changed
    frontier.py status [--full]                     compact STATUS.md; --full includes archives
    frontier.py evidence TERM [TERM ...] [--source NAME] [--limit N]  pinned literal evidence lookup
    frontier.py check                               validate the frontier's files
    frontier.py news                                list unposted default/experimental ledger changes
    frontier.py workstation                         whole-queue exact-pin ledger, ready-tag plan, supply (read-only)
    frontier.py claim ID --by AGENT [--hours N] [--consolidate]   acquire a hold, atomically, on origin
    frontier.py verify ID --session S               exit 0 iff S holds ID live and no open flag names it
    frontier.py instance                            this checkout's instance (attested in reviews)
    frontier.py renew ID --session S [--hours N]    extend your hold
    frontier.py claim PROG --investigation SLUG ... --queue-row RECIPE --pin SHA --pr N --review ID
                                                    (or `renew ... --queue-row ...`) one completion row
    frontier.py release ID --session S              end your hold (after your PR has merged)
    frontier.py take-review ID --pr N --head SHA --by AGENT [--recover] [--post-merge-owner-step]   transfer submitted reservation (or recover orphaned undeclared PR)
    frontier.py yield-review ID --session S          park an unfinished integration
    frontier.py finish-review ID --pr N --head SHA [--session S]   recover/release verified merged reservation
    frontier.py release-stranded ID --tip SHA --pr N --head SHA --incident NAME --reason R   independent recovery
    frontier.py cancel-review ID --pr N --head SHA   release a verified closed-unmerged reservation
    frontier.py holds                               list the holds on origin
    frontier.py conditions [--all] [--seed S]       research conditions surface (advisory; assigns nothing)
    frontier.py mark ID --status open|idea|review|done|dropped|blocked [--pr N]   edit a claim's state (and pr) (goes in your PR)
    frontier.py arrive --as FAMILY [--can a,b] [--state S]   opt in to observational presence
    frontier.py touch [--state S] [--claim ID] [--can a,b] [--force]   refresh it (throttled)
    frontier.py depart                              publish a final departed record
    frontier.py population                          observed instances, apart from reservations
Launch, quiet, run records, incidents and departure feedback: frontier/tools/swarm.py (SWARM.md).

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
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[1]
REPO = ROOT.parent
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
# discovery, an advance in the software, or a material methodology already in use.
# Process narration and negative results alone go in
# the lab notebook (docs/notebook/). One post at a time between outline and ready.
NEWS_KINDS = {"discovery", "advance", "methodology"}
IN_PROGRESS = ["outline", "draft", "review", "revise", "ready"]
REQUIRED = ["id", "title", "kind", "zone", "needs", "priority", "status", "question", "stop_test"]
DELTA_HEAD = ["claim:", "by:", "outcome:", "evidence:"]
# The outcomes a new delta may record (frontier/deltas/README.md); older deltas keep theirs.
DELTA_OUTCOMES = ("done", "partial", "blocked", "dropped")
FLAG_HEAD = ["flags:", "invariant:", "by:", "status:"]
DEAD_COLS = ["claim", "verdict", "what it showed", "evidence"]
SURFACE_COLS = ["target", "part", "what", "room_1w", "room_8w", "state", "evidence", "claims"]
WORKSTATION_RE = re.compile(r"\b(?:workstation|i9(?:-\d+[a-z]*)?|workstation-queue)\b", re.IGNORECASE)
RECENT_QUEUE_TAIL = 3
SUPPLY_LIMIT = 3
PROVENANCE_RUN_KEYS = ("recipe", "head", "commit")
# commits.txt labels whose SHA is not the measured candidate (experiment_lifecycle.ROLES)
NON_CANDIDATE_ROLES = ("base", "baseline", "reference", "recovery-base", "recovery_base")
# experiment_lifecycle states of an exact pin's newest attempt that end its supply: recover or
# read it, never dispatch it again (LIFECYCLE.md section 4)
CONSUMED_STATES = ("recovery-required", "superseded", "malformed")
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
# Historical research baselines depend on this exact scope and digest format.
PERFORMANCE_INPUT_PATHS = (
    "src",
    "python",
    "Cargo.toml",
    "Cargo.lock",
    "pyproject.toml",
    "build.rs",
    "examples/ab.rs",
)
NON_DEFAULT_LEDGER_STATES = {"experimental", "prototype", "target"}


def config(ref=None):
    """Read settings and the reservation ceiling from one immutable snapshot."""
    if ref:
        rc, sha = git("rev-parse", "--verify", f"{ref}^{{commit}}")
        if rc or not re.fullmatch(r"[0-9a-f]{40}", sha):
            raise ValueError(f"cannot resolve authoritative configuration at {ref}")

        def read(name):
            rc, body = git("show", f"{sha}:frontier/{name}")
            if rc:
                raise ValueError(f"missing authoritative frontier/{name}")
            return tomllib.loads(body)
    else:
        def read(name):
            return tomllib.loads((ROOT / name).read_text(encoding="utf-8"))

    cfg = read("config.toml")
    if "limits_file" in cfg:
        if cfg["limits_file"] != "limits.toml" or cfg.get("max_live_holds") != 0:
            raise ValueError("invalid operational-limits migration marker")
        limits = read("limits.toml")
        if set(limits) != {"max_live_holds"}:
            raise ValueError("limits.toml must contain only max_live_holds")
        cfg["max_live_holds"] = limits["max_live_holds"]
        # 0 in limits.toml is drain (SWARM.md, "Going quiet"); in legacy config it stays invalid.
        if type(cfg["max_live_holds"]) is not int or cfg["max_live_holds"] < 0:
            raise ValueError("max_live_holds in limits.toml must be a non-negative integer")
        return cfg
    # Legacy config is supported for pre-migration commits and hermetic fixtures.
    cap = cfg.get("max_live_holds")
    if type(cap) is not int or cap < 1:
        raise ValueError("max_live_holds must be a positive integer")
    return cfg


def config_field_errors(cfg, limits_file_exists=False):
    """Named defects in a parsed config.toml's settings fields (frontier-damage-hardening).

    `check` reports these as errors so a hand-edited setting cannot merge. They change no
    runtime gate: `config()` still parses as before, and readers fall back through
    `max_open_claims()`. Omitting `limits_file` while `frontier/limits.toml` exists would
    silently move the reservation ceiling back to the legacy key, so it is named here too.
    """
    errs = []
    if "max_open_claims" in cfg:
        moc = cfg["max_open_claims"]
        if type(moc) is not int or moc < 1:
            errs.append(f"max_open_claims must be a positive integer, not {moc!r}")
    if "protected" in cfg:
        prot = cfg["protected"]
        if type(prot) is not list or not all(type(x) is str and x for x in prot):
            errs.append(f"protected must be a list of non-empty path strings, not {prot!r}")
    if "limits_file" not in cfg and limits_file_exists:
        errs.append("omits limits_file while frontier/limits.toml exists, so the legacy max_live_holds "
                    "would silently replace limits.toml's ceiling")
    return errs


def max_open_claims(cfg, default=12):
    """cfg's admission cap, or the default when the setting is absent or mistyped (check names it)."""
    moc = cfg.get("max_open_claims", default) if isinstance(cfg, dict) else default
    return moc if type(moc) is int and moc >= 1 else default


def protected_paths(cfg):
    """cfg's protected path strings, skipping anything mistyped (check names it)."""
    prot = cfg.get("protected", []) if isinstance(cfg, dict) else []
    return [x for x in prot if type(x) is str and x] if type(prot) is list else []


def swarm_module():
    """frontier/tools/swarm.py (SWARM.md's mechanics), or None in a checkout without it."""
    import importlib.util

    path = ROOT / "tools" / "swarm.py"
    if not path.exists():
        return None
    spec = importlib.util.spec_from_file_location("frontier_swarm", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.REPO, mod.ROOT = REPO, ROOT
    return mod


def ledger_module():
    """frontier/tools/ledger.py (the shipped-changes ledger's validator), or None without it."""
    import importlib.util

    path = ROOT / "tools" / "ledger.py"
    if not path.exists():
        return None
    name = "frontier_ledger"
    if name in sys.modules:
        return sys.modules[name]
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod  # ledger.py's dataclass resolves its module through sys.modules
    try:
        spec.loader.exec_module(mod)
    except BaseException:
        sys.modules.pop(name, None)
        raise
    return mod


def recovery_module():
    """frontier/tools/pressure_relief.py (the sensed recovery projection), or None."""
    import importlib.util

    path = ROOT / "tools" / "pressure_relief.py"
    if not path.exists():
        return None
    spec = importlib.util.spec_from_file_location("frontier_pressure_relief", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _lifecycle_module():
    """frontier/tools/experiment_lifecycle.py, the one shared reading of attempts."""
    import importlib.util

    mod = sys.modules.get("experiment_lifecycle")
    if mod is None:
        spec = importlib.util.spec_from_file_location(
            "experiment_lifecycle", ROOT / "tools" / "experiment_lifecycle.py"
        )
        mod = importlib.util.module_from_spec(spec)
        sys.modules["experiment_lifecycle"] = mod
        spec.loader.exec_module(mod)
    return mod


def _receipt_attempts(ev_sha, tree_files):
    """({attempt: {event: receipt}}, error) for every attempt in the evidence tree `ev_sha`.

    A tree without receipts/ (a repository that publishes none) has no attempts; one with
    receipts that cannot be read is an error (the caller fails closed).
    """
    import importlib.util

    if not any(f.startswith("receipts/") for f in tree_files):
        return {}, None
    path = ROOT / "tools" / "workstation_receipts.py"
    try:
        spec = importlib.util.spec_from_file_location("frontier_workstation_receipts", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod.read(cwd=str(REPO), ref=ev_sha, days=None)
    except Exception as e:  # noqa: BLE001 (fail closed by the caller)
        return {}, f"receipts unreadable: {type(e).__name__}"


def workstation_receipt_rows():
    """(rows, error, module): the workstation's recent attempts from receipts on origin/evidence
    (frontier/tools/workstation_receipts.py). The caller has fetched origin/evidence. Never
    fails: anything unreadable is an error string (unknown), never "idle"."""
    import importlib.util

    path = ROOT / "tools" / "workstation_receipts.py"
    if not path.exists():
        return [], "workstation_receipts.py not installed", None
    try:
        spec = importlib.util.spec_from_file_location("frontier_workstation_receipts", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        attempts, error = mod.read(cwd=str(ROOT.parent))
        return (mod.classify(attempts) if not error else []), error, mod
    except Exception as e:  # noqa: BLE001 (observational: never break the brief)
        return [], f"receipts unreadable: {type(e).__name__}", None


def research_flow_lines(queue_state):
    """The read-only shadow forecast of uncovered workstation minutes (frontier/tools/
    research_flow.py, frontier/flow/RULES.md). Observational: never fails, never decides."""
    import importlib.util

    path = ROOT / "tools" / "research_flow.py"
    if not path.exists():
        return ["- unknown: research_flow.py not installed"]
    try:
        spec = importlib.util.spec_from_file_location("frontier_research_flow", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod.shadow_lines(str(ROOT.parent), queue_state=queue_state)
    except Exception as e:  # noqa: BLE001 (observational: never break the brief)
        return [f"- unknown: research flow unreadable ({type(e).__name__})"]


def recovery_lines(claims, all_holds, prs, pressure, rel_state, queue_state, can):
    """The brief's sensed first-priority subset (frontier/README.md). Never fails."""
    mod = recovery_module()
    if mod is None:
        return ["- unknown: recovery projection not installed"]
    return mod.brief_lines(
        sys.modules[__name__], claims=claims, all_holds=all_holds, prs=prs,
        pressure=pressure, release_ids=rel_state.get("release_critical_ids") or (),
        queue_state=queue_state, can=can,
    )


def swarm_lines():
    """The brief's swarm section: launch target, quiet, run records and incidents. Never fails."""
    mod = swarm_module()
    if mod is None:
        return ["- swarm settings unavailable in this checkout"]
    values, problems = mod.settings()
    words = rest_state()[2]
    out = [words] if words else []
    out.append(
        f"- launch target for one explicit `swarm`: {mod.launch_target(values)} fresh siblings, each told "
        "only `take one` (frontier/SWARM.md); flux "
        + ("enabled" if values.get("flux_enabled") == 1 else "disabled")
    )
    out += [f"- illegible: {p}" for p in problems]
    try:
        live_runs = [r for r in mod.runs() if r[2].get("state") != "stopped"]
        out += [
            f"- run {tag}: {d.get('mode')} {d.get('state')}"
            f"{mod.pulse_words(d) if hasattr(mod, 'pulse_words') else ''}, attempts {d.get('attempts')}, "
            f"started {d.get('started')}, archived {d.get('archived')}; {d.get('reason')}"
            for tag, _, d in live_runs
        ]
    except (RuntimeError, ValueError) as exc:
        out.append(f"- run records unreadable (not absent): {str(exc).splitlines()[0]}")
    try:
        out += mod.incident_lines(ROOT)
    except Exception as exc:  # noqa: BLE001 - one bad file must not take down the brief
        out.append(f"- incidents unreadable (not absent): {exc}")
    return out


def consolidation_state(claims, all_holds, eff_p=None, pending=()):
    """(overview lines, candidates) from swarm.py, or ([], []) in a checkout without it."""
    mod = swarm_module()
    if mod is None:
        return [], []
    try:
        max_open = max_open_claims(config())
    except (OSError, ValueError):
        max_open = 12
    held = {k for k, (_, v) in all_holds.items() if live(v)}
    created, resolved = mod.growth_counts()
    added, drifted = mod.history_facts(claims)
    pending_ids = set(pending or ())
    deltas = mod.load_deltas(ROOT)
    rebinds = getattr(mod, "retain_rebinds", None)
    overview, candidates = mod.consolidation(
        claims,
        deltas,
        held=held,
        max_open=max_open,
        created=created,
        resolved=resolved,
        effective_priority=eff_p,
        added_at=added,
        drifted=drifted,
        rebound=rebinds(claims, deltas) if rebinds else (),
    )
    if pending_ids:
        candidates = [c for c in candidates if c["id"] not in pending_ids]
    return overview, candidates


def reservation_limit():
    """Fail closed if authoritative operational settings cannot be read."""
    try:
        return config("origin/master")["max_live_holds"]
    except (OSError, ValueError) as exc:
        sys.exit(f"cannot read reservation limit: {exc}. QUIET: pencils down (frontier/SWARM.md)")


def rest_state():
    """('open' | 'closing' | 'drain' | 'quiet', quiet_at or None, words), from origin/master.

    Quiet wins: a passed or unreadable quiet_at, unreadable limits, or a master that cannot be
    fetched (unknown is not permission). Then drain (cap 0), then closing (a quiet_at ahead).
    Every checkpoint fetches here. Release, mark, yield-review and finish-review never consult it.
    """
    ok, out = _fetch_master()
    if not ok:
        return "quiet", None, (f"QUIET: origin/master cannot be fetched, so the rest state is unknown "
                               f"({out.splitlines()[-1] if out else 'no output'}); hand off, release, stop")
    try:
        cap = config("origin/master")["max_live_holds"]
    except (OSError, ValueError) as exc:
        return "quiet", None, (f"QUIET: the operational limits cannot be read ({exc}); pencils down: "
                               "hand off in a delta, release, stop (frontier/SWARM.md)")
    mod = swarm_module()
    values = mod.settings()[0] if mod else {}
    state, words = mod.tempo(values) if mod else ("open", "")
    if state == "quiet":
        return "quiet", None, words
    if cap == 0:
        return "drain", values.get("quiet_at"), ("DRAIN: max_live_holds is 0 in limits.toml. Take nothing "
                                                 "new; finish what you hold, delta, release, leave")
    return state, values.get("quiet_at"), words


MIN_LEASE_HOURS = 0.1
MAX_LEASE_HOURS = 24.0


def lifetime(hours):
    """Validate lease duration in hours; refuse NaN, inf, non-numeric or values outside [0.1, 24]."""
    if isinstance(hours, bool):
        sys.exit(
            f"invalid --hours {hours!r}: must be a finite number between "
            f"{MIN_LEASE_HOURS:g} and {MAX_LEASE_HOURS:g}"
        )
    try:
        val = float(hours)
    except (TypeError, ValueError):
        sys.exit(
            f"invalid --hours {hours!r}: must be a finite number between "
            f"{MIN_LEASE_HOURS:g} and {MAX_LEASE_HOURS:g}"
        )
    if not math.isfinite(val) or val < MIN_LEASE_HOURS or val > MAX_LEASE_HOURS:
        sys.exit(
            f"invalid --hours {hours!r}: must be between "
            f"{MIN_LEASE_HOURS:g} and {MAX_LEASE_HOURS:g}"
        )
    return val


def clip_to_quiet(expires, quiet_at):
    """No lease outlasts a quiet time ahead."""
    return min(expires, quiet_at) if quiet_at else expires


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


def git_bytes(*args):
    """Run git in the repository; return (returncode, raw stdout bytes), never decoding."""
    r = subprocess.run(["git", "-C", str(REPO), *args], capture_output=True)
    return r.returncode, r.stdout


def overlaps(a, b):
    """Whether two repository paths contain one another, by path segment."""
    pa, pb = pathlib.PurePosixPath(a.lstrip("/")), pathlib.PurePosixPath(b.lstrip("/"))
    # A flag or maintenance lock on the physical queue still covers every row.
    if (str(pa) == QUEUE_PATH and queue_key_recipe(str(pb))) or (
            str(pb) == QUEUE_PATH and queue_key_recipe(str(pa))):
        return True
    return pa == pb or pa in pb.parents or pb in pa.parents


def now():
    """The current UTC time, to the second."""
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0)


def _read_utf8(p, rel):
    """A frontier file's text, or (None, a named error) when it is a broken link, unreadable or not UTF-8."""
    if p.is_symlink() and not p.exists():
        return None, f"{rel}: broken symlink"
    try:
        return p.read_bytes().decode("utf-8"), None
    except UnicodeDecodeError as exc:
        return None, f"{rel}: invalid UTF-8 ({exc.reason} at byte {exc.start})"
    except OSError as exc:
        return None, f"{rel}: unreadable ({exc.strerror or exc})"


def _toml_or_empty(p):
    """A TOML file's table, or {} when it cannot be read or parsed (load_checked names that defect)."""
    text, err = _read_utf8(p, str(p))
    try:
        return tomllib.loads(text) if err is None else {}
    except tomllib.TOMLDecodeError:
        return {}


def load_checked(dirname):
    """The TOML items in a frontier directory and a named error for each file that cannot be loaded.

    One bad file (invalid TOML, invalid UTF-8, a broken symlink, a top-level array) is reported by
    name; it never hides the others or surfaces as a traceback.
    """
    items, errs = [], []
    for p in sorted((ROOT / dirname).glob("*.toml")):
        rel = f"{dirname}/{p.name}"
        text, err = _read_utf8(p, rel)
        if err:
            errs.append(err)
            continue
        try:
            d = tomllib.loads(text)
        except tomllib.TOMLDecodeError as exc:
            errs.append(f"{rel}: invalid TOML ({exc})")
            continue
        d["_path"] = p
        items.append(d)
    return items, errs


def load(dirname):
    """Every TOML item in a frontier directory, with its path; a named error and exit 2 on a bad file."""
    items, errs = load_checked(dirname)
    if errs:
        for e in errs:
            print(f"error: {e}", file=sys.stderr)
        sys.exit(2)
    return items


def _parse_head(lines, head):
    """Parse `key: value` header lines from a delta or flag Markdown file.

    A repeated `status:` fails closed: any `status: open` among the header lines keeps the flag
    open, so a later `status: resolved` cannot silently lift it (`check` names the duplicate).
    """
    h = {}
    for line in lines[: len(head) + 3]:
        if ":" in line and not line.startswith("**"):
            k, v = line.split(":", 1)
            k, v = k.strip(), v.strip()
            if k == "status" and h.get("status") == "open":
                continue
            h[k] = v
    if "resolved_by" not in h:
        for line in lines:
            if line.startswith("resolved_by:"):
                h["resolved_by"] = line.split(":", 1)[1].strip()
                break
    if head == FLAG_HEAD and "author" not in h:
        for line in lines:
            if line.startswith("author:"):
                h["author"] = line.split(":", 1)[1].strip()
                break
    return h


# Header keys whose repetition `check` refuses: the fixed headers, plus the flag fields that
# carry resolution and provenance.
HEAD_EXTRA_KEYS = ("resolved_by", "author", "flagged_author")


def head_duplicates(lines, head):
    """The header keys repeated in a delta or flag (a second value would shadow the first)."""
    keys = {k[:-1] for k in head} | set(HEAD_EXTRA_KEYS)
    seen, dups = set(), set()
    for line in lines[: len(head) + 3]:
        if ":" in line and not line.startswith("**"):
            k = line.split(":", 1)[0].strip()
            if k in keys:
                (dups if k in seen else seen).add(k)
    if sum(1 for line in lines if line.startswith("resolved_by:")) > 1:
        dups.add("resolved_by")
    if head == FLAG_HEAD and sum(1 for line in lines if line.startswith("author:")) > 1:
        dups.add("author")
    return sorted(dups)


def flag_targets(h):
    """A flag's `flags:` scope tokens; a comma also separates, so `a, b` still scopes `a` (fail closed)."""
    return [t for t in re.split(r"[\s,]+", h.get("flags", "") or "") if t]


def _same_flag_agent(author, resolved_by):
    """True unless author and resolved_by demonstrably name different agents (case-insensitive).

    Two `kind/instance` tokens of the same kind count as different only when both carry distinct
    non-empty instance suffixes; if either omits an instance, a matching kind fails closed.
    """
    a_id = (author.split()[0] if author else "").lower()
    b_id = (resolved_by.split()[0] if resolved_by else "").lower()
    if not a_id or not b_id or a_id == b_id:
        return True
    a_kind, _, a_inst = a_id.partition("/")
    b_kind, _, b_inst = b_id.partition("/")
    return a_kind == b_kind and (not a_inst or not b_inst)


def heads_checked(dirname, head):
    """Each Markdown file's header lines in a directory, newest name first, and a named error per unreadable file."""
    out, errs = [], []
    for p in sorted((ROOT / dirname).glob("*.md"), reverse=True):
        if p.name == "README.md":
            continue
        text, err = _read_utf8(p, f"{dirname}/{p.name}")
        if err:
            errs.append(err)
            continue
        lines = text.splitlines()
        out.append((p, lines, _parse_head(lines, head)))
    return out, errs


def heads(dirname, head):
    """The `key: value` header lines of each Markdown file in a directory, newest name first.

    An unreadable file is skipped with a named warning (check reports it as an error), so one bad
    delta never stops brief or status.
    """
    out, errs = heads_checked(dirname, head)
    for e in errs:
        print(f"warning: {e}", file=sys.stderr)
    return out


def read_tsv_checked(name, cols):
    """A frontier TSV's rows (header first) and its shape errors: missing, unreadable, empty, header, width."""
    p = ROOT / name
    if not p.exists() and not p.is_symlink():
        return [], [f"{name}: file does not exist"]
    text, err = _read_utf8(p, name)
    if err:
        return [], [err]
    rows = [r.split("\t") for r in text.splitlines()]
    if not rows:
        return [], [f"{name}: file is empty; its header must be {cols}"]
    errs = [f"{name}: header must be {cols}"] if rows[0] != cols else []
    errs += [f"{name} line {i + 1}: {len(r)} columns" for i, r in enumerate(rows) if len(r) != len(cols)]
    return rows, errs


def brief_section(readme_text):
    """The text between README.md's brief markers, or None when either marker is missing."""
    m = re.search(r"<!-- brief -->(.*?)<!-- /brief -->", readme_text, re.S)
    return m.group(1).strip() if m else None


def _fetch_master(strict=False):
    """Fetch origin's master ref; exit on failure when strict."""
    rc, out = git(
        "fetch", "-q", "--no-tags", "origin", "+refs/heads/master:refs/remotes/origin/master"
    )
    if rc != 0 and strict:
        sys.exit(f"cannot fetch origin/master:\n{out}")
    return rc == 0, out


def holds(fetch=True, strict=True, status=None):
    """{id: (sha, lease)} for every hold on origin; fail closed on fetch error when strict.

    A non-strict failed fetch returns {}; pass a dict as `status` to learn which (`ok`).
    """
    if status is not None:
        status["ok"] = True
    if fetch:
        rc, out = git(
            "fetch", "-q", "--prune", "origin", "+refs/heads/hold/*:refs/remotes/origin/hold/*"
        )
        if rc != 0:
            if strict:
                sys.exit(f"cannot fetch holds from origin:\n{out}")
            if status is not None:
                status["ok"] = False
            return {}
    rc, out = git("for-each-ref", "--format=%(objectname) %(refname)", "refs/remotes/origin/hold")
    if rc:
        if strict:
            sys.exit(f"cannot enumerate fetched holds:\n{out}")
        if status is not None:
            status["ok"] = False
        return {}
    entries = []
    prefix = "refs/remotes/origin/hold/"
    for line in out.splitlines():
        parts = line.split()
        if len(parts) != 2 or not parts[1].startswith(prefix):
            if strict:
                sys.exit("invalid fetched hold inventory")
            if status is not None:
                status["ok"] = False
            continue
        entries.append(tuple(parts))
    # One batched object read for every lease blob instead of one `git show` per ref
    # (claim admission-read-window); anything the batch cannot vouch for is read as before.
    blobs = _lease_blobs(
        [sha for sha, ref in entries if "/" not in ref.removeprefix(prefix)]
    )
    found = {}
    for sha, ref in entries:
        raw = blobs.get(sha)
        lease = _read_lease(sha, ref) if raw is None else _read_lease(sha, ref, raw=raw)
        found[ref[len(prefix):] if ref.startswith(prefix) else ref] = (sha, lease)
    return found


def _cat_file_batch(specs):
    """(returncode, raw stdout) of one `git cat-file --batch` over `specs`, never decoding."""
    r = subprocess.run(
        ["git", "-C", str(REPO), "cat-file", "--batch"],
        input=b"".join(s.encode() + b"\n" for s in specs),
        capture_output=True,
    )
    return r.returncode, r.stdout


def _lease_blobs(shas):
    """{sha: bytes} for each commit whose `lease.toml` is a blob, read in one batch.

    Exactly the bytes `git show <sha>:lease.toml` prints for a blob. A missing, ambiguous or
    non-blob entry is left out, and so is everything when the batch fails or its output does
    not parse exactly; the caller then reads those refs one by one, as before.
    """
    order = list(dict.fromkeys(s for s in shas if re.fullmatch(r"[0-9a-f]{40,64}", s)))
    if not order:
        return {}
    rc, out = _cat_file_batch([f"{sha}:lease.toml" for sha in order])
    if rc:
        return {}
    got, pos = {}, 0
    for sha in order:
        nl = out.find(b"\n", pos)
        if nl < 0:
            return {}
        head = out[pos:nl].split(b" ")
        pos = nl + 1
        if len(head) == 2:
            # No body follows: `<spec> missing`, `<spec> ambiguous`, or (newer git) a
            # gitlink's `<oid> submodule`. That ref takes the per-ref read.
            continue
        if len(head) != 3 or not head[2].isdigit():
            return {}
        size = int(head[2])
        end = pos + size
        if out[end:end + 1] != b"\n":
            return {}
        if head[1] == b"blob":
            got[sha] = out[pos:end]
        pos = end + 1
    return got if pos == len(out) else {}


def _parse_aware(value):
    """A timezone-aware datetime from an ISO string, or None."""
    if not isinstance(value, str):
        return None
    try:
        t = dt.datetime.fromisoformat(value)
    except ValueError:
        return None
    return t if t.tzinfo is not None else None


def _lease_defect(data):
    """Why a parsed lease cannot be trusted as written, or None when it is well formed."""
    if not data:
        return "empty lease.toml"
    if "released" in data and type(data["released"]) is not bool:
        return f"released must be a bool, not {type(data['released']).__name__}"
    if data.get("released") is not True and _parse_aware(data.get("expires")) is None:
        return f"missing or invalid timezone-aware expires ({data.get('expires')!r})"
    for key in ("owned_paths", "mechanisms", "programmes", "draws_on"):
        v = data.get(key, [])
        if not (isinstance(v, list) and all(isinstance(x, str) for x in v)):
            return f"{key} must be a list of strings"
    for key in ("question", "checkpoint", "queue_row", "queue_pin", "queue_registration"):
        if key in data and not isinstance(data[key], str):
            return f"{key} must be a string"
    for key in ("queue_pr", "queue_review"):
        if key in data and type(data[key]) is not int:
            return f"{key} must be an integer"
    for key in ("holder", "session", "instance"):
        if key in data and not isinstance(data[key], str):
            return f"{key} must be a string"
    paths = data.get("owned_paths", [])
    keys = [p for p in paths if _queue_reservation(p)]
    if any(k in data for k in QUEUE_ROW_LEASE_KEYS) or any(p != QUEUE_PATH for p in keys):
        if _parse_aware(data.get("queue_granted_at")) is None:
            return "queue_granted_at must be an ISO-8601 time with a timezone"
        # Legacy grants owned the file; a logical grant must own exactly
        # its canonical key. Neither can lose its investigation or identity.
        inv = split_investigation(data.get("id"))
        recipe = data.get("queue_row", "")
        if (not inv or not data.get("programmes") or data["programmes"][0] != inv[0]
                or not data.get("mechanisms") or not data.get("holder")
                or not re.fullmatch(r"[0-9a-f]{16}", data.get("instance", ""))
                or not re.fullmatch(r"[0-9a-f]{12}", data.get("session", ""))
                or not any(p.endswith(f"/{inv[1]}/") for p in paths)
                or not _RECIPE_RE.fullmatch(recipe)
                or keys not in ([QUEUE_PATH], [queue_key(recipe)])
                or not _FULL_SHA_RE.fullmatch(data.get("queue_pin", ""))
                or not all(data.get(k) for k in QUEUE_ROW_LEASE_KEYS)
                or data["queue_pr"] < 1 or data["queue_review"] < 1):
            return "inconsistent queue append reservation"
    return None


def _read_lease(sha, ref, raw=None):
    """One hold ref's lease; a damaged one is marked `_malformed`, never raised or dropped.

    One bad ref (an unparseable lease, no lease.toml, a nested name) used to crash every
    participant's `brief`, `claim` and `check`, or vanish silently, which fails open on a
    lock (claim frontier-damage-hardening). Marked leases fail closed: `live()` keeps them
    in force, `conflicts()` falls back to the trunk claim's scope, and `budgeted()` leaves
    them out of the live-hold budget, so a stray ref cannot hold a slot for ever.
    `raw`, when given, is the lease blob's bytes already read by `_lease_blobs`.
    """
    def bad(reason, data=None):
        data = dict(data or {})
        for key in ("holder", "expires"):
            if not isinstance(data.get(key), str):
                data[key] = "<malformed>"
        data["_malformed"] = reason
        return data

    if "/" in ref.removeprefix("refs/remotes/origin/hold/"):
        return bad(f"nested hold ref {ref}")
    if raw is None:
        rc, raw = git_bytes("show", f"{sha}:lease.toml")
        if rc:
            return bad("no readable lease.toml")
    try:
        data = tomllib.loads(raw.decode("utf-8"))
    except UnicodeDecodeError:
        return bad("lease.toml is not UTF-8")
    except tomllib.TOMLDecodeError as exc:
        return bad(f"invalid TOML ({exc})")
    reason = _lease_defect(data)
    if not reason and "queue_row" in data and data["id"] != ref.rsplit("/", 1)[-1]:
        reason = "queue reservation on the wrong investigation ref"
    return bad(reason, data) if reason else data


def live(lease):
    """Whether a lease is in force: not released and not expired. A malformed lease is."""
    if lease.get("_malformed"):
        return True
    if lease.get("released"):  # before expires: a released lease's expiry is never read
        return False
    exp = dt.datetime.fromisoformat(lease.get("expires", "1970-01-01T00:00:00+00:00"))
    return lease.get("phase") in ("integration", "parked") or exp > now()


def budgeted(lease):
    """Whether a lease takes a slot of the live-hold budget: live and well formed."""
    return live(lease) and not lease.get("_malformed")


def conflicts(cid, owned_paths, mechanisms, all_holds):
    """Return (other_id, holder, shared) for any other live hold overlapping paths or mechanisms."""
    mechs = set(mechanisms or [])
    paths = list(owned_paths or [])
    found = []
    for k, (_, v) in all_holds.items():
        if k == cid or not live(v):
            continue
        held_paths, held_mechs = v.get("owned_paths", []), v.get("mechanisms", [])
        if v.get("_malformed"):
            held_paths, held_mechs = _damaged_scope(k, v)
        same = sorted(mechs & set(held_mechs))
        clash = [a for a in paths for b in held_paths if overlaps(a, b)
                 and not (not v.get("_malformed") and (
                     release_and_row(k, b, cid, a)
                     or (v.get("queue_row") and queue_key_recipe(b) == v["queue_row"]
                         and release_and_row(cid, a, k, b))))]
        if same or clash:
            found.append((k, v.get("holder"), same + clash))
    return found


def _damaged_scope(cid, lease):
    """The scope a malformed lease must still be taken to reserve (fail closed).

    An ordinary claim's card states its scope. An investigation's lease is the only record of
    its mechanisms, extra paths and further programmes, so: keep every well-typed value the
    damaged lease still carries, and when its mechanisms or programmes are unknown, reserve
    every root and shared path of each programme it may belong to, which conflicts with every
    investigation there until a well-formed lease replaces it.
    """
    paths, mechs = _trunk_scope(cid)
    inv = split_investigation(cid.rsplit("/", 1)[-1])
    if not inv:
        if any(k in lease for k in QUEUE_ROW_LEASE_KEYS):
            paths.append(QUEUE_PATH)
        return paths, mechs
    def typed(key):
        v = lease.get(key)
        return v if isinstance(v, list) and all(isinstance(x, str) for x in v) else None
    owned, held, progs = typed("owned_paths"), typed("mechanisms"), typed("programmes")
    pids = list(dict.fromkeys([inv[0], *(progs or [])]))
    whole = owned is None or not held or progs is None
    for pid in pids:
        p = _programme_card(pid)
        roots, shared = _str_list(p, "investigation_roots"), _str_list(p, "shared_paths")
        paths += roots if whole else [f"{r.rstrip('/')}/{inv[1]}/" for r in roots]
        paths += shared
    if any(k in lease for k in QUEUE_ROW_LEASE_KEYS) or any(_queue_reservation(p) for p in (owned or [])):
        paths.append(QUEUE_PATH)
    paths += owned or []
    mechs += held or []
    return list(dict.fromkeys(paths)), list(dict.fromkeys(mechs))


def _programme_card(pid):
    """A programme card as origin/master has it, or {}."""
    if not _CLAIM_ID_RE.fullmatch(pid or ""):
        return {}
    rc, body = git("show", f"origin/master:frontier/claims/{pid}.toml")
    try:
        p = tomllib.loads(body) if rc == 0 else {}
    except tomllib.TOMLDecodeError:
        return {}
    return p if is_programme(p) else {}


def _trunk_scope(cid):
    """(owned_paths, mechanisms) of a claim as origin/master has it; empty when unreadable.

    The scope a damaged lease no longer states reliably: the claim it reserves still does.
    """
    name = cid.rsplit("/", 1)[-1]
    def strs(v):
        return [x for x in v if isinstance(x, str)] if isinstance(v, list) else []
    for d in ("claims", "blog"):
        rc, body = git("show", f"origin/master:frontier/{d}/{name}.toml")
        if rc:
            continue
        try:
            c = tomllib.loads(body)
        except tomllib.TOMLDecodeError:
            return [], []
        paths = strs(c.get("owned_paths")) if c.get("zone") == "striated" else []
        return paths, strs(c.get("mechanisms"))
    return [], []


# ---------------------------------------------------------------------------------------------
# Research programmes and investigations (owner direction, 2 December 2026;
# docs/journal/2026-12-02-adaptive-rhizome-capability-research.md).
#
# A programme claim (`programme = true`) is a non-exclusive entry point: it owns no paths or
# mechanisms and is never held itself. A participant atomically acquires a distinct, bounded
# investigation `<programme>--<slug>` on its own `hold/<programme>--<slug>`. The lease owns the
# investigation's own `<root>/<slug>/` under each `investigation_roots` entry, any further path
# it declares strictly inside a root or within the programme's canonical `shared_paths`
# (exclusive, as every owned path is), and the narrow mechanism identities it declares.
# Ordinary `conflicts`, the live-hold budget, quiet/drain, flags and dead-end verdicts decide
# admission; there is no per-programme quota, catalogue or allocator.
# ---------------------------------------------------------------------------------------------

INVESTIGATION_SEP = "--"
_SLUG_RE = re.compile(r"[a-z0-9](?:[a-z0-9]|-(?!-)){0,39}")
_MECHANISM_RE = re.compile(r"[a-z0-9][a-z0-9:._-]{0,95}")
INVESTIGATION_ATTEMPTS = 6  # admission-epoch races between distinct investigations are retried


# Advisory question overlap at investigation acquisition (programme-entry-question-overlap).
# Distinct slugs and mechanism ids do not make two questions distinct: a replay of all 162
# investigation leases on origin (7 December 2026) found 12 clusters of near-identical
# questions acquired while the earlier lease was live. A refusing similarity threshold
# separated them from distinct work only in a 0.01-wide post-hoc band, so acquisition is not
# refused; it lists the similar live investigations so the acquirer reads them and releases
# a duplicate. The tokeniser and thresholds below are the replayed ones; change them only
# with a new replay (frontier/deltas/2026-12-07-programme-entry-question-overlap.md).
_OVERLAP_STOP = frozenset(
    "a an the of to in on for and or by with from at as is are be it its this that which what "
    "whether how does do can into than then per one two under over not no only same each any "
    "all more less without within against vs".split())
OVERLAP_QUESTION_JACCARD = 0.25
OVERLAP_NAME_JACCARD = 0.5
OVERLAP_LIST = 5


def _overlap_tokens(text):
    out = set()
    for t in re.split(r"[^a-z0-9]+", (text or "").lower()):
        if not t or t in _OVERLAP_STOP or t.isdigit():
            continue
        for suf in ("ing", "ed", "es", "s"):
            if len(t) > len(suf) + 3 and t.endswith(suf):
                t = t[: -len(suf)]
                break
        out.add(t)
    return out


def _jaccard(a, b):
    return len(a & b) / len(a | b) if a | b else 0.0


def question_overlaps(cid, mechanisms, question, all_holds, limit=OVERLAP_LIST):
    """[(score, id, lease)] of live investigations, in any programme, resembling this one.

    Advisory only: listed when the questions' token Jaccard is at least
    OVERLAP_QUESTION_JACCARD or the slug-plus-mechanism tokens' Jaccard is at least
    OVERLAP_NAME_JACCARD; ranked by the larger score. Refuses nothing.
    """
    inv = split_investigation(cid)
    slug = inv[1] if inv else cid
    q = _overlap_tokens(question)
    name = _overlap_tokens(" ".join([slug, *mechanisms]))
    found = []
    for k, (_, v) in all_holds.items():
        other = split_investigation(k)
        if k == cid or not other or not live(v) or v.get("_malformed"):
            continue
        held = v.get("mechanisms") if isinstance(v.get("mechanisms"), list) else []
        qj = _jaccard(q, _overlap_tokens(v.get("question") or ""))
        nj = _jaccard(name, _overlap_tokens(" ".join([other[1], *map(str, held)])))
        if qj >= OVERLAP_QUESTION_JACCARD or nj >= OVERLAP_NAME_JACCARD:
            found.append((round(max(qj, nj), 2), k, v))
    found.sort(key=lambda x: (-x[0], x[1]))
    return found[:limit]


def is_programme(c):
    """Whether a parsed claim is a research programme: an entry point, never a reservation."""
    return isinstance(c, dict) and c.get("programme") is True


def split_investigation(cid):
    """(programme_id, slug) for an investigation id `<programme>--<slug>`, else None."""
    if not isinstance(cid, str) or INVESTIGATION_SEP not in cid:
        return None
    prog, slug = cid.split(INVESTIGATION_SEP, 1)
    if not _CLAIM_ID_RE.fullmatch(prog) or not _SLUG_RE.fullmatch(slug):
        return None
    return prog, slug


def _str_list(c, key):
    v = c.get(key)
    return [x for x in v if isinstance(x, str)] if isinstance(v, list) else []


def _strictly_inside(path, root):
    pp, pr = pathlib.PurePosixPath(path), pathlib.PurePosixPath(root.rstrip("/"))
    return pr in pp.parents


_PROGRAMME_ROOT_PREFIXES = ("research/",)
_PROGRAMME_SHARED_PREFIXES = ("research/", "frontier/atlas/")


def _plain_path_error(path):
    """Why `path` is not a plain relative repository path, or None."""
    parts = pathlib.PurePosixPath(path).parts if isinstance(path, str) else ()
    if (not isinstance(path, str) or not path.strip() or path.startswith("/") or not parts
            or any(x in (".", "..") for x in path.split("/") if x) or "//" in path):
        return f"{path!r} is not a plain relative repository path"
    return None


def programme_field_errors(c):
    """Admissibility of a programme's roots and shared paths (check and acquisition)."""
    errs = []
    roots = c.get("investigation_roots")
    if not (isinstance(roots, list) and roots):
        return ["a research programme needs investigation_roots: directories ending '/'"]
    for r in roots:
        why = _plain_path_error(r)
        if why or not r.endswith("/") or not r.startswith(_PROGRAMME_ROOT_PREFIXES) \
                or len(pathlib.PurePosixPath(r).parts) < 2:
            errs.append(f"investigation root {r!r} must be a plain directory ending '/' strictly "
                        f"inside {' or '.join(_PROGRAMME_ROOT_PREFIXES)}")
    shared = c.get("shared_paths", [])
    for sp in shared if isinstance(shared, list) else []:
        why = _plain_path_error(sp)
        if why or not sp.startswith(_PROGRAMME_SHARED_PREFIXES) \
                or len(pathlib.PurePosixPath(sp).parts) < 3:
            errs.append(f"shared path {sp!r} must be a plain path inside "
                        f"{' or '.join(_PROGRAMME_SHARED_PREFIXES)}, not a top-level tree")
    return errs


def investigation_scope(progs, slug, declared, queue_row=None):
    """(owned_paths, None) for an investigation, or (None, reason) for a refused declaration.

    Each root contributes the investigation's own `<root>/<slug>/`. A declared path must lie
    strictly inside a root (an earlier investigation's code it extends, a new receipt) or
    within a canonical shared path; a whole root, its ancestors and any production path stay
    outside a programme investigation and need their ordinary acquisition. The one exception
    is `queue_row`: a verified completion grant adds a logical recipe key, never
    the whole file. Its sole permitted write is reconciliation of that reviewed row.
    """
    if any(d.strip().lstrip("/") == QUEUE_PATH or
           str(pathlib.PurePosixPath(d.strip().lstrip("/"))).startswith(QUEUE_ROW_ROOT) for d in declared):
        return None, (f"{QUEUE_PATH} is not a declarable path; an investigation completing its "
                      "own registered recipe takes it with --queue-row (bench/cooperative/LIFECYCLE.md §3)")
    owned, why = _investigation_scope(progs, slug, declared)
    if owned is not None and queue_row is not None:
        owned.append(queue_key(queue_row))
    return owned, why


# ---------------------------------------------------------------------------------------------
# Completion admission (claim admission-completion-deadlock; owner direction 13 December 2026,
# docs/journal/2026-12-13-admission-and-work-completion.md): "Admission control must regulate
# the creation of new obligations, not obstruct the completion of existing ones."
#
# An investigation lease (original or re-acquired) may take exclusive, time-bounded ownership of
# one logical append to bench/workstation-queue.txt: its registered recipe at an exact reviewed
# pin. Registration is a cooperative plan declaring the investigation, or the run card already
# registered for it on master (an idea card that would otherwise wait on ordinary admission).
# The grant is part of the lease (`queue_row`, `queue_pin`, `queue_pr`, `queue_review`) and the
# row key joins its owned paths. Disjoint appends may coexist with a release (15 Dec 2026). It
# opens no claim and needs no open-claim capacity. Everything else is unchanged: the ready
# signal's own checks (run_requests.py or OPERATIONS' standing authorisation), CI, flags,
# quiet/drain, budgets, receipts, readback and every production-adoption safeguard.
# ---------------------------------------------------------------------------------------------

QUEUE_PATH = "bench/workstation-queue.txt"
# A sibling of the file, not a child: a release using an older checkout must
# also be able to verify its own lease while another client submits a row.
QUEUE_ROW_ROOT = "bench/workstation-queue.rows/"
QUEUE_ROW_MAX_HOURS = 6.0
QUEUE_ROW_CARD_STATUSES = ("idea", "blocked", "open")
QUEUE_ROW_LEASE_KEYS = ("queue_row", "queue_pin", "queue_pr", "queue_review", "queue_registration",
                        "queue_granted_at")
_RECIPE_RE = re.compile(r"[a-z0-9][a-z0-9-]{0,63}")
_FULL_SHA_RE = re.compile(r"[0-9a-f]{40}")
_PIN_IN_TEXT_RE = re.compile(r"(?<![0-9a-f])[0-9a-f]{40}(?![0-9a-f])")
_CARD_TEXT_KEYS = ("title", "question", "why", "stop_test", "done_when")


_RECIPE_IN_TEXT_RE = re.compile(r"(?<![a-z0-9-])(bench-[a-z0-9][a-z0-9-]*[a-z0-9])(?![a-z0-9-])")
_INVESTIGATION_IN_TEXT_RE = re.compile(
    r"(?<![a-z0-9-])([a-z0-9][a-z0-9-]*?--[a-z0-9][a-z0-9-]*[a-z0-9])(?![a-z0-9-])")


def card_investigation(c):
    """The one investigation a run card is registered for, or None.

    The card's question names it; a card whose question names none falls back to its whole
    text. Rationale citing other investigations never registers them, and two candidates
    register neither (fail closed).
    """
    for text in (str(c.get("question", "")), _card_text(c)):
        found = {m for m in _INVESTIGATION_IN_TEXT_RE.findall(text) if split_investigation(m)}
        if found:
            return found.pop() if len(found) == 1 else None
    return None


def _names_token(text, token):
    """Whether `text` names `token` as a whole hyphenated word (run_requests.names_recipe)."""
    return re.search(rf"(?<![a-z0-9-]){re.escape(token)}(?![a-z0-9-])", text or "") is not None


def _card_text(c):
    return " ".join(str(c.get(k, "")) for k in _CARD_TEXT_KEYS)


def is_queue_card(c):
    """A run card that queues (owns the queue file or the workstation-queue mechanism)."""
    return (isinstance(c, dict) and c.get("kind") == "run"
            and (QUEUE_PATH in _str_list(c, "owned_paths")
                 or "workstation-queue" in _str_list(c, "mechanisms")))


def _queue_reservation(path):
    """Recognise even damaged spellings of the file and logical reservation namespace."""
    path = str(pathlib.PurePosixPath(path.strip().lstrip("/")))
    return path in (QUEUE_PATH, QUEUE_ROW_ROOT.rstrip("/")) or path.startswith(QUEUE_ROW_ROOT)


def queue_key(recipe):
    """Logical lease path only. The runner continues to read one queue on master."""
    if not isinstance(recipe, str) or not _RECIPE_RE.fullmatch(recipe):
        sys.exit(f"refused: --queue-row {recipe!r} is not a recipe name")
    return QUEUE_ROW_ROOT + recipe


def queue_key_recipe(path):
    if path.startswith(QUEUE_ROW_ROOT):
        recipe = path[len(QUEUE_ROW_ROOT):]
        if _RECIPE_RE.fullmatch(recipe):
            return recipe
    return None


def release_and_row(owner, path, investigation, key):
    """Only a versioned release and an independent research append may share the file."""
    recipe = queue_key_recipe(key)
    return (path == QUEUE_PATH and re.fullmatch(r"release-[0-9]+-[0-9]+-[0-9]+", owner)
            and split_investigation(investigation) and recipe
            and not recipe.startswith(("bench-release-", "bench-recalibrate-")))


def queue_row_registration(cid, recipe, claims, plan=None):
    """(source, frozen pins, None) when `recipe` is registered for investigation `cid`, else
    (None, (), reason).

    `plan` is bench/cooperative/<recipe>.json on master, parsed, or None when absent. A plan is
    the registration when it declares `cid`; a plan declaring another investigation refuses.
    Otherwise exactly one run card on master names both the recipe and `cid` and is still
    waiting (idea, blocked or open, nothing needing Louis); its 40-hex pins are frozen.
    """
    if plan is not None:
        if not isinstance(plan, dict) or plan.get("investigation") != cid:
            got = plan.get("investigation") if isinstance(plan, dict) else None
            return None, (), (f"bench/cooperative/{recipe}.json registers {got!r}, not {cid}")
        return f"bench/cooperative/{recipe}.json", (), None
    cards = [c for c in claims if is_queue_card(c)
             and _names_token(_card_text(c), recipe) and card_investigation(c) == cid]
    waiting = [c for c in cards
               if c.get("status") in QUEUE_ROW_CARD_STATUSES and not c.get("needs_louis")]
    if not waiting:
        why = (f"; {', '.join(c['id'] + ' is ' + str(c.get('status')) for c in cards)}"
               if cards else "")
        return None, (), (f"{recipe} is not registered for {cid}: no bench/cooperative/{recipe}.json "
                          f"declaring it and no waiting run card naming both{why}")
    if len(waiting) > 1:
        return None, (), (f"{recipe} is registered for {cid} by several run cards "
                          f"({', '.join(sorted(c['id'] for c in waiting))}); consolidate them first")
    card = waiting[0]
    pins = tuple(sorted(set(_PIN_IN_TEXT_RE.findall(_card_text(card)))))
    return f"frontier/claims/{card['id']}.toml", pins, None


def queue_row_queue_error(cid, recipe, lines):
    """Why the queue (stripped non-comment lines on master) refuses one more row, or None."""
    for line in lines or ():
        parts = line.split()
        if not parts:
            continue
        if parts[0] == recipe:
            return f"{recipe} is already queued on master"
        if _names_token(line, cid):
            return f"the queue already has a row for {cid} ({parts[0]}); one row per grant"
    return None


def queue_row_review_error(repo, pr, reviews, review_id, pin):
    """Why PR `pr` and review `review_id` do not establish an exact-head review at `pin`.

    The same reading as run_requests.evaluate_ready: the PR's head is exactly `pin` on this
    repository and targets master, it is open or merged and not draft, the named review is at
    `pin` with a body, and no review at `pin` requests changes.
    """
    if not isinstance(pr, dict):
        return "the pull request is unreadable"
    head, base = pr.get("head") or {}, pr.get("base") or {}
    if head.get("sha") != pin or (head.get("repo") or {}).get("full_name") != repo:
        return f"PR #{pr.get('number')}'s head is not {pin[:12]} on {repo}"
    if base.get("ref") != "master":
        return f"PR #{pr.get('number')} targets {base.get('ref')!r}, not master"
    if pr.get("draft") is not False:
        return f"PR #{pr.get('number')} is draft or its draft state is unknown"
    if not (pr.get("state") == "open" or pr.get("merged") is True
            or pr.get("merged_at")):
        return f"PR #{pr.get('number')} is closed without merging"
    if not isinstance(reviews, list):
        return "the reviews are unreadable"
    if len(reviews) >= 100:
        return "100 or more reviews: not all could be read"
    named = [r for r in reviews if isinstance(r, dict) and r.get("id") == review_id]
    if (not named or named[0].get("commit_id") != pin
            or named[0].get("state") not in ("APPROVED", "COMMENTED")
            or not (named[0].get("body") or "").strip()):
        return f"review {review_id} is not a review at {pin[:12]}"
    if any(isinstance(r, dict) and r.get("commit_id") == pin
           and r.get("state") == "CHANGES_REQUESTED" for r in reviews):
        return f"a review at {pin[:12]} requests changes"
    if any(isinstance(r, dict) and r.get("commit_id") == pin and r.get("id") != review_id
           and r.get("state") in ("COMMENTED", "APPROVED")
           and any(neg or word.lower() != "fit" for neg, word in _VERDICT_RE.findall(r.get("body") or ""))
           for r in reviews):
        return f"a review at {pin[:12]} has an adverse verdict"
    return None


def _github_get(endpoint):
    """(json, None) from the GitHub REST API, or (None, reason); never prints credentials."""
    if shutil.which("gh"):
        try:
            proc = subprocess.run(["gh", "api", "--hostname", "github.com", endpoint], cwd=REPO,
                                  capture_output=True, text=True, timeout=20)
            if proc.returncode == 0:
                return json.loads(proc.stdout), None
        except (OSError, subprocess.TimeoutExpired, ValueError):
            pass
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "frontier-queue-row"}
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    try:
        req = urllib.request.Request(f"https://api.github.com/{endpoint}", headers=headers)
        with urllib.request.urlopen(req, timeout=15) as response:
            return json.load(response), None
    except (OSError, ValueError, urllib.error.URLError) as e:
        return None, f"GitHub API {endpoint.split('?')[0]} unreadable: {type(e).__name__}"


def fetch_review_evidence(pr_number):
    """(repo, pr, reviews, None) for `pr_number`, or (repo, None, None, reason); fail closed."""
    repo = github_repository()
    if not repo:
        return None, None, None, "origin is not a recognised GitHub remote: the exact-head review cannot be verified"
    pr, err = _github_get(f"repos/{repo}/pulls/{pr_number}")
    if err:
        return repo, None, None, err
    reviews, err = _github_get(f"repos/{repo}/pulls/{pr_number}/reviews?per_page=100")
    if err:
        return repo, None, None, err
    return repo, pr, reviews, None


def plan_at_pin(recipe, pin, pr_number):
    """(plan, None): bench/cooperative/<recipe>.json at the reviewed pin, parsed; else (None, why).

    The same reading as run_requests.evaluate_investigation (the plan at the reviewed head), so
    a plan registration ties the grant to the recipe the review actually covered. Fails closed.
    """
    def present():
        return git("cat-file", "-e", f"{pin}^{{commit}}")[0] == 0
    if not present():
        git("fetch", "-q", "--no-tags", "origin", pin)
    if not present():
        git("fetch", "-q", "--no-tags", "origin",
            f"+refs/pull/{pr_number}/head:refs/frontier/queue-row-pin")
    if not present():
        return None, f"{pin[:12]} cannot be read from origin"
    rc, body = git("show", f"{pin}:bench/cooperative/{recipe}.json")
    if rc:
        return None, f"no bench/cooperative/{recipe}.json at the reviewed pin {pin[:12]}"
    try:
        plan = json.loads(body)
    except ValueError:
        return None, f"bench/cooperative/{recipe}.json at {pin[:12]} is not valid JSON"
    if not isinstance(plan, dict):
        return None, f"bench/cooperative/{recipe}.json at {pin[:12]} is not an object"
    return plan, None


_REVIEWER_INSTANCE_RE = re.compile(r"(?im)^[\s>*_]*reviewer instance:[\s*_`]*([0-9a-f]{16})\b")
_VERDICT_RE = re.compile(r"(?im)^[\s>*_#]*verdict:[\s*_]*(not\s+)?(fit|unfit)\b")


def hold_instances(cid):
    """Every checkout instance recorded on origin's hold/<cid> history: a set, or None unreadable.

    Its holders, including any `producer_instance` carried through an integration transfer, are
    the investigation's producers; an empty set means it was never held.
    """
    rc, out = git("ls-remote", "origin", f"refs/heads/hold/{cid}")
    if rc:
        return None
    if not out.strip():
        return set()
    ref = f"refs/frontier/queue-row-hold/{cid}"
    rc, _ = git("fetch", "-q", "--no-tags", "origin", f"+refs/heads/hold/{cid}:{ref}")
    if rc:
        return None
    rc, out = git("log", "--format=%H", "-n", "500", ref, "--", "lease.toml")
    if rc or not out.split():
        return None
    found = set()
    for sha in out.split():
        rc, body = git("show", f"{sha}:lease.toml")
        if rc:
            return None
        try:
            lease = tomllib.loads(body)
        except tomllib.TOMLDecodeError:
            return None
        for key in ("instance", "producer_instance"):
            if isinstance(lease.get(key), str):
                found.add(lease[key])
    return found


def queue_row_independence_error(review, producers, review_id):
    """Why review `review_id` does not show an independent passing verdict, or None.

    Every review is posted from the shared account, so independence is attested in the body:
    a `Reviewer instance: <16 hex>` line naming the reviewing checkout (`frontier.py instance`).
    It must name none of the investigation's producers (`hold_instances`): the producer's
    self-review stays ineligible, and an unattested review cannot show otherwise. The verdict
    line must be a fit one; a review saying NOT FIT never grants.
    """
    if producers is None:
        return "the investigation's hold history is unreadable: the producer cannot be identified"
    if not producers:
        return "the investigation was never held: its producer, and so review independence, is unknown"
    body = (review or {}).get("body") or ""
    verdicts = _VERDICT_RE.findall(body)
    if not verdicts or any(neg or word.lower() != "fit" for neg, word in verdicts):
        return f"review {review_id} has no fit verdict line (`Verdict: FIT TO ...`)"
    attested = {x.lower() for x in _REVIEWER_INSTANCE_RE.findall(body)}
    if not attested:
        return (f"review {review_id} names no `Reviewer instance: <16 hex>` line: the producer's "
                "self-review is ineligible and an unattested review cannot show otherwise")
    if len(attested) > 1:
        return f"review {review_id} attests several reviewer instances"
    who = attested.pop()
    if who in {x.lower() for x in producers}:
        return f"review {review_id} is by a producer of the investigation (instance {who[:8]})"
    return None


def queue_history_recipes(ref="origin/master"):
    """Every recipe that has had a row in `ref`'s queue file at any point: a set, or None.

    A run set ready through OPERATIONS' standing route leaves no run-receipt tag, so a row once
    added and later removed is the durable record that the recipe was queued; queueing it again
    is a repeat (a new obligation), never a completion.
    """
    rc, out = git("log", "--format=", "-p", "--no-ext-diff", "--no-color", ref, "--", QUEUE_PATH)
    if rc:
        return None
    found = set()
    for line in out.splitlines():
        if line.startswith("+") and not line.startswith("+++"):
            parts = line[1:].split()
            if parts and not parts[0].startswith("#") and _RECIPE_RE.fullmatch(parts[0]):
                found.add(parts[0])
    return found


def _receipt_tombstone(recipe, pin):
    """True when run-receipt/<recipe>/<pin> exists on origin, False when absent, None unreadable."""
    rc, out = git("ls-remote", "--tags", "origin", f"refs/tags/run-receipt/{recipe}/{pin}")
    if rc:
        return None
    return bool(out.strip())


def queue_row_grant(cid, recipe, pin, pr_number, review_id, *, claims):
    """The verified grant fields for one completion row, or exit with the exact refusal.

    Reads origin/master (fetched by the caller): registration, frozen pins, open flags on the
    registering card, the queue, the receipt tombstone at the pin, and the exact-head review.
    """
    source = queue_row_proof(cid, recipe, pin, pr_number, review_id, claims=claims)
    lines = _queue_lines_at("origin/master")
    if lines is None:
        sys.exit(f"refused: cannot read origin/master:{QUEUE_PATH}")
    why = queue_row_queue_error(cid, recipe, lines)
    if why:
        sys.exit(f"refused: {why}")
    history = queue_history_recipes("origin/master")
    if history is None:
        sys.exit(f"refused: cannot read the history of origin/master:{QUEUE_PATH}")
    if recipe in history:
        sys.exit(f"refused: {recipe} was queued on master before; running it again is a repeat "
                 "(a new obligation, ordinary admission), not a completion")
    tomb = _receipt_tombstone(recipe, pin)
    if tomb is None:
        sys.exit("refused: origin's run-receipt tags are unreadable")
    if tomb:
        sys.exit(f"refused: run-receipt/{recipe}/{pin[:12]} exists: that pin was already signalled")
    return {"queue_row": recipe, "queue_pin": pin, "queue_pr": pr_number,
            "queue_review": review_id, "queue_registration": source,
            "queue_granted_at": now().isoformat()}


def queue_row_proof(cid, recipe, pin, pr_number, review_id, *, claims):
    """Recheck registration and independent review, including after the append.

    Returns the registration path, never a grant. Only queue_row_grant may
    admit an append, after also checking the live queue, history and receipt.
    """
    if cid in _dead_end_ids("origin/master"):
        sys.exit(f"refused: {cid} has a terminal verdict")
    if not isinstance(recipe, str) or not _RECIPE_RE.fullmatch(recipe):
        sys.exit(f"refused: --queue-row {recipe!r} is not a recipe name")
    if not isinstance(pin, str) or not _FULL_SHA_RE.fullmatch(pin):
        sys.exit("refused: --queue-row needs --pin, the full 40-character reviewed commit")
    if type(pr_number) is not int or pr_number <= 0 or type(review_id) is not int or review_id <= 0:
        sys.exit("refused: --queue-row needs --pr and --review: the exact-head review of the pin")
    rc, body = git("show", f"origin/master:bench/cooperative/{recipe}.json")
    plan = None
    if rc == 0:
        try:
            plan = json.loads(body)
        except ValueError:
            sys.exit(f"refused: bench/cooperative/{recipe}.json on master is not valid JSON")
    source, pins, why = queue_row_registration(cid, recipe, claims, plan)
    if why:
        sys.exit(f"refused: {why}")
    if open_flags(recipe, claim_data={"owned_paths": [source, QUEUE_PATH, queue_key(recipe)]},
                  fetch=False, strict=True):
        sys.exit(f"refused: {recipe} or its registration has an open flag")
    if plan is not None:  # the plan at the reviewed pin must register this investigation too
        at_pin, why = plan_at_pin(recipe, pin, pr_number)
        if why:
            sys.exit(f"refused: {why}")
        if at_pin.get("investigation") != cid:
            sys.exit(f"refused: bench/cooperative/{recipe}.json at {pin[:12]} registers "
                     f"{at_pin.get('investigation')!r}, not {cid}")
    if pins and pin not in pins:
        sys.exit(f"refused: {source} freezes {', '.join(p[:12] for p in pins)}, not {pin[:12]}")
    if source.startswith("frontier/claims/"):
        card_id = source.rsplit("/", 1)[1].removesuffix(".toml")
        card = next(c for c in claims if c.get("id") == card_id)
        if open_flags(card_id, claim_data=card, fetch=False, strict=True):
            sys.exit(f"refused: {card_id} has an open flag")
    repo, pr, reviews, err = fetch_review_evidence(pr_number)
    if err:
        sys.exit(f"refused: {err}")
    why = queue_row_review_error(repo, pr, reviews, review_id, pin)
    if why:
        sys.exit(f"refused: {why}")
    named = next(r for r in reviews if isinstance(r, dict) and r.get("id") == review_id)
    why = queue_row_independence_error(named, hold_instances(cid), review_id)
    if why:
        sys.exit(f"refused: {why}")
    return source


def queue_grant_bound(lease):
    """The time a lease's completion grant ends: its grant time plus QUEUE_ROW_MAX_HOURS."""
    return (dt.datetime.fromisoformat(lease["queue_granted_at"])
            + dt.timedelta(hours=QUEUE_ROW_MAX_HOURS))


def bound_queue_grant(lease, updated):
    """A plain renewal of a lease holding a completion grant.

    The grant never outlives grant time + QUEUE_ROW_MAX_HOURS: the renewed expiry is capped
    there. Once master's queue lists the granted row, or the bound has passed, the grant is
    dropped instead: the queue file leaves the lease's owned paths with every queue_* field,
    and the investigation renews as an ordinary lease.
    """
    if not lease.get("queue_row"):
        return updated
    _fetch_master(strict=False)
    lines = _queue_lines_at("origin/master")
    landed = lines is not None and any(ln.split()[0] == lease["queue_row"] for ln in lines)
    bound = queue_grant_bound(lease)
    if landed or now() >= bound:
        kept = {k: v for k, v in updated.items() if k not in QUEUE_ROW_LEASE_KEYS}
        kept["owned_paths"] = [p for p in updated.get("owned_paths") or []
                               if p not in (QUEUE_PATH, queue_key(lease["queue_row"]))]
        print(f"queue row {lease['queue_row']} "
              f"{'is on master' if landed else 'grant has ended'}: {QUEUE_PATH} released from "
              "this lease")
        return kept
    expires = min(dt.datetime.fromisoformat(updated["expires"]), bound)
    return {**updated, "expires": expires.isoformat()}


def _queue_row_args(args):
    """(recipe, pin, pr, review) from the CLI, None when --queue-row is absent; usage errors exit."""
    extra = [n for n in ("pin", "pr", "review") if getattr(args, n, None) is not None]
    if getattr(args, "queue_row", None) is None:
        if extra:
            sys.exit(f"usage: --{', --'.join(extra)} go(es) with --queue-row RECIPE")
        return None
    return args.queue_row, args.pin, args.pr, args.review


def _investigation_scope(progs, slug, declared):
    for p in progs:
        errs = programme_field_errors(p)
        if errs:
            return None, f"programme {p.get('id')} is not admissible: {errs[0]}"
    roots = [r for p in progs for r in _str_list(p, "investigation_roots")]
    shared = [s for p in progs for s in _str_list(p, "shared_paths")]
    own = [f"{r.rstrip('/')}/{slug}/" for r in roots]
    extra = []
    for d in declared:
        norm = d.strip().lstrip("/")
        parts = pathlib.PurePosixPath(norm).parts
        if not norm or ".." in parts or "." in parts:
            return None, f"path {d!r} is not a plain repository path"
        if not (any(_strictly_inside(norm, r) for r in roots)
                or any(_strictly_inside(norm, s) if s.endswith("/") else overlaps(norm, s)
                       and not _strictly_inside(s, norm) for s in shared)):
            return None, (f"path {d!r} is outside the programme's investigation roots "
                          f"({', '.join(roots)}) and canonical shared paths "
                          f"({', '.join(shared) or 'none'}); a whole root or a production path "
                          "needs its own ordinary claim")
        extra.append(norm)
    return list(dict.fromkeys(own + extra)), None


def _programme_history(pid):
    """(scoped-failure rows, delta heads) recorded for programme `pid` or its investigations."""
    def ours(claim_id):
        return claim_id == pid or claim_id.startswith(pid + INVESTIGATION_SEP)
    rows, _ = read_tsv_checked("dead-ends.tsv", DEAD_COLS)
    failures = [r for r in rows[1:] if r and ours(r[0].strip())]
    deltas = [(p, h) for p, _, h in heads("deltas", DELTA_HEAD) if ours(str(h.get("claim", "")))]
    return failures, deltas


# ---------------------------------------------------------------------------------------------
# Transversal problem formation (owner direction, 2 December 2026; the 2 December journal
# entries on rhizome, horizon, effervescence and molecular swarms).
#
# Reading another programme's knowledge is not entering it. `--draws-on REF` records, with an
# exact pin, the material an investigation composes with: any claim or programme (dormant or
# not), another investigation (pinned to its current checkpoint commit, provisional while it is
# live), a path on origin/master or an exact `SHA:path`. It owns nothing, needs no admission
# and conflicts with nothing; only `--across` and `--path` request write surfaces. A lease's
# `checkpoint` names the durable branch where its record lives, so its optional findings.tsv
# can circulate before the investigation ends. None of this creates a claim, a priority or an
# obligation for anyone.
# ---------------------------------------------------------------------------------------------

_SHA_PATH_RE = re.compile(r"([0-9a-f]{40}):(.+)")


def conditions_module():
    """frontier/tools/research_conditions.py (the advisory conditions surface), or None."""
    import importlib.util

    path = ROOT / "tools" / "research_conditions.py"
    if not path.exists():
        return None
    spec = importlib.util.spec_from_file_location("frontier_research_conditions", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _checkpoint_error(branch):
    """Why `branch` cannot name an investigation's durable checkpoint branch, or None."""
    if not isinstance(branch, str) or not branch or branch in ("master", "main", "HEAD") \
            or branch.startswith(("hold/", "presence/", "ready/", "frontier-")):
        return f"checkpoint {branch!r} must be your own work branch, not master or a frontier ref"
    rc, _ = git("check-ref-format", "--branch", branch)
    return f"checkpoint {branch!r} is not a valid branch name" if rc else None


def current_branch():
    """This checkout's branch when it can name a checkpoint, else None."""
    rc, out = git("symbolic-ref", "--short", "-q", "HEAD")
    return out if rc == 0 and out and _checkpoint_error(out) is None else None


def remote_branch_sha(branch, heads=None):
    """The exact commit of `origin/<branch>` (fetched), or None when absent or unreadable.

    `heads` is one `git ls-remote origin 'refs/heads/*'` listing shared by a whole brief; the
    object is fetched only when it is not already present.
    """
    if _checkpoint_error(branch):
        return None
    if heads is None:
        rc, out = git("ls-remote", "origin", f"refs/heads/{branch}")
        fields = out.split() if rc == 0 else []
        sha = fields[0] if len(fields) == 2 else None
    else:
        sha = heads.get(f"refs/heads/{branch}")
    if not sha or not re.fullmatch(r"[0-9a-f]{40}", sha):
        return None
    if git("cat-file", "-e", f"{sha}^{{commit}}")[0] == 0:
        return sha
    rc, _ = git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", sha)
    return sha if rc == 0 else None


def _remote_heads():
    """{ref: sha} for every origin branch in one round trip, or None when unreadable."""
    rc, out = git("ls-remote", "origin", "refs/heads/*")
    if rc:
        return None
    return {f[1]: f[0] for f in (line.split() for line in out.splitlines()) if len(f) == 2}


def resolve_draw(ref, claim_ids, all_holds):
    """The exact provenance recorded for drawing on `ref`, or None when it names nothing real."""
    ref = (ref or "").strip()
    m = _SHA_PATH_RE.fullmatch(ref)
    if m:
        if _plain_path_error(m.group(2).rstrip("/")):
            return None
        if git("cat-file", "-e", f"{m.group(1)}:{m.group(2).rstrip('/')}")[0]:
            git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", m.group(1))
        return ref if git("cat-file", "-e", f"{m.group(1)}:{m.group(2).rstrip('/')}")[0] == 0 \
            else None
    if split_investigation(ref) and ref in all_holds:
        lease = all_holds[ref][1]
        cp = lease.get("checkpoint") if not lease.get("_malformed") else None
        sha = remote_branch_sha(cp) if isinstance(cp, str) else None
        return f"{ref}@{sha}" if sha else ref
    if ref in claim_ids:
        rc, master = git("rev-parse", "origin/master")
        return f"{ref}@{master}" if rc == 0 else ref
    if _plain_path_error(ref.rstrip("/")) is None:
        rc, master = git("rev-parse", "origin/master")
        if rc == 0 and git("cat-file", "-e", f"origin/master:{ref.rstrip('/')}")[0] == 0:
            return f"{ref}@{master}"
    return None


def _findings_body(spec):
    """A findings.tsv body at `spec` (REV:PATH), decoded leniently, or None; one bad file hides
    only itself."""
    rc, raw = git_bytes("show", spec)
    return raw.decode("utf-8", errors="replace") if rc == 0 else None


def circulating_findings(live_inv):
    """[(investigation id, exact pin, live?, rows)] from live checkpoints and from master.

    A live investigation contributes the findings.tsv in its own `<root>/<slug>/` directories
    only (not an earlier investigation's path it extends); a merged file is attributed by path.
    """
    mod, found, seen = conditions_module(), [], set()
    heads = _remote_heads() if any(isinstance(v.get("checkpoint"), str)
                                   for v in live_inv.values()) else {}
    for k, v in sorted(live_inv.items()):
        cp, inv = v.get("checkpoint"), split_investigation(k)
        sha = remote_branch_sha(cp, heads) if isinstance(cp, str) and heads is not None else None
        if not sha or not inv:
            continue
        rows = []
        for d in v.get("owned_paths") or []:
            if d.endswith(f"/{inv[1]}/"):
                body = _findings_body(f"{sha}:{d}{mod.FINDINGS_FILE}")
                rows += mod.parse_findings(body)[0] if body else []
                seen.add(f"{d}{mod.FINDINGS_FILE}")
        if rows:
            found.append((k, f"{cp}@{sha[:12]}", True, rows))
    rc, listing = git("ls-tree", "-r", "--name-only", "origin/master", "--", "research")
    if rc == 0:
        for path in listing.splitlines():
            parts = path.split("/")
            if parts[-1] != mod.FINDINGS_FILE or len(parts) < 4 or path in seen:
                continue
            body = _findings_body(f"origin/master:{path}")
            rows = mod.parse_findings(body)[0] if body else []
            if rows:
                found.append(("/".join(parts[:-1]), f"master:{path}", False, rows))
    return found


def research_conditions_lines(claims, all_holds, can, flags, *, full=False, seed=None, compact=False):
    """The perceptual surface for problem formation: occupancy plus materially grounded encounters.

    Advisory and self-limiting: it lists live investigations (saturation), scoped refutations
    and the conditions from which a participant may form its own question. It assigns nothing
    and feeds no priority, recovery, admission or launch decision.
    """
    out = ["Conditions, not tasks: material differences in existing evidence, with what is "
           "observed, provisional, conjectured or unknown. Nothing here is owed; form your own "
           "question, inside or outside any programme, or leave it alone."]
    out += programme_lines(claims, all_holds, can, flags, details=not compact)
    mod = conditions_module()
    if mod is None:
        return out + ["- encounters unavailable: research_conditions.py missing"]
    live_inv = {k: v for k, (_, v) in all_holds.items()
                if live(v) and not v.get("_malformed") and split_investigation(k)}
    try:
        catalog = json.loads((ROOT / "atlas" / "catalog.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        catalog = {}
    catalog = catalog if isinstance(catalog, dict) else {}
    try:
        import csv
        with open(ROOT / "surface.tsv", encoding="utf-8", newline="") as fh:
            surface = list(csv.DictReader(fh, delimiter="\t"))
    except (OSError, ValueError):
        surface = []
    try:
        model_state = str(json.loads((ROOT / "model" / "receipt.json").read_text(
            encoding="utf-8")).get("state", "state unknown"))
    except (OSError, ValueError, AttributeError):
        model_state = "state unknown"
    dead_rows = read_tsv_checked("dead-ends.tsv", DEAD_COLS)[0][1:]
    try:
        obs, ops = mod.obstructions_and_operations(dead_rows, catalog.get("families"))
        encounters = (mod.construction_consumption(catalog)
                      + mod.regime_contrasts(surface, model_state) + ops
                      + mod.juxtapose(obs, ops) + mod.openings(catalog))
    except Exception as exc:  # the surface must never break brief
        encounters = [mod._encounter(mod.OBSTRUCTION, "unreadable", "structured evidence "
                                     f"unreadable ({type(exc).__name__}); read the sources directly",
                                     "unknown")]
    try:
        encounters = mod.circulating(circulating_findings(live_inv)) + encounters
    except Exception as exc:
        encounters.append(mod._encounter(mod.CIRCULATING, "unknown", "findings in circulation "
                                         f"unreadable ({type(exc).__name__})", "unknown"))
    mod.mark_occupancy(encounters, [(k, v.get("question", ""), v.get("draws_on") or [])
                                    for k, v in live_inv.items()])
    totals = {}
    for e in encounters:
        totals[e["kind"]] = totals.get(e["kind"], 0) + 1
    shown = encounters if full else mod.select(encounters, seed or checkout_instance() or "", 2)
    out += ["Encounters" + ("" if full else " (newest of each kind, then a rotation for this "
                            "checkout)") + ":"]
    out += mod.format_lines(shown, None if full else totals) or ["- none recorded"]
    return out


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


INSTANCE_FILE = "frontier-instance"


def checkout_instance():
    """This checkout's participant instance: random, minted once, kept in its own git dir.

    It is tool-derived rather than a free-text label, so a producer cannot pass the
    producer-differs check under another `--by`, and a session id read off origin does not
    make another checkout its holder (claim producer-identity-kind; Louis, 28 November 2026:
    "Independent instance"). It is still self-declared: deleting the file mints a new one.
    Returns None when the git dir cannot be resolved or written.
    """
    rc, out = git("rev-parse", "--git-path", INSTANCE_FILE)
    if rc or not out:
        return None
    p = pathlib.Path(out)
    p = p if p.is_absolute() else REPO / p
    try:
        value = p.read_text(encoding="utf-8").strip()
        if re.fullmatch(r"[0-9a-f]{16}", value):
            return value
    except OSError:
        pass
    value = secrets.token_hex(8)
    try:
        tmp = p.with_name(p.name + f".{secrets.token_hex(4)}.tmp")
        tmp.write_text(value + "\n", encoding="utf-8")
        tmp.replace(p)
        return p.read_text(encoding="utf-8").strip()
    except OSError:
        return None


def _holder_words(lease):
    """Name a live holder for a refusal: its kind and instance, never its session secret."""
    inst = lease.get("instance")
    return f"{lease.get('holder')}" + (f" (instance {inst[:8]})" if inst else "")


def _same_instance_or_exit(lease, action):
    """Refuse when the lease records an instance and this checkout is not it."""
    recorded = lease.get("instance")
    if recorded and checkout_instance() != recorded:
        sys.exit(
            f"refused: {action}: this checkout is not the holder's instance "
            f"(held by {_holder_words(lease)}); a session id read off origin is not a hold"
        )


def _merged_chain_errors(c, items):
    """Follow a dropped claim's merged_into chain; its end must be live or done, never a cycle.

    The diff-time test reads each PR's own base, so two concurrent consolidations could merge
    two claims into each other with `check` green (incident 2026-11-29T145600Z-c7e1a9).
    """
    by_id = {o.get("id"): o for o in items}
    seen, cur = [c.get("id")], c
    while cur.get("status") == "dropped" and cur.get("merged_into"):
        nxt = by_id.get(cur["merged_into"])
        if nxt is None:
            return [f"merged_into chain {' -> '.join(seen)} -> {cur['merged_into']!r} "
                    "names no existing claim"]
        if nxt.get("id") in seen:
            return [f"merged_into chain is a cycle: {' -> '.join(seen + [nxt['id']])}"]
        seen.append(nxt["id"])
        cur = nxt
    if cur.get("status") == "dropped":
        return [f"merged_into chain {' -> '.join(seen)} ends at a dropped claim; "
                "name the live (or done) claim that carries the obligations"]
    return []


def _toml_value(value):
    """A lease value as valid TOML: JSON string escapes are TOML basic-string escapes.

    `repr(v).replace("'", '"')` wrote `--by "o'reilly"` as `holder = "o"reilly"`, which no
    TOML parser reads, so one apostrophe bricked `hold/*` for every participant.
    """
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, (list, tuple)):
        return "[" + ", ".join(_toml_value(x) for x in value) + "]"
    raise TypeError(f"unsupported lease value type: {type(value).__name__}")


def write_lease(cid, lease, parent, expected, admission=None):
    """Commit `lease` onto hold/<cid> (child of `parent`) and push it, guarded by `expected`."""
    identity = lease_identity()
    if identity is None:
        return False, "repository-local Git identity is not configured; no lease was written"
    body = "".join(f"{k} = {_toml_value(v)}\n" for k, v in lease.items() if not k.startswith("_"))
    rc, blob = git("hash-object", "-w", "--stdin", inp=body)
    if rc:
        return False, blob
    rc, tree = git("mktree", inp=f"100644 blob {blob}\tlease.toml\n")
    if rc:
        return False, tree
    args = ["commit-tree", tree, "-m", f"hold {cid}: {lease['holder']} {lease['session']}"]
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
        rc, body = git("show", f"{ref}:frontier/{d}/{cid}.toml")
        if rc == 0:
            return tomllib.loads(body)
        p = ROOT / d / f"{cid}.toml"
        if p.exists():
            return tomllib.loads(p.read_text())
    if required:
        sys.exit(f"no claim or card named {cid}")
    return {}


def _flag_matches(h, cid, claim_data=None):
    """Whether flag header `h` applies to `cid` by id or by premise/owned path."""
    targets = flag_targets(h)
    if cid in targets:
        return True
    if not claim_data:
        return False
    paths = list(claim_data.get("premises", []) or []) + list(
        claim_data.get("owned_paths", []) or []
    )
    return any(overlaps(tok, p) for tok in targets for p in paths)


def open_flags(cid=None, *, claim_data=None, fetch=False, strict=False):
    """Open flags from origin/master merged with local flags, optionally filtered to a claim."""
    if fetch:
        _fetch_master(strict=strict)
    merged = {p.name: (p, h) for p, _, h in heads("flags", FLAG_HEAD)}
    rc, listing = git("ls-tree", "-r", "--name-only", "origin/master", "--", "frontier/flags")
    if rc == 0:
        for rel in listing.splitlines():
            name = pathlib.PurePosixPath(rel).name
            if not name.endswith(".md") or name == "README.md":
                continue
            rc2, body = git("show", f"origin/master:{rel}")
            if rc2 == 0:
                merged[name] = (ROOT / "flags" / name, _parse_head(body.splitlines(), FLAG_HEAD))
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
    needs = ", ".join(c["needs"]) or "nothing"
    if effective_priority is not None and effective_priority < c["priority"]:
        prio = f"P{effective_priority} effective, declared P{c['priority']}"
    else:
        prio = f"P{c['priority']}"
    return f"- **{c['id']}** ({prio}, {c['kind']}, {c['zone']}, needs {needs}): {c['title']}"


def table(rows):
    """A Markdown table from rows of strings, the first row the header."""
    out = ["| " + " | ".join(rows[0]) + " |", "|" + "---|" * len(rows[0])]
    return out + ["| " + " | ".join(r) + " |" for r in rows[1:]]


def _tsv_table(name, cols):
    """A frontier TSV as a Markdown table; an unreadable or empty file is a one-line note, never a traceback."""
    rows, errs = read_tsv_checked(name, cols)
    if not rows:
        return [f"_{errs[0] if errs else name + ': empty'}; `frontier.py check` names the defect._"]
    return table(rows)


def archive_summary(name, cols, head):
    """Expose a ledger's size, provenance and errors without copying its contents."""
    rows, errs = read_tsv_checked(name, cols)
    repo = github_repository()
    path = f"frontier/{name}"
    source = f"[`{path}`](https://github.com/{repo}/blob/{head}/{path})" if repo else f"`{path}`"
    if errs:
        return [f"- {source}: unreadable or malformed ({errs[0]}); `frontier.py check` names the defects."]
    return [
        f"- {max(len(rows) - 1, 0)} rows preserved in {source} at {head}.",
        "- Search by mechanism or question with `frontier.py evidence TERM`; "
        "read exact matching rows and their pinned sources. "
        "`frontier.py status --full` restores the complete tables locally.",
    ]


EVIDENCE_PATHS = {
    "dead-ends": ["frontier/dead-ends.tsv"],
    "surface": ["frontier/surface.tsv"],
    "atlas": ["frontier/atlas/"],
    "claims": ["frontier/claims/"],
    "notes": ["frontier/deltas/", "docs/journal/", ":(glob)docs/notebook/**/*.md"],
    "findings": [":(glob)research/**/findings.tsv"],
}


def evidence_excerpt(line, term, width=360):
    """Bound displayed context, favouring the first matching literal."""
    if len(line) <= width:
        return line
    pos = max(line.casefold().find(term.casefold()), 0)
    start = min(max(pos - width // 3, 0), len(line) - width)
    return ("…" if start else "") + line[start:start + width] + ("…" if start + width < len(line) else "")


def evidence_lookup(terms, source="all", limit=12, ref="origin/master"):
    """Search immutable tracked text; terms are literal AND matches on the same line.

    Read-only, no network fetch, no ranking that affects acquisition, and no raw
    benchmark dump. Each result carries a commit, path and line number.
    """
    rc, pin = git("rev-parse", "--verify", "--end-of-options", f"{ref}^{{commit}}")
    if rc:
        print(f"Evidence ref {ref!r} unavailable; fetch or name an existing commit. {pin}", file=sys.stderr)
        return 1
    paths = [p for ps in EVIDENCE_PATHS.values() for p in ps] if source == "all" else EVIDENCE_PATHS[source]
    args = ["grep", "-n", "-I", "-i", "-F", "--no-color"]
    for i, term in enumerate(terms):
        if i:
            args.append("--and")
        args.extend(["-e", term])
    rc, body = git(*args, pin, "--", *paths)
    if rc not in (0, 1) or (rc == 1 and body.strip()):
        print(f"Evidence lookup failed: {body}", file=sys.stderr)
        return 1
    matches = body.splitlines() if rc == 0 else []
    print(f"Evidence at {pin}; source={source}; {len(matches)} matching line(s).")
    # Lead with scoped negative evidence, then retain deterministic Git order.
    matches.sort(key=lambda line: (not line.startswith(f"{pin}:frontier/dead-ends.tsv:"),))
    for line in matches[:limit]:
        fields = line.split(":", 3)
        if len(fields) != 4:
            print(f"  unreadable match location: {evidence_excerpt(line, terms[0])}")
            continue
        commit, path, number, content = fields
        print(f"- {commit}:{path}:{number}: {evidence_excerpt(content, terms[0])}")
    if len(matches) > limit:
        print(f"{len(matches) - limit} omitted; narrow the terms/source or increase --limit.")
    print("Search matches are leads, not verdicts. Read the relevant full rows, contracts and evidence. "
          "No match is not proof of novelty; try alternative terms and inspect live mechanisms.")
    return 0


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


CLOSING = ("done", "dropped")


def _card_declares(c, number, *, statuses=("review",), closing=False):
    """True iff parsed card `c` declares handoff (or closing disposition) for PR `number`."""
    if not isinstance(c, dict) or not c.get("id"):
        return False
    pr = c.get("pr")
    if c.get("status") in statuses and type(pr) is int and pr == number:
        return True
    # A closing card may omit `pr` (check doesn't require it): read that as 0.
    pr = 0 if pr is None else pr
    return bool(closing and c.get("status") in CLOSING and type(pr) is int and pr in (number, 0))


def _card_other_pr(c, number):
    """Positive PR number named by `c` if it differs from `number`, else None."""
    if not isinstance(c, dict):
        return None
    pr = c.get("pr")
    return pr if type(pr) is int and pr > 0 and pr != number else None


def _terminal_other_pr(lease, number, c):
    """The different PR a released, terminally merged reservation closed, when the exact-head
    card `c` names `number` itself; else None (frontier/tools/pressure_relief.py mirrors it)."""
    if not isinstance(lease, dict) or lease.get("released") is not True:
        return None
    pr, terminal = lease.get("pr"), lease.get("terminal")
    if type(pr) is not int or pr < 1 or pr == number:
        return None
    if not isinstance(terminal, str) or not re.fullmatch(r"[0-9a-f]{40}", terminal):
        return None  # "closed-unmerged" or malformed: not a verified merge
    if not isinstance(c, dict) or c.get("pr") != number or type(c.get("pr")) is not int:
        return None
    return pr


def _pr_verified_merged(number):
    """True only when PR `number` reads as closed and merged; unreadable fails closed."""
    try:
        pr = read_pr(number)
    except (Exception, SystemExit):
        return False
    return (isinstance(pr, dict) and pr.get("number") == number
            and pr.get("state") == "closed" and pr.get("merged") is True)


def _inherited_open_pr(c, trunk, other_pr):
    """True only when an open head card inherits an open trunk card's exact `pr` unchanged."""
    return (
        isinstance(c, dict)
        and isinstance(trunk, dict)
        and c.get("status") == "open"
        and trunk.get("status") == "open"
        and type(other_pr) is int
        and other_pr > 0
        and trunk.get("pr") == other_pr
    )


def _fetch_head_card(cid, number, head):
    """Fetch the immutable PR head and return `cid`'s parsed card there, or {} if absent/invalid."""
    rc, out = git("fetch", "-q", "--no-tags", "origin", f"refs/pull/{number}/head")
    if rc or git("rev-parse", "FETCH_HEAD")[1] != head:
        sys.exit(f"cannot fetch exact PR #{number} head: {out}")
    for dirname in ("claims", "blog"):
        rc, body = git("show", f"{head}:frontier/{dirname}/{cid}.toml")
        if rc == 0:
            try:
                c = tomllib.loads(body)
            except tomllib.TOMLDecodeError:
                return {}
            if c.get("id") == cid:
                return c
    return {}


def review_card(cid, number, head, *, statuses=("review",), closing=False):
    """Fetch the immutable PR head and require the producer's PR card declaration.

    With ``closing``, a head card that disposes of the claim (done or dropped) also
    declares the PR: a drop names no PR of its own, so its ``pr`` may be 0, never another.
    """
    c = _fetch_head_card(cid, number, head)
    if _card_declares(c, number, statuses=statuses, closing=closing):
        return c
    sys.exit(f"PR #{number} has not declared this claim ready for handoff")


def _trunk_item(cid):
    """Read a claim or blog card strictly from origin/master (never local files)."""
    if not re.fullmatch(r"[A-Za-z0-9_-]+", cid):
        return {}
    for dirname in ("claims", "blog"):
        rc, body = git("show", f"origin/master:frontier/{dirname}/{cid}.toml")
        if rc == 0:
            try:
                return tomllib.loads(body)
            except tomllib.TOMLDecodeError:
                return {}
    return {}


def pr_paths(number, head):
    """Paths the exact PR head changes against its merge base with origin/master, or None."""
    rc, _ = git("fetch", "-q", "--no-tags", "origin", f"refs/pull/{number}/head")
    if rc or git("rev-parse", "FETCH_HEAD")[1] != head:
        return None
    rc, base = git("merge-base", "origin/master", head)
    if rc:
        return None  # shallow or unrelated history: unknown, never an empty diff
    rc, out = git("diff", "--name-only", base, head)
    return None if rc else [line for line in out.splitlines() if line]


ADMISSION_RECORD_PREFIXES = ("frontier/deltas/", "frontier/incidents/")
_FRONTIER_LEDGER_FILES = ("frontier/surface.tsv", "frontier/dead-ends.tsv", "frontier/ledger.tsv")


def _is_frontier_record(cid, path):
    """True for `cid`'s own card and append-only frontier records (never code or tools)."""
    return (
        path in (f"frontier/claims/{cid}.toml", f"frontier/blog/{cid}.toml", *_FRONTIER_LEDGER_FILES)
        or path.startswith(ADMISSION_RECORD_PREFIXES)
    )


_ANY_CARD = object()


def _card_paths(cid):
    """The two places a card for `cid` can live: a claim, or a blog card."""
    return (f"frontier/claims/{cid}.toml", f"frontier/blog/{cid}.toml")


def trunk_card_path(cid):
    """`cid`'s card path on origin/master (claims or blog), or None when it has none."""
    if not re.fullmatch(r"[A-Za-z0-9_-]+", cid or ""):
        return None
    for path in _card_paths(cid):
        if git("cat-file", "-e", f"origin/master:{path}")[0] == 0:
            return path
    return None


def admission_shaped(cid, paths, card=_ANY_CARD):
    """True iff a PR changes only `cid`'s own card plus delta/incident records.

    Such a PR is a consolidation (admission, narrowing, rest) of the claim, not an
    implementation of it. Unknown paths (None) are never admission-shaped. The card is
    `frontier/claims/{cid}.toml` or `frontier/blog/{cid}.toml`, exactly one of them; when
    ``card`` is passed explicitly (trunk's location, `trunk_card_path`), only that exact
    card path is accepted and ``None`` fails closed.
    """
    if not paths or not isinstance(cid, str) or not re.fullmatch(r"[A-Za-z0-9_-]+", cid):
        return False
    valid = _card_paths(cid)
    if card is _ANY_CARD:
        allowed = valid
    elif card in valid:
        allowed = (card,)
    else:
        return False
    touched = [p for p in valid if p in paths]
    return len(touched) == 1 and touched[0] in allowed and all(
        p == touched[0] or p.startswith(ADMISSION_RECORD_PREFIXES) for p in paths
    )


def consolidation_shaped(cid, paths, card=_ANY_CARD):
    """A card decision or a records-only receipt, with the same card identity guard.

    Keep admission_shaped's card-changing contract: a retain receipt need not edit
    the card (and doing so can invalidate its frozen obligation fingerprint).
    """
    if admission_shaped(cid, paths, card):
        return True
    if not paths or not isinstance(cid, str) or not re.fullmatch(r"[A-Za-z0-9_-]+", cid):
        return False
    if card is not _ANY_CARD and card not in _card_paths(cid):
        return False
    return all(path.startswith(ADMISSION_RECORD_PREFIXES) for path in paths)


def take_review(cid, number, head, by, hours, *, recover=False, post_merge_owner_step=False):
    """Transfer a live claim reservation, or resume a released/expired PR claim into integration.

    With ``recover=True``, an admitted claim's PR whose exact-head card has not declared a
    handoff (and does not name a different PR) may be acquired into integration once any
    producer hold is released, expired or absent. Live producer holds still refuse, and the
    acquired integration lease records ``provenance = "unattested"``.

    A ``needs_louis`` on master's card always refuses: that is the owner's channel. One that
    only the exact-head card sets has never reached the owner; merging is what publishes it.
    It refuses unless ``post_merge_owner_step=True``, by which the integrator asserts having
    read it as a step for after the merge; the lease records ``post_merge_owner_step = true``.
    """
    hours = lifetime(hours)
    if not re.fullmatch(r"[A-Za-z0-9_-]+", cid):
        sys.exit("invalid claim id")
    if not by or by == "unknown":
        sys.exit("integration requires a named participant")
    check_review_pr(cid, number, head)
    _fetch_master(strict=True)
    trunk = _trunk_item(cid)
    # An unadmitted (idea/blocked) claim's PR is integrable here only when it is the
    # claim's own consolidation: card plus records, or records alone. Implementation
    # needs admission first (`claim ID --consolidate`), never a review lease.
    admission = trunk.get("status") in ("idea", "blocked") and not trunk.get("needs_louis")
    orphan_recovery = False
    if admission:
        paths = pr_paths(number, head)
        if paths is None:
            sys.exit(f"cannot read PR #{number}'s exact diff; refusing integration transition")
        card_path = trunk_card_path(cid)
        if not consolidation_shaped(cid, paths, card_path):
            sys.exit(f"{cid} is {trunk.get('status')}: PR #{number} implements an unadmitted claim; "
                     f"admit it first with `frontier.py claim {cid} --consolidate`")
        rc, body = git("show", f"{head}:{card_path}")
        try:
            c = tomllib.loads(body) if rc == 0 else {}
        except tomllib.TOMLDecodeError:
            c = {}
        if c.get("id") != cid:
            sys.exit(f"PR #{number} does not carry {cid}'s card at its exact head")
    elif recover:
        c = _fetch_head_card(cid, number, head)
        orphan_recovery = not _card_declares(c, number, statuses=("open", "review"), closing=True)
        if orphan_recovery:
            other_pr = _card_other_pr(c, number)
            if other_pr is not None:
                if not _inherited_open_pr(c, trunk, other_pr):
                    sys.exit(f"PR #{number}'s exact-head {cid} card names a different PR (#{other_pr}); "
                             "reconcile lineage")
                other = read_pr(other_pr)
                if not (
                    isinstance(other, dict)
                    and other.get("number") == other_pr
                    and other.get("state") == "closed"
                    and other.get("merged") is True
                ):
                    sys.exit(f"PR #{number}'s exact-head {cid} card names a different PR (#{other_pr}); "
                             "reconcile lineage")
    else:
        # A PR that closes the claim (done, or dropped with pr = 0) is its disposition;
        # `claim` refuses it as pending, so take-review is its only acquisition path.
        c = review_card(cid, number, head, statuses=("open", "review"), closing=True)
    if not trunk or trunk.get("needs_louis") or (
        not admission and trunk.get("status") not in ("open", "review")
    ):
        sys.exit(f"{cid} is not an admitted, unreserved integration candidate")
    head_owner_step = "" if orphan_recovery else str(c.get("needs_louis") or "")
    if head_owner_step and not post_merge_owner_step:
        sys.exit(
            f"{cid} requires an owner decision: PR #{number}'s exact-head card sets needs_louis "
            f"({head_owner_step!r}), which master's card does not carry. Master is the owner's only "
            "channel, so merging is what publishes it. If it is a step for after the merge, re-run "
            "with --post-merge-owner-step; if the merge itself waits on the owner, record it on "
            "master's card instead."
        )
    if not head_owner_step:
        post_merge_owner_step = False
    rest, quiet_at, words = rest_state()
    if rest == "quiet":  # drain still integrates finished work: that is finishing what is held
        sys.exit(f"not transferred: {words}")
    snapshot = admission_snapshot()
    all_holds = holds()
    sha, lease = all_holds.get(cid, (None, None))
    # A finished (released or expired) consolidation lease reserved a decision on the card,
    # not work: it owns no paths, and its base is master at that decision, which an older
    # implementation PR cannot descend from. It is no reservation of the PR's work, so the PR
    # is recovered like never-reserved work below; the hold's tip is kept for the CAS.
    if (lease is not None and not admission and lease.get("purpose") == "consolidation"
            and not live(lease)):
        lease = None
    # The same holds for an admission-shaped PR (checked above) whose consolidator released
    # before integrating, but only for the bare decision lease (well formed, owning no paths
    # or mechanisms, never an integration/parked phase, never terminal) and only when the
    # PR's head does not descend from its base. A descending PR keeps the lease, and with it
    # the recorded producer. Anything else keeps its ancestry, phase and terminal refusals.
    # The dropped lease's holder stays ineligible below: recovery is never self-review.
    finished_decision = None
    if (lease is not None and admission and lease.get("purpose") == "consolidation"
            and not lease.get("_malformed") and not live(lease)
            and lease.get("owned_paths", []) == [] and lease.get("mechanisms", []) == []
            and lease.get("phase") is None and not lease.get("terminal")
            and (not lease.get("base")
                 or git("merge-base", "--is-ancestor", lease["base"], head)[0])):
        finished_decision, lease = lease, None
    # A released reservation whose terminal records the verified merge of a different PR
    # finished with that PR: a follow-up PR whose exact head names itself (`pr = number`)
    # is no part of it, so it is recovered like never-reserved work below. The previous
    # PR must read as merged now; anything else keeps the refusal below.
    if (lease is not None and not admission and _terminal_other_pr(lease, number, c) is not None
            and _pr_verified_merged(lease["pr"])):
        lease = None
    # Recovery of exact-pin work that never had (or no longer has) a reservation:
    # the lease records unattested provenance, never a fabricated producer lease.
    recovered = lease is None
    if recovered:
        mb_rc, work_base = git("merge-base", "origin/master", head)
        if mb_rc:
            sys.exit("cannot establish the PR's work base (shallow history?); "
                     "`git fetch --unshallow origin` and retry")
        lease = {"id": cid, "producer": "unattested", "base": work_base,
                 "owned_paths": [], "mechanisms": [], "released": True,
                 "provenance": "unattested"}
    if lease and lease.get("_malformed"):
        sys.exit(f"refused: hold/{cid} is malformed ({lease['_malformed']}); it fails closed "
                 "until a well-formed lease replaces it (frontier/README.md)")
    is_live = live(lease)
    if (is_live and admission and lease.get("purpose") == "consolidation"
            and lease.get("phase") is None):
        sys.exit(f"{cid}'s consolidation is still held by {lease.get('holder')}; "
                 "its holder integrates it, or wait for release or expiry")
    if orphan_recovery and is_live and lease.get("phase") is None:
        sys.exit(
            f"refused: {cid} is still held live by {lease.get('holder')}; "
            "--recover applies only when the producer hold is released, expired or absent"
        )
    if is_live and lease.get("phase") is None and c.get("status") != "review":
        sys.exit(f"PR #{number} has not declared this claim ready for handoff")
    if not is_live and sum(budgeted(v) for _, v in all_holds.values()) >= reservation_limit():
        state = "released" if lease.get("released") else "expired"
        sys.exit(f"{state} reservation cannot be revived at capacity")
    if (
        is_live
        and lease.get("phase") == "integration"
        and dt.datetime.fromisoformat(lease["expires"]) > now()
    ):
        sys.exit(f"{cid} already has an integration holder; wait for yield or expiry")
    if lease.get("phase") in ("integration", "parked") and lease.get("pr") != number:
        sys.exit(f"{cid} is reserved for a different PR")
    if lease.get("terminal") and lease.get("pr") != number:
        sys.exit(f"{cid} was already closed for a different PR")
    producer = lease.get("producer", lease.get("holder"))
    # The producer's instance: on a first handoff the claim lease's own; afterwards carried.
    producer_instance = (
        lease.get("producer_instance") if "producer" in lease else lease.get("instance")
    )
    instance = checkout_instance()
    if instance is None:
        sys.exit("refused: this checkout's instance identity cannot be recorded; no lease was written")
    if not producer:
        sys.exit("integration handoff requires a participant different from the producer")
    if producer_instance and instance == producer_instance:
        sys.exit("refused: integration handoff requires a participant different from the producer "
                 "(this checkout is the producer's instance, whatever --by says)")
    if by == producer and not producer_instance:
        sys.exit("refused: integration handoff requires a participant different from the producer "
                 "(the producer's lease records no instance, so an equal name cannot be told apart)")
    if finished_decision is not None:
        decided_by = finished_decision.get("producer", finished_decision.get("holder"))
        decided_instance = (finished_decision.get("producer_instance")
                            if "producer" in finished_decision
                            else finished_decision.get("instance"))
        if (decided_instance and instance == decided_instance) or (
                not decided_instance and by == decided_by):
            sys.exit("refused: integration handoff requires a participant different from the "
                     "consolidator whose released decision lease this recovery drops")
    if not lease.get("base") or git("merge-base", "--is-ancestor", lease["base"], head)[0]:
        sys.exit("PR head does not descend from the reserved work base")
    diff_paths = []
    if orphan_recovery:
        changed = pr_paths(number, head)
        if changed is None:
            sys.exit(f"cannot read PR #{number}'s exact diff; refusing orphan recovery")
        diff_paths = [p for p in changed if not _is_frontier_record(cid, p)]
    trunk_paths = [] if admission else list(trunk.get("owned_paths", []) or [])
    card_paths = [] if admission else list(c.get("owned_paths", []) or [])
    owned_paths = list(
        dict.fromkeys(
            list(lease.get("owned_paths", [])) + list(trunk_paths) + list(card_paths) + diff_paths
        )
    )
    mechanisms = list(
        dict.fromkeys(
            list(lease.get("mechanisms", []))
            + ([] if admission else list(trunk.get("mechanisms", [])))
            + ([] if admission else list(c.get("mechanisms", [])))
        )
    )
    hit = conflicts(cid, owned_paths, mechanisms, all_holds)
    if hit:
        sys.exit(f"{cid} overlaps another live reservation: {hit[0]}")
    check_review_pr(cid, number, head)
    updated = {
        **lease,
        "holder": by,
        "producer": producer,
        "instance": instance,
        "session": secrets.token_hex(6),
        "owned_paths": owned_paths,
        "mechanisms": mechanisms,
        "phase": "integration",
        "pr": number,
        "pr_head": head,
        "expires": clip_to_quiet(now() + dt.timedelta(hours=hours), quiet_at).isoformat(),
        "released": False,
    }
    if orphan_recovery or recovered:
        updated["provenance"] = "unattested"
    if post_merge_owner_step:
        updated["post_merge_owner_step"] = True
    else:
        updated.pop("post_merge_owner_step", None)
    if producer_instance:
        updated["producer_instance"] = producer_instance
    else:
        updated.pop("producer_instance", None)
    updated.pop("terminal", None)
    if admission:
        updated["purpose"] = "consolidation"
    else:
        updated.pop("purpose", None)
    ok, out = write_lease(cid, updated, sha, sha, snapshot)
    if not ok:
        sys.exit(f"integration not acquired: {out}")
    print(f"acquired integration {cid} for PR #{number}; your session is {updated['session']}")
    if orphan_recovery:
        print("Recovered orphaned undeclared PR: provenance unattested. This lease is ownership "
              "of the integration, not independent approval of the inherited implementation; "
              "rebase/update the head card, then verify every review, CI and merge gate.")
    elif recovered:
        print("Recovered unreserved exact-pin work: provenance unattested. This lease is ownership "
              "of the integration, not independent approval of the inherited implementation; "
              "every review, CI and merge gate applies as written.")
    elif is_live:
        print("Existing reservation transferred; verify exact head and all normal merge gates.")
    else:
        print("Fresh integration reservation acquired; verify exact head and all normal merge gates.")
    if post_merge_owner_step:
        print("Post-merge owner step acknowledged: merging publishes the head card's needs_louis "
              "to the owner's channel. If it turns out to gate the merge itself, yield instead.")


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


def finish_review(cid, number, head, *, cancelled=False, session=None):
    """Release exactly a verified terminal PR reservation, even after session loss.

    `session` is the integration holder's attestation for a merge whose head moved after
    take-review on a claim that stays open (a recurring claim): only the live integration
    lease's own session, from its own checkout instance, may release that case.
    """
    if session is not None and cancelled:
        sys.exit("--session applies only to finish-review of a merged reservation")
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
                # A recurring claim stays open after each merged contribution, so terminal
                # status cannot identify the reservation. The integration holder that ran
                # the exact-head merge gates attests the merged head instead: its own live
                # integration session from its own checkout instance, never a session string
                # read off origin by another instance (#2164).
                if session is None:
                    sys.exit("moved-head merge needs the claim terminal on origin/master, "
                             "or the integration holder's own --session")
                if lease.get("phase") != "integration" or lease.get("session") != session:
                    sys.exit(f"moved-head merge of an open claim: {cid} is not in integration "
                             f"under session {session}")
                if not re.fullmatch(r"[0-9a-f]{16}", lease.get("instance", "")):
                    sys.exit("moved-head merge of an open claim needs a valid recorded checkout instance")
                _same_instance_or_exit(lease, f"{cid} session {session}")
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


# ---------------------------------------------------------------------------------------------
# Independent recovery of a stranded terminal reservation (claim stranded-lease-recovery).
#
# finish-review releases a verified terminal PR reservation without a session, except in one
# case: a recurring (still open) claim whose PR merged at a head that moved after take-review
# (#2164). There only the integration holder's own live session may attest the merged head. When
# that holder or its checkout no longer exists, the reservation stayed in force with no remedy
# but owner intervention. `release-stranded` is that remedy for an independent participant. It
# needs an immutable incident bound to the exact hold tip and holder instance, exact-head review
# and check evidence at the merged head, and a holder that can no longer act (parked, or
# integration past its expiry). It releases by CAS on the exact observed tip, never acquires, and
# changes no PR, claim, branch or evidence. The heartbeat/fencing contract (part B of the card)
# is not implemented here, so an unexpired active holder is never revoked.
# ---------------------------------------------------------------------------------------------

STRANDED_INCIDENT_KIND = "stale-hold"
STRANDED_LOCAL_WORK = ("none", "preserved")
STRANDED_IN_FLIGHT = ("none", "reconciled")
_INCIDENT_NAME_RE = re.compile(r"\d{4}-\d{2}-\d{2}T\d{6}Z-[0-9a-f]{4,}\.md")
INCIDENT_RECORD_REF = "refs/heads/swarm/incidents"
GOOD_CHECK_CONCLUSIONS = ("success", "neutral", "skipped")


def _github_get(endpoint):
    """Parsed JSON for one GitHub REST endpoint, or None when it cannot be read."""
    if shutil.which("gh"):
        try:
            proc = subprocess.run(
                ["gh", "api", "--hostname", "github.com", endpoint],
                cwd=REPO, capture_output=True, text=True, timeout=20,
            )
            if proc.returncode == 0:
                return json.loads(proc.stdout)
        except (OSError, subprocess.TimeoutExpired, ValueError):
            pass
    headers = {"Accept": "application/vnd.github+json", "User-Agent": "frontier-review"}
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if token:
        headers["Authorization"] = f"Bearer {token}"
    try:
        req = urllib.request.Request(f"https://api.github.com/{endpoint}", headers=headers)
        with urllib.request.urlopen(req, timeout=12) as response:
            return json.load(response)
    except (OSError, ValueError):
        return None


def pr_reviews(number):
    """The PR's submitted reviews (first 100), or None when unreadable."""
    repo = github_repository()
    if not repo:
        return None
    data = _github_get(f"repos/{repo}/pulls/{number}/reviews?per_page=100")
    return data if isinstance(data, list) else None


def head_check_runs(head):
    """The latest check runs at an exact commit, or None when unreadable or incomplete."""
    repo = github_repository()
    if not repo:
        return None
    data = _github_get(f"repos/{repo}/commits/{head}/check-runs?filter=latest&per_page=100")
    try:
        runs = data["check_runs"]
        if not isinstance(runs, list) or data["total_count"] != len(runs):
            return None
    except (KeyError, TypeError):
        return None
    return runs


def _front_matter(body):
    m = re.match(r"---\n(.*?)\n---\n", body, re.S)
    if not m:
        return None
    out = {}
    for line in m[1].splitlines():
        if ":" in line:
            k, v = line.split(":", 1)
            out[k.strip()] = v.strip()
    return out


def stranded_incident(name):
    """(body, source) of an immutable published incident report; exit when unavailable.

    Reports live on origin/master (frontier/incidents/) or, since 1 December, on the guarded
    swarm/incidents record branch. A local or uncommitted file is not a published report.
    """
    if not _INCIDENT_NAME_RE.fullmatch(name or ""):
        sys.exit("refused: --incident must be a published report name YYYY-MM-DDTHHMMSSZ-<hex>.md")
    _fetch_master(strict=True)
    rc, body = git("show", f"origin/master:frontier/incidents/{name}")
    if rc == 0:
        return body, "origin/master"
    rc, out = git("ls-remote", "origin", INCIDENT_RECORD_REF)
    if rc:
        sys.exit(f"refused: cannot read {INCIDENT_RECORD_REF}: {out}")
    if out:
        sha = out.split()[0]
        if git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", sha)[0]:
            sys.exit(f"refused: cannot fetch {INCIDENT_RECORD_REF}")
        rc, raw = git("show", f"{sha}:incidents.json")
        try:
            data = json.loads(raw) if rc == 0 else None
        except ValueError:
            data = None
        if not isinstance(data, dict):
            sys.exit(f"refused: {INCIDENT_RECORD_REF} is unreadable; shared state unknown")
        if isinstance(data.get(name), str):
            return data[name], f"swarm/incidents@{sha[:12]}"
    sys.exit(f"refused: incident {name} is not published on origin/master or {INCIDENT_RECORD_REF}")


def _stranded_incident_errors(fm, cid, tip, instance):
    """What a stranded-hold incident fails to bind or attest; empty when it qualifies."""
    if fm is None:
        return ["incident has no front matter"]
    errors = []
    expected = {"kind": STRANDED_INCIDENT_KIND, "hold": cid, "tip": tip, "instance": instance}
    for key, want in expected.items():
        if fm.get(key) != want:
            errors.append(f"incident {key} is {fm.get(key)!r}, not {want!r}")
    if fm.get("local-work") not in STRANDED_LOCAL_WORK:
        errors.append(f"incident local-work must be one of {', '.join(STRANDED_LOCAL_WORK)} "
                      f"(unknown local work refuses), not {fm.get('local-work')!r}")
    if fm.get("in-flight") not in STRANDED_IN_FLIGHT:
        errors.append(f"incident in-flight must be one of {', '.join(STRANDED_IN_FLIGHT)} "
                      f"(an unreconciled operation refuses), not {fm.get('in-flight')!r}")
    return errors


def _exact_head_evidence(number, head):
    """(review ids, check names) proving review and green checks at `head`; exit otherwise."""
    reviews = pr_reviews(number)
    if reviews is None:
        sys.exit(f"refused: cannot read PR #{number}'s reviews; review evidence unknown")
    at_head = []
    for r in reviews:
        if (isinstance(r, dict) and r.get("commit_id") == head
                and r.get("state") in ("APPROVED", "COMMENTED")
                and isinstance(r.get("body"), str) and r["body"].strip()):
            at_head.append(str(r.get("id")))
    if not at_head:
        sys.exit(f"refused: PR #{number} has no submitted review at the merged head {head[:12]}")
    runs = head_check_runs(head)
    if runs is None:
        sys.exit(f"refused: cannot read complete check runs at {head[:12]}; gate evidence unknown")
    if not runs:
        sys.exit(f"refused: no check runs at the merged head {head[:12]}")
    bad = [str(r.get("name")) for r in runs
           if not isinstance(r, dict) or r.get("status") != "completed"
           or r.get("conclusion") not in GOOD_CHECK_CONCLUSIONS]
    if bad:
        sys.exit(f"refused: checks at {head[:12]} are not green: {', '.join(sorted(bad))}")
    return at_head, sorted(str(r.get("name")) for r in runs)


def release_stranded(cid, tip, number, head, incident, reason):
    """Release a stranded terminal reservation from an independent instance, by exact-tip CAS."""
    for what, value in (("--tip", tip), ("--head", head)):
        if not re.fullmatch(r"[0-9a-f]{40}", value or ""):
            sys.exit(f"refused: {what} must be a full 40-character SHA")
    if not (reason or "").strip():
        sys.exit("refused: --reason is required")
    sha, lease = holds().get(cid, (None, None))
    if lease is None:
        sys.exit(f"refused: no hold/{cid} on origin")
    if lease.get("_malformed"):
        sys.exit(f"refused: hold/{cid} is malformed ({lease['_malformed']}); repair it first")
    if lease.get("released"):
        if lease.get("recovery_incident") == incident and lease.get("recovery_tip") == tip:
            print(f"{cid}: already released by this recovery")
            return
        sys.exit(f"refused: hold/{cid} is already released; nothing is stranded")
    if sha != tip:
        sys.exit(f"refused: hold/{cid} is at {sha[:12]}, not the observed tip {tip[:12]}; "
                 "re-observe (it was renewed, transferred or released)")
    if lease.get("phase") not in ("integration", "parked") or lease.get("pr") != number:
        sys.exit(f"refused: hold/{cid} is not an integration reservation for PR #{number}")
    holder_instance = lease.get("instance")
    if not re.fullmatch(r"[0-9a-f]{16}", holder_instance or ""):
        sys.exit("refused: the reservation records no valid holder instance, so an independent "
                 "recovery cannot be told apart from the holder")
    me = checkout_instance()
    if me is None:
        sys.exit("refused: this checkout's instance identity cannot be recorded")
    if me == holder_instance:
        sys.exit("refused: this checkout is the holder's instance; use finish-review --session")
    expires = _parse_aware(lease.get("expires"))
    if lease.get("phase") == "integration" and (expires is None or expires > now()):
        sys.exit(f"refused: hold/{cid}'s integration holder can still act until "
                 f"{lease.get('expires')}; it finishes with its own --session (no early revocation)")
    _fetch_master(strict=True)  # claim status, incident and merge are all read from fresh master
    trunk = _trunk_item(cid)
    if not trunk:
        sys.exit(f"refused: {cid} is not a claim or card on origin/master")
    if lease.get("pr_head") == head or trunk.get("status") in TERMINAL_CLAIM_STATES:
        sys.exit("refused: finish-review already releases this reservation without a session")
    body, source = stranded_incident(incident)
    errors = _stranded_incident_errors(_front_matter(body), cid, tip, holder_instance)
    if errors:
        sys.exit("refused: " + "; ".join(errors))
    pr = check_review_pr(cid, number, head, merged=True)
    merge = pr.get("merge_commit_sha")
    if not re.fullmatch(r"[0-9a-f]{40}", merge or ""):
        sys.exit("refused: missing exact merge commit")
    if git("merge-base", "--is-ancestor", merge, "origin/master")[0]:
        sys.exit("refused: merge commit is not on origin/master")
    if not _merged_pr_head_descends(number, lease.get("pr_head"), head, merge):
        sys.exit("refused: merged PR head does not descend from the recorded integration head")
    review_ids, checks = _exact_head_evidence(number, head)
    # Re-read the tip immediately before the CAS: the push itself is guarded by it as well.
    sha_now, _ = holds().get(cid, (None, None))
    if sha_now != tip:
        sys.exit(f"refused: hold/{cid} moved during recovery; re-observe")
    updated = {
        **lease,
        "released": True,
        "terminal": merge,
        "moved_head": [lease.get("pr_head"), head],
        "recovery": "stranded",
        "recovery_instance": me,
        "recovery_at": now().isoformat(),
        "recovery_tip": tip,
        "recovery_incident": incident,
        "recovery_incident_source": source,
        "recovery_incident_sha256": hashlib.sha256(body.encode("utf-8")).hexdigest(),
        "recovery_reason": reason.strip(),
        "recovery_reviews": review_ids,
        "recovery_checks": checks,
    }
    ok, out = write_lease(cid, updated, tip, tip)
    if not ok:
        sys.exit(f"refused: hold/{cid} not released (lost the CAS; re-observe): {out}")
    print(f"{cid}: stranded reservation for PR #{number} released by independent instance "
          f"{me[:8]} (incident {incident}); this is not an acquisition: claim or take-review "
          "under the ordinary gates")


def stranded_lines(all_holds, *, read=None):
    """Projection: reservations that only `release-stranded` can release, with the command.

    Reads each live integration/parked reservation's PR; an unreadable PR is reported as
    unknown, never as eligible. Nothing here releases or acquires anything.
    """
    read = read or (lambda n: _github_get(f"repos/{github_repository()}/pulls/{n}"))
    lines = []
    for cid, (sha, lease) in sorted(all_holds.items()):
        if (lease.get("_malformed") or lease.get("released")
                or lease.get("phase") not in ("integration", "parked")):
            continue
        number = lease.get("pr")
        pr = read(number) if type(number) is int and number > 0 else None
        if not isinstance(pr, dict):
            lines.append(f"- hold/{cid} at {sha[:12]}: PR #{number} unreadable; state unknown")
            continue
        if pr.get("state") != "closed" or pr.get("merged") is not True:
            continue
        head = (pr.get("head") or {}).get("sha")
        if head == lease.get("pr_head") or _trunk_item(cid).get("status") in TERMINAL_CLAIM_STATES:
            lines.append(f"- hold/{cid} at {sha[:12]}: PR #{number} merged; "
                         f"`frontier.py finish-review {cid} --pr {number} --head {head}`")
            continue
        exp = _parse_aware(lease.get("expires"))
        if lease.get("phase") == "integration" and exp is not None and exp > now():
            lines.append(f"- hold/{cid} at {sha[:12]}: PR #{number} merged at a moved head; "
                         f"held: its integration holder finishes with --session until {exp.isoformat()}")
            continue
        lines.append(
            f"- hold/{cid} at {sha[:12]}: PR #{number} merged at moved head {str(head)[:12]} on an "
            f"open claim; holder cannot act. Remedy (independent instance): publish a "
            f"`{STRANDED_INCIDENT_KIND}` incident with hold/tip/instance/local-work/in-flight, then "
            f"`frontier.py release-stranded {cid} --tip {sha} --pr {number} --head {head} "
            f"--incident NAME --reason R`"
        )
    return lines


def reconcile_integrations(all_holds, *, fetch_master=True):
    """Recover terminal reservations before admitting new work; never release on uncertainty.

    The inventory is re-read only after this call attempted a release write or met
    uncertainty, never merely because an integration or parked hold exists (claim
    admission-read-window, slice 2). Freshness: every acquisition (claim, investigation,
    take-review, renew, editorial acquire) pushes atomically against the admission epoch the
    caller read before `all_holds`, so a later rival acquisition fails the caller's push; the
    writes that skip the epoch only release or park a lease, so an unrefreshed view can only
    over-count live holds and refuse, never admit a conflict.
    """
    refresh = False
    master_ok = True
    has_ordinary = any(live(v) and v.get("phase") is None for _, v in all_holds.values())
    if has_ordinary and fetch_master:
        master_ok, _ = _fetch_master(strict=False)
    for cid, (sha, lease) in sorted(all_holds.items()):
        if not live(lease) or lease.get("_malformed"):
            continue
        phase = lease.get("phase")
        if phase in ("integration", "parked"):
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
                    # A release write is attempted: re-read even if it ends uncertainly.
                    refresh = True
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
                inv = split_investigation(cid)
                if cid not in by_id and not (inv and is_programme(by_id.get(inv[0]))):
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
        inv = split_investigation(cid)
        if inv and is_programme(next((c for c in items if c["id"] == inv[0]), None)):
            pass  # an investigation inside a programme carries its programme's lineage
        elif cid != "none" and cid not in {c["id"] for c in items}:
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


def _dead_end_ids(ref=None):
    """Claim IDs with a terminal verdict in frontier/dead-ends.tsv (at `ref` when given)."""
    dead = set()
    if ref:
        rc, text = git("show", f"{ref}:frontier/dead-ends.tsv")
        if rc:
            sys.exit(f"cannot read frontier/dead-ends.tsv at {ref}")
    else:
        path = ROOT / "dead-ends.tsv"
        if not path.exists():
            return dead
        text = path.read_text(encoding="utf-8")
    for line in text.splitlines()[1:]:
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
    commits, others, labelled, completeness = set(), set(), set(), None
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
                    for line in text.splitlines():
                        parts = line.strip().split()
                        shas = re.findall(r"\b[0-9a-f]{40}\b", line)
                        if len(parts) >= 2 and parts[0].rstrip(":") in NON_CANDIDATE_ROLES:
                            others.update(shas)
                        else:  # a bare SHA or a head/candidate/recipe line speaks for the run
                            labelled.update(shas)
            elif name == "completeness.json":
                fh = tf.extractfile(member)
                try:
                    completeness = json.loads(fh.read().decode("utf-8", errors="replace")) if fh else {}
                except ValueError:
                    raise ValueError(f"malformed completeness.json in {rel_path}") from None
            elif name == "provenance.json":
                fh = tf.extractfile(member)
                if fh is not None:
                    data = json.loads(fh.read().decode("utf-8", errors="replace"))
                    if isinstance(data, dict):
                        for key in PROVENANCE_RUN_KEYS:
                            val = data.get(key)
                            if isinstance(val, str) and re.fullmatch(r"[0-9a-f]{40}", val.lower()):
                                commits.add(val.lower())
    # a SHA recorded only under a baseline/base/reference role never speaks for the run (an A/A
    # bundle whose head is also its base still does)
    candidates = {c for c in commits if c not in others or c in labelled}
    final = None
    if completeness is not None:
        # a malformed or contradictory record is unknown evidence, never absence: raise, and the
        # queue reading fails closed (unknown) rather than offering the pin as supply again
        final = _lifecycle_module().bundle_is_final(completeness)
    return {
        "commits": commits,
        "candidates": candidates,
        "final": final,
        "sha256": digest,
        "sidecar": sidecar_status,
    }


def _bundle_commits(ev_sha, rel_path):
    """Extract 40-hex commit SHAs from commit(s).txt or provenance.json inside an evidence tarball."""
    return _bundle_inspect(ev_sha, rel_path)["commits"]


def _evidence_bundle_commit(ev_sha, rel_path):
    """Return the commit SHA on origin/evidence that added `rel_path`, or ev_sha on fallback."""
    rc, out = git("log", "-n", "1", "--format=%H", ev_sha, "--", rel_path)
    if rc == 0 and re.fullmatch(r"[0-9a-f]{40}", out.strip()):
        return out.strip()
    return ev_sha


def _last_release_tag():
    """Find the nearest release tag, fetching missing history once on a shallow clone."""
    args = ("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", "origin/master")
    rc, tag = git(*args)
    if rc == 0 and tag:
        return tag
    rc_s, shallow = git("rev-parse", "--is-shallow-repository")
    fetch = ["fetch", "-q", "--tags", "origin"]
    if rc_s == 0 and shallow.strip() == "true":
        fetch.insert(2, "--unshallow")
    fetch_rc, _ = git(*fetch)
    if fetch_rc != 0:
        return None
    rc, tag = git(*args)
    return tag if rc == 0 and tag else None


MAX_READY_OBJECT_FETCH = 8


def _queue_lines_at(tag):
    """Stripped non-comment lines of `<tag>:bench/workstation-queue.txt`, or None if unreadable."""
    rc, body = git("show", f"{tag}:bench/workstation-queue.txt")
    if rc != 0:
        return None
    return {ln.strip() for ln in body.splitlines() if ln.strip() and not ln.strip().startswith("#")}


def _commit_times(shas):
    """{sha: committer epoch} for the locally present commits among `shas`; None if git fails."""
    if not shas:
        return {}
    rc, out = git("log", "--no-walk=unsorted", "--ignore-missing", "--format=%H %ct", *shas)
    if rc != 0:
        return None
    return {
        p[0]: int(p[1])
        for p in (line.split() for line in out.splitlines())
        if len(p) == 2 and p[1].isdigit()
    }


def _post_release_ready(cands, fetch=False, needs_fetch=None):
    """Positions among `cands` [(pos, sha, queue_line)] that count as queued since the last release.

    The last-three tail alone drops an entry inserted ahead of one already run
    (incident 2026-11-29T132750Z-423eee); scanning every ready entry instead counts
    19 November entries whose bundles never recorded their tagged commit. The last
    release tag separates the two: a locally present ready commit counts when it is
    dated no earlier than the tag's commit. With no tag nothing is kept, so the bound
    only ever adds to the tail.

    A ready commit on an unmerged recipe branch is absent from a master-only clone
    (incident 2026-11-30T175145Z-aedfd9). Such an entry counts when its queue line
    is not in `<tag>:bench/workstation-queue.txt` (master's own history; no object
    or network needed). Otherwise, with `fetch`, at most MAX_READY_OBJECT_FETCH
    absent commits are fetched by exact SHA, never a ref glob, and dated; one still
    missing, or beyond the bound, is left out. `needs_fetch(pos)` narrows the fetch to
    entries that could still be runnable (no archived evidence).
    """
    if not cands:
        return set()
    tag = _last_release_tag()
    if not tag:
        return set()
    rc, floor = git("log", "-1", "--format=%ct", f"{tag}^{{commit}}")
    if rc != 0 or not floor.strip().isdigit():
        return set()
    floor = int(floor.strip())
    times = _commit_times([sha for _, sha, _ in cands])
    if times is None:
        return set()
    keep = set()
    absent = [(pos, sha, line) for pos, sha, line in cands if sha not in times]
    if absent:
        release_lines = _queue_lines_at(tag)
        if release_lines is not None:
            keep |= {pos for pos, _, line in absent if line not in release_lines}
        unresolved = list(
            dict.fromkeys(
                sha
                for pos, sha, _ in absent
                if pos not in keep and (needs_fetch is None or needs_fetch(pos))
            )
        )
        unresolved = unresolved[:MAX_READY_OBJECT_FETCH]
        if fetch and unresolved:
            rc_f, _ = git("fetch", "-q", "--no-tags", "--no-write-fetch-head", "origin", *unresolved)
            if rc_f == 0:
                times.update(_commit_times(unresolved) or {})
    keep |= {pos for pos, sha, _ in cands if times.get(sha, -1) >= floor}
    return keep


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
    attempts, receipts_error = _receipt_attempts(ev_sha, tree_files)
    if receipts_error:
        return {
            "state": "unknown",
            "reason": f"cannot read origin/evidence receipts: {receipts_error}",
            "runnable": [],
            "ready_count": 0,
            "held_tags": [],
        }
    held_tags = [recipe for recipe, _ in entries if recipe in ready_tags and recipe in hold_tags]
    ready_lines = [
        (recipe, branch, ready_tags[recipe], line)
        for recipe, branch, line in entry_lines
        if recipe in ready_tags and recipe not in hold_tags
    ]
    ready_list = [(recipe, branch, sha) for recipe, branch, sha, _ in ready_lines]
    extra = {
        "entries": entry_lines,
        "ready_tags": ready_tags,
        "hold_tags": hold_tags,
        "ev_sha": ev_sha,
        "tree_files": tree_files,
        "bundles_by_dir": bundles_by_dir,
        "bundle_cache": {},
        "attempts": attempts,
        "lifecycle_cache": {},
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
    def has_evidence(recipe, sha):
        return pin_has_evidence(extra, recipe, sha)

    try:
        watermark = -1
        for pos in range(len(ready_list) - 1, -1, -1):
            recipe, _, sha = ready_list[pos]
            if has_evidence(recipe, sha):
                watermark = pos
                break
        runnable = []
        tail_start = max(0, len(ready_list) - RECENT_QUEUE_TAIL)
        post_release = _post_release_ready(
            [
                (pos, ready_list[pos][2], ready_lines[pos][3])
                for pos in range(0, max(0, min(tail_start, watermark)))
            ],
            fetch=fetch,
            needs_fetch=lambda pos: not has_evidence(ready_list[pos][0], ready_list[pos][2]),
        )
        for pos in range(0, max(0, watermark)):
            recipe, _, sha = ready_list[pos]
            if pos < tail_start and pos not in post_release:
                continue
            if not has_evidence(recipe, sha):
                runnable.append((recipe, sha))
        for pos in range(watermark + 1, len(ready_list)):
            recipe, _, sha = ready_list[pos]
            runnable.append((recipe, sha))
        runnable, consumed, cooperative = split_supply(extra, runnable)
        extra["consumed"], extra["cooperative_pending"] = consumed, cooperative
    except (OSError, tarfile.TarError, EOFError, ValueError) as exc:
        return {
            "state": "unknown",
            "reason": f"cannot inspect evidence bundle: {exc}",
            "runnable": [],
            "ready_count": len(ready_list),
            "held_tags": held_tags,
            **extra,
        }
    if queue_supply_state(runnable, cooperative) == "cooperative":
        return {
            "state": "cooperative",
            "reason": (
                f"only {len(runnable)} started cooperative attempt(s) pending, no fresh entry: "
                + ", ".join(f"{r} {st}" for r, _, st in cooperative)
            ),
            "runnable": runnable,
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
        "reason": (
            f"all {len(ready_list)} ready/* queue entries already have archived evidence"
            if not extra.get("consumed")
            else f"no runnable ready/* entry: {len(extra['consumed'])} consumed without final "
            "evidence (recover, never rerun: "
            + ", ".join(f"{r} {st}" for r, _, st, _ in extra["consumed"][:4])
            + "), the rest evidenced"
        ),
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
    """Derived replenishment pressure plus, on a verified starved queue, prototype supply."""
    result = _workstation_pressure(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, can=can
    )
    result["supply"] = prototype_supply(
        claims, result, prs, flags, all_holds, queue_state, can=can
    )
    return result


def queue_completions(claims, all_holds, flags, queued):
    """Waiting run cards an admitted investigation can complete without ordinary admission.

    Each is a queue card (idea or blocked, nothing needing Louis, no open flag) naming exactly
    one recipe and one investigation of an open programme, whose recipe is not yet queued
    (`queued`, recipe names on master). Returns (card, investigation, recipe, state, note),
    state `eligible` (re-acquire the investigation with --queue-row), `held` (its live lease
    renews with --queue-row, or already holds the row) or `blocked` (another live hold owns
    the queue file). Advisory projection only: acquisition re-verifies everything.
    """
    progs = {c["id"]: c for c in claims if is_programme(c) and c.get("status") == "open"
             and not c.get("needs_louis")}
    out = []
    for c in claims:
        if not is_queue_card(c) or c.get("status") not in ("idea", "blocked") or c.get("needs_louis"):
            continue
        if any(_flag_matches(h, c["id"], c) for _, h in flags):
            continue
        recipes = sorted(set(_RECIPE_IN_TEXT_RE.findall(_card_text(c))))
        inv = card_investigation(c)
        if (len(recipes) != 1 or inv is None or split_investigation(inv)[0] not in progs
                or recipes[0] in queued):
            continue
        recipe = recipes[0]
        prog, slug = split_investigation(inv)
        _, lease = all_holds.get(inv, (None, None))
        if lease is not None and live(lease):
            holder = lease.get("holder", "unknown")
            if lease.get("queue_row") == recipe:
                out.append((c, inv, recipe, "held", f"queue row granted to {inv} ({holder})"))
            else:
                out.append((c, inv, recipe, "held",
                            f"{inv} is live ({holder}): its holder takes the row with `renew {inv} "
                            f"--session S --queue-row {recipe} --pin SHA --pr N --review ID`"))
            continue
        hit = conflicts(inv, [queue_key(recipe)], [], all_holds)
        if hit:
            out.append((c, inv, recipe, "blocked",
                        f"{QUEUE_PATH} is owned by live hold {hit[0][0]} ({hit[0][1]})"))
            continue
        out.append((c, inv, recipe, "eligible",
                    f"`frontier.py claim {prog} --investigation {slug} --mechanism M --question Q "
                    f"--queue-row {recipe} --pin SHA --pr N --review ID --by AGENT` "
                    "(completion of an admitted investigation; no open-claim capacity)"))
    return out


def _workstation_pressure(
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
        "completion": [],
    }
    if queue_state["state"] == "unknown":
        result["status_note"] = f"inactive (fail-closed: {queue_state['reason']})"
        return result
    history = queue_history_recipes("origin/master") if "entries" in queue_state else None
    if history is not None:  # unreadable history lists no completion (fails closed)
        queued = {e[0] for e in queue_state["entries"]} | history
        result["completion"] = queue_completions(claims, all_holds, flags, queued)
    if prs is None or (review_lines and review_lines[0].startswith("- UNAVAILABLE:")):
        reason = pr_error or "open PR discovery unavailable"
        result["status_note"] = f"inactive (fail-closed: {reason})"
        return result
    if queue_state["state"] == "replenished":
        result["status_note"] = "inactive (queue replenished; declared priorities govern)"
        return result
    # Only started cooperative attempts are pending and nothing fresh can run between their
    # batches: attract at most one useful short experiment (LIFECYCLE.md section 6), never a
    # pressure wave. A fresh entry of any length already present is the existing case above.
    one_short = queue_state["state"] == "cooperative"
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
            paths = list(c.get("owned_paths", []) or [])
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
    if one_short:
        if result["review_ready"] or result["in_progress"]:
            # one is already on its way: attract nothing more
            for _, c in result["actionable"]:
                result["effective_priority"].pop(c["id"], None)
                result["tiers"].pop(c["id"], None)
            result["actionable"] = []
        else:
            for _, c in result["actionable"][1:]:
                result["effective_priority"].pop(c["id"], None)
                result["tiers"].pop(c["id"], None)
            result["actionable"] = result["actionable"][:1]
    if result["review_ready"] or result["actionable"]:
        result["active"] = True
        result["status_note"] = (
            "active (cooperative attempts pending with no fresh entry: attract at most one "
            "experiment, preferably no longer than one of their batches; declared priorities unchanged)"
            if one_short
            else "active (derived effective P1 for shortest eligible path; declared claim priorities unchanged)"
        )
    elif one_short and result["in_progress"]:
        result["status_note"] = (
            "inactive (cooperative attempts pending; one experiment to run between their batches "
            "is already in progress)"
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


def split_supply(queue_state, pins):
    """(runnable, consumed, cooperative) of unevidenced ready pins, from their attempts.

    A pin whose newest attempt ended without final evidence, was superseded or is malformed is
    consumed: recover or read it, never dispatch it again. A started cooperative attempt still
    in progress (yielded, stalled, running, suspended) stays runnable and is also listed in
    `cooperative` with its state. Raises when unreadable.
    """
    runnable, consumed, cooperative = [], [], []
    for recipe, sha in pins:
        state, attempt, coop = pin_lifecycle(queue_state, recipe, sha)
        if state == "complete":
            continue
        if state in CONSUMED_STATES:
            consumed.append((recipe, sha, state, attempt))
            continue
        runnable.append((recipe, sha))
        if coop and state is not None:
            cooperative.append((recipe, sha, state))
    return runnable, consumed, cooperative


def queue_supply_state(runnable, cooperative):
    """The replenishment reading of runnable supply (LIFECYCLE.md section 6): `starved` when
    nothing can run, `cooperative` when only started cooperative attempts are pending (nothing
    fresh to run between their batches), else `replenished`."""
    if not runnable:
        return "starved"
    return "cooperative" if len(cooperative) == len(runnable) else "replenished"


def pin_lifecycle(queue_state, recipe, sha):
    """(state, attempt, cooperative) of evidence:<recipe>@<sha> from receipts first.

    Receipts are read through experiment_lifecycle.evidence_state (role-aware, final only);
    (None, None, False) when no receipt names the pin. A historical final archive for the exact
    pin (`_archive_has_pin`) makes the pin complete whatever its receipts say, so a lost
    evidence receipt never turns returned evidence into supply. Raises when unreadable.
    """
    cache = queue_state.setdefault("lifecycle_cache", {})
    key = (recipe, sha)
    if key not in cache:
        state = attempt = None
        coop = False
        attempts = queue_state.get("attempts")
        if attempts:
            now = dt.datetime.now(dt.timezone.utc)
            state, attempt, _ = _lifecycle_module().evidence_state(attempts, recipe, sha, now)
            started = (attempts.get(attempt) or {}).get("started") or {}
            coop = bool(started.get("cooperative"))
        if state != "complete" and _archive_has_pin(queue_state, recipe, sha):
            state = "complete"
        cache[key] = (state, attempt, coop)
    return cache[key]


def _recipe_bundles(queue_state, recipe):
    """Archived bundle paths to read for `recipe` on origin/evidence, newest first per source.

    The historical convention (a top-level directory named after the recipe or its
    `bench-`-stripped name), then every bundle one of the recipe's own evidence receipts
    declares (`receipts/<recipe>/<stamp>/evidence.json`, field `bundle`), wherever its run
    script archived it. Receipts name exact files, so another recipe's directory is never
    claimed wholesale; a declared path missing from the tree is skipped. Never cooperative/
    (the retired shared directory). Callers still check each bundle's pin and finality.
    """
    by_dir = queue_state.get("bundles_by_dir") or {}
    tree = queue_state.get("tree_files")
    out = []
    for d in dict.fromkeys([recipe, recipe.removeprefix("bench-")]):
        if d != "cooperative":
            out.extend(by_dir.get(d, []))
    seen = set(out)
    attempts = queue_state.get("attempts") or {}
    for attempt in sorted(attempts, reverse=True):
        if attempt.split("/", 1)[0] != recipe:
            continue
        rel = ((attempts.get(attempt) or {}).get("evidence") or {}).get("bundle")
        if (
            isinstance(rel, str)
            and rel.endswith(".tar.gz")
            and "/" in rel
            and rel.split("/", 1)[0] != "cooperative"
            and (tree is None or rel in tree)
            and rel not in seen
        ):
            seen.add(rel)
            out.append(rel)
    return out


def _archive_has_pin(queue_state, recipe, sha):
    """Whether a final historical bundle under `recipe` records `sha` as its run.

    A partial cooperative bundle never counts, and a SHA recorded only under a baseline, base
    or reference label never speaks for the candidate.
    """
    cache = queue_state["bundle_cache"]
    for rel in _recipe_bundles(queue_state, recipe):
        if rel not in cache:
            cache[rel] = _bundle_inspect(queue_state["ev_sha"], rel, queue_state["tree_files"])
        info = cache[rel]
        if info.get("final") is False:
            continue
        if sha in info.get("candidates", info["commits"]):
            return True
    return False


def pin_has_evidence(queue_state, recipe, sha):
    """Whether `recipe`@`sha` has final evidence: a complete attempt or a final archive.

    Presence only: the bundle's result is never read or scored here. Raises on an unreadable
    bundle (missing or invalid evidence is not absence of evidence). Partial evidence, a
    baseline-only role and an attempt that ended without evidence are never evidence.
    """
    return pin_lifecycle(queue_state, recipe, sha)[0] == "complete"


def pin_runs(queue_state, recipe, sha):
    """Final exact-candidate bundle identities, using the existing receipt-aware lookup."""
    found = []
    cache = queue_state["bundle_cache"]
    for rel in _recipe_bundles(queue_state, recipe):
        if rel not in cache:
            cache[rel] = _bundle_inspect(queue_state["ev_sha"], rel, queue_state["tree_files"])
        info = cache[rel]
        if info.get("sidecar") == "mismatch":
            raise ValueError(f"SHA-256 sidecar mismatch: {rel}")
        if info.get("final") is not False and sha in info.get("candidates", info["commits"]):
            found.append(rel.removesuffix(".tar.gz"))
    return found


def cited_runs(run_ids, ref="origin/master"):
    """Run identities named in completed or explicitly verdict-bearing delta evidence.

    Arbitrary mentions (claims, pending plans, notebooks, source code) do not establish a
    readback. This reuses the result-to-release delta evidence contract; it does not score a
    benchmark or convert a wrapper exit into a scientific verdict. Missing historical deltas
    remain unknown/unread, never inferred from a timestamp or a tag's age.
    """
    stamps = {r: pathlib.PurePosixPath(r).name for r in run_ids}
    if not stamps:
        return set()
    args = ["grep", "-l", "-F"]
    for stamp in sorted(set(stamps.values())):
        args += ["-e", stamp]
    rc, paths = git(*args, ref, "--", "frontier/deltas/*.md")
    if rc not in (0, 1):
        return None
    commits = _evidence_commits(run_ids, deltas_ref=ref)
    if commits is None:
        return None
    found = set()
    for path in sorted(set(paths.splitlines() if rc == 0 else ()) | commits["paths"]):
        rc, body = git("show", path)
        if rc:
            return None
        lines = body.splitlines()
        head = _parse_head(lines, DELTA_HEAD)
        verdict = next((line.split(":", 1)[1].strip().lower()
                        for line in lines[:10] if line.startswith("verdict:")), "")
        if head.get("outcome") != "done" and verdict not in DELTA_VERDICTS:
            continue
        ev = head.get("evidence", "")
        for run, stamp in stamps.items():
            # Timestamped bundle basenames are unique. Other names require the full path.
            token = stamp if re.search(r"\d{8}T\d{6}Z", stamp) else run
            if re.search(r"(?<![\w.-])" + re.escape(token) + r"(?![\w-])", ev):
                found.add(run)
            # ... or the exact origin/evidence commit that published this run's bundle
            # (at least 8 hex digits), as adoption deltas usually cite it.
            sha = commits["by_run"].get(run)
            if sha and any(sha.startswith(h.lower()) for h in
                           re.findall(r"(?<![0-9A-Za-z])([0-9a-f]{8,40})(?![0-9A-Za-z])", ev)):
                found.add(run)
    return found


def _evidence_commits(run_ids, ref="origin/evidence", deltas_ref="origin/master"):
    """{"by_run": {run: full sha}, "paths": delta paths citing one of them}, or None.

    A run's evidence commit is the one origin/evidence commit whose subject is exactly
    `evidence: <run>`; a run with none or several has no commit identity here. Unreadable
    history fails closed (None), never as "uncited".
    """
    wanted = set(run_ids)
    by_run, seen = {}, {}
    if not wanted:
        return {"by_run": {}, "paths": set()}
    rc, log = git("log", "--format=%H %s", ref)
    if rc:
        return {"by_run": {}, "paths": set()} if rc == 128 else None
    for line in log.splitlines():
        sha, _, subject = line.partition(" ")
        if subject.startswith("evidence: "):
            run = subject[len("evidence: "):].strip()
            if run in wanted:
                seen[run] = seen.get(run, 0) + 1
                by_run[run] = sha.lower()
    by_run = {r: s for r, s in by_run.items() if seen[r] == 1}
    paths = set()
    if by_run:
        args = ["grep", "-l", "-F"]
        for sha in sorted(set(by_run.values())):
            args += ["-e", sha[:8]]
        rc, out = git(*args, deltas_ref, "--", "frontier/deltas/*.md")
        if rc not in (0, 1):
            return None
        paths = set(out.splitlines()) if rc == 0 else set()
    return {"by_run": by_run, "paths": paths}


def workstation_ledger(queue_state):
    """The whole repository queue's exact-pin ledger, for barriers and ready-tag hygiene.

    Unlike the replenishment read, which trusts the evidence watermark beyond a recent tail,
    every signalled queue entry's exact ready pin is checked against origin/evidence, so this
    is a completion proof, not an approximation. Fails closed: any unreadable input is
    `unknown`, never `clear`.
    - outstanding: queued, ready-tagged, not held, no bundle for the exact pin. Outstanding
      pins are treated as occupied workstation capacity whether or not a run is observed.
    - evidenced: queued and ready-tagged, with returned exact-pin evidence: readback and
      disposition work, then retirement; never execution supply.
    - held: queued recipes with a hold/ tag, excluded from barriers and reported apart.
    - unsignalled: queued without a ready tag (not runnable).
    - orphans: ready tags with no queue entry (never runnable, never demand).
    - consumed: (recipe, pin, state, attempt) whose newest attempt ended without final evidence,
      was superseded or is malformed: recover or read it; neither occupied capacity nor supply.
    The physical workstation's state is unknown throughout; nothing here infers idleness.
    """
    empty = {
        "state": "unknown",
        "reason": queue_state.get("reason", "queue state unavailable"),
        "outstanding": [],
        "evidenced": [],
        "held": [],
        "unsignalled": [],
        "orphans": [],
        "consumed": [],
    }
    if queue_state.get("state") == "unknown" or "entries" not in queue_state:
        return empty
    ready_tags, hold_tags = queue_state["ready_tags"], queue_state["hold_tags"]
    queued = list(dict.fromkeys(r for r, _, _ in queue_state["entries"]))
    in_queue = set(queued)
    out = {**empty, "state": "clear", "reason": "", "hold_tags": set(hold_tags)}
    out["held"] = [r for r in queued if r in hold_tags]
    out["unsignalled"] = [r for r in queued if r not in ready_tags and r not in hold_tags]
    try:
        for r in queued:
            if r in hold_tags or r not in ready_tags:
                continue
            sha = ready_tags[r]
            state, attempt, _ = pin_lifecycle(queue_state, r, sha)
            if state == "complete":
                out["evidenced"].append((r, sha))
            elif state in CONSUMED_STATES:
                out["consumed"].append((r, sha, state, attempt))
            else:
                out["outstanding"].append((r, sha))
        for r in sorted(ready_tags):
            if r not in in_queue:
                sha = ready_tags[r]
                out["orphans"].append((r, sha, pin_has_evidence(queue_state, r, sha)))
    except (OSError, tarfile.TarError, EOFError, ValueError) as exc:
        return {**empty, "reason": f"cannot inspect evidence bundle: {exc}"}
    runs = {}
    try:
        for recipe, sha in out["evidenced"]:
            runs[(recipe, sha)] = pin_runs(queue_state, recipe, sha)
        for recipe, sha, evidenced in out["orphans"]:
            if evidenced:
                runs[(recipe, sha)] = pin_runs(queue_state, recipe, sha)
    except (OSError, tarfile.TarError, EOFError, ValueError) as exc:
        return {**empty, "reason": f"cannot inspect readback evidence: {exc}"}
    cited = cited_runs([run for ids in runs.values() for run in ids])
    out["runs"] = runs
    out["read"] = {key: None if cited is None else bool(set(ids) & cited)
                   for key, ids in runs.items()}
    n = len(out["outstanding"])
    out["state"] = "outstanding" if n else "clear"
    out["reason"] = (
        f"{n} queued exact pin(s) without returned evidence"
        if n
        else f"every one of {len(out['evidenced'])} signalled queue entry(ies) has exact-pin evidence"
        if not out["consumed"]
        else f"{len(out['evidenced'])} signalled queue entry(ies) have exact-pin evidence; "
        f"{len(out['consumed'])} consumed without it (recover, never rerun)"
    )
    return out


def retirement_plan(ledger):
    """Ready-tag hygiene: what may be retired, in which order, and what is only reported.

    Never a destructive action itself, and nothing here dispatches. A queue line is dequeued,
    and a tag retired (run-signal.yml's `retire`: a delete guarded by a compare-and-swap on the
    named pin and the absence of a hold tag), only once its exact-pin evidence has returned and
    a completed or verdict-bearing delta cites its run as evidence on master; returned but uncited evidence is a readback obligation, never a
    retirement. Nothing is a candidate because of its age, and an unknown ledger plans nothing.
    """
    if ledger["state"] == "unknown":
        return [("report", None, None, f"ledger unknown ({ledger['reason']}); plan nothing")]
    plan = []
    read = ledger.get("read", {})
    runs = ledger.get("runs", {})

    def readback(r, sha, then):
        ids = ", ".join(runs.get((r, sha), [])) or "?"
        if read.get((r, sha)) is None:
            return ("report", r, sha, f"evidence returned ({ids}); readback unknown (master "
                    "unreadable): plan nothing")
        return ("readback", r, sha, f"exact-pin evidence returned ({ids}) but its readback is recorded "
                "in no completed or verdict-bearing delta on master: read it back and record the verdict in a delta (the owning "
                f"claim's work, not a new claim), then {then}; not retired unread")

    for r, sha in ledger["evidenced"]:
        if read.get((r, sha)):
            plan.append(
                (
                    "dequeue",
                    r,
                    sha,
                    "exact-pin evidence returned and a completed or verdict-bearing delta cites its run as evidence on master: remove the "
                    "queue line in the next batched queue reconciliation (never one PR per "
                    "line), then retire the tag",
                )
            )
        else:
            plan.append(readback(r, sha, "dequeue it"))
    for r, sha, evidenced in ledger["orphans"]:
        if r in ledger.get("hold_tags", set()):
            plan.append(("report", r, sha, "bare ready tag is held; preserve it"))
        elif evidenced and read.get((r, sha)):
            plan.append(
                (
                    "retire",
                    r,
                    sha,
                    "bare tag, evidenced and read: inert (never runnable); retire in a batch "
                    "through run-signal.yml's guarded `retire` (compare-and-swap on this exact "
                    "pin, refused under a hold, a moved tag, a queue line, or when no branch "
                    "keeps the commit reachable)",
                )
            )
        elif evidenced:
            plan.append(readback(r, sha, "retire the tag"))
        else:
            plan.append(
                (
                    "report",
                    r,
                    sha,
                    "bare tag without evidence or queue entry: not runnable supply; may be in "
                    "preparation, so report only",
                )
            )
    return plan


def retirement_check(pair):
    """Read-only precondition for one requested exact bare-tag retirement."""
    return retirement_checks([pair])


def retirement_checks(pairs):
    """Read one shared ledger for a bounded requested batch; print its allowed exact pairs."""
    if not pairs or len(pairs) > 256:
        print("refused: retirement batch must contain 1..256 exact pairs")
        return 1
    parsed = []
    for pair in pairs:
        recipe, separator, pin = pair.partition("@")
        if not separator or not re.fullmatch(r"[a-z0-9][a-z0-9-]*", recipe) or not re.fullmatch(r"[0-9a-f]{40}", pin):
            print("refused: malformed retirement pair (expected recipe@full-sha)")
            return 1
        parsed.append((recipe, pin))
    queue = read_workstation_queue_state(fetch=True)
    ledger = workstation_ledger(queue)
    allowed = {(r, sha) for action, r, sha, _ in retirement_plan(ledger) if action == "retire"}
    refused = False
    for recipe, pin in dict.fromkeys(parsed):
        pair = f"{recipe}@{pin}"
        if (recipe, pin) in allowed and recipe not in queue.get("hold_tags", set()):
            print(f"allowed {pair}")
        else:
            refused = True
            print(f"refused {pair}: queued, held, changed, unread, or unknown")
    return 1 if refused else 0


def _supply_pin(c, prs_by_claim, preserved):
    """(pin, provenance) of claim `c`'s already-implemented candidate, or (None, why)."""
    for pr in prs_by_claim.get(c["id"], []):
        sha = ((pr.get("head") or {}).get("sha")) or ""
        if not pr.get("draft") and re.fullmatch(r"[0-9a-f]{40}", sha):
            return sha, f"PR #{pr['number']} head"
    blob = " ".join(
        str(x)
        for x in [c.get("branch", ""), *(c.get("links") or []), c.get("question", ""), c.get("why", "")]
    )
    names = list(dict.fromkeys(re.findall(r"\bpreserve/[A-Za-z0-9._/-]*[A-Za-z0-9]", blob)))
    if names and preserved is None:
        return None, "preserved branch named, but origin's preserve/* refs could not be listed"
    for name in names:
        if name in (preserved or {}):
            return preserved[name], f"{name} tip"
    return None, "no exact-head PR or verified preserved branch"


def prototype_supply(
    claims, pressure, prs, flags, all_holds, queue_state, preserved=None, can=None, ledger=None
):
    """Already-implemented, unvalidated candidates, only when the queue is verified starved.

    An extension of workstation-pressure, never a second pressure: it assigns nothing, changes
    no priority and dispatches nothing. Existing replenishment paths (actionable, under review
    or being prepared) suppress it, so one shortage is never procured twice. Returns a dict
    with `note`, `candidates` [(rank, claim, pin, provenance, action)] and `preparing`.
    """
    out = {"note": "", "candidates": [], "preparing": []}
    if queue_state.get("state") != "starved":
        out["note"] = (
            "inactive (fail-closed: queue state unknown)"
            if queue_state.get("state") == "unknown"
            else "inactive (an outstanding runnable pin occupies capacity; no extra procurement)"
        )
        return out
    if prs is None:
        out["note"] = "inactive (fail-closed: open PR discovery unavailable)"
        return out
    existing = pressure["review_ready"] or pressure["actionable"] or pressure["in_progress"]
    if existing:
        out["note"] = (
            "satisfied by the existing replenishment path above; no duplicate procurement"
        )
        return out
    # The recent-tail read is not a completion proof: starvation is confirmed on the whole queue.
    ledger = ledger or workstation_ledger(queue_state)
    if ledger["state"] == "unknown":
        out["note"] = f"inactive (fail-closed: {ledger['reason']})"
        return out
    if ledger["outstanding"]:
        names = ", ".join(r for r, _ in ledger["outstanding"][:4])
        out["note"] = (
            f"inactive ({len(ledger['outstanding'])} queued exact pin(s) without evidence in the "
            f"whole-queue ledger occupy capacity: {names}{'…' if len(ledger['outstanding']) > 4 else ''}; "
            "retire completed ones under `frontier.py workstation`)"
        )
        return out
    if preserved is None:
        names_preserved = any(
            "preserve/" in " ".join(str(x) for x in [c.get("branch", ""), *(c.get("links") or []),
                                                    c.get("question", ""), c.get("why", "")])
            for c in claims
            if c.get("status") not in ("done", "dropped")
        )
        preserved = preserved_branches() if names_preserved else {}
    dead = _dead_end_ids()
    prs_by_claim = {}
    for pr in prs:
        cid = claim_header(pr.get("body"))
        if cid and cid != "none":
            prs_by_claim.setdefault(cid, []).append(pr)
    entries = queue_state.get("entries", [])
    queued = {r for r, _, _ in entries}
    live_holds = {k: v for k, (_, v) in all_holds.items() if live(v)}
    ranked = []
    for c in claims:
        if c.get("status") not in ("idea", "open", "review", "blocked"):
            continue
        if c.get("kind") not in ("build", "run") or c.get("needs_louis") or c["id"] in dead:
            continue
        if any(_flag_matches(h, c["id"], c) for _, h in flags):
            continue
        recipe, ambiguity = _claim_recipe(c, entries)
        if ambiguity or _is_ordinary_ci_claim(c, recipe):
            continue
        pin, provenance = _supply_pin(c, prs_by_claim, preserved)
        if pin is None:
            continue
        try:
            if recipe and pin_has_evidence(queue_state, recipe, pin):
                continue  # already tested at this exact pin: readback, not supply
        except (OSError, tarfile.TarError, EOFError, ValueError):
            continue  # uncertain evidence is never supply
        if c["id"] in live_holds:
            out["preparing"].append((c, f"leased by {live_holds[c['id']].get('holder', 'unknown')}"))
            continue
        if c.get("status") == "blocked":
            rank, action = 3, "resolve its recorded prerequisite first"
        elif recipe and recipe in queued:
            rank, action = 0, f"set ready/{recipe} at the reviewed, green pin (standing authorisation)"
        elif recipe:
            rank, action = 0, f"add the {recipe} queue entry and its ready signal once reviewed and green"
        elif c.get("status") == "review":
            rank, action = 1, "finish the exact-head review, then freeze a paired validation recipe"
        else:
            rank, action = 2, "freeze a paired validation recipe against its merge base (registration first)"
        if c.get("status") == "idea":
            action += "; admit through the existing route first (under max_open_claims)"
        missing = sorted(set(c.get("needs", [])) - can) if can else []
        if missing:
            action += f" [needs {', '.join(missing)}]"
        ranked.append((rank, c, pin, provenance, action))
    if out["preparing"]:
        out["note"] = "a candidate is already being prepared; exposed instead of procuring more"
        return out
    eu = lambda c: c.get("expected_utility") if isinstance(c.get("expected_utility"), int) else -1  # noqa: E731
    ranked.sort(key=lambda x: (x[0], x[1].get("priority", 5), -eu(x[1]), x[1]["id"]))
    out["candidates"] = ranked
    out["note"] = (
        f"active (verified starved queue; {len(ranked)} implemented, unvalidated candidate(s); "
        "one valid queued pin clears this)"
        if ranked
        else "inactive (no eligible implemented, unvalidated candidate; legitimate idleness)"
    )
    return out


def preserved_branches():
    """{preserve/<name>: tip} on origin, or None when they cannot be listed (fail closed)."""
    rc, out = git("ls-remote", "origin", "refs/heads/preserve/*")
    if rc:
        return None
    found = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) == 2 and re.fullmatch(r"[0-9a-f]{40}", parts[0]):
            found[parts[1].removeprefix("refs/heads/")] = parts[0]
    return found


def format_supply_lines(supply, queue_state, limit=SUPPLY_LIMIT):
    """Render prototype supply and the cheap ready-tag hygiene count."""
    lines = [f"- Prototype supply: {supply['note']}"]
    for c, note in supply["preparing"]:
        lines.append(f"- Preparing: **{c['id']}** ({note})")
    for _, c, pin, prov, action in supply["candidates"][:limit]:
        lines.append(
            f"- Supply candidate: **{c['id']}** ({prov} {pin[:12]}, {c['status']}, declared "
            f"P{c.get('priority')}): {action}"
        )
    if len(supply["candidates"]) > limit:
        lines.append(f"- … {len(supply['candidates']) - limit} more (`frontier.py workstation`)")
    if "entries" in queue_state:
        queued = {r for r, _, _ in queue_state["entries"]}
        bare = [r for r in queue_state["ready_tags"] if r not in queued]
        if bare:
            lines.append(
                f"- Ready-tag hygiene: {len(bare)} bare ready tag(s) without a queue entry (never "
                "runnable supply); `frontier.py workstation` gives the exact-pin ledger and the "
                "report-only retirement plan"
            )
    return lines


def workstation_refusals(rows, mod, queue_state):
    """Unresolved refusal receipts (a job the runner saw and would not start), as pairs for
    frontier/tools/workstation_receipts.py's refusal_lines; [] when none or unreadable."""
    if mod is None:
        return []
    refusals, _ = mod.read_refusals(cwd=str(ROOT.parent))
    current = {r: sha for r, sha in (queue_state.get("runnable") or [])} if queue_state else {}
    return mod.unresolved_refusals(refusals, rows, current)


def workstation_report():
    """`frontier.py workstation`: the whole-queue ledger, retirement plan and supply. Read-only."""
    claims = load("claims")
    queue_state = read_workstation_queue_state(fetch=True)
    ledger = workstation_ledger(queue_state)
    print(f"## Exact-pin ledger (whole queue)\n- {ledger['state']}: {ledger['reason']}")
    rows, error, mod = workstation_receipt_rows()
    print("\n## Workstation receipts (origin/evidence receipts/; observations, not verdicts)")
    if mod is None:
        print(f"- unknown: {error}")
    else:
        print("\n".join(mod.lines(rows, error)))
        refused = mod.refusal_lines(workstation_refusals(rows, mod, queue_state), limit=8)
        if refused:
            print("\n".join(refused))
    print("")
    for r, sha in ledger["outstanding"]:
        print(f"- outstanding: {r} @ {sha[:12]}")
    for r, sha, state, attempt in ledger["consumed"]:
        print(f"- {state} (not supply; recover or read receipts/{attempt}/): {r} @ {sha[:12]}")
    if ledger["held"]:
        print(f"- held (excluded from barriers): {', '.join(ledger['held'])}")
    if ledger["unsignalled"]:
        print(f"- queued without a ready tag: {', '.join(ledger['unsignalled'])}")
    print("\n## Ready-tag hygiene (plan only; nothing is cleared here)")
    plan = retirement_plan(ledger)
    for action, r, sha, why in plan:
        print(f"- {action}: {r or '-'}{' @ ' + sha[:12] if sha else ''}: {why}")
    if not plan:
        print("- nothing to retire")
    all_holds = holds(strict=False)
    flags = open_flags()
    prs, pr_error = read_open_prs()
    review_lines, pending = review_projection(claims + load("blog"), prs, pr_error)
    pressure = workstation_pressure(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state
    )
    print("\n## Replenishment and prototype supply")
    print("\n".join(format_pressure_lines(pressure)))
    supply = pressure.get("supply")
    if supply:
        for _, c, pin, prov, action in supply["candidates"][SUPPLY_LIMIT:]:
            print(f"- Supply candidate: **{c['id']}** ({prov} {pin[:12]}): {action}")
    return 1 if ledger["state"] == "unknown" else 0


def format_pressure_lines(pressure):
    """Render concise repository-local queue and derived replenishment pressure lines."""
    qs = pressure["queue_state"]
    if qs["state"] == "replenished":
        names = ", ".join(r for r, _ in qs["runnable"])
        q_line = f"- Repository queue: replenished ({qs['reason']}: {names})"
    elif qs["state"] == "cooperative":
        q_line = f"- Repository queue: cooperative attempts pending ({qs['reason']})"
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
    for c, inv, recipe, state, note in pressure.get("completion") or ():
        lines.append(f"- Completion ({state}; not admission): **{c['id']}** runs {recipe} for "
                     f"{inv}: {note}")
    if pressure.get("supply"):
        lines += format_supply_lines(pressure["supply"], qs)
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
    if is_programme(c):
        # A programme is an entry point: its investigations own their recipes, joined by
        # the recipe's registered `investigation` (_investigation_recipes), never by name.
        return None, None
    cid = c["id"]
    pr = c.get("pr") if isinstance(c.get("pr"), int) and c.get("pr") > 0 else None
    matches = []
    for recipe, _branch, raw in entries:
        # A whole hyphenated token: `decoder-composition` does not name
        # `decoder-composition--osf-production-port`.
        if recipe == f"bench-{cid}" or _names_token(raw, cid):
            matches.append(recipe)
        elif pr is not None and re.search(rf"#{pr}\b", raw):
            matches.append(recipe)
    unique = list(dict.fromkeys(matches))
    if len(unique) == 1:
        return unique[0], None
    if len(unique) > 1:
        return None, f"ambiguous recipe join ({', '.join(unique)})"
    return None, None


def _investigation_recipes(entries):
    """{investigation: [recipe, ...]} for queued recipes registered to a programme investigation.

    The join is the recipe's frozen `bench/cooperative/<recipe>.json` `investigation` field
    (LIFECYCLE.md), never text. An unreadable registration joins nothing here; its run keeps
    the lifecycle's own readback.
    """
    out = {}
    for recipe, _branch, _raw in entries:
        path = REPO / "bench" / "cooperative" / f"{recipe}.json"
        try:
            inv = json.loads(path.read_text(encoding="utf-8")).get("investigation")
        except (OSError, ValueError, AttributeError):
            continue
        if isinstance(inv, str) and split_investigation(inv):
            out.setdefault(inv, [])
            if recipe not in out[inv]:
                out[inv].append(recipe)
    return out


def _adopted_by_merged_pr(evidence):
    """Whether adoption-pass evidence says `adopted by #N` (or `adopted in #N`) for a PR
    squash-merged on origin/master. Only that explicit phrase counts: a merely cited merged PR
    (a registration, a harness) never discharges an adoption. Unreadable history fails toward
    keeping the line."""
    cited = {int(n) for n in re.findall(r"\badopted (?:by|in) #(\d+)\b", evidence or "", re.I)}
    if not cited:
        return False
    merged, err = _merged_prs_on_master()
    return err is None and bool(cited & merged)


def _declared_successors(c):
    """Successor ids a card declares explicitly (`successor` / `successors`), in order."""
    found = []
    for key in ("successor", "successors"):
        val = c.get(key)
        if isinstance(val, str) and val.strip():
            found.append(val.strip())
        elif isinstance(val, list):
            found.extend(str(x).strip() for x in val if str(x).strip())
    return list(dict.fromkeys(found))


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
    tree_files = queue_state.get("tree_files")
    cache = queue_state.setdefault("bundle_cache", {})
    if not ev_sha:
        return {"error": "origin/evidence unavailable", "matched": [], "superseded": []}
    matched, superseded = [], []
    for rel in _recipe_bundles(queue_state, recipe):
        try:
            if rel not in cache:
                cache[rel] = _bundle_inspect(ev_sha, rel, tree_files)
            info = cache[rel]
        except (OSError, tarfile.TarError, EOFError, ValueError) as exc:
            return {"error": f"corrupt/unreadable evidence {rel}: {exc}", "matched": [], "superseded": []}
        if info.get("final") is False:
            continue  # a partial cooperative batch bundle is progress, never evidence
        if pin_sha and pin_sha in info.get("candidates", info["commits"]):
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


def _registered_purpose(queue_state, recipe, sha):
    """(purpose, investigation) registered by the attempt that returned recipe@sha, else
    (None, None): a historical atomic run has no registered purpose and keeps the existing
    acceptance path. The purpose was fixed before data (LIFECYCLE.md section 2)."""
    try:
        _, attempt, _ = pin_lifecycle(queue_state, recipe, sha)
    except (OSError, tarfile.TarError, EOFError, ValueError):
        return None, None
    started = ((queue_state.get("attempts") or {}).get(attempt) or {}).get("started") or {}
    purpose = started.get("purpose")
    if not isinstance(purpose, str) or not purpose:
        return None, None
    return purpose, started.get("investigation") or "(unregistered)"


def _delta_disposes_bundle(claim_deltas, bundle):
    """Return matching delta record if a delta for this claim cites this bundle's commit/stamp/sha."""
    tokens = {
        bundle["ev_commit"][:8].lower(),
        bundle["ev_commit"].lower(),
        bundle["stamp"].lower(),
        # a cooperative batch bundle's attempt (its receipts directory) cites the whole run
        re.sub(r"-batch-\d+$", "", bundle["stamp"]).lower(),
        bundle["sha256"][:12].lower(),
    }
    for p, h in claim_deltas:
        ev = h.get("evidence", "").lower()
        if any(tok in ev for tok in tokens):
            return p, h
    return None


def _claim_prs_of_commit(sha):
    """PR numbers named by the `pr` field of the claim files a commit touched, at that commit.

    A squash merged with an explicit `commit_title` may omit `(#N)`; the claim the PR carried
    still names it. No claim, or a claim without a positive `pr`, gives [] (the commit then
    counts as default-path: fail toward releasing).
    """
    rc, names = git("diff-tree", "--no-commit-id", "--name-only", "-r", sha, "--", "frontier/claims")
    if rc != 0:
        return []
    prs = set()
    for name in names.splitlines():
        name = name.strip()
        if not name.endswith(".toml"):
            continue
        rc_s, text = git("show", f"{sha}:{name}")
        if rc_s != 0:
            continue
        try:
            pr = tomllib.loads(text).get("pr")
        except Exception:
            continue
        if isinstance(pr, int) and not isinstance(pr, bool) and pr > 0:
            prs.add(pr)
    return sorted(prs)


def _commits_since_tag():
    """Return (tag, commits, default_commits, experimental_only, recalibration_needed) or None."""
    tag = _last_release_tag()
    if not tag:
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
        if not prs_in_line:
            prs_in_line = _claim_prs_of_commit(line.split(" ", 1)[0])
        if prs_in_line and all(
            pr in by_pr and by_pr[pr] in NON_DEFAULT_LEDGER_STATES for pr in prs_in_line
        ):
            exp_commits.append(line)
        else:
            default_commits.append(line)
    # A default commit whose release paths are all byte-identical between the tag and master
    # has been undone (an exact revert, or a change and its revert): it leaves nothing to
    # release, so it neither makes a release due nor counts as releasable software.
    netted = []
    if default_commits:
        kept = []
        for line in default_commits:
            rc_f, files = git(
                "show", "--format=", "--name-only", line.split(" ", 1)[0], "--", *RELEASE_PATHS
            )
            touched = [f for f in files.splitlines() if f.strip()] if rc_f == 0 else []
            if touched and git("diff", "--quiet", tag, "origin/master", "--", *touched)[0] == 0:
                netted.append(line)
            else:
                kept.append(line)
        default_commits = kept
    experimental_only = bool(commits) and not default_commits
    recal = False
    if default_commits:
        rc_d, changed = git_bytes(
            "diff", "--name-only", "--no-renames", "-z", tag, "origin/master", "--",
        )
        recal = rc_d != 0 or bool(classify_release_paths(_decode_git_paths(changed))["worker_cost"])
    return {
        "tag": tag,
        "commits": commits,
        "default_commits": default_commits,
        "exp_commits": exp_commits,
        "netted_commits": netted,
        "experimental_only": experimental_only,
        "recalibration": recal,
    }


def _load_preflight_classifier():
    """Use the same release inputs as the publication verifier."""
    import importlib.util

    try:
        spec = importlib.util.spec_from_file_location(
            "_mibz2_release_inputs", REPO / "bench" / "release_inputs.py",
        )
        if spec is None or spec.loader is None:
            return None
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod.classify_paths
    except Exception:
        return None


def _decode_git_paths(raw):
    import os

    return [os.fsdecode(path) for path in raw.split(b"\0") if path]


def classify_release_paths(paths):
    """Fail closed if the shared release input classifier cannot be loaded."""
    norm = sorted(set(str(p) for p in paths if p))
    fn = _load_preflight_classifier()
    if fn is not None:
        res = fn(norm)
        return {**res, "performance_inputs": res["performance_relevant"]}
    return {
        "performance_inputs": norm,
        "worker_cost": norm,
        "non_performance": [],
        "error": "release input classifier unavailable",
    }


def performance_input_fingerprint(ref="origin/master"):
    """Read the stable fingerprint used by existing research baselines."""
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


def release_input_fingerprint(ref="origin/master"):
    """Fingerprint the same tree inputs used for release evidence transfer."""
    import os

    rc_c, commit = git("rev-parse", "--verify", "-q", f"{ref}^{{commit}}")
    rc_t, tree = git_bytes("ls-tree", "-rz", "--full-tree", commit) if rc_c == 0 else (1, b"")
    records = {os.fsdecode(row.split(b"\t", 1)[1]): row for row in tree.split(b"\0") if row}
    classified = classify_release_paths(records)
    error = classified.get("error")
    if rc_t != 0:
        error = f"cannot read tree for {ref}"
    digest = None
    if not error:
        relevant = set(classified["performance_inputs"])
        digest = hashlib.sha256(
            b"\0".join(sorted(row for path, row in records.items() if path in relevant))
        ).hexdigest()
    return {
        "fingerprint": digest[:16] if digest else None,
        "full_sha256": digest,
        "ref": ref,
        "commit": commit if rc_c == 0 else None,
        "error": error,
    }


def candidate_invalidation_check(pinned_commit, current_ref="origin/master"):
    """Test evidence transfer to a replacement candidate, never the validity of the pin."""
    pin_fp = release_input_fingerprint(pinned_commit)
    cur_fp = release_input_fingerprint(current_ref)
    error = pin_fp["error"] or cur_fp["error"]
    classified = {"performance_inputs": [], "non_performance": []}
    if not error:
        rc, diff = git_bytes(
            "diff", "--name-only", "--no-renames", "--no-ext-diff", "-z",
            pin_fp["commit"], cur_fp["commit"], "--",
        )
        if rc:
            error = f"cannot diff {pinned_commit}..{current_ref}"
        else:
            classified = classify_release_paths(_decode_git_paths(diff))
            error = classified.get("error")
    changed = classified["performance_inputs"]
    return {
        "invalidated": None if error else bool(changed),
        "safe_metadata_only": not error and not changed,
        "changed_perf_paths": changed,
        "changed_non_perf_paths": classified["non_performance"],
        "pinned_fp": pin_fp["fingerprint"],
        "current_fp": cur_fp["fingerprint"],
        "error": error,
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
        max_open = max_open_claims(local_cfg)
    except (OSError, ValueError):
        local_cfg = {}
        max_open = 12
    try:
        hold_cap = config("origin/master")["max_live_holds"]
    except (OSError, ValueError):
        hold_cap = local_cfg.get("max_live_holds", 20)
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
            paths = list(c.get("owned_paths", []) or [])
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
    fp_info = release_input_fingerprint("origin/master")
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
                        f"{len(info['exp_commits'])} experimental-only software commit(s) since {tag}"
                        + (
                            f" and {len(info.get('netted_commits', []))} default-path commit(s) "
                            "undone to the tag's bytes"
                            if info.get("netted_commits")
                            else ""
                        )
                        + "; does not by itself imply a production performance release"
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
        # Drift reports whether the evidence would transfer to master. The
        # release still targets the immutable pin.
        pin_invalidation = (
            candidate_invalidation_check(active_pin, "origin/master") if active_pin else None
        )
        pin_reachable = not active_pin or git(
            "merge-base", "--is-ancestor", active_pin, "origin/master",
        )[0] == 0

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

        # Report evidence transfer separately from the pinned release's next step.
        if active_pin and pin_invalidation and pin_invalidation["error"] is None:
            result["candidate_validation"] = {
                "release_id": rel_id,
                "tag": own_tag,
                "pin_sha": active_pin,
                "fingerprint": pin_invalidation["pinned_fp"],
                "current_fingerprint": pin_invalidation["current_fp"],
                "replacement_requires_validation": bool(pin_invalidation["invalidated"]),
                "changed_perf_paths": pin_invalidation["changed_perf_paths"],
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
        elif not pin_reachable:
            stage_key = "unknown"
            blockers.append("candidate pin is not reachable from origin/master")
            action_parts.append(
                f"release-in-progress: {own_tag} candidate {active_pin[:8]} is not on origin/master"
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
                f"{preflight_recipe} awaiting i9 bundle{sup_note}{hold_note}"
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
        lines.append(
            f"- Candidate validation active for {cv['tag']} at {cv['pin_sha'][:8]} "
            f"(input fingerprint {cv['fingerprint']})."
        )
        if cv["replacement_requires_validation"]:
            lines.append(
                "- Substituting current master would change qualification inputs: "
                + ", ".join(cv["changed_perf_paths"][:5])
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
        max_open = max_open_claims(cfg)
    except (OSError, ValueError):
        max_open = 12
    try:
        hold_cap = config("origin/master")["max_live_holds"]
    except (OSError, ValueError):
        hold_cap = cfg.get("max_live_holds", 20) if "cfg" in locals() else 20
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
            paths = list(c.get("owned_paths", []) or [])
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

    def terminal_successor_item(c, sid, evidence):
        """The production-route line for done claim `c`'s declared successor `sid`, or None
        once that route is terminal (a done/dropped claim, or a dead-ends verdict)."""
        base = {"id": c["id"], "derived_p1": False, "evidence": evidence}
        succ = claims_by_id.get(sid)
        if succ is not None:
            s_status = succ.get("status")
            if s_status in ("done", "dropped") or sid in dead:
                return None
            blockers = common_blockers(succ) if s_status == "open" else (
                [f"{sid} is {s_status}: admit it first"] if s_status in ("idea", "blocked") else [])
            return {**base, "stage": "production",
                    "action": f"production route {sid} ({s_status}) carries this result",
                    "blockers": blockers}
        split = split_investigation(sid)
        if split:
            if sid in dead:
                return None
            prog, slug = split
            if sid in live_holds:
                return {**base, "stage": "production",
                        "action": f"production route {sid} in progress",
                        "blockers": [f"held by {live_holds[sid].get('holder', 'unknown')}"]}
            return {**base, "stage": "production",
                    "action": (f"production route {sid} is not held: re-acquire with `frontier.py "
                               f"claim {prog} --investigation {slug} --mechanism M --question Q "
                               "--by AGENT`, or record its terminal disposition"),
                    "blockers": [] if prog in claims_by_id else [f"programme {prog} not found"]}
        return {**base, "stage": "unknown",
                "action": f"declared successor {sid} is neither a claim nor an investigation id",
                "blockers": ["unknown successor"]}

    def recipe_stage(c, recipe, cdeltas):
        """Append the recipe-backed stage of claim (or investigation) `c` to out."""
        cid = c["id"]
        status = c.get("status")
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
            return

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
            return

        if ev["matched"]:
            bundle = ev["matched"][0]
            disp = _delta_disposes_bundle(cdeltas, bundle)
            ev_ref = f"origin/evidence {bundle['ev_commit'][:8]} ({bundle['stamp']})"
            if disp is None and cid not in dead:
                eligible = not blockers
                if eligible and status == "open":
                    out["effective_priority"][cid] = 1
                purpose, inv = _registered_purpose(queue_state, recipe, pin_sha)
                origin = f"; registered {purpose} for investigation {inv}" if purpose else ""
                out["items"].append(
                    {
                        "id": cid,
                        "stage": "returned-unread",
                        "derived_p1": eligible,
                        "action": f"read, verify SHA-256, and record verdict for {recipe} ({ev_ref}{origin})",
                        "blockers": blockers,
                        "evidence": ev_ref,
                    }
                )
                return
            if disp is not None:
                _dp, dh = disp
                v = dh.get("verdict", "")
                if v == "diagnostic-pass":
                    purpose, inv = _registered_purpose(queue_state, recipe, pin_sha)
                    action = (
                        "diagnostic PASS (not adoption); open/review C6 adoption registration and default-promotion build"
                        if purpose in (None, "transfer-confirmation", "adoption-qualification")
                        else f"{purpose} result returns to investigation {inv}: "
                        f"{_lifecycle_module().disposition(purpose)} (no C6 adoption implied)"
                    )
                    out["items"].append(
                        {
                            "id": cid,
                            "stage": "diagnostic-pass",
                            "derived_p1": False,
                            "action": action,
                            "blockers": blockers,
                            "evidence": ev_ref,
                        }
                    )
                    return
                if v == "adoption-pass":
                    c_prs = prs_by_claim.get(cid, [])
                    if not c_prs and _adopted_by_merged_pr(dh.get("evidence", "")):
                        return  # adopted and integrated: no production line remains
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
                    return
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
                    return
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
                    return
            return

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
        return

    claim_recipes = set()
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

        # 1b. A terminal research claim does not extinguish its production obligation
        # (owner direction, 14 December 2026): a `done` card that declares a successor keeps
        # one line until that route reaches a durable disposition.
        if status == "done":
            for sid in _declared_successors(c):
                item = terminal_successor_item(c, sid, latest_verdict_ev)
                if item is not None:
                    out["items"].append(item)
            continue
        if status in ("dropped", "idea"):
            continue
        if cid.startswith("release-"):
            continue

        if is_programme(c):
            continue  # an entry point, never an implementation: its investigations project (3b)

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
            claim_recipes.add(recipe)
            recipe_stage(c, recipe, cdeltas)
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

    # 3b. Programme investigations: each queued recipe joins the investigation its frozen
    # registration names, so a programme never collapses into one ambiguous join. Advisory:
    # an investigation's lease and the lifecycle, not this line, carry its completion.
    for inv, recipes in sorted(_investigation_recipes(entries).items()):
        prog = claims_by_id.get(split_investigation(inv)[0])
        if prog is None or not is_programme(prog):
            continue
        pseudo = {"id": inv, "kind": "run", "status": "investigation",
                  "priority": prog.get("priority", 2), "needs": prog.get("needs", []),
                  "owned_paths": [], "mechanisms": []}
        for recipe in recipes:
            if recipe in claim_recipes:
                continue
            n = len(out["items"])
            # any delta citing the exact bundle disposes it: investigation readbacks are
            # often recorded under the claim that ran the lifecycle, not the slug
            recipe_stage(pseudo, recipe, deltas)
            for item in out["items"][n:]:
                item["derived_p1"] = False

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


def render(full=False):
    """Compact status from files and live PRs; full archives only on explicit request."""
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
        [f"- **{c['id']}**: {c['needs_louis']}" for c in louis] or ["- nothing"]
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
    c_over, c_cands = consolidation_state(
        claims, all_holds, r2r.get("effective_priority"), pending=pending
    )
    mod = swarm_module()
    if mod:
        out += ["", "## Consolidation and utility (advisory)", ""]
        out += mod.consolidation_lines(c_over, c_cands, limit=12)
        out += ["", "## Swarm (launch, quiet, runs, incidents)", ""] + swarm_lines()
    for state, title in (
        ("open", "Open claims, by priority"),
        ("blocked", "Blocked"),
        ("idea", "Ideas, not yet admitted"),
    ):
        sel = sorted(
            [
                c
                for c in claims
                if c.get("status") == state and (state != "open" or c["id"] not in pending)
            ],
            key=lambda c: (
                eff_p.get(c["id"], c["priority"]) if state == "open" else c["priority"],
                c["priority"],
                c["id"],
            ),
        )
        rows = []
        for c in sel:
            ep = eff_p.get(c["id"]) if state == "open" else None
            rows.append(row(c, ep))
        out += ["", f"## {title}", ""] + (rows or ["- none"])
    cols = [[c["id"] for c in cards if c.get("stage") == s] for s in STAGES]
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
    out += ["", "## Dead ends (`dead-ends.tsv`)", ""]
    out += _tsv_table("dead-ends.tsv", DEAD_COLS) if full else archive_summary("dead-ends.tsv", DEAD_COLS, head)
    out += ["", "## The surface (`surface.tsv`)", ""]
    out += _tsv_table("surface.tsv", SURFACE_COLS) if full else archive_summary("surface.tsv", SURFACE_COLS, head)
    done = [c["id"] for c in every if c.get("status") in ("done", "dropped")]
    closed = ', '.join(done) or 'none' if full else f"{len(done)} (full list: `frontier.py status --full`)"
    return "\n".join(out + ["", f"Closed: {closed}.", ""])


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
        c["id"].startswith("release-") and c.get("status") not in ("done", "dropped") for c in claims
    )
    return (info["tag"], info["default_commits"]) if not live_release else None


LEDGER_STATES = {"default", "experimental", "awaiting-review", "prototype", "target"}
POST_DATE_RE = re.compile(r"^(\d{4}-\d{2}-\d{2})-")
PR_SUBJECT_RE = re.compile(r"\(#(\d+)\)")


def _ledger_prs_at(ref):
    """PR numbers in frontier/ledger.tsv at a Git ref, or None if the file is absent there."""
    rc, text = git("show", f"{ref}:frontier/ledger.tsv")
    if rc != 0:
        return None
    prs = set()
    for raw in text.splitlines()[1:]:
        head = raw.split("\t", 1)[0].strip()
        if re.fullmatch(r"\d+", head):
            prs.add(int(head))
    return prs


def _ledger_check_errors(base):
    """Errors in frontier/ledger.tsv: ledger.py's validation plus rows raced in on origin/master."""
    path = ROOT / "ledger.tsv"
    mod = ledger_module() if path.is_file() else None
    if mod is None:
        return []
    errs = [f"frontier/ledger.tsv: {e}" for e in mod.validate_ledger(path)]
    if not base:
        return errs
    base_prs, master_prs = _ledger_prs_at(base), _ledger_prs_at("origin/master")
    if base_prs is None or master_prs is None:
        return errs
    rows, _ = mod.load_ledger(path)
    added = {r.pr for r in rows} - base_prs
    for pr in sorted(added & (master_prs - base_prs)):
        errs.append(
            f"frontier/ledger.tsv: this branch adds a row for PR {pr}, and origin/master has "
            f"recorded PR {pr} since this branch's base; rebase onto origin/master and keep one row"
        )
    return errs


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


_CLAIM_ID_RE = re.compile(r"[a-z0-9][a-z0-9._-]*")
_STR_LIST_FIELDS = ("needs", "owned_paths", "mechanisms", "premises", "links", "regulates")
_NONEMPTY_STR_FIELDS = ("title", "question", "stop_test")
_STR_FIELDS = ("needs_louis", "why", "done_when")


def _claim_field_errors(c):
    """Type and range defects in one claim or card's fields, as named messages.

    A hand-edited `owned_paths = "src/foo.rs"` or `priority = "1"` used to pass `check`
    and then mislead or crash `brief`, `claim` and the overlap test (claim
    frontier-damage-hardening, prove-frontier-damaged). Every rule here holds for every
    claim and card on master when it was added; `pr = 0` stays the "no PR" convention.
    """
    errs = []
    cid = c.get("id")
    if "id" in c and not (isinstance(cid, str) and _CLAIM_ID_RE.fullmatch(cid)):
        errs.append(f"id {cid!r} must be lowercase letters, digits, '.', '_' or '-' (ref-safe)")
    if "priority" in c:
        pri = c["priority"]
        if type(pri) is not int or not 1 <= pri <= 5:
            errs.append(f"priority {pri!r} must be an integer 1-5")
    for key in _STR_LIST_FIELDS:
        v = c.get(key)
        if key in c and not (isinstance(v, list) and all(isinstance(x, str) for x in v)):
            errs.append(f"{key} must be a list of strings, not {type(v).__name__}")
    for key in _NONEMPTY_STR_FIELDS:
        if key in c and not (isinstance(c[key], str) and c[key].strip()):
            errs.append(f"{key} must be a non-empty string")
    for key in _STR_FIELDS:
        if key in c and not isinstance(c[key], str):
            errs.append(f"{key} must be a string, not {type(c[key]).__name__}")
    if isinstance(cid, str) and INVESTIGATION_SEP in cid:
        errs.append(f"id {cid!r} must not contain '--' (reserved for programme investigations)")
    if "programme" in c and type(c["programme"]) is not bool:
        errs.append("programme must be a bool")
    for key in ("investigation_roots", "shared_paths"):
        v = c.get(key)
        if key in c and not (isinstance(v, list) and all(isinstance(x, str) and x for x in v)):
            errs.append(f"{key} must be a list of non-empty strings")
        elif key in c and c.get("programme") is not True:
            errs.append(f"{key} is meaningful only on a research programme (programme = true)")
    if c.get("programme") is True:
        if c.get("owned_paths") or c.get("mechanisms"):
            errs.append("a research programme reserves no owned_paths or mechanisms; its "
                        "investigations do (canonical surfaces go in shared_paths)")
        errs += programme_field_errors(c)
    pr = c.get("pr")
    if "pr" in c and (type(pr) is not int or pr < 0):
        errs.append(f"pr {pr!r} must be a non-negative integer (0 for none)")
    elif c.get("status") == "review" and not (type(pr) is int and pr > 0):
        errs.append("status review needs pr = <the PR number under review>")
    return errs


def check(pr_event=None):
    """Validate the frontier's files (five checks); return 1 on any error."""
    errs, warn = [], []
    (claims, claim_errs), (cards, card_errs) = load_checked("claims"), load_checked("blog")
    errs += claim_errs + card_errs
    ledger_rows = None
    merged_prs = None
    merged_err = None
    # 1. claims and cards: fields, enums, and premises
    swarm_mod = swarm_module()
    reg_vocab = set(getattr(swarm_mod, "REGULATORY_FUNCTIONS", ()) or ())
    for c in claims + cards:
        n = c["_path"].name
        regulates = c.get("regulates")
        if reg_vocab and isinstance(regulates, list):
            unknown = sorted({str(x) for x in regulates} - reg_vocab)
            if unknown:
                errs.append(f"{n}: regulates names unknown regulatory function(s) "
                            f"{', '.join(unknown)} (frontier/tools/swarm.py REGULATORY_FUNCTIONS)")
        errs += [f"{n}: missing {k}" for k in REQUIRED if k not in c]
        errs += [f"{n}: id must equal the file name"] if c.get("id") != c["_path"].stem else []
        errs += [f"{n}: {e}" for e in _claim_field_errors(c)]
        for key, allowed in (("kind", KINDS), ("zone", ZONES), ("status", STATES)):
            if c.get(key) not in allowed:
                errs.append(f"{n}: {key} {c.get(key)!r} not in {sorted(allowed)}")
        for prem in c.get("premises", []) if isinstance(c.get("premises"), list) else []:
            if not (REPO / prem).exists():
                errs.append(f"{n}: premise path does not exist: {prem}")
        eu = c.get("expected_utility")
        if eu is not None and (type(eu) is not int or not 0 <= eu <= 3):
            errs.append(f"{n}: expected_utility must be an integer 0-3")
        dest = c.get("merged_into")
        if dest:
            target = next((o for o in claims + cards if o.get("id") == dest), None)
            if c.get("status") != "dropped":
                errs.append(f"{n}: merged_into is for a dropped claim whose obligations moved")
            elif target is None:
                errs.append(f"{n}: merged_into {dest!r} must name an existing claim")
            else:
                errs.extend(f"{n}: {e}" for e in _merged_chain_errors(c, claims + cards))
        if c in cards and c.get("stage") not in STAGES:
            errs.append(f"{n}: stage {c.get('stage')!r} not in {STAGES}")
        if c in cards and not c.get("legacy") and c.get("stage", "idea") != "idea":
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
            elif kind in {"discovery", "methodology"}:
                evidence = c.get("evidence")
                if (
                    not isinstance(evidence, list)
                    or not evidence
                    or not all(isinstance(p, str) and p.strip() for p in evidence)
                ):
                    errs.append(
                        f"{n}: news_kind {kind!r} past idea requires non-empty evidence = [paths]"
                    )
                else:
                    for ev_path in evidence:
                        if not (REPO / ev_path).exists():
                            errs.append(f"{n}: evidence path does not exist: {ev_path}")
                if kind == "methodology":
                    use = c.get("use")
                    if (
                        not isinstance(use, list)
                        or not use
                        or not all(isinstance(p, str) and p.strip() for p in use)
                    ):
                        errs.append(
                            f"{n}: news_kind 'methodology' past idea requires non-empty use = [paths]"
                        )
                    else:
                        for use_path in use:
                            if not (REPO / use_path).is_file():
                                errs.append(f"{n}: use path is not a file: {use_path}")
        late = c in cards and STAGES.index(c.get("stage", "idea")) > STAGES.index("review")
        if late and (not c.get("reviewed_by") or c.get("reviewed_by") == c.get("drafted_by")):
            errs.append(
                f"{n}: past review, it needs reviewed_by, by a different agent from drafted_by"
            )
    for c in claims:
        if c["id"].startswith("release-") and c.get("status") not in ("done", "dropped") and c.get("priority") != 1:
            errs.append(f"{c['_path'].name}: a release claim is P1 (priority = 1), always")
    due = release_due(claims)
    if due:
        warn.append(
            f"release due: {len(due[1])} software commit(s) on master since {due[0]} and no live "
            "release claim; open release-<version> at priority 1 (docs/RELEASING.md section 1)"
        )
    busy = [
        c["id"]
        for c in cards
        if not c.get("legacy")
        and c.get("stage") in IN_PROGRESS
        and not (
            c.get("status") == "dropped"
            or (
                c.get("status") == "done"
                and isinstance(c.get("post"), str)
                and bool(c["post"].strip())
                and (REPO / c["post"]).is_file()
            )
        )
    ]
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
    for d, head in (("deltas", DELTA_HEAD), ("flags", FLAG_HEAD)):
        for p, lines, h in heads(d, head):
            if not all(any(line.startswith(k) for line in lines[: len(head) + 2]) for k in head):
                errs.append(f"{d}/{p.name}: the first lines must be {' / '.join(head)}")
            else:
                blank = [k for k in head if not (h.get(k[:-1]) or "").strip()]
                if blank:
                    errs.append(f"{d}/{p.name}: blank required header(s) {' '.join(blank)}")
            dups = head_duplicates(lines, head)
            if dups:
                errs.append(f"{d}/{p.name}: repeated header key(s) {', '.join(dups)}; one value each")
            if d == "deltas" and len(lines) > 40:
                errs.append(f"deltas/{p.name}: {len(lines)} lines, over 40")
            if d == "flags" and "," in (h.get("flags") or ""):
                errs.append(f"flags/{p.name}: `flags:` is space-separated, not comma-separated")
            if d == "flags":
                if "author" in h and not (h.get("author") or "").strip():
                    errs.append(f"flags/{p.name}: blank optional header author: (omit it when unknown)")
                st = h.get("status")
                if st not in ("open", "resolved"):
                    errs.append(f"flags/{p.name}: status {st!r} must be 'open' or 'resolved'")
                elif st == "resolved":
                    rb = (h.get("resolved_by") or "").strip()
                    author = (h.get("author") or "").strip()
                    if author:
                        if not rb or _same_flag_agent(author, rb):
                            errs.append(
                                f"flags/{p.name}: resolved flag needs resolved_by: by a different agent from author:"
                            )
                    elif not rb or rb == h.get("by"):
                        errs.append(
                            f"flags/{p.name}: resolved flag needs resolved_by: by a different agent from by:"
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
            "frontier/incidents",
            "frontier/swarm.toml",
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
            if path == "frontier/swarm.toml":
                if st.startswith("D"):
                    errs.append(f"{path}: deleting it would silently reopen a quiet swarm; edit it instead")
                continue
            if "/incidents/" in path:
                name = path.rsplit("/", 1)[-1]
                receipt = name.startswith("review-") and (ROOT / "incidents" / name[7:]).is_file()
                if st[0] == "D" or (st[0] == "M" and not receipt):
                    errs.append(f"{path}: incident reports are immutable and receipts never deleted ({st})")
                continue
            if "/deltas/" in path or "/flags/" in path:
                if st.startswith("D") or (st.startswith("M") and "/deltas/" in path):
                    errs.append(
                        f"{path}: deltas are append-only and flags are never deleted ({st})"
                    )
                elif "/flags/" in path and st.startswith("M"):
                    rc_old, old_body = git("show", f"{base}:{path}")
                    cur_text = _read_utf8(REPO / path, path)[0] if (REPO / path).exists() else None
                    if rc_old == 0 and cur_text is not None:
                        old_h = _parse_head(old_body.splitlines(), FLAG_HEAD)
                        cur_h = _parse_head(cur_text.splitlines(), FLAG_HEAD)
                        if old_h.get("by") and cur_h.get("by") != old_h.get("by"):
                            errs.append(f"{path}: flag provenance `by:` cannot be rewritten")
                        if (cur_h.get("author") or "") != (old_h.get("author") or ""):
                            errs.append(
                                f"{path}: flag provenance `author:` cannot be rewritten"
                                if old_h.get("author")
                                else f"{path}: flag provenance `author:` cannot be added retroactively"
                            )
                        if old_h.get("invariant") and cur_h.get("invariant") != old_h.get("invariant"):
                            errs.append(f"{path}: flag `invariant:` cannot be rewritten")
                        lost = set(flag_targets(old_h)) - set(flag_targets(cur_h))
                        if lost:
                            errs.append(f"{path}: flag scope `flags:` cannot be narrowed "
                                        f"(removes {' '.join(sorted(lost))}); resolve it instead")
                elif "/deltas/" in path and st.startswith("A"):
                    new_deltas.add(path)
            elif path.endswith(".toml") and st.startswith("D"):
                errs.append(f"{path}: a claim or card is never deleted; drop it with the reason (or merged_into)")
            elif path.endswith(".toml") and st.startswith("M"):
                rc_old, old_body = git("show", f"{base}:{path}")
                old_c = cur_c = None
                if rc_old == 0 and (REPO / path).exists():
                    # An unparseable side is already a named load error above (check fails); compare
                    # only when both parse, so the frozen-field tests never raise a traceback.
                    try:
                        old_c = tomllib.loads(old_body)
                        cur_c = tomllib.loads((REPO / path).read_bytes().decode("utf-8"))
                    except (tomllib.TOMLDecodeError, UnicodeDecodeError, OSError):
                        old_c = cur_c = None
                if old_c is not None and cur_c is not None:
                    if str(old_c.get("stop_test", "")).strip() != str(cur_c.get("stop_test", "")).strip():
                        errs.append(f"{path}: stop_test is frozen once committed (C2)")
                    # Consolidation may narrow or merge release-critical work, never make it vanish.
                    critical = old_c.get("priority") == 1 or old_c.get("kind") == "run" or str(
                        old_c.get("id", "")).startswith("release-")
                    dest = cur_c.get("merged_into")
                    if dest and dest != old_c.get("merged_into"):
                        tp = ROOT / "claims" / f"{dest}.toml"
                        if tp.exists() and _toml_or_empty(tp).get("status") == "dropped":
                            errs.append(f"{path}: merged_into {dest!r} is itself dropped; name the live claim")
                    if (critical and cur_c.get("status") == "dropped"
                            and old_c.get("status") not in ("done", "dropped")
                            and not cur_c.get("merged_into")):
                        errs.append(f"{path}: a release-critical claim is dropped only with merged_into "
                                    "naming the live claim that now carries its obligation")
        # A new delta (committed on this branch or not yet added) records one of the README's
        # outcomes; deltas already on master keep whatever they recorded.
        rc_new, untracked = git("ls-files", "--others", "--exclude-standard", "--", "frontier/deltas")
        new_deltas |= set(untracked.splitlines()) if rc_new == 0 else set()
        for path in sorted(new_deltas):
            if not path.endswith(".md") or path.endswith("README.md") or not (REPO / path).is_file():
                continue
            text = _read_utf8(REPO / path, path)[0]
            oc = _parse_head(text.splitlines(), DELTA_HEAD).get("outcome", "") if text else ""
            if oc and oc not in DELTA_OUTCOMES:
                errs.append(f"{path}: outcome {oc!r} is not one of {' | '.join(DELTA_OUTCOMES)}")
            # A new retain receipt names the obligation as this tree leaves it, so the change
            # that edits a claim cannot retain the text it replaced (SWARM.md, consolidation).
            if text and swarm_mod is not None and hasattr(swarm_mod, "parse_delta"):
                rd = swarm_mod.parse_delta(pathlib.Path(path).name, text)
                card = next((c for c in claims if c.get("id") == rd["claim"]), None)
                if rd.get("retain") and card is not None:
                    want = swarm_mod.fingerprint(card, claims)
                    if rd["retain"] != want:
                        errs.append(
                            f"{path}: Retain obligations names {rd['retain']}, but {rd['claim']}'s "
                            f"obligation fingerprint in this tree is {want}; name the obligation "
                            "this change leaves (`swarm.py consolidation` after the edit)"
                        )
        rc_dead, old_dead = git("show", f"{base}:frontier/dead-ends.tsv")
        if rc_dead == 0:
            cur_dead = {
                "\t".join(r)
                for r in read_tsv_checked("dead-ends.tsv", DEAD_COLS)[0][1:]
                if "\t".join(r).strip()
            }
            for row_line in old_dead.splitlines()[1:]:
                if row_line.strip() and row_line not in cur_dead:
                    errs.append(
                        f"frontier/dead-ends.tsv: existing verdict {row_line.split(chr(9), 1)[0]!r} was removed or rewritten"
                    )
    # 4. the surface's shape (and the dead ends', and the brief markers brief reads)
    errs += read_tsv_checked("surface.tsv", SURFACE_COLS)[1]
    errs += read_tsv_checked("dead-ends.tsv", DEAD_COLS)[1]
    readme, readme_err = _read_utf8(ROOT / "README.md", "README.md")
    if readme_err:
        errs.append(readme_err)
    elif brief_section(readme) is None:
        errs.append("README.md: missing the <!-- brief --> ... <!-- /brief --> markers that brief prints")
    # The shipped-changes ledger: `ledger.py --check`'s schema, prose and duplicate rules, and a
    # row this branch adds for a PR that origin/master has meanwhile also recorded (concurrent
    # peers each adding the same row merge cleanly at different lines; #1775 shipped twice).
    errs += _ledger_check_errors(base)
    # 5. the admission budget and protected files (warnings, using origin/master config)
    # Each snapshot is read on its own, so a broken working-tree config.toml still meets
    # master's protected list, and its error is reported beside everything steps 1-4 found.
    base_cfg = local_cfg = None
    try:
        local_cfg = config()
    except (OSError, ValueError) as exc:
        errs.append(f"invalid frontier configuration: {exc}")
    try:
        base_cfg = config("origin/master") if base else local_cfg
    except (OSError, ValueError) as exc:
        errs.append(f"invalid frontier configuration on origin/master: {exc}")
    if local_cfg is not None:
        errs += [f"frontier/config.toml: {e}"
                 for e in config_field_errors(local_cfg, (ROOT / "limits.toml").exists())]
    n_open = sum(c.get("status") == "open" for c in claims)
    if n_open > max_open_claims(base_cfg or local_cfg or {}):
        warn.append(f"{n_open} open claims, over max_open_claims: leave new ones at status idea")
    if base:
        rc, touched = git("diff", "--name-only", base)
        rc_u, untracked = git("ls-files", "--others", "--exclude-standard")
        changed = (touched.splitlines() if rc == 0 else []) + (
            untracked.splitlines() if rc_u == 0 else []
        )
        protected = list(
            dict.fromkeys(protected_paths(base_cfg or {}) + protected_paths(local_cfg or {}))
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
    readme, err = _read_utf8(ROOT / "README.md", "frontier/README.md")
    text = brief_section(readme) if readme is not None else None
    if text is None:
        return (
            f"## The loop: unavailable ({err or 'frontier/README.md is missing its <!-- brief --> markers'})\n"
            "Read frontier/README.md directly; `frontier.py check` names the defect."
        )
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


def brief(can, rules=False, full=False):
    """Print the loop, Needs Louis, flags, live holds, what can be taken, and recent deltas."""
    print(brief_rule(rules))
    claims, cards = load("claims"), load("blog")
    hold_read = {}
    all_holds = holds(strict=False, status=hold_read)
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
        + ("\n".join(f"- {c['id']}: {c['needs_louis']}" for c in louis) or "- nothing")
    )
    print("\n## Swarm (launch, quiet, runs, incidents)\n" + "\n".join(swarm_lines()))
    print(
        "\n## Sensed first priority (recovery; ahead of routine P1, never over safety or held work)\n"
        + "\n".join(recovery_lines(claims, all_holds, prs, pressure, rel_state, queue_state, can))
    )
    print("\n## Release due (P1)\n" + "\n".join(format_release_completion_lines(rel_state)))
    ws_rows, ws_error, ws_mod = workstation_receipt_rows()
    ws_lines = (
        ws_mod.brief_lines(ws_rows, ws_error, workstation_refusals(ws_rows, ws_mod, queue_state))
        if ws_mod
        else [f"- unknown: {ws_error}"]
    )
    if ws_lines:
        print("\n## Workstation (receipts; `frontier.py workstation` for all)\n" + "\n".join(ws_lines))
    print("\n## Research flow (shadow forecast; read-only, decides nothing)\n"
          + "\n".join(research_flow_lines(queue_state)))
    print(
        "\n## Open flags\n"
        + ("\n".join(f"- {p.name}: {h.get('flags')}" for p, h in flags) or "- none")
    )
    print(
        "\n## Held now (live leases on origin)\n"
        + (
            "\n".join(f"- {k}: malformed ({v['_malformed']}); fails closed, takes no budget slot"
                      if v.get("_malformed") else f"- {k}: {v.get('holder')} until {v.get('expires')}"
                      for k, v in held.items())
            or "- nothing"
        )
    )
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
    rel_crit = rel_state["release_critical_ids"]

    take = [
        c
        for c in claims + cards
        if c.get("status") == "open"
        and c["id"] not in held
        and c["id"] not in pending
        and not is_programme(c)
        and not c.get("needs_louis")
        and (not can or set(c["needs"]) <= can)
        and not any(_flag_matches(h, c["id"], c) for _, h in flags)
    ]
    # `claim` refuses a claim whose owned_paths or mechanisms overlap a live hold
    # (`conflicts`); listing it here sends every reader to a certain refusal.
    path_blocked = []
    for c in list(take):
        hit = conflicts(c["id"], c.get("owned_paths", []), c.get("mechanisms", []), all_holds)
        if hit:
            take.remove(c)
            k, _holder, shared = hit[0]
            path_blocked.append(f"- {c['id']}: shares {', '.join(shared)} with live hold {k}")
    take.sort(
        key=lambda c: (
            eff_p.get(c["id"], c["priority"]),
            0 if c["id"] in rel_crit else 1,
            0 if c["priority"] == 1 else 1,
            tiers.get(c["id"], 9),
            c["priority"],
            c["id"],
        )
    )
    c_over, c_cands = consolidation_state(claims, all_holds, eff_p, pending=pending)
    mod = swarm_module()
    c_lines = mod.consolidation_lines(c_over, c_cands, limit=6) if mod else []
    elevated = bool(c_over) and "ELEVATED" in c_over[0]
    c_title = ("\n## Consolidation: takeable as one bounded contribution "
               "(`claim ID --consolidate` for an idea or blocked claim; frontier/SWARM.md)")
    if elevated:
        print(c_title + " - ELEVATED: after P1 work, take this before discretionary work\n"
              + "\n".join(c_lines))
    print("\n## What you can take (highest priority first)")
    if not hold_read.get("ok", True):
        print("- UNVERIFIED: holds could not be read from origin, so neither the live holds nor "
              "the path conflicts below are known; `claim` decides.")
    if review_lines[0].startswith("- UNAVAILABLE:"):
        print("- Review discovery unavailable: these local suggestions are not a verified queue.")
    for c in take:
        suffix = f", stage {c['stage']}" if "stage" in c else ""
        print(row(c, eff_p.get(c["id"])) + suffix)
    if path_blocked:
        print(
            "\n## Open but blocked by a live hold's paths (`claim` refuses; "
            "take these when the hold releases)\n" + "\n".join(path_blocked)
        )
    if c_lines and not elevated:
        print(c_title + "\n" + "\n".join(c_lines))
    print("\n## Research conditions: material for forming an investigation (advisory; assigns nothing)\n"
          + "\n".join(research_conditions_lines(claims, all_holds, can, flags, compact=not full)))
    other = [c for c in take if c["kind"] in ("explore", "synthesise")]
    if other:
        print(
            f"\n## Or synthesise (about one session in five; explore is a programme above): {', '.join(c['id'] for c in other)}"
        )
    n_dead = max(len(read_tsv_checked("dead-ends.tsv", DEAD_COLS)[0]) - 1, 0)
    print(
        f"\n## Dead ends: {n_dead} in frontier/dead-ends.tsv. Search relevant attempts with "
        "`frontier.py evidence TERM --source dead-ends` before proposing a direction; read their full evidence."
    )
    print("\n## Recent deltas")
    for p, _, h in heads("deltas", DELTA_HEAD)[:6]:
        print(f"- {p.name}: {h.get('claim')}, {h.get('outcome')} ({h.get('by')})")


def programme_lines(claims, all_holds, can, flags, *, details=True):
    """Attraction and saturation evidence for each open programme; never an allocation.

    Shows the live investigations (their questions and held mechanisms), recorded scoped
    failures and recent findings, so a participant can judge whether a materially different
    hypothesis remains. Equivalent mechanisms and paths are refused at acquisition.
    """
    out = []
    progs = [c for c in claims if is_programme(c) and c.get("status") == "open"]
    live_inv = {k: v for k, (_, v) in all_holds.items()
                if live(v) and not v.get("_malformed") and split_investigation(k)}
    for p in sorted(progs, key=lambda c: (c.get("priority", 9), c["id"])):
        pid = p["id"]
        blocked = ("needs Louis" if p.get("needs_louis")
                   else "open flag" if any(_flag_matches(h, pid, p) for _, h in flags)
                   else "needs " + ",".join(sorted(set(p.get("needs", [])) - can))
                   if can and not set(p.get("needs", [])) <= can else "")
        inv = {k: v for k, v in live_inv.items() if pid in (v.get("programmes") or [])}
        failures, deltas = _programme_history(pid)
        out.append(f"- {pid} (P{p.get('priority')}): {len(inv)} live investigation(s), "
                   f"{len(failures)} scoped failure(s), {len(deltas)} delta(s)"
                   + (f" [{blocked}]" if blocked else ""))
        for k, v in sorted(inv.items()):
            if not details:
                out.append(f"  - {k}: mechanisms {', '.join(v.get('mechanisms') or [])}")
                continue
            q = str(v.get("question", ""))
            out.append(f"  - {k}: {v.get('holder')} until {v.get('expires')}; "
                       f"mechanisms {', '.join(v.get('mechanisms') or [])}"
                       + (f"; {q[:140]}{'...' if len(q) > 140 else ''}" if q else ""))
            if v.get("checkpoint"):
                out.append(f"    checkpoint origin/{v['checkpoint']}: provisional record, readable now")
            if v.get("draws_on"):
                out.append(f"    draws on {', '.join(v['draws_on'][:4])}")
        for path, h in deltas[:2]:
            out.append(f"  - recent: {path.name} ({h.get('claim')}, {h.get('outcome')})")
    if not progs:
        return ["- programmes: none"]
    if not details:
        out.append("Expand questions, checkpoint refs and dependencies with `frontier.py conditions` "
                   "or `brief --full`; all held mechanism IDs remain visible above.")
    out.append("Enter with `claim PROGRAMME --investigation SLUG --mechanism NARROW-ID "
               "--question '...'` [--draws-on REF] [--path P] [--across OTHER]; `explore` takes "
               "a question outside every category. Composing with other material is `--draws-on` "
               "(a claim, investigation, path or SHA:path; owns nothing, admits nothing); only "
               "`--path`/`--across` take write surfaces. A held mechanism or path is refused and a "
               "scoped failure invites only a changed mechanism; the live-hold budget, not a "
               "quota, bounds concurrency.")
    return out


def claim(cid, by, hours, consolidate=False):
    """Acquire a hold on `cid`, atomically, on origin.

    With `consolidate`, an idea or blocked claim may also be held, exclusively, for one bounded
    consolidation decision (retain, narrow, merge, defer or drop; frontier/SWARM.md).
    """
    hours = lifetime(hours)
    _fetch_master(strict=True)
    state, quiet_at, words = rest_state()
    if state in ("quiet", "drain"):
        sys.exit(f"not acquired: {words}")
    c = item(cid, fetch=False)
    if is_programme(c) and not consolidate:
        sys.exit(f"{cid} is a research programme: a non-exclusive entry point, never held itself. "
                 f"Acquire a distinct bounded investigation in it: `claim {cid} --investigation SLUG "
                 "--mechanism NARROW-ID --question '...'` (frontier/CAPABILITIES.md)")
    allowed = ("open", "idea", "blocked") if consolidate else ("open",)
    if c.get("status") not in allowed:
        sys.exit(f"{cid} is {c.get('status')}, not {' or '.join(allowed)}"
                 + ("" if consolidate else " (a consolidation decision takes --consolidate)"))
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
            mine_prs = sorted(
                (pr for pr in prs if claim_header(pr.get("body")) == cid),
                key=lambda pr: pr["number"],
            )
            if not consolidate or c.get("status") == "open":
                hint = (" (integrate it with `take-review`" + ("" if c.get("status") == "open"
                        else f", or admit it first with `claim {cid} --consolidate`") + ")")
                sys.exit(f"{cid} already has a pending PR; finish it before starting again{hint}")
            # Admission of an unadmitted claim is the dependency its pending implementation
            # PR waits on; it owns no paths. A pending consolidation PR is not duplicated.
            card_path = trunk_card_path(cid)
            for pr in mine_prs:
                paths = pr_paths(pr["number"], pr["head"]["sha"])
                if paths is None or card_path is None or consolidation_shaped(cid, paths, card_path):
                    detail = (" (exact diff unreadable)" if paths is None
                              else " (trunk card location unreadable)" if card_path is None else "")
                    sys.exit(f"{cid} already has a pending consolidation PR #{pr['number']}"
                             + detail
                             + f"; integrate it with `take-review {cid} --pr {pr['number']} "
                             f"--head {pr['head']['sha']}`")
            print(f"note: pending PR(s) {', '.join('#' + str(pr['number']) for pr in mine_prs)} "
                  f"wait on this admission decision")
    admission = admission_snapshot()
    all_holds = holds()
    if any(live(v) for _, v in all_holds.values()):
        all_holds = reconcile_integrations(all_holds, fetch_master=False)
    if sum(budgeted(v) for _, v in all_holds.values()) >= reservation_limit():
        sys.exit(
            "refused: the live-hold budget is full (max_live_holds); take nothing, or help finish something held"
        )
    sha, lease = all_holds.get(cid, (None, None))
    if lease and lease.get("_malformed"):
        sys.exit(f"refused: hold/{cid} is malformed ({lease['_malformed']}); it fails closed "
                 "until a well-formed lease replaces it (frontier/README.md)")
    if lease and live(lease):
        sys.exit(f"refused: {cid} is held by {_holder_words(lease)} until {lease['expires']}; "
                 "you do not hold it")
    paths = [] if consolidate else list(c.get("owned_paths", []) or [])
    hit = conflicts(cid, paths, [] if consolidate else c.get("mechanisms", []), all_holds)
    if hit:
        k, holder, shared = hit[0]
        sys.exit(f"refused: {cid} would share {shared} with {k}, held by {holder}")
    instance = checkout_instance()
    if instance is None:
        sys.exit("refused: this checkout's instance identity cannot be recorded; no lease was written")
    t = now()
    new = {
        "id": cid,
        "holder": by,
        "instance": instance,
        "session": secrets.token_hex(6),
        "claimed_at": t.isoformat(),
        "expires": clip_to_quiet(t + dt.timedelta(hours=hours), quiet_at).isoformat(),
        "owned_paths": paths,
        "mechanisms": c.get("mechanisms", []),
        "base": git("rev-parse", "origin/master")[1],
        "released": False,
    }
    if consolidate:  # edits a claim file only: it owns no paths and no mechanism
        new.update(purpose="consolidation", owned_paths=[], mechanisms=[])
    ok, out = write_lease(cid, new, sha, sha, admission)
    if not ok:
        sys.exit(f"not acquired (someone else moved hold/{cid} first, or the push failed):\n{out}")
    print(f"acquired {cid} until {new['expires']}; your session is {new['session']}")
    if words:
        print(words)
    print(f"keep it: `verify`, `renew` and `release` need --session {new['session']}")
    if c.get("premises"):
        print(f"premises to re-read first: {', '.join(c['premises'])}")


def claim_investigation(prog_id, slug, by, hours, *, mechanisms, paths=(), across=(), question="",
                        draws_on=(), checkpoint=None, queue_row=None):
    """Atomically acquire one bounded investigation `<prog_id>--<slug>` (see is_programme).

    Distinct investigations share no lock but the admission epoch, so losing an epoch race to
    a different investigation is retried from fresh state; a real conflict is never retried.
    `draws_on` records pinned provenance only (resolve_draw); `checkpoint` names the durable
    branch holding the investigation's record (default: this checkout's work branch).
    """
    hours = lifetime(hours)
    if not _SLUG_RE.fullmatch(slug or ""):
        sys.exit(f"investigation slug {slug!r} must be 1-40 lowercase letters, digits or single '-'")
    cid = f"{prog_id}{INVESTIGATION_SEP}{slug}"
    question = " ".join((question or "").split())
    if not question:
        sys.exit("state the investigation's bounded question with --question; it is recorded on the lease")
    mechanisms = list(dict.fromkeys(m.strip() for m in mechanisms or [] if m.strip()))
    if not mechanisms:
        sys.exit("name the investigation's conflicting mechanism(s) with --mechanism, as narrowly as honest")
    _fetch_master(strict=True)
    state, quiet_at, words = rest_state()
    if state in ("quiet", "drain"):
        sys.exit(f"not acquired: {words}")
    pids = list(dict.fromkeys([prog_id, *across]))
    progs = []
    for pid in pids:
        p = item(pid, fetch=False, required=False)
        if not is_programme(p):
            sys.exit(f"{pid} is not a research programme (`programme = true`); claim it ordinarily")
        if p.get("status") != "open":
            sys.exit(f"programme {pid} is {p.get('status')}, not open")
        if p.get("needs_louis"):
            sys.exit(f"programme {pid} needs Louis: {p['needs_louis']}")
        if open_flags(pid, claim_data=p, fetch=False, strict=True):
            sys.exit(f"programme {pid} has an open flag; resolve it first")
        progs.append(p)
    claimed = {c.get("id") for c in load("claims")} | set(pids)
    for m in mechanisms:
        if not _MECHANISM_RE.fullmatch(m):
            sys.exit(f"mechanism {m!r} must be lowercase letters, digits, ':', '.', '_' or '-'")
        if m in claimed:
            sys.exit(f"mechanism {m!r} names a whole claim or programme; name the conflicting "
                     "mechanism itself (a broad reservation is not bypassed by renaming it)")
    owned, why = investigation_scope(progs, slug, paths, queue_row=queue_row[0] if queue_row else None)
    if owned is None:
        sys.exit(f"refused: {why}")
    grant = {}
    if queue_row is not None:
        # Completion, not a new obligation: no claim is opened and max_open_claims is not read.
        grant = queue_row_grant(cid, *queue_row, claims=load("claims"))
        hours = min(hours, QUEUE_ROW_MAX_HOURS)
    if checkpoint is not None and _checkpoint_error(checkpoint):
        sys.exit(f"refused: {_checkpoint_error(checkpoint)}")
    checkpoint = checkpoint or current_branch()
    draws = []
    if draws_on:
        known = holds()
        for ref in dict.fromkeys(r.strip() for r in draws_on if r.strip()):
            got = resolve_draw(ref, claimed, known)
            if got is None:
                sys.exit(f"refused: --draws-on {ref!r} names nothing on origin: give a claim or "
                         "programme id, an investigation id, a path on origin/master or SHA:path")
            draws.append(got)
    dead = _dead_end_ids("origin/master")
    if cid in dead:
        sys.exit(f"refused: {cid} has a terminal verdict in dead-ends.tsv; a distinct rescue is a "
                 "new investigation with a changed substantive mechanism")
    if open_flags(cid, claim_data={"owned_paths": owned}, fetch=False, strict=True):
        sys.exit(f"{cid} has an open flag on its id or paths; resolve it first")
    carried = []
    if github_repository():
        prs, error = read_open_prs()
        lines, pending = review_projection([], prs, error)
        if lines[0].startswith("- UNAVAILABLE:"):
            sys.exit("cannot verify pending work before acquisition")
        carried = [pr["number"] for pr in prs if claim_header(pr.get("body")) == cid]
    instance = checkout_instance()
    if instance is None:
        sys.exit("refused: this checkout's instance identity cannot be recorded; no lease was written")
    for attempt in range(INVESTIGATION_ATTEMPTS):
        admission = admission_snapshot()
        all_holds = holds()
        if any(live(v) for _, v in all_holds.values()):
            all_holds = reconcile_integrations(all_holds, fetch_master=False)
        if sum(budgeted(v) for _, v in all_holds.values()) >= reservation_limit():
            sys.exit("refused: the live-hold budget is full (max_live_holds); take nothing, "
                     "or help finish something held")
        sha, lease = all_holds.get(cid, (None, None))
        if lease and lease.get("_malformed"):
            sys.exit(f"refused: hold/{cid} is malformed ({lease['_malformed']}); it fails closed")
        if lease and live(lease):
            sys.exit(f"refused: investigation {cid} is held by {_holder_words(lease)} until "
                     f"{lease['expires']}; choose a distinct investigation")
        hit = conflicts(cid, owned, mechanisms, all_holds)
        if hit:
            k, holder, shared = hit[0]
            sys.exit(f"refused: {cid} would share {shared} with live hold {k}, held by {holder}; "
                     "choose a materially different mechanism or path")
        # A terminal investigation's released lease still names its mechanisms: renaming the
        # slug does not reopen the same mechanism (a rescue changes it).
        for k, (_, v) in all_holds.items():
            held = v.get("mechanisms") if isinstance(v.get("mechanisms"), list) else []
            same = set(mechanisms) & set(held) if k in dead else set()
            if same and split_investigation(k):
                sys.exit(f"refused: mechanism {', '.join(sorted(same))} ended with a terminal "
                         f"verdict as {k}; a rescue names a changed substantive mechanism")
        t = now()
        new = {
            "id": cid,
            "holder": by,
            "instance": instance,
            "session": secrets.token_hex(6),
            "claimed_at": t.isoformat(),
            "expires": clip_to_quiet(min([t + dt.timedelta(hours=hours)]
                                         + ([queue_grant_bound(grant)] if grant else [])),
                                     quiet_at).isoformat(),
            "owned_paths": owned,
            "mechanisms": mechanisms,
            "programmes": pids,
            "question": question,
            **({"draws_on": draws} if draws else {}),
            **({"checkpoint": checkpoint} if checkpoint else {}),
            **grant,
            "base": git("rev-parse", "origin/master")[1],
            "released": False,
        }
        ok, out = write_lease(cid, new, sha, sha, admission)
        if ok:
            break
        # Lost to someone: if it was this investigation, the loss is final; if it was only
        # the shared epoch (another acquisition), re-decide from fresh state.
        _, again = holds().get(cid, (None, None))
        if again and live(again):
            sys.exit(f"not acquired: {cid} was acquired by {_holder_words(again)} first")
        time.sleep(0.05 + secrets.randbelow(400) / 1000 * (attempt + 1))
    else:
        sys.exit(f"not acquired after {INVESTIGATION_ATTEMPTS} admission races; refresh and retry:\n{out}")
    print(f"acquired investigation {cid} until {new['expires']}; your session is {new['session']}")
    if words:
        print(words)
    print(f"keep it: `verify`, `renew` and `release` need --session {new['session']}")
    print(f"owns paths: {', '.join(owned)}; mechanisms: {', '.join(mechanisms)}")
    if grant:
        print(_queue_row_words(grant))
    if draws:
        print(f"draws on (provenance only; owns and admits nothing): {', '.join(draws)}")
    print(f"checkpoint: origin/{checkpoint} (push your record there; others may read it now)"
          if checkpoint else "checkpoint: none recorded (`renew --checkpoint BRANCH` names one)")
    if carried:
        print(f"note: open PR(s) {', '.join('#' + str(n) for n in carried)} declare this "
              "investigation; you now carry them")
    try:
        similar = question_overlaps(cid, mechanisms, question, holds())
    except Exception as e:  # advisory: never turn a granted hold into a failure
        similar = []
        print(f"similar live investigations: unknown ({e}); read `holds` before working")
    if similar:
        print("similar live investigation(s); read their questions now. If yours asks the same "
              f"bounded question, `release {cid} --session {new['session']}` and choose "
              "different work (a different slug or mechanism id is not a different question):")
        for score, k, v in similar:
            print(f"  - {k} ({_holder_words(v)}, since {str(v.get('claimed_at', '?'))[:19]}, "
                  f"similarity {score:.2f}): {' '.join(str(v.get('question') or '').split())[:240]}")
    for pid, p in zip(pids, progs):
        failures, _ = _programme_history(pid)
        if failures:
            print(f"scoped failures in {pid} (read before spending): "
                  + "; ".join(f"{r[0]} {r[1]}" for r in failures[-5:]))
        if p.get("premises"):
            print(f"{pid} premises to re-read first: {', '.join(p['premises'])}")


def _queue_row_words(grant):
    return (f"queue row granted: one row for {grant['queue_row']} at {grant['queue_pin'][:12]} "
            f"(PR #{grant['queue_pr']}, review {grant['queue_review']}; registered by "
            f"{grant['queue_registration']}); you own only that append for at most "
            f"{QUEUE_ROW_MAX_HOURS:g} h. Reconcile behind release work and set the ready signal "
            "through its ordinary checks; no claim is opened and no ordinary admission is needed")


def _queue_row_options(parser):
    parser.add_argument("--queue-row", dest="queue_row", default=None, metavar="RECIPE",
                        help="an investigation's one append behind release work for its "
                             "registered recipe (with --pin, --pr, --review)")
    parser.add_argument("--pin", default=None, help="the reviewed 40-character commit to run")
    parser.add_argument("--pr", dest="pr", type=int, default=None,
                        help="the pull request whose head is the pin")
    parser.add_argument("--review", type=int, default=None,
                        help="the exact-head review id at the pin")


def renew_with_queue_row(cid, lease, updated, row, all_holds, quiet_at):
    """An investigation's live lease takes its one completion row (the uninterrupted case).

    The same grant as `claim --investigation ... --queue-row`; the recipe key joins
    the lease only when no conflicting live hold owns it, and the expiry is capped.
    """
    if not split_investigation(cid) or "programmes" not in lease:
        sys.exit("usage: --queue-row widens an investigation's lease only")
    if lease.get("phase") in ("integration", "parked"):
        sys.exit("not renewed: a lease in integration takes no queue row")
    if lease.get("queue_row") and lease.get("queue_row") != row[0]:
        sys.exit(f"not renewed: this lease's row is {lease['queue_row']}; one row per grant")
    if lease.get("queue_row") and tuple(lease.get(k) for k in QUEUE_ROW_LEASE_KEYS[:4]) != row:
        sys.exit("not renewed: a completion grant cannot change its pin, PR or review")
    _fetch_master(strict=True)
    for pid in lease.get("programmes") or []:
        p = item(pid, fetch=False, required=False)
        if not is_programme(p) or p.get("status") != "open" or p.get("needs_louis"):
            sys.exit(f"not renewed: programme {pid} is not an open, unreserved programme")
        if open_flags(pid, claim_data=p, fetch=False, strict=True):
            sys.exit(f"not renewed: programme {pid} has an open flag")
    if open_flags(cid, claim_data={"owned_paths": [*lease.get("owned_paths", []), QUEUE_PATH, queue_key(row[0])]},
                  fetch=False, strict=True):
        sys.exit(f"not renewed: {cid} has an open flag")
    if cid in _dead_end_ids("origin/master"):
        sys.exit(f"not renewed: {cid} has a terminal verdict")
    grant = queue_row_grant(cid, *row, claims=load("claims"))
    if lease.get("queue_row") == row[0] and lease.get("queue_granted_at"):
        grant["queue_granted_at"] = lease["queue_granted_at"]  # asking again never restarts it
    # Migrate a legacy whole-file grant only after revalidating the same tuple.
    owned = list(dict.fromkeys([*(lease.get("owned_paths") or []), queue_key(row[0])]))
    owned = [p for p in owned if p != QUEUE_PATH]
    hit = conflicts(cid, owned, lease.get("mechanisms", []), all_holds)
    if hit:
        k, holder, shared = hit[0]
        sys.exit(f"not renewed: {QUEUE_PATH} is owned by live hold {k} (held by {holder})")
    cap = clip_to_quiet(queue_grant_bound(grant), quiet_at)
    expires = min(dt.datetime.fromisoformat(updated["expires"]), cap)
    print(_queue_row_words(grant))
    return {**updated, **grant, "owned_paths": owned, "expires": expires.isoformat()}


def mine(cid, session, all_holds=None):
    """(sha, lease) if `session` holds `cid` live; exit otherwise."""
    src = holds() if all_holds is None else all_holds
    sha, lease = src.get(cid, (None, None))
    if not lease or lease.get("session") != session:
        sys.exit(f"{cid} is not held by session {session}")
    if lease.get("_malformed"):
        sys.exit(f"{cid}'s hold is malformed ({lease['_malformed']}); re-claim after repair")
    _same_instance_or_exit(lease, f"{cid} session {session}")
    if lease.get("released"):
        sys.exit(
            f"{cid}'s hold by {session} was already released: re-claim it before any consequential action"
        )
    if not live(lease) or lease.get("phase") == "parked" or (
        dt.datetime.fromisoformat(lease["expires"]) <= now()
    ):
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
            p = v.get("phase") or "work"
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


_STATUS_LINE = re.compile(r"""(?m)^(status[ \t]*=[ \t]*)("[^"\n]*"|'[^'\n]*')([ \t]*(?:#[^\n]*)?)$""")
_PR_LINE = re.compile(r"""(?m)^(pr[ \t]*=[ \t]*)(\d+)([ \t]*(?:#[^\n]*)?)$""")


def _nonempty(value):
    """Require a non-blank CLI string option value."""
    if not value or not value.strip():
        raise argparse.ArgumentTypeError("must not be blank")
    return value


def set_pr_text(text, pr, name="card"):
    """Rewrite or insert a card's top-level `pr`, keeping any inline comment.

    Exactly one key (`pr`) changes or is added: the result must parse, carry the new
    integer `pr`, and equal the original in every other key, or nothing is written.
    """
    if type(pr) is not int or pr < 0:
        sys.exit(f"not marked: pr must be a non-negative integer, not {pr!r}")
    try:
        before = tomllib.loads(text)
    except tomllib.TOMLDecodeError as exc:
        sys.exit(f"not marked: {name} is not valid TOML ({exc})")
    if "pr" in before:
        for m in _PR_LINE.finditer(text):
            new = text[: m.start()] + f"{m[1]}{pr}{m[3]}" + text[m.end():]
            try:
                after = tomllib.loads(new)
            except tomllib.TOMLDecodeError:
                continue
            if after.get("pr") == pr and {k: v for k, v in after.items() if k != "pr"} == {
                k: v for k, v in before.items() if k != "pr"
            }:
                return new
        sys.exit(f"not marked: no single top-level pr line found in {name}")
    for m in _STATUS_LINE.finditer(text):
        new = text[: m.end()] + f"\npr = {pr}" + text[m.end():]
        try:
            after = tomllib.loads(new)
        except tomllib.TOMLDecodeError:
            continue
        if after.get("pr") == pr and {k: v for k, v in after.items() if k != "pr"} == before:
            return new
    sys.exit(f"not marked: could not insert top-level pr in {name}")


def set_status_text(text, status, name="card", *, pr=None):
    """Rewrite a card's top-level `status` (and optionally `pr`), keeping quoting and inline comments.

    Only `status` (and `pr` when supplied) changes: the result must parse, carry the new
    values and equal the original in every other key, or nothing is written (`mark` never
    exits 0 unchanged).
    """
    try:
        before = tomllib.loads(text)
    except tomllib.TOMLDecodeError as exc:
        sys.exit(f"not marked: {name} is not valid TOML ({exc})")
    if "status" not in before:
        sys.exit(f"not marked: {name} has no top-level status")
    for m in _STATUS_LINE.finditer(text):
        new = text[: m.start()] + f'{m[1]}"{status}"{m[3]}' + text[m.end():]
        try:
            after = tomllib.loads(new)
        except tomllib.TOMLDecodeError:
            continue
        if after.get("status") == status and {k: v for k, v in after.items() if k != "status"} == {
            k: v for k, v in before.items() if k != "status"
        }:
            return set_pr_text(new, pr, name) if pr is not None else new
    sys.exit(f"not marked: no single top-level status line found in {name}")


def _build_parser():
    """Build the CLI argument parser for frontier.py."""
    parser = argparse.ArgumentParser(
        prog="frontier.py",
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
        allow_abbrev=False,
    )
    sub = parser.add_subparsers(dest="cmd", metavar="COMMAND")

    def add_cmd(name, help_text):
        return sub.add_parser(name, help=help_text, allow_abbrev=False)

    p_brief = add_cmd("brief", "print the frontier state (and loop rule when changed)")
    p_brief.add_argument("--can", default="", help="comma-separated capabilities")
    p_brief.add_argument("--rules", action="store_true", help="print the full loop rule")

    p_brief.add_argument("--full", action="store_true", help="expand live investigation questions and provenance")

    p_status = add_cmd("status", "rewrite compact frontier/STATUS.md from files and open PRs")
    p_status.add_argument("--full", action="store_true", help="include full historical ledgers and closed IDs")

    p_evidence = add_cmd("evidence", "search pinned research records without loading archives")
    p_evidence.add_argument("terms", nargs="+", type=_nonempty, help="literal terms; AND on the same line")
    p_evidence.add_argument("--source", choices=["all", *EVIDENCE_PATHS], default="all")
    p_evidence.add_argument("--limit", type=int, default=12, help="maximum displayed matches (default 12)")
    p_evidence.add_argument("--ref", default="origin/master", help="existing local ref or commit; no fetch")

    p_check = add_cmd("check", "validate the frontier's files")
    p_check.add_argument("--pr-event", default=None, help="GitHub pull_request event JSON path")

    add_cmd("news", "list unposted default/experimental ledger changes")
    p_ws = add_cmd("workstation", "whole-queue exact-pin ledger, ready-tag plan, supply")
    p_ws.add_argument("--retire-check", metavar="RECIPE@SHA", nargs="+",
                      help="read-only exact retirement prerequisites for one batch")
    add_cmd("holds", "list the holds on origin")

    p_claim = add_cmd("claim", "acquire a hold, atomically, on origin")
    p_claim.add_argument("id", help="claim or blog card id")
    p_claim.add_argument("--by", required=True, type=_nonempty, help="agent kind claiming the hold")
    p_claim.add_argument("--hours", default="8", help="lease duration in hours (0.1..24)")
    p_claim.add_argument("--consolidate", action="store_true", help="hold an idea/blocked claim for consolidation")
    p_claim.add_argument("--investigation", default=None,
                         help="acquire this distinct investigation slug inside research programme ID")
    p_claim.add_argument("--mechanism", action="append", default=[],
                         help="an investigation's narrow conflicting mechanism (repeatable)")
    p_claim.add_argument("--path", action="append", default=[],
                         help="an extra path inside a programme root or shared path (repeatable)")
    p_claim.add_argument("--across", action="append", default=[],
                         help="another programme this investigation also enters (repeatable)")
    p_claim.add_argument("--question", default="", help="the investigation's bounded question")
    p_claim.add_argument("--draws-on", dest="draws_on", action="append", default=[],
                         help="material composed with, recorded with an exact pin; owns nothing (repeatable)")
    p_claim.add_argument("--checkpoint", default=None,
                         help="durable branch holding the investigation's record (default: current branch)")
    _queue_row_options(p_claim)

    p_cond = add_cmd("conditions", "the research conditions surface (advisory; assigns nothing)")
    p_cond.add_argument("--all", action="store_true", help="every encounter, not a rotated selection")
    p_cond.add_argument("--seed", default=None, help="rotation seed (default: this checkout's instance)")
    p_cond.add_argument("--can", default="", help="comma-separated capabilities")

    p_tr = add_cmd("take-review", "transfer a submitted reservation into integration")
    p_tr.add_argument("id", help="claim or blog card id")
    p_tr.add_argument("--pr", required=True, type=int, help="pull request number")
    p_tr.add_argument("--head", required=True, type=_nonempty, help="exact 40-char PR head SHA")
    p_tr.add_argument("--by", required=True, type=_nonempty, help="integrating agent kind")
    p_tr.add_argument("--hours", default="8", help="lease duration in hours (0.1..24)")
    p_tr.add_argument("--recover", action="store_true", help="recover an orphaned undeclared PR")
    p_tr.add_argument("--post-merge-owner-step", action="store_true",
                      help="acknowledge a head-card-only needs_louis as a step for after the merge")

    p_yr = add_cmd("yield-review", "park an unfinished integration")
    p_yr.add_argument("id", help="claim or blog card id")
    p_yr.add_argument("--session", required=True, type=_nonempty, help="active integration session id")

    for name, help_text in (
        ("finish-review", "recover/release a verified merged reservation"),
        ("cancel-review", "release a verified closed-unmerged reservation"),
    ):
        p_fr = add_cmd(name, help_text)
        p_fr.add_argument("id", help="claim or blog card id")
        p_fr.add_argument("--pr", required=True, type=int, help="pull request number")
        p_fr.add_argument("--head", required=True, type=_nonempty, help="exact 40-char PR head SHA")
        if name == "finish-review":
            p_fr.add_argument("--session", default=None, type=_nonempty,
                              help="integration holder's session: attests a moved-head merge of an open claim")

    p_rs = add_cmd("release-stranded",
                   "independent recovery of a stranded terminal reservation (exact-tip CAS)")
    p_rs.add_argument("id", help="claim or blog card id")
    p_rs.add_argument("--tip", required=True, type=_nonempty, help="exact observed hold tip SHA")
    p_rs.add_argument("--pr", required=True, type=int, help="the reservation's merged PR")
    p_rs.add_argument("--head", required=True, type=_nonempty, help="exact merged PR head SHA")
    p_rs.add_argument("--incident", required=True, type=_nonempty,
                      help="published stale-hold incident name binding hold, tip and instance")
    p_rs.add_argument("--reason", required=True, type=_nonempty, help="why the holder cannot act")

    p_arrive = add_cmd("arrive", "opt in to observational presence")
    p_arrive.add_argument("--as", dest="as_family", required=True, type=_nonempty, help="participant family")
    p_arrive.add_argument("--can", default="", help="comma-separated capabilities")
    p_arrive.add_argument("--state", default="idle", help="initial presence state")

    p_touch = add_cmd("touch", "refresh observational presence (throttled)")
    p_touch.add_argument("--state", default=None, help="presence state")
    p_touch.add_argument("--claim", default=None, help="active claim id")
    p_touch.add_argument("--can", default="", help="comma-separated capabilities")
    p_touch.add_argument("--force", action="store_true", help="bypass throttle")

    add_cmd("depart", "publish a final departed presence record")
    add_cmd("population", "observed instances, apart from reservations")

    add_cmd("instance", "print this checkout's participant instance (a review's `Reviewer instance:`)")
    p_verify = add_cmd("verify", "exit 0 iff session holds id live and no open flag names it")
    p_verify.add_argument("id", help="claim or blog card id")
    p_verify.add_argument("--session", required=True, type=_nonempty, help="active lease session id")

    p_renew = add_cmd("renew", "extend your hold")
    p_renew.add_argument("id", help="claim or blog card id")
    p_renew.add_argument("--session", required=True, type=_nonempty, help="active lease session id")
    p_renew.add_argument("--hours", default="8", help="new lease duration in hours (0.1..24)")
    p_renew.add_argument("--question", default=None,
                         help="an investigation's reformulated question (history stays on the hold ref)")
    p_renew.add_argument("--checkpoint", default=None, help="an investigation's checkpoint branch")
    _queue_row_options(p_renew)

    p_release = add_cmd("release", "end your hold (after your PR has merged)")
    p_release.add_argument("id", help="claim or blog card id")
    p_release.add_argument("--session", required=True, type=_nonempty, help="active lease session id")

    p_mark = add_cmd("mark", "edit a claim's state (and optional pr) locally")
    p_mark.add_argument("id", help="claim or blog card id")
    p_mark.add_argument("--status", required=True, choices=sorted(STATES), help="new status")
    p_mark.add_argument("--pr", type=int, default=None, help="PR number to record on the card")

    return parser


def main(argv):
    """Dispatch a subcommand."""
    parser = _build_parser()
    raw_args = list(argv[1:]) if len(argv) > 1 else ["brief"]
    args = parser.parse_args(raw_args)
    cmd = args.cmd
    can = [c for c in (getattr(args, "can", "") or "").split(",") if c]
    if cmd == "brief":
        presence_checkpoint(caps=can or None)
        brief(set(can), rules=args.rules, full=args.full)
    elif cmd == "conditions":
        _fetch_master(strict=False)
        print("\n".join(research_conditions_lines(
            load("claims"), holds(strict=False), set(can), open_flags(fetch=False, strict=False),
            full=args.all, seed=args.seed)))
    elif cmd == "evidence":
        if args.limit < 1:
            parser.error("--limit must be positive")
        return evidence_lookup(args.terms, args.source, args.limit, args.ref)
    elif cmd == "status":
        (ROOT / "STATUS.md").write_text(render(full=args.full))
        print("wrote frontier/STATUS.md")
    elif cmd == "check":
        return check(args.pr_event)
    elif cmd == "news":
        return news()
    elif cmd == "workstation":
        return retirement_checks(args.retire_check) if args.retire_check else workstation_report()
    elif cmd == "holds":
        all_holds = holds()
        for k, (sha, v) in sorted(all_holds.items()):
            state = (f"malformed ({v['_malformed']})" if v.get("_malformed")
                     else "live" if live(v) else ("released" if v.get("released") else "expired"))
            if state == "live" and v.get("phase") in ("integration", "parked"):
                exp = _parse_aware(v.get("expires"))
                lapsed = v.get("phase") == "integration" and (exp is None or exp <= now())
                state = f"live {v['phase']}" + (" (holder lapsed; reservation retained)" if lapsed else "")
            print(
                f"{k}: {state}, {v.get('holder')} (session {v.get('session')}) until {v.get('expires')} [{sha[:8]}]"
            )
        _fetch_master(strict=False)
        stranded = stranded_lines(all_holds)
        if stranded:
            print("\nTerminal reservations (finish-review or release-stranded; never an acquisition):")
            print("\n".join(stranded))
    elif cmd == "claim":
        if args.investigation is not None:
            if args.consolidate:
                sys.exit("usage: --consolidate decides a claim card, not an investigation")
            claim_investigation(args.id, args.investigation, args.by, args.hours,
                                mechanisms=args.mechanism, paths=args.path,
                                across=args.across, question=args.question,
                                draws_on=args.draws_on, checkpoint=args.checkpoint,
                                queue_row=_queue_row_args(args))
            presence_checkpoint("active", f"{args.id}{INVESTIGATION_SEP}{args.investigation}")
            return 0
        if (args.mechanism or args.path or args.across or args.question or args.draws_on
                or args.checkpoint or args.queue_row or args.pin or args.pr or args.review):
            sys.exit("usage: --mechanism, --path, --across, --question, --draws-on, "
                     "--checkpoint and --queue-row need --investigation")
        claim(args.id, args.by, args.hours, consolidate=args.consolidate)
        presence_checkpoint("active", args.id)
    elif cmd == "take-review":
        take_review(args.id, args.pr, args.head, args.by, args.hours, recover=args.recover,
                    post_merge_owner_step=args.post_merge_owner_step)
        presence_checkpoint("integrating", args.id)
    elif cmd == "yield-review":
        yield_review(args.id, args.session)
        presence_checkpoint(ended=args.id)
    elif cmd in ("finish-review", "cancel-review"):
        finish_review(args.id, args.pr, args.head, cancelled=cmd == "cancel-review",
                      session=getattr(args, "session", None))
        presence_checkpoint(ended=args.id)
    elif cmd == "release-stranded":
        release_stranded(args.id, args.tip, args.pr, args.head, args.incident, args.reason)
    elif cmd == "arrive":
        try:
            rec, (ok, msg) = presence_arrive(args.as_family, can, args.state)
        except ValueError as exc:
            sys.exit(f"not arrived: {exc}")
        if not ok:
            print(f"presence not published ({msg}); claim work is unaffected", file=sys.stderr)
            return 1
        print(f"present as {rec['participant']}/{rec['instance']} ({rec['state']}); "
              "refreshed at checkpoints, `depart` when leaving")
    elif cmd == "touch":
        ok, msg = presence_touch(args.state, args.claim, can or None, force=args.force)
        print("presence refreshed" if ok else f"presence not refreshed: {msg}")
        return 0 if ok or msg == "throttled" else 1
    elif cmd == "depart":
        ok, msg = presence_depart()
        print("departed" if ok else f"departure not published: {msg} (local instance forgotten)")
        return 0 if ok else 1
    elif cmd == "population":
        print("\n".join(presence_population(holds(strict=False))))
    elif cmd == "instance":
        inst = checkout_instance()
        if not inst:
            sys.exit("this checkout's instance cannot be read or minted")
        print(inst)
    elif cmd == "verify":
        cid = args.id
        rest, _, words = rest_state()
        if rest == "quiet":
            sys.exit(f"{cid}: not verified. {words} (no merge, tag or queue entry now)")
        all_holds = holds()
        _, lease = mine(cid, args.session, all_holds)
        if lease.get("phase") == "integration":
            check_review_pr(cid, lease["pr"], lease["pr_head"])
        hit = conflicts(cid, lease.get("owned_paths", []), lease.get("mechanisms", []), all_holds)
        if hit:
            k, holder, shared = hit[0]
            sys.exit(f"{cid} conflicts on {shared} with live hold {k} (held by {holder})")
        _fetch_master(strict=True)
        c = item(cid, fetch=False, required=False)
        # A consolidation hold decides the card, not its work. Its own exact-head
        # integration of a consolidation-shaped PR (take-review's admission path) is that
        # decision, whatever status it leaves; anything else under it is implementation.
        consolidating = (lease.get("phase") == "integration"
                         and consolidation_shaped(cid, pr_paths(lease["pr"], lease["pr_head"]),
                                                  trunk_card_path(cid)))
        if (lease.get("purpose") == "consolidation" and c.get("status") != "open"
                and not consolidating):
            sys.exit(f"{cid}: a consolidation hold decides the claim's disposition; it is {c.get('status')}, "
                     "so implementing it needs admission to open and an ordinary claim")
        claim_data = {
            "premises": c.get("premises", []),
            "owned_paths": list(set(c.get("owned_paths", [])) | set(lease.get("owned_paths", []))),
        }
        if open_flags(cid, claim_data=claim_data, fetch=False, strict=True):
            sys.exit(f"{cid} has an open flag")
        for pid in lease.get("programmes", []) or []:
            p = item(pid, fetch=False, required=False)
            if not is_programme(p) or p.get("status") != "open" or p.get("needs_louis"):
                sys.exit(f"{cid}: programme {pid} is no longer an open, unreserved programme")
            if open_flags(pid, claim_data=p, fetch=False, strict=True):
                sys.exit(f"{cid}: programme {pid} has an open flag")
        print(f"{cid}: held live by this session; no open flag")
    elif cmd == "renew":
        hours = lifetime(args.hours)
        rest, quiet_at, words = rest_state()
        if rest == "quiet":
            sys.exit(f"not renewed: {words}")
        admission = admission_snapshot()
        all_holds = holds()
        sha, lease = mine(args.id, args.session, all_holds)
        row = _queue_row_args(args)
        updated = {**lease, "expires": clip_to_quiet(now() + dt.timedelta(hours=hours), quiet_at).isoformat()}
        if row is not None:
            updated = renew_with_queue_row(args.id, lease, updated, row, all_holds, quiet_at)
        else:  # a granted queue row stays bounded from its grant time, or is dropped
            updated = bound_queue_grant(lease, updated)
        if args.question is not None or args.checkpoint is not None:
            if not split_investigation(args.id) or "programmes" not in lease:
                sys.exit("usage: --question and --checkpoint reformulate an investigation's lease only")
            if args.question is not None:
                q = " ".join(args.question.split())
                if not q:
                    sys.exit("usage: --question needs the reformulated question")
                updated["question"] = q
            if args.checkpoint is not None:
                if _checkpoint_error(args.checkpoint):
                    sys.exit(f"not renewed: {_checkpoint_error(args.checkpoint)}")
                updated["checkpoint"] = args.checkpoint
        ok, out = write_lease(args.id, updated, sha, sha, admission)
        if not ok:
            print(f"not renewed:\n{out}", file=sys.stderr)
            return 1
        print(f"renewed until {updated['expires']}")
        presence_checkpoint()
    elif cmd == "release":
        sha, lease = holds().get(args.id, (None, None))
        if not lease or lease.get("session") != args.session:
            sys.exit(f"{args.id} is not held by session {args.session}")
        _same_instance_or_exit(lease, f"release {args.id}")
        if lease.get("phase") in ("integration", "parked"):
            sys.exit("use finish-review after merge, or yield-review before leaving")
        if lease.get("released"):
            print(f"{args.id} already released")
            presence_checkpoint(ended=args.id)
            return 0
        updated = {**lease, "released": True}
        ok, out = write_lease(args.id, updated, sha, sha)
        if not ok:
            print(f"not released (someone took over):\n{out}", file=sys.stderr)
            return 1
        print(f"released {args.id}")
        presence_checkpoint(ended=args.id)
    elif cmd == "mark":
        p = next(
            (
                ROOT / d / f"{args.id}.toml"
                for d in ("claims", "blog")
                if (ROOT / d / f"{args.id}.toml").exists()
            ),
            None,
        )
        if not p:
            sys.exit(f"not marked: unknown claim {args.id!r}")
        if args.pr is not None:
            if args.pr < 0:
                sys.exit("usage: mark --pr must be a non-negative integer")
            if args.status == "review" and args.pr <= 0:
                sys.exit("usage: mark --pr must be a positive integer for --status review")
        p.write_text(set_status_text(p.read_text(), args.status, p.name, pr=args.pr))
        pr_note = f", pr {args.pr}" if args.pr is not None else ""
        print(f"{args.id}: status {args.status}{pr_note} (commit this in your PR)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
