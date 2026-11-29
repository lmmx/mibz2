"""Read-only recovery pressure: follow observed obstructions to independently takeable work.

The caller, not this module, establishes freshness, exact-head lineage, ownership,
capability and authority. Signals are evidence, not assignments or permission to
acquire, dispatch or merge. The same projection can feed selection and admission.
"""
from dataclasses import dataclass
import re


@dataclass(frozen=True)
class Action:
    key: str
    state: str  # eligible, blocked, held, external, unknown, resolved
    dependencies: tuple = ()
    reason: str = ""


@dataclass(frozen=True)
class Signal:
    key: str
    action: str
    reason: str


def project(signals, actions, *, fresh):
    """Project distinct, evidenced roots to distinct eligible leaves.

    A held or unknown intermediate is not an invitation to compete for it.
    Only explicit dependency edges propagate pressure. A root disappears when
    the originating observation clears, not when someone writes another report.
    """
    if fresh is not True:
        return {"eligible": {}, "blocked": (("snapshot", "unknown or stale observations"),)}
    eligible = {}
    blocked = set()

    def visit(root, key, trail):
        if key in trail:
            blocked.add((root, f"dependency cycle at {key}"))
            return
        item = actions.get(key)
        if item is None or item.key != key:
            blocked.add((root, f"unknown eligibility for {key}"))
            return
        if item.state == "eligible" and not item.dependencies:
            eligible.setdefault(key, set()).add(root)
        elif item.state == "blocked" and item.dependencies:
            for dependency in sorted(set(item.dependencies)):
                visit(root, dependency, trail | {key})
        elif item.state == "resolved":
            # A still-sensed root has not been relieved merely by closing an action.
            blocked.add((root, f"{key}: resolved action but obstruction still observed"))
        else:
            blocked.add((root, f"{key}: {item.state}; {item.reason or 'no verified takeable remedy'}"))

    for signal in sorted(set(signals), key=lambda s: (s.key, s.action, s.reason)):
        visit(signal.key, signal.action, set())
    return {
        "eligible": {k: tuple(sorted(v)) for k, v in sorted(eligible.items())},
        "blocked": tuple(sorted(blocked)),
    }


def recovery_supply(projection, *, ordinary, pending, remaining, allowed=True):
    """Upper bound on extra recovery admissions *inside* the existing allowance.

    Pending arrivals consume supply conservatively. The caller must use the
    existing atomic acquisition/exclusion and charge gates; this is not a charge.
    """
    if allowed is not True or any(
        type(v) is not int or v < 0 for v in (ordinary, pending, remaining)
    ):
        return 0
    return min(
        max(0, len(projection["eligible"]) - pending),
        max(0, remaining - ordinary - pending),
    )


<<<<<<< HEAD
def claim_header(body):
    """The PR's first-line Claim header, exactly as frontier.claim_header reads it."""
    lines = (body or "").splitlines()
    m = re.fullmatch(r"Claim: ([a-z0-9][a-z0-9_-]*)", lines[0].strip()) if lines else None
    return m.group(1) if m else None


=======
>>>>>>> origin/master
def _pin(sha):
    return isinstance(sha, str) and re.fullmatch(r"[0-9a-f]{40}", sha) is not None


def _pr_action(number, head):
    return f"integration:{number}:{head}"


def lineage_signals(number, head, header, cards, *, fresh):
    """Sense mismatched review pointers in an exact PR tree, not by title or age."""
    if fresh is not True or type(number) is not int or number < 1 or not _pin(head):
        return []
    bad = sorted({
        c["id"] for c in cards
        if isinstance(c.get("id"), str) and c.get("status") == "review"
        and c.get("pr") == number and c["id"] != header
    })
    if not bad:
        return []
    action = _pr_action(number, head)
    return [Signal(f"review-lineage:{number}:{head}", action,
                   f"PR claim {header!r} differs from review pointer(s): {', '.join(bad)}")]


