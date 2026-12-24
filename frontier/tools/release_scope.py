"""Read-only release swarm scope: the current release's independently takeable leaves.

`take one within release` and a `release swarm` launch read the same projection. Demand is
every live version release claim (an `ops` card named `release-<major>-<minor>-<patch>...`;
non-version `release-*` cards such as reporting or tooling work are not releases) as
`frontier.py`'s `release_completion_state` renders it. Its roots follow the release's
registered dependencies (`depends_on` or release-gate `links`, `_release_dependency_ids`):
while any is unmet, only that dependency's own next step is offered (its PR's integration,
its admission, or its claim), never the release's downstream preparation or publication.
Once every dependency is met, the release's own PR or its claim is offered. Leaves are
classified only by the existing acquisition paths (`pressure_relief.sensed_frontier`), so
held, external and unknown actions supply nothing, and shared dependencies count once.
An unknown release stage, a missing dependency card, duplicate open PRs or any unreadable
shared state fail closed: they are reported as obstructed roots and supply nothing.

This module grants nothing. It does not launch, acquire, dispatch, merge or relax a gate;
the launch bound is `swarm.regulatory_bound`'s ceiling, never a target.
"""

import argparse
import re
import sys

VERSION_RELEASE = re.compile(r"^release-\d+-\d+-\d+(?:-[a-z0-9]+)*$")
TERMINAL = ("done", "dropped")


def is_version_release(card):
    """A release claim proper: `kind = "ops"` and a version-shaped id.

    `release_completion_state` currently treats every `release-*` id as a version tag
    (significant-release-initiation, defect (c)); this scope does not inherit that, and
    reports the excluded ids so the difference stays visible.
    """
    return card.get("kind") == "ops" and bool(VERSION_RELEASE.match(str(card.get("id", ""))))


def _declared_dependencies(rel, by_id):
    """Fallback for hermetic callers: explicit `depends_on` only."""
    present, missing = [], []
    for raw in rel.get("depends_on") or ():
        dep = str(raw).strip()
        if not dep or dep == rel["id"]:
            continue
        (present if dep in by_id else missing).append(dep)
    return list(dict.fromkeys(present)), list(dict.fromkeys(missing))


def _awaiting_workstation(item):
    """The release's next step is an exact-pin bundle the workstation owes, not agent work.

    `release_completion_state` exposes this only as its stage and action text: a queued exact
    candidate, or a pinned scaling run "awaiting i9 bundle" after the tag.
    """
    stage = item.get("completion_stage", item.get("stage"))
    return stage == "queued-exact-candidate" or "awaiting i9 bundle" in str(item.get("action"))