def check_signals(number, head, checks, *, fresh):
    """Report terminal red exact-head checks; pending CI is execution, not failure."""
    if fresh is not True or type(number) is not int or number < 1 or not _pin(head):
        return []
    failed = sorted({
        c["name"] for c in checks
        if isinstance(c.get("name"), str) and c.get("head_sha", head) == head
        and c.get("status") == "completed"
        and c.get("conclusion") in ("failure", "timed_out", "action_required")
    })
    if not failed:
        return []
    return [Signal(f"integration-check:{number}:{head}", _pr_action(number, head),
                   "terminal check failure: " + ", ".join(failed))]


def queue_signals(ledger, remedies):
    """Use whole-queue exact-pin evidence; outstanding is not itself proof of a fault.

    A genuine running or queued computation may simply need time. A caller may
    supply a verified ordinary reconciliation action keyed by recipe AND pin.
    No evidence or no telemetry is not permission to cancel or retire a signal.
    """
    if ledger.get("state") != "outstanding":
        return []
    return [
        Signal(f"workstation:{recipe}:{sha}",
               remedies.get((recipe, sha), f"await-evidence:{recipe}:{sha}"),
               "runnable pin has no returned exact evidence; wait or verify a legitimate disposition")
        for recipe, sha in sorted(set(tuple(p) for p in ledger.get("outstanding", [])))
        if isinstance(recipe, str) and _pin(sha)
    ]


<<<<<<< HEAD
def workstation_ledger(queue_state):
    """Whole-queue exact-pin ledger from frontier's existing queue reading.

    `runnable` ready pins have no returned evidence yet; that is outstanding work
    for the workstation, never by itself a removable fault. Unknown stays unknown.
    """
    state = (queue_state or {}).get("state")
    if state not in ("runnable", "replenished", "starved"):
        return {"state": "unknown", "outstanding": []}
    pins = [tuple(r) for r in queue_state.get("runnable") or []]
    return {"state": "outstanding" if pins else "settled", "outstanding": pins}


def _lease(cid, all_holds):
    found = (all_holds or {}).get(cid)
    return found[1] if found else None


def claim_action(cid, *, claims, all_holds, live, can=None):
    """Classify `claim:<id>` by the existing atomic acquisition path (`claim`)."""
    key = f"claim:{cid}"
    c = claims.get(cid)
    if c is None:
        return Action(key, "unknown", reason=f"no claim card {cid} on master")
    lease = _lease(cid, all_holds)
    if lease is not None and live(lease):
        return Action(key, "held", reason=f"held by {lease.get('holder')}")
    if c.get("needs_louis"):
        return Action(key, "external", reason="owner decision (needs_louis)")
    if c.get("status") != "open":
        return Action(key, "external" if c.get("status") == "blocked" else "unknown",
                      reason=f"claim status {c.get('status')}")
    missing = sorted(set(c.get("needs") or []) - set(can)) if can else []
    if missing:
        return Action(key, "external", reason=f"needs {', '.join(missing)}")
    return Action(key, "eligible", reason=f"`frontier.py claim {cid} --by AGENT`")


def integration_action(number, head, header, *, claims, all_holds, live):
    """Classify `integration:<n>:<head>` by the existing exclusive paths.

    A PR's integration is only attractive when an atomic acquisition exists: the
    master claim card plus `claim` (no reservation) or `take-review` (a parked or
    review-ready reservation). Without one there is no exclusion, so duplicate
    effort cannot be prevented and the action is reported, not advertised.
    """
    key = f"integration:{number}:{head}"
    c = claims.get(header)
    if c is None:
        return Action(key, "unknown",
                      reason=f"claim {header!r} not on master: no atomic acquisition path yet")
    if c.get("needs_louis"):
        return Action(key, "external", reason="owner decision (needs_louis)")
    lease = _lease(header, all_holds)
    if lease is not None and live(lease) and lease.get("phase") != "parked":
        if lease.get("phase") == "integration" or c.get("status") != "review":
            return Action(key, "held", reason=f"{header} held by {lease.get('holder')}")
    if lease is None and c.get("status") == "open":
        how = f"`frontier.py claim {header} --by AGENT`, then repair PR #{number}"
    elif c.get("status") in ("open", "review"):
        how = f"`frontier.py take-review {header} --pr {number} --head {head} --by AGENT`"
    else:
        return Action(key, "unknown", reason=f"claim {header} is {c.get('status')}")
    return Action(key, "eligible", reason=how)