def release_frontier(
    pr,
    rel_state,
    *,
    claims,
    all_holds,
    live,
    prs,
    can,
    fresh=True,
    conflicts=None,
    open_count=None,
    max_open=None,
    dependencies=None,
):
    """The release scope, through the same projection and acquisition paths as recovery.

    `rel_state` is `release_completion_state`'s result for the same snapshot. Returns
    `sensed_frontier`'s projection plus `demand` (live version releases), `scope` (those
    releases and their unmet dependencies), `excluded` (non-version `release-*` ids) and
    `unavailable` (a reason when the whole scope is unknown).
    """
    by_id = {c["id"]: c for c in claims} if not isinstance(claims, dict) else dict(claims)
    deps_of = dependencies or _declared_dependencies
    ready = [
        p for p in prs or () if not p.get("draft") and pr._pin((p.get("head") or {}).get("sha"))
    ]
    heads = {p.get("number"): (p.get("head") or {}).get("sha") for p in ready}
    headers = {p.get("number"): pr.claim_header(p.get("body")) for p in ready}

    def prs_of(cid):
        return sorted(n for n, h in headers.items() if h == cid)

    live_rel = [
        c
        for c in by_id.values()
        if str(c.get("id", "")).startswith("release-") and c.get("status") not in TERMINAL
    ]
    demand = sorted(c["id"] for c in live_rel if is_version_release(c))
    excluded = sorted(c["id"] for c in live_rel if not is_version_release(c))
    items = {it.get("id"): it for it in (rel_state or {}).get("items") or ()}
    unavailable = None
    if rel_state is None:
        unavailable = "release completion state unknown"
    elif rel_state.get("fail_closed"):
        unavailable = f"release completion {rel_state['fail_closed']}"
    elif not isinstance(fresh, bool) or not fresh:
        unavailable = "unknown or stale observations"

    roots, blocked, scope, duplicated = [], set(), set(demand), set()
    for rid in demand:
        root = f"release:{rid}"
        item = items.get(rid)
        if item is None:
            blocked.add((root, "release completion state did not render this release"))
            continue
        if item.get("completion_stage", item.get("stage")) == "unknown":
            why = "; ".join(item.get("blockers") or ()) or item.get("action") or "unknown"
            blocked.add((root, f"release stage unknown ({why})"))
            continue
        if any("open flag" in str(b) for b in item.get("blockers") or ()):
            blocked.add((root, "open flag on the release claim"))
            continue
        present, missing = deps_of(by_id[rid], by_id)
        if missing:
            blocked.add((root, f"unknown dependency claim(s): {', '.join(missing)}"))
            continue
        unmet = [d for d in present if by_id[d].get("status") not in TERMINAL]
        if not unmet and _awaiting_workstation(item):
            blocked.add(
                (
                    root,
                    "external; the workstation owes this release's exact-pin bundle "
                    f"({item.get('completion_stage')})",
                )
            )
            continue
        targets = unmet or [rid]
        for cid in targets:
            scope.add(cid)
            c = by_id[cid]
            nums = prs_of(cid)
            why = "release dependency" if unmet else "release claim (dependencies met)"
            if len(nums) > 1:
                refs = ", ".join(f"#{n}" for n in nums)
                blocked.add((root, f"duplicate open PRs for {cid} ({refs}); reconcile first"))
                duplicated.add(cid)
            elif nums:
                n = nums[0]
                roots.append(pr.Signal(root, f"integration:{n}:{heads[n]}", f"{why} PR #{n}"))
            elif c.get("status") in ("idea", "blocked") and not c.get("needs_louis"):
                roots.append(pr.Signal(root, f"admit:{cid}", f"{why} not yet admitted"))
            else:
                roots.append(pr.Signal(root, f"claim:{cid}", why))
    in_scope = [row for row in ready if headers[row["number"]] in scope - duplicated]
    out = pr.sensed_frontier(
        roots,
        claims=by_id,
        all_holds=all_holds,
        live=live,
        prs=in_scope,
        can=can,
        fresh=unavailable is None,
        conflicts=conflicts,
        open_count=open_count,
        max_open=max_open,
    )
    if unavailable is not None:
        out["eligible"] = {}
    out["blocked"] = tuple(sorted(set(out.get("blocked") or ()) | blocked))
    out["demand"] = demand
    out["scope"] = sorted(scope)
    out["excluded"] = excluded
    out["unavailable"] = unavailable
    out["stages"] = {rid: (items.get(rid) or {}).get("completion_stage") for rid in demand}
    return out


def release_report(rel, bound=None):
    """Lines separating release demand, eligible leaves, obstructions and the launch bound."""
    if rel.get("unavailable"):
        return [f"unavailable; launch nobody: {rel['unavailable']}"]
    demand = rel.get("demand") or []
    lines = [f"Release demand: {len(demand)} live version release claim(s)"]
    for rid in demand:
        lines.append(f"- {rid} [{rel['stages'].get(rid) or 'unrendered'}]")
    if rel.get("excluded"):
        lines.append(
            "Not releases (non-version `release-*` cards; release_completion_state "
            "still renders them until significant-release-initiation (c)): "
            + ", ".join(rel["excluded"])
        )
    eligible = rel.get("eligible") or {}
    lines.append(f"Eligible release actions: {len(eligible)}")
    for key, origins in eligible.items():
        lines.append(f"- **{key}**: {rel['actions'][key].reason} <- {', '.join(origins)}")
    blocked = rel.get("blocked") or ()
    if blocked:
        lines.append(f"Obstructed (visible, not takeable; do not duplicate): {len(blocked)}")
        for root, why in blocked:
            lines.append(f"- {root}: {why}")
    if bound is not None:
        n, bounds = bound
        lines.append("Supply bound: " + ", ".join(f"{k} {v}" for k, v in bounds.items()))
    if not demand:
        lines.append("no live release: launch nobody")
    elif not eligible:
        lines.append(
            f"launch nobody: {len(demand)} release(s) unmet and no eligible action; "
            "the obstructions above are the work"
        )
    return lines