def sensed_frontier(signals, *, claims, all_holds, live, prs=(), pressure=None,
                    release_ids=(), can=None, fresh=True):
    """One deduplicated first-priority recovery frontier from fresh shared state.

    Adds supply and release obstructions (from frontier's existing derivations)
    to the integration and queue signals, builds actions only from existing
    acquisition paths, and projects. Selection and admission use this one result.
    """
    claims = {c["id"]: c for c in claims} if not isinstance(claims, dict) else claims
    signals = list(signals)
    actions = {}
    heads = {p.get("number"): (p.get("head") or {}).get("sha") for p in prs or ()}
    headers = {p.get("number"): claim_header(p.get("body")) for p in prs or ()}

    def claim_key(cid):
        a = claim_action(cid, claims=claims, all_holds=all_holds, live=live, can=can)
        actions[a.key] = a
        return a.key

    for sig in signals:
        if sig.action.startswith("integration:"):
            _, n, h = sig.action.split(":", 2)
            a = integration_action(int(n), h, headers.get(int(n)), claims=claims,
                                   all_holds=all_holds, live=live)
            actions[a.key] = a
        elif sig.action.startswith("await-evidence:"):
            actions[sig.action] = Action(sig.action, "external",
                                         reason="the workstation owes this exact-pin bundle")
    if pressure and pressure.get("active"):
        deps = []
        for c, nums in pressure.get("review_ready") or ():
            for n in nums:
                if _pin(heads.get(n)):
                    a = integration_action(n, heads[n], headers.get(n), claims=claims,
                                           all_holds=all_holds, live=live)
                    actions[a.key] = a
                    deps.append(a.key)
        for _, c in pressure.get("actionable") or ():
            deps.append(claim_key(c["id"]))
        for _, c, _missing in pressure.get("capability_blocked") or ():
            deps.append(claim_key(c["id"]))
        for c, _note in pressure.get("in_progress") or ():
            deps.append(claim_key(c["id"]))
        actions["supply:workstation"] = Action(
            "supply:workstation", "blocked" if deps else "unknown", tuple(deps),
            reason="no takeable path to a new runnable pin")
        signals.append(Signal("workstation-supply", "supply:workstation",
                              "repository queue starved"))
    for cid in sorted(set(release_ids or ())):
        signals.append(Signal(f"release:{cid}", claim_key(cid), "release-critical claim"))
    projected = project(signals, actions, fresh=fresh)
    projected["actions"] = actions
    projected["roots"] = {s.key: s.reason for s in signals}
    return projected


def frontier_lines(projected, issues=(), *, limit=8):
    """Render the sensed first-priority subset for `brief`; empty is healthy."""
    lines = []
    eligible = projected["eligible"]
    actions = projected.get("actions", {})
    roots = projected.get("roots", {})
    for key, origins in list(eligible.items())[:limit]:
        why = "; ".join(f"{o} ({roots.get(o, '')})" for o in origins)
        lines.append(f"- **{key}**: {actions[key].reason if key in actions else ''} <- {why}")
    if len(eligible) > limit:
        lines.append(f"- ... {len(eligible) - limit} more eligible remedies")
    blocked = projected["blocked"]
    if blocked:
        shown = blocked[:limit]
        lines.append(f"- Not takeable (held, external or unknown; do not duplicate): {len(blocked)}")
        lines.extend(f"  - {root}: {reason}" for root, reason in shown)
        if len(blocked) > limit:
            lines.append(f"  - ... {len(blocked) - limit} more")
    lines.extend(f"- unknown: {i}" for i in issues)
    if not eligible:
        lines.insert(0, "- no eligible recovery remedy sensed: ordinary research is eligible")
    else:
        lines.insert(0, f"- {len(eligible)} eligible remedies; acquire one atomically before "
                        "substantive work, a lost acquisition means choose another")
    return lines