def _sense(swarm, caps):
    """Fresh shared state read as `swarm.sense_recovery` reads it, plus the release state."""
    try:
        pr = swarm._tool("pressure_relief")
        f = swarm._tool("frontier")
        claims = f.load("claims") + f.load("blog")
        all_holds = f.holds(strict=True)
        flags = f.open_flags(fetch=True, strict=True)
        prs, pr_error = f.read_open_prs()
        if prs is None:
            return None, f"open PRs unknown: {pr_error}"
        review_lines, pending = f.review_projection(claims, prs, pr_error)
        queue_state = f.read_workstation_queue_state(fetch=True)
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
        _projected, observed, holds, prs, _signals = pr.live_projection(
            f,
            claims=[c for c in claims if "id" in c],
            all_holds=all_holds,
            prs=prs,
            pressure=pressure,
            queue_state=queue_state,
            can=caps,
        )
        return {
            "pr": pr,
            "f": f,
            "claims": list(observed.values()),
            "holds": holds,
            "prs": prs,
            "rel_state": r2r["release_state"],
        }, None
    except SystemExit as exc:
        return None, f"shared state unknown ({exc})"
    except Exception as exc:  # the sensor must never authorise on failure
        return None, f"release sensor failed ({type(exc).__name__}: {exc})"


def main(argv=None):
    """Print the release scope and its launch bound. 0, or 1 when unavailable."""
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument(
        "--arrivals",
        type=int,
        default=None,
        help="siblings started but not yet holding (0 if none); required",
    )
    ap.add_argument("--headroom", type=int, default=None, help="actual native headroom")
    ap.add_argument("--can", default=None, help="peer execution abilities, comma-separated")
    args = ap.parse_args(argv)
    sys.path.insert(0, __file__.rsplit("/", 1)[0])
    import swarm

    unknown = swarm.fetch_master()
    if unknown:
        print(f"unavailable; launch nobody: {unknown}")
        return 1
    values, problems = swarm.settings()
    state, words = swarm.tempo(values)
    if problems or state == "quiet":
        print("unavailable; launch nobody: " + ("; ".join(problems) or words))
        return 1
    drain = swarm.drained()
    if drain:
        print(f"launch nobody: {drain}")
        return 1
    if args.arrivals is None or args.arrivals < 0:
        print(
            "unavailable; launch nobody: pending arrivals unknown or negative "
            "(pass --arrivals N, 0 if none)"
        )
        return 1
    if args.headroom is not None and args.headroom < 0:
        print("unavailable; launch nobody: native headroom cannot be negative")
        return 1
    caps = set((args.can or swarm.SIBLING_CAN).split(",")) - {""}
    seen, why = _sense(swarm, caps)
    if seen is None:
        print(f"unavailable; launch nobody: {why}")
        return 1
    f = seen["f"]
    try:
        limit = f.reservation_limit()
        max_open = f.max_open_claims(f.config())
    except (SystemExit, OSError, ValueError, AttributeError) as exc:
        print(f"unavailable; launch nobody: shared state unknown ({exc})")
        return 1
    claims = seen["claims"]
    open_count = sum(1 for c in claims if c.get("status") == "open")
    rel = release_frontier(
        seen["pr"],
        seen["rel_state"],
        claims=claims,
        all_holds=seen["holds"],
        live=f.live,
        prs=seen["prs"],
        can=caps,
        conflicts=getattr(f, "conflicts", None),
        open_count=open_count,
        max_open=max_open,
        dependencies=f._release_dependency_ids,
    )
    if rel.get("unavailable"):
        print(release_report(rel)[0])
        return 1
    free = max(0, limit - sum(1 for _, v in seen["holds"].values() if f.budgeted(v)))
    bound = swarm.regulatory_bound(
        rel["eligible"], args.arrivals, swarm.launch_target(values), free, args.headroom
    )
    for line in release_report(rel, bound):
        print(line)
    if args.headroom is None:
        print("(native headroom not given: launches are also bounded by it)")
    n = bound[0]
    if n:
        print(
            f"launch at most {n} fresh sibling(s), each told only: take one within release "
            "(the actions above; acquire atomically before substantive work; a lost "
            "acquisition means choose another in scope or depart)"
        )
    elif rel["eligible"]:
        print(
            "launch nobody: eligible actions are consumed by pending arrivals, the launch "
            "target, free holds or native headroom"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