def observe(*, limit=12, queue_state=None, f=None):
=======
def observe(*, limit=12):
>>>>>>> origin/master
    """Read-only bounded live sensor using frontier's existing Git and PR access.

    Exact changed review cards and latest check runs are inspected for linked,
    non-draft PRs. Recheck open PR heads before returning. A partial observation
    is explicitly unknown, not an empty recovery frontier. This standalone
    adapter does not establish an independent repair hold or advertise launches.
<<<<<<< HEAD
    Returns (signals, issues, fresh): fresh is False when the snapshot as a
    whole could not be taken or moved underneath us, so nothing may be projected.
=======
>>>>>>> origin/master
    """
    import json
    import pathlib
    import shutil
    import subprocess
    import tomllib

<<<<<<< HEAD
    if f is None:
        import frontier as f
=======
    import frontier as f
>>>>>>> origin/master

    signals = []
    issues = []
    ok, _ = f._fetch_master(strict=False)
    if not ok:
<<<<<<< HEAD
        return [], ["master unavailable"], False
    master = f.git("rev-parse", "origin/master")[1]
    prs, error = f.read_open_prs()
    if prs is None:
        return [], [error or "PR discovery unavailable"], False
=======
        return [], ["master unavailable"]
    master = f.git("rev-parse", "origin/master")[1]
    prs, error = f.read_open_prs()
    if prs is None:
        return [], [error or "PR discovery unavailable"]
>>>>>>> origin/master
    linked = sorted(
        (p for p in prs if not p.get("draft") and
         f.claim_header(p.get("body")) not in (None, "none")),
        key=lambda p: p["number"],
    )
    if len(linked) > limit:
        issues.append(f"PR scan bounded to {limit} of {len(linked)} linked PRs")
    observed = {}
    repo = f.github_repository()
    for pr in linked[:limit]:
        number = pr["number"]
        head = (pr.get("head") or {}).get("sha")
        base = (pr.get("base") or {}).get("sha")
        if not _pin(head) or not _pin(base):
            issues.append(f"PR {number}: invalid head or base")
            continue
        rc, _ = f.git("fetch", "-q", "--no-tags", "origin", f"refs/pull/{number}/head")
        if rc or f.git("rev-parse", "FETCH_HEAD")[1] != head:
            issues.append(f"PR {number}: exact head unavailable")
            continue
        rc, paths = f.git("diff", "--name-only", "--diff-filter=ACMR", base, head, "--",
                          "frontier/claims", "frontier/blog")
        if rc:
            issues.append(f"PR {number}: exact diff unavailable")
            continue
        cards = []
        valid = True
        for path in paths.splitlines():
            if not path.endswith(".toml"):
                continue
            rc, body = f.git("show", f"{head}:{path}")
            try:
                if rc:
                    raise ValueError("unreadable")
                cards.append(tomllib.loads(body))
            except (ValueError, tomllib.TOMLDecodeError):
                issues.append(f"PR {number}: unreadable review card {path}")
                valid = False
                break
        if not valid:
            continue
        observed[number] = (head, base, f.claim_header(pr.get("body")), pr.get("draft"))
        signals.extend(lineage_signals(number, head, f.claim_header(pr.get("body")),
                                       cards, fresh=True))
        if not repo or not shutil.which("gh"):
            issues.append(f"PR {number}: latest check-run metadata unavailable")
            continue
        try:
            endpoint = f"repos/{repo}/commits/{head}/check-runs?filter=latest&per_page=100"
            proc = subprocess.run(["gh", "api", "--hostname", "github.com", endpoint],
                                  cwd=pathlib.Path(f.REPO), capture_output=True, text=True, timeout=12)
            if proc.returncode:
                raise ValueError("request failed")
            payload = json.loads(proc.stdout)
            checks = payload["check_runs"]
            if not isinstance(checks, list) or payload["total_count"] != len(checks):
                raise ValueError("incomplete check metadata")
            signals.extend(check_signals(number, head, checks, fresh=True))
        except (OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired):
            issues.append(f"PR {number}: latest check-run metadata unavailable")
<<<<<<< HEAD
    try:
        state = queue_state if queue_state is not None else f.read_workstation_queue_state(fetch=True)
        ledger = workstation_ledger(state)
        if ledger.get("state") == "unknown":
            issues.append(f"whole-queue evidence unavailable ({state.get('reason', 'unknown')})")
        else:
            signals.extend(queue_signals(ledger, {}))
    except (OSError, ValueError, KeyError, TypeError):
        issues.append("whole-queue evidence unavailable")
    latest, error = f.read_open_prs()
    if latest is None:
        return [], issues + [error or "PR refresh failed"], False
=======
    if hasattr(f, "workstation_ledger"):
        try:
            ledger = f.workstation_ledger(f.read_workstation_queue_state(fetch=True))
            if ledger.get("state") == "unknown":
                issues.append("whole-queue evidence unavailable")
            else:
                signals.extend(queue_signals(ledger, {}))
        except (OSError, ValueError, KeyError, TypeError):
            issues.append("whole-queue evidence unavailable")
    else:
        issues.append("whole-queue exact-pin ledger not installed")
    latest, error = f.read_open_prs()
    if latest is None:
        return [], issues + [error or "PR refresh failed"]
>>>>>>> origin/master
    latest_heads = {
        p["number"]: ((p.get("head") or {}).get("sha"), (p.get("base") or {}).get("sha"),
                      f.claim_header(p.get("body")), p.get("draft")) for p in latest
    }
    if any(latest_heads.get(n) != stamp for n, stamp in observed.items()):
<<<<<<< HEAD
        return [], issues + ["PR snapshot moved; refresh before projecting"], False
    ok, _ = f._fetch_master(strict=False)
    if not ok or f.git("rev-parse", "origin/master")[1] != master:
        return [], issues + ["master snapshot moved; refresh before projecting"], False
    return signals, issues, True


def main():
    """Print the live sensed first-priority subset; never manufacture a reservation."""
    import frontier as f

    print("Sensed first priority (recovery; read-only, acquire atomically before work)")
    for line in brief_lines(f):
        print(line)
    return 0


def brief_lines(f, *, claims=None, all_holds=None, prs=None, pressure=None,
                release_ids=(), queue_state=None, can=None):
    """The `brief` adapter: observe, classify by existing acquisition paths, project.

    Any failure is reported as unknown, never as an empty (healthy) frontier.
    """
    try:
        signals, issues, fresh = observe(queue_state=queue_state, f=f)
        if claims is None:
            claims = f.load("claims")
        if all_holds is None:
            all_holds = f.holds(strict=False)
        if prs is None:
            prs, _ = f.read_open_prs()
        projected = sensed_frontier(
            signals, claims=claims, all_holds=all_holds, live=f.live, prs=prs or (),
            pressure=pressure, release_ids=release_ids, can=can, fresh=fresh)
    except Exception as exc:  # the sensor must never break brief
        return [f"- unknown: recovery sensor failed ({type(exc).__name__}); "
                "this is not an empty frontier"]
    if not fresh:
        return [f"- unknown: {i}" for i in issues] + [
            "- unknown: snapshot not fresh; nothing projected (not an empty frontier)"]
    return frontier_lines(projected, issues)
=======
        return [], issues + ["PR snapshot moved; refresh before projecting"]
    ok, _ = f._fetch_master(strict=False)
    if not ok or f.git("rev-parse", "origin/master")[1] != master:
        return [], issues + ["master snapshot moved; refresh before projecting"]
    return signals, issues


def main():
    """Expose verified obstruction classes; never manufacture a repair reservation."""
    signals, issues = observe()
    print("Recovery pressure (read-only, independent repair eligibility not verified)")
    for signal in sorted(signals, key=lambda s: s.key):
        print(f"- {signal.key}: {signal.reason}; next action {signal.action}")
    for issue in issues:
        print(f"- unknown: {issue}")
    if not signals and not issues:
        print("- no sensed obstructions in this scope")
    return 1 if issues else 0
>>>>>>> origin/master


if __name__ == "__main__":
    raise SystemExit(main())
