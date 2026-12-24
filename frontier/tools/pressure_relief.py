"""Read-only recovery pressure: follow observed obstructions to independently takeable work.

The caller, not this module, establishes freshness, exact-head lineage, ownership,
capability and authority. Signals are evidence, not assignments or permission to
acquire, dispatch or merge. The same projection can feed selection and admission.
"""

import datetime as dt
from dataclasses import dataclass
import re
import sys
import tarfile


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
            blocked.add(
                (root, f"{key}: {item.state}; {item.reason or 'no verified takeable remedy'}")
            )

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


def claim_header(body):
    """The PR's first-line Claim header, exactly as frontier.claim_header reads it."""
    lines = (body or "").splitlines()
    m = re.fullmatch(r"Claim: ([a-z0-9][a-z0-9_-]*)", lines[0].strip()) if lines else None
    return m.group(1) if m else None


def _pin(sha):
    return isinstance(sha, str) and re.fullmatch(r"[0-9a-f]{40}", sha) is not None


def _pr_action(number, head):
    return f"integration:{number}:{head}"


def lineage_signals(number, head, header, cards, *, fresh):
    """Sense mismatched review pointers in an exact PR tree, not by title or age."""
    if fresh is not True or type(number) is not int or number < 1 or not _pin(head):
        return []
    bad = sorted(
        {
            c["id"]
            for c in cards
            if isinstance(c.get("id"), str)
            and c.get("status") == "review"
            and c.get("pr") == number
            and c["id"] != header
        }
    )
    if not bad:
        return []
    action = _pr_action(number, head)
    return [
        Signal(
            f"review-lineage:{number}:{head}",
            action,
            f"PR claim {header!r} differs from review pointer(s): {', '.join(bad)}",
        )
    ]


def check_signals(number, head, checks, *, fresh):
    """Report terminal red exact-head checks; pending CI is execution, not failure."""
    if fresh is not True or type(number) is not int or number < 1 or not _pin(head):
        return []
    failed = sorted(
        {
            c["name"]
            for c in checks
            if isinstance(c.get("name"), str)
            and c.get("head_sha", head) == head
            and c.get("status") == "completed"
            and c.get("conclusion") in ("failure", "timed_out", "action_required")
        }
    )
    if not failed:
        return []
    return [
        Signal(
            f"integration-check:{number}:{head}",
            _pr_action(number, head),
            "terminal check failure: " + ", ".join(failed),
        )
    ]


def queue_signals(ledger, remedies):
    """Use whole-queue exact-pin evidence; outstanding is not itself proof of a fault.

    A genuine running or queued computation may simply need time. A caller may
    supply a verified ordinary reconciliation action keyed by recipe AND pin.
    No evidence or no telemetry is not permission to cancel or retire a signal.
    """
    if ledger.get("state") != "outstanding":
        return []
    return [
        Signal(
            f"workstation:{recipe}:{sha}",
            remedies.get((recipe, sha), f"await-evidence:{recipe}:{sha}"),
            "runnable pin has no returned exact evidence; wait or verify a legitimate disposition",
        )
        for recipe, sha in sorted(set(tuple(p) for p in ledger.get("outstanding", [])))
        if isinstance(recipe, str) and _pin(sha)
    ]


UNRESOLVED_DURATION_STATES = {
    "overdue",
    "unended",
    "ended without evidence",
    "failed",
    "recovery-required",
    "stalled",
    "superseded",
}


def duration_signals(rows, settled_pins=()):
    """Exact receipt observations; inspection is external, never new execution supply.

    A later start or a nonzero wrapper exit does not settle missing publication. Only the
    existing receipt interpreter's final evidence removes these roots. Cooperative yields
    and suspensions are not execution overruns.
    """
    out = []
    for row in rows:
        recipe, pin, attempt = (row.get(k) for k in ("recipe", "pin", "attempt"))
        if (
            row.get("state") not in UNRESOLVED_DURATION_STATES
            or not _pin(pin)
            or not all(isinstance(v, str) and v for v in (recipe, attempt))
        ):
            continue
        if (recipe, pin) in settled_pins:
            continue
        key = f"workstation-duration:{recipe}:{pin}:{attempt}"
        out.append(
            Signal(
                key,
                f"inspect-workstation:{recipe}:{pin}:{attempt}",
                f"{row['state']}: exact attempt {attempt}; "
                "owner-only workstation inspection or publication recovery; "
                "preserve the run, never rerun its pin",
            )
        )
    return out


def workstation_ledger(queue_state):
    """Whole-queue exact-pin ledger from frontier's existing queue reading.

    `runnable` ready pins have no returned evidence yet; that is outstanding work
    for the workstation, never by itself a removable fault. Unknown stays unknown.
    """
    state = (queue_state or {}).get("state")
    if state not in ("runnable", "replenished", "starved", "cooperative"):
        return {"state": "unknown", "outstanding": []}
    pins = [tuple(r) for r in queue_state.get("runnable") or []]
    return {"state": "outstanding" if pins else "settled", "outstanding": pins}


# Exact-head memo of observed PR shapes: {(number, head): admission-shaped?}. A pure
# function of immutable commits, filled by `observe`, read when `shapes` is not given.
OBSERVED_SHAPES = {}
# (number, head) -> the PR's linked claim card as its exact head has it ({} when the head
# carries none or it is unreadable). Same memo discipline; read when `head_cards` is not given.
OBSERVED_HEAD_CARDS = {}
# (producer base, PR head) -> True/False/None. Reset each observation: unknown or
# uninspected ancestry must never inherit permission from a previous snapshot.
OBSERVED_ANCESTRY = {}
# inherited trunk PR number -> True (merged) / False (open or unmerged) / None (unknown).
# Reset each observation so uninspected PRs never inherit permission across snapshots.
OBSERVED_MERGED_PRS = {}
# (number, head) -> the PR's exact diff paths that are not its own frontier records
# (frontier._is_frontier_record), as `take_review` adds them to an orphan recovery's scope.
# A pure function of immutable commits, filled by `observe`; read when `diff_paths` is not given.
OBSERVED_DIFF_PATHS = {}
# Investigation ids with a terminal dead-ends.tsv verdict on fetched master (frontier.py
# `_dead_end_ids`), filled by `observe`; None is unobserved, which fails closed.
OBSERVED_DEAD_ENDS = None
CLOSING = ("done", "dropped")  # frontier.CLOSING: a head card that disposes of the claim


def producer_ancestry(f, base, head):
    """Read the existing take-review ancestry gate without inventing missing history."""
    if not _pin(base) or not _pin(head):
        return None
    rc, _ = f.git("merge-base", "--is-ancestor", base, head)
    if rc == 0:
        return True
    if rc == 1 and f.git("rev-parse", "--is-shallow-repository") == (0, "false"):
        return False
    return None


def pr_merged(f, number):
    """Read whether an inherited trunk PR number is verified merged; unknown fails closed."""
    if type(number) is not int or number < 1 or not hasattr(f, "read_pr"):
        return None
    try:
        pr = f.read_pr(number)
    except (Exception, SystemExit):
        return None
    if not isinstance(pr, dict) or pr.get("number") != number:
        return None
    if pr.get("state") == "closed" and pr.get("merged") is True:
        return True
    if pr.get("state") in ("open", "closed"):
        return False
    return None


def head_card(f, head, cid):
    """`cid`'s card at the exact commit `head`, as `frontier.review_card` reads it.

    Claims first, then blog cards, each only when its `id` matches. {} when the head carries
    no such card or it does not parse: take-review cannot accept it either way.
    """
    import tomllib

    if not cid or not all(ch.isalnum() or ch in "_-" for ch in cid):
        return {}
    for dirname in ("claims", "blog"):
        rc, body = f.git("show", f"{head}:frontier/{dirname}/{cid}.toml")
        if rc:
            continue
        try:
            card = tomllib.loads(body)
        except tomllib.TOMLDecodeError:
            return {}
        if card.get("id") == cid:
            return card
    return {}


def head_declares(card, number):
    """take-review's head-card gate (`review_card(statuses=("open", "review"), closing=True)`).

    The exact head must name this PR: open or review with `pr = number`, or close the claim
    (done, or dropped) with `pr` of 0, absent, or `number`.
    """
    if not isinstance(card, dict):
        return False
    pr, status = card.get("pr"), card.get("status")
    if status in ("open", "review") and type(pr) is int and pr == number:
        return True
    pr = 0 if pr is None else pr
    return status in CLOSING and type(pr) is int and pr in (number, 0)


def _lease(cid, all_holds):
    found = (all_holds or {}).get(cid)
    return found[1] if found else None


def claim_action(cid, *, claims, all_holds, live, can=None, conflicts=None):
    """Classify `claim:<id>` by the existing atomic acquisition path (`claim`).

    `conflicts` is `frontier.conflicts`, the overlap test `claim` itself refuses on; when it
    is given, a claim whose paths or mechanisms another live hold covers is held, not eligible.
    """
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
        return Action(
            key,
            "external" if c.get("status") == "blocked" else "unknown",
            reason=f"claim status {c.get('status')}",
        )
    missing = sorted(set(c.get("needs") or []) - set(can)) if can else []
    if missing:
        return Action(key, "external", reason=f"needs {', '.join(missing)}")
    if conflicts is not None:
        hit = conflicts(cid, c.get("owned_paths") or [], c.get("mechanisms") or [], all_holds or {})
        if hit:
            other, holder, shared = hit[0][0], hit[0][1], hit[0][2]
            return Action(
                key,
                "held",
                reason=f"overlaps live hold {other} (held by {holder}) on "
                f"{', '.join(map(str, shared))}",
            )
    return Action(key, "eligible", reason=f"`frontier.py claim {cid} --by AGENT`")


def consolidation_action(cid, *, all_holds, live):
    """`claim <id> --consolidate`: the admission an unadmitted claim's PR waits on."""
    key = f"consolidate:{cid}"
    lease = _lease(cid, all_holds)
    if lease is not None and live(lease):
        return Action(key, "held", reason=f"{cid} held by {lease.get('holder')}")
    return Action(
        key,
        "eligible",
        reason=f"`frontier.py claim {cid} --consolidate --by AGENT` (admit, narrow or rest)",
    )


def admission_action(cid, *, claims, all_holds, live, open_count=None, max_open=None):
    """`admit:<id>`: an unadmitted claim with no PR of its own waits on admission.

    Admission is `claim <id> --consolidate` (admit, narrow or rest) within `max_open_claims`.
    At the cap it is blocked with the exact count: admission waits on a terminal disposition
    or a consolidation that rests an open claim, never on a raised cap. An unknown count or cap
    is unknown, not eligible. A live consolidation is held.
    """
    key = f"admit:{cid}"
    c = claims.get(cid)
    if c is None:
        return Action(key, "unknown", reason=f"no claim card {cid} on master")
    if c.get("needs_louis"):
        return Action(key, "external", reason="owner decision (needs_louis)")
    if c.get("status") not in ("idea", "blocked"):
        return Action(key, "unknown", reason=f"claim status {c.get('status')}; not an admission")
    lease = _lease(cid, all_holds)
    if lease is not None and live(lease):
        return Action(key, "held", reason=f"{cid} held by {lease.get('holder')}")
    if type(open_count) is not int or type(max_open) is not int:
        return Action(key, "unknown", reason="open-claim count or max_open_claims unknown")
    if open_count >= max_open:
        return Action(
            key,
            "blocked",
            reason=(
                f"open claims {open_count}/{max_open} (max_open_claims); admission waits on a "
                "terminal disposition or a consolidation that rests an open claim"
            ),
        )
    return Action(
        key,
        "eligible",
        reason=(
            f"`frontier.py claim {cid} --consolidate --by AGENT` (admit within "
            f"{open_count}/{max_open}, narrow or rest)"
        ),
    )


def _other_pr(card, number):
    """Positive PR number named by `card` if it differs from `number`, else None."""
    if not isinstance(card, dict):
        return None
    pr = card.get("pr")
    return pr if type(pr) is int and pr > 0 and pr != number else None


def _terminal_other_pr(lease, number, card):
    """The different PR a released, terminally merged reservation closed, when the exact-head
    `card` names `number` itself; else None (mirrors frontier.py)."""
    if not isinstance(lease, dict) or lease.get("released") is not True:
        return None
    pr = lease.get("pr")
    if type(pr) is not int or pr < 1 or pr == number or not _pin(lease.get("terminal")):
        return None
    if not isinstance(card, dict) or type(card.get("pr")) is not int or card.get("pr") != number:
        return None
    return pr


def _inherited_open_pr(card, trunk, other_pr):
    """True only when an open head card inherits an open trunk card's exact `pr` unchanged."""
    return (
        isinstance(card, dict)
        and isinstance(trunk, dict)
        and card.get("status") == "open"
        and trunk.get("status") == "open"
        and type(other_pr) is int
        and other_pr > 0
        and trunk.get("pr") == other_pr
    )


def _scope(*parts):
    """Union of (owned_paths, mechanisms) in order, as take_review builds its reservation."""
    paths, mechs = [], []
    for part in parts:
        if not part:
            continue
        paths.extend(part.get("owned_paths") or [])
        mechs.extend(part.get("mechanisms") or [])
    return list(dict.fromkeys(paths)), list(dict.fromkeys(mechs))


def _overlap(key, cid, scope, all_holds, conflicts):
    """`take_review`'s own refusal: another live hold overlaps the reservation it would write."""
    if conflicts is None:
        return None
    hit = conflicts(cid, scope[0], scope[1], all_holds or {})
    if not hit:
        return None
    other, holder, shared = hit[0][0], hit[0][1], hit[0][2]
    return Action(
        key,
        "held",
        reason=(
            f"take-review would overlap live hold {other} (held by {holder}) on "
            f"{', '.join(map(str, shared))}"
        ),
    )


def integration_action(
    number,
    head,
    header,
    *,
    claims,
    all_holds,
    live,
    can=None,
    shape=None,
    card=None,
    ancestry=None,
    merged_prs=None,
    conflicts=None,
    diff_paths=None,
    dead_ends=None,
):
    """Classify an open PR by the acquisition path frontier.py actually offers it.

    `shape` is True when the exact diff is consolidation-shaped (the claim's own card plus
    records, or records alone, `frontier.consolidation_shaped`), False for an implementation,
    None unobserved.
    `card` is the linked claim's card at the exact head (`head_card`; {} when absent), None
    unobserved. When observed it is judged as take-review judges it (`head_declares`): a
    live producer hold with an undeclared head card is held; a released, expired, absent
    or parked hold with an undeclared head card (not naming a different PR, except when
    an open head card inherits an open trunk card's verified-merged PR) is recoverable
    via `take-review --recover`.
    An implementation of an unadmitted claim depends on `consolidate:<id>`; an admitted,
    unreserved PR and an unheld admission PR are recoverable with take-review.
    A retained producer lease also requires observed ancestry from its exact base to
    this head. Missing observations fail closed, as does an unreadable Git history.
    `conflicts` is `frontier.conflicts`: when given, an otherwise eligible take-review whose
    reservation (lease, trunk and head-card scope, plus the exact non-record diff for an
    orphan recovery) overlaps another live hold is held, as `take_review` refuses it.
    `diff_paths` maps (number, head) to that diff ({} when absent, `OBSERVED_DIFF_PATHS`
    when None); an orphan recovery with an unobserved diff is unknown.
    A programme investigation's PR (`Claim: PROGRAMME--SLUG`) has no card by design and is
    classified by its lease (`investigation_action`); `conflicts` and `dead_ends` serve it.
    """
    key = _pr_action(number, head)
    if header in (None, "none"):
        return Action(
            key,
            "blocked",
            reason=(
                f"PR #{number} declares no claim (registration or owner-directed change): its "
                "author integrates it under ordinary review and checks; there is no take-review path"
            ),
        )
    c = claims.get(header)
    if c is None and _investigation_programme(header, claims) is not None:
        return investigation_action(
            number,
            head,
            header,
            claims=claims,
            all_holds=all_holds,
            live=live,
            can=can,
            ancestry=ancestry,
            conflicts=conflicts,
            dead_ends=dead_ends,
        )
    if c is None:
        return Action(
            key,
            "blocked",
            reason=f"claim {header!r} not on master; reconcile registration and PR lineage",
        )
    if c.get("needs_louis"):
        return Action(key, "external", reason="owner decision (needs_louis)")
    if can:  # as claim_action: an undeclared (empty) capability set filters nothing
        missing = sorted(set(c.get("needs") or ()) - set(can))
        if missing:
            return Action(key, "external", reason=f"needs {', '.join(missing)}")
    lease = _lease(header, all_holds)
    how = f"`frontier.py take-review {header} --pr {number} --head {head} --by AGENT`"
    status = c.get("status")
    if status in ("idea", "blocked"):
        if shape is None:
            return Action(
                key,
                "blocked",
                reason=f"claim {header} is not admitted and PR #{number}'s "
                "exact diff was not observed; admission route unknown",
            )
        if shape is False:
            return Action(
                key,
                "blocked",
                (f"consolidate:{header}",),
                reason=f"claim {header} is not admitted; its implementation waits on admission",
            )
        if lease is not None:
            if lease.get("_malformed"):
                return Action(key, "blocked", reason=f"hold/{header} is malformed; fails closed")
            phase = lease.get("phase")
            if live(lease) and phase is None:
                return Action(
                    key, "held", reason=f"{header} consolidation held by {lease.get('holder')}"
                )
            if live(lease) and phase == "integration":
                try:
                    active = dt.datetime.fromisoformat(lease["expires"]) > dt.datetime.now(
                        dt.timezone.utc
                    )
                except (KeyError, ValueError, TypeError):
                    return Action(key, "unknown", reason=f"{header} integration expiry unknown")
                if active:
                    return Action(key, "held", reason=f"{header} has an active integration holder")
            if phase in ("integration", "parked") and lease.get("pr") != number:
                return Action(key, "blocked", reason="reservation belongs to a different PR")
            if lease.get("terminal") and lease.get("pr") != number:
                return Action(
                    key, "blocked", reason="reservation belongs to a terminal different PR"
                )
            base = lease.get("base")
            known = OBSERVED_ANCESTRY if ancestry is None else ancestry
            observed = known.get((base, head)) if _pin(base) else None
            if observed is False:
                return Action(
                    key, "blocked", reason="PR head does not descend from the reserved work base"
                )
            if observed is not True:
                return Action(
                    key,
                    "unknown",
                    reason="producer-base ancestry unknown; cannot advertise take-review",
                )
        if card is not None and card.get("id") != header:
            return Action(
                key,
                "blocked",
                reason=f"PR #{number}'s exact head carries no {header} "
                "card; take-review cannot integrate the admission",
            )
        held = _overlap(key, header, _scope(lease), all_holds, conflicts)
        if held is not None:
            return held
        return Action(key, "eligible", reason=f"{how} (integrates this admission PR)")
    # Finished consolidation leases do not bind an implementation PR (mirrors frontier.py).
    if lease is not None and lease.get("purpose") == "consolidation" and not live(lease):
        lease = None
    # A released reservation terminally merged for a different PR does not bind a follow-up
    # PR whose exact head names itself (mirrors frontier.py `_terminal_other_pr`).
    finished = _terminal_other_pr(lease, number, card)
    if finished is not None:
        known_merged = OBSERVED_MERGED_PRS if merged_prs is None else merged_prs
        merged_state = known_merged.get(finished)
        if merged_state is True:
            lease = None
        elif merged_state is None:
            return Action(
                key,
                "unknown",
                reason=(
                    f"PR #{number} follows terminal PR #{finished}, whose merge state is unknown; "
                    "cannot advertise take-review"
                ),
            )
    if lease is not None and lease.get("_malformed"):
        return Action(key, "blocked", reason=f"hold/{header} is malformed; fails closed")
    # take-review reads a live producer's handoff from the head card, not master's.
    # A live producer hold with an undeclared head card stays held (--recover refuses it).
    handoff = (card if card is not None else c).get("status")
    undeclared = card is not None and not head_declares(card, number)
    if lease is not None and live(lease) and lease.get("phase") != "parked":
        if lease.get("phase") == "integration" or handoff != "review" or undeclared:
            return Action(key, "held", reason=f"{header} held by {lease.get('holder')}")
    if status not in ("open", "review"):
        return Action(
            key, "blocked", reason=f"claim {header} is {status}; reconcile terminal disposition"
        )
    if lease is not None:
        if lease.get("phase") in ("integration", "parked") and lease.get("pr") != number:
            return Action(
                key,
                "blocked",
                reason=f"reservation belongs to a different PR (#{lease.get('pr')}); reconcile lineage",
            )
        if lease.get("terminal") and lease.get("pr") != number:
            return Action(key, "blocked", reason="reservation belongs to a terminal different PR")
        base = lease.get("base")
        known = OBSERVED_ANCESTRY if ancestry is None else ancestry
        observed = known.get((base, head)) if _pin(base) else None
        if observed is False:
            return Action(
                key,
                "blocked",
                reason=(
                    f"PR #{number} head {head} does not descend from the reserved work base "
                    f"{base}; reconcile producer lineage"
                ),
            )
        if observed is not True:
            return Action(
                key,
                "unknown",
                reason=(
                    f"PR #{number} head {head}: producer-base ancestry unknown for "
                    f"{base or 'missing base'}; cannot advertise take-review"
                ),
            )
    if undeclared:
        declared = (
            f"{card.get('status')} with pr = {card.get('pr')}" if card else "absent or unreadable"
        )
        other_pr = _other_pr(card, number)
        inherited_note = ""
        if other_pr is not None:
            if not _inherited_open_pr(card, c, other_pr):
                return Action(
                    key,
                    "blocked",
                    reason=(
                        f"PR #{number}'s exact-head {header} card is {declared}: "
                        f"names a different PR (#{other_pr}); reconcile lineage"
                    ),
                )
            known_merged = OBSERVED_MERGED_PRS if merged_prs is None else merged_prs
            merged_state = known_merged.get(other_pr)
            if merged_state is False:
                return Action(
                    key,
                    "blocked",
                    reason=(
                        f"PR #{number}'s exact-head {header} card is {declared}: "
                        f"names a different PR (#{other_pr}); reconcile lineage"
                    ),
                )
            if merged_state is not True:
                return Action(
                    key,
                    "unknown",
                    reason=(
                        f"PR #{number}'s exact-head {header} card inherits open pr = {other_pr}, "
                        "whose merge state is unknown; cannot advertise take-review"
                    ),
                )
            inherited_note = f"; inherited pr = {other_pr} verified merged"
        if conflicts is not None:
            known_diff = OBSERVED_DIFF_PATHS if diff_paths is None else diff_paths
            changed = known_diff.get((number, head))
            if changed is None:
                return Action(
                    key,
                    "unknown",
                    reason=(
                        f"PR #{number}'s exact diff was not observed; cannot test its orphan "
                        "recovery's reservation against live holds"
                    ),
                )
            held = _overlap(
                key, header, _scope(lease, c, card, {"owned_paths": changed}), all_holds, conflicts
            )
            if held is not None:
                return held
        recover_how = (
            f"`frontier.py take-review {header} --pr {number} --head {head} --recover --by AGENT`"
        )
        return Action(
            key,
            "eligible",
            reason=(
                f"{recover_how} (recovers orphaned undeclared PR; exact-head card is {declared}"
                f"{inherited_note}; provenance unattested, gates unchanged)"
            ),
        )
    held = _overlap(
        key, header, _scope(lease, c, card if card is not None else c), all_holds, conflicts
    )
    if held is not None:
        return held
    if lease is None:
        return Action(
            key,
            "eligible",
            reason=f"{how} (recovers unreserved work; provenance unattested, gates unchanged)",
        )
    return Action(key, "eligible", reason=how)


# Mirrors frontier.py (INVESTIGATION_SEP, _CLAIM_ID_RE, _SLUG_RE, split_investigation):
# an investigation id is `<programme>--<slug>`, and claim_investigation refuses other slugs.
INVESTIGATION_SEP = "--"
_CLAIM_ID_RE = re.compile(r"[a-z0-9][a-z0-9._-]*")
_SLUG_RE = re.compile(r"[a-z0-9](?:[a-z0-9]|-(?!-)){0,39}")


def _split_investigation(cid):
    """(programme id, slug) for a well-formed investigation id, else None (split_investigation)."""
    if not isinstance(cid, str) or INVESTIGATION_SEP not in cid:
        return None
    pid, slug = cid.split(INVESTIGATION_SEP, 1)
    if not _CLAIM_ID_RE.fullmatch(pid) or not _SLUG_RE.fullmatch(slug):
        return None
    return pid, slug


def _investigation_programme(header, claims):
    """(programme id, slug) when `header` names an investigation of a programme card, else None."""
    inv = _split_investigation(header)
    prog = claims.get(inv[0]) if inv else None
    if not isinstance(prog, dict) or prog.get("programme") is not True:
        return None
    return inv


def _str_items(v):
    return [x for x in v if isinstance(x, str)] if isinstance(v, list) else None


def investigation_action(
    number,
    head,
    header,
    *,
    claims,
    all_holds,
    live,
    can=None,
    ancestry=None,
    conflicts=None,
    dead_ends=None,
):
    """Classify a programme-investigation PR by the reacquisition `claim_investigation` offers.

    The lease `hold/PROGRAMME--SLUG` is the investigation's only record (frontier/CAPABILITIES.md):
    a handoff is a delta plus release, and the next participant re-acquires the same id and
    carries its PR. This mirrors claim_investigation's refusals: the entry programme(s) must be
    open, owner-free and capability-compatible; a malformed lease fails closed; a live lease is
    held (its holder integrates); a terminal dead-ends verdict on the id, or on a lease mechanism
    under another investigation, is not reopened; a live overlapping hold is held. Unobserved
    dead-ends state is unknown, never eligible. `ancestry` is accepted for signature parity only.
    """
    key = _pr_action(number, head)
    pid, slug = _investigation_programme(header, claims)
    lease = _lease(header, all_holds)
    if lease is None:
        # Never reserved: the id is free, so a participant acquires it with their own question.
        lease = {"released": True, "programmes": [pid], "owned_paths": [], "_absent": True}
    if lease.get("_malformed"):
        return Action(key, "blocked", reason=f"hold/{header} is malformed; fails closed")
    if live(lease):
        return Action(key, "held", reason=f"investigation {header} held by {lease.get('holder')}")
    mechanisms = _str_items(lease.get("mechanisms"))
    owned = _str_items(lease.get("owned_paths"))
    progs = _str_items(lease.get("programmes")) or [pid]
    question = " ".join(str(lease.get("question") or "").split())
    if lease.get("_absent"):
        mechanisms, question = ["MECHANISM"], "QUESTION"
    if not mechanisms or owned is None or not question or progs[0] != pid:
        return Action(
            key,
            "blocked",
            reason=(
                f"hold/{header} does not record its mechanisms, paths, programme or question; "
                "the reacquisition cannot be reconstructed"
            ),
        )
    roots = []
    for prog_id in progs:
        prog = claims.get(prog_id)
        if not isinstance(prog, dict) or prog.get("programme") is not True:
            return Action(key, "blocked", reason=f"{prog_id} is not a research programme on master")
        if prog.get("needs_louis"):
            return Action(
                key, "external", reason=f"programme {prog_id}: owner decision (needs_louis)"
            )
        if prog.get("status") != "open":
            return Action(
                key, "blocked", reason=f"programme {prog_id} is {prog.get('status')}, not open"
            )
        if can:
            missing = sorted(set(prog.get("needs") or ()) - set(can))
            if missing:
                return Action(key, "external", reason=f"needs {', '.join(missing)}")
        roots += [
            f"{r.rstrip('/')}/{slug}/" for r in _str_items(prog.get("investigation_roots")) or ()
        ]
    known_dead = OBSERVED_DEAD_ENDS if dead_ends is None else dead_ends
    if known_dead is None:
        return Action(
            key,
            "unknown",
            reason=(
                f"terminal-verdict state for {header} unobserved; cannot advertise its reacquisition"
            ),
        )
    if header in known_dead:
        return Action(
            key,
            "blocked",
            reason=(f"{header} has a terminal verdict in dead-ends.tsv; reacquisition refuses it"),
        )
    for other, (_, v) in sorted((all_holds or {}).items()):
        held = _str_items(v.get("mechanisms")) or []
        same = sorted(set(mechanisms) & set(held))
        if other != header and other in known_dead and same and _split_investigation(other):
            return Action(
                key,
                "blocked",
                reason=(f"mechanism {', '.join(same)} ended with a terminal verdict as {other}"),
            )
    if conflicts is not None:
        hit = conflicts(header, owned, mechanisms, all_holds or {})
        if hit:
            other, holder, shared = hit[0][0], hit[0][1], hit[0][2]
            return Action(
                key,
                "held",
                reason=f"{header} overlaps live hold {other} (held by "
                f"{holder}) on {', '.join(map(str, shared))}",
            )
    # No producer-base ancestry test: reacquisition does not apply one, and a re-acquired
    # lease's `base` is master at re-acquisition, which an earlier head need not descend from.
    import shlex

    words = ["frontier.py", "claim", pid, "--investigation", slug]
    words += [w for m in mechanisms for w in ("--mechanism", m)]
    words += [w for path in owned if path not in roots for w in ("--path", path)]
    words += [w for prog_id in progs[1:] for w in ("--across", prog_id)]
    words += ["--question", question]
    checkpoint = lease.get("checkpoint")
    if isinstance(checkpoint, str) and checkpoint:
        words += ["--checkpoint", checkpoint]
    how = " ".join(shlex.quote(w) for w in words) + " --by AGENT"
    if lease.get("_absent"):
        how = how.replace("'MECHANISM'", "MECHANISM").replace("'QUESTION'", "QUESTION")
        return Action(
            key,
            "eligible",
            reason=(
                f"`{how}` (no lease ever recorded: name the mechanism and question honestly) then "
                f"integrate PR #{number} at {head} under the ordinary gates"
            ),
        )
    return Action(
        key,
        "eligible",
        reason=(
            f"`{how}` then integrate PR #{number} at {head} under the ordinary gates "
            "(re-acquires the released investigation and carries its PR; frontier/CAPABILITIES.md)"
        ),
    )


def structural_signals(
    prs,
    claims,
    all_holds,
    live,
    shapes=None,
    head_cards=None,
    ancestry=None,
    merged_prs=None,
    conflicts=None,
    dead_ends=None,
):
    """Cheap whole-open-PR coverage, including items outside the bounded check scan.

    No age-only pressure. Ordinary active production, drafts and owner-only waits
    do not become orphan repairs. A red/lineage signal can still explain their state.
    An unreserved, unadmitted or undeclared orphaned pending PR is a stranded root
    even when a recovery path exists: the pressure persists until taken and relieved.
    """
    signals = []
    shapes = shapes or {}
    head_cards = head_cards or {}
    for p in prs or ():
        n, head = p.get("number"), (p.get("head") or {}).get("sha")
        cid = claim_header(p.get("body"))
        if (
            type(n) is not int
            or n < 1
            or not _pin(head)
            or p.get("draft")
            or cid in (None, "none")
            or p.get("state", "open") != "open"
            or (p.get("base") or {}).get("ref", "master") != "master"
        ):
            continue
        card = head_cards.get(n)
        a = integration_action(
            n,
            head,
            cid,
            claims=claims,
            all_holds=all_holds,
            live=live,
            shape=shapes.get(n),
            card=card,
            ancestry=ancestry,
            merged_prs=merged_prs,
            conflicts=conflicts,
            dead_ends=dead_ends,
        )
        c = claims.get(cid) or {}
        lease = _lease(cid, all_holds)
        undeclared = card is not None and not head_declares(card, n)
        # A released investigation's PR waits on reacquisition: stranded until taken.
        investigation = cid not in claims and _investigation_programme(cid, claims) is not None
        stranded = a.state == "eligible" and (
            lease is None or investigation or c.get("status") in ("idea", "blocked") or undeclared
        )
        if a.state in ("blocked", "unknown") or stranded:
            signals.append(Signal(f"admission-deadlock:{n}:{head}", a.key, a.reason))
        if p.get("mergeable") is False:
            signals.append(Signal(f"merge-conflict:{n}:{head}", a.key, "verified merge conflict"))
    return signals


def sensed_frontier(
    signals,
    *,
    claims,
    all_holds,
    live,
    prs=(),
    pressure=None,
    release_ids=(),
    can=None,
    fresh=True,
    shapes=None,
    head_cards=None,
    conflicts=None,
    ancestry=None,
    merged_prs=None,
    open_count=None,
    max_open=None,
    dead_ends=None,
):
    """One deduplicated first-priority recovery frontier from fresh shared state.

    Adds supply and release obstructions (from frontier's existing derivations)
    to the integration and queue signals, builds actions only from existing
    acquisition paths, and projects. Selection and admission use this one result.
    """
    claims = {c["id"]: c for c in claims} if not isinstance(claims, dict) else claims
    actions = {}
    ready_prs = [
        p
        for p in prs or ()
        if not p.get("draft")
        and _pin((p.get("head") or {}).get("sha"))
        and p.get("state", "open") == "open"
        and (p.get("base") or {}).get("ref", "master") == "master"
    ]
    heads = {p.get("number"): (p.get("head") or {}).get("sha") for p in ready_prs}
    headers = {p.get("number"): claim_header(p.get("body")) for p in ready_prs}
    signals = list(signals)
    if shapes is None:
        shapes = {n: OBSERVED_SHAPES[(n, h)] for n, h in heads.items() if (n, h) in OBSERVED_SHAPES}
    shapes = dict(shapes)
    if head_cards is None:
        head_cards = {
            n: OBSERVED_HEAD_CARDS[(n, h)]
            for n, h in heads.items()
            if (n, h) in OBSERVED_HEAD_CARDS
        }
    head_cards = dict(head_cards)
    if fresh is True:
        signals.extend(
            structural_signals(
                ready_prs,
                claims,
                all_holds,
                live,
                shapes,
                head_cards,
                ancestry,
                merged_prs,
                conflicts,
                dead_ends,
            )
        )

    def integration_key(n, h):
        a = integration_action(
            n,
            h,
            headers.get(n),
            claims=claims,
            all_holds=all_holds,
            live=live,
            can=can,
            shape=shapes.get(n),
            card=head_cards.get(n),
            ancestry=ancestry,
            merged_prs=merged_prs,
            conflicts=conflicts,
            dead_ends=dead_ends,
        )
        for dep in a.dependencies:
            if dep.startswith("consolidate:"):
                actions[dep] = consolidation_action(
                    dep.split(":", 1)[1], all_holds=all_holds, live=live
                )
        actions[a.key] = a
        return a.key

    def claim_key(cid):
        a = claim_action(
            cid, claims=claims, all_holds=all_holds, live=live, can=can, conflicts=conflicts
        )
        actions[a.key] = a
        return a.key

    current_signals = []
    for sig in signals:
        if sig.action.startswith("integration:"):
            _, n, h = sig.action.split(":", 2)
            if heads.get(int(n)) != h:
                continue
            integration_key(int(n), h)
        elif sig.action.startswith("claim:"):
            claim_key(sig.action.split(":", 1)[1])
        elif sig.action.startswith("admit:"):
            cid = sig.action.split(":", 1)[1]
            actions[sig.action] = admission_action(
                cid,
                claims=claims,
                all_holds=all_holds,
                live=live,
                open_count=open_count,
                max_open=max_open,
            )
        elif sig.action.startswith("inspect-workstation:"):
            actions[sig.action] = Action(sig.action, "external", reason=sig.reason)
        elif sig.action.startswith("await-evidence:"):
            actions[sig.action] = Action(
                sig.action, "external", reason="the workstation owes this exact-pin bundle"
            )
        current_signals.append(sig)
    signals = current_signals
    if pressure and pressure.get("active"):
        deps = []
        for c, nums in pressure.get("review_ready") or ():
            for n in nums:
                if _pin(heads.get(n)):
                    deps.append(integration_key(n, heads[n]))
        for _, c in pressure.get("actionable") or ():
            deps.append(claim_key(c["id"]))
        for _, c, _missing in pressure.get("capability_blocked") or ():
            deps.append(claim_key(c["id"]))
        for c, _note in pressure.get("in_progress") or ():
            deps.append(claim_key(c["id"]))
        actions["supply:workstation"] = Action(
            "supply:workstation",
            "blocked" if deps else "unknown",
            tuple(deps),
            reason="no takeable path to a new runnable pin",
        )
        signals.append(
            Signal("workstation-supply", "supply:workstation", "repository queue starved")
        )
    for cid in sorted(set(release_ids or ())):
        signals.append(Signal(f"release:{cid}", claim_key(cid), "release-critical claim"))
    projected = project(signals, actions, fresh=fresh)
    projected["actions"] = actions
    projected["roots"] = {s.key: s.reason for s in signals}
    projected["admission"] = (open_count, max_open)
    alarms = {}
    if fresh is True:
        for sig in signals:
            if sig.action.startswith("integration:") and sig.action in actions:
                alarms.setdefault(sig.action, set()).add((sig.key, sig.reason))
    projected["alarms"] = {k: tuple(sorted(v)) for k, v in sorted(alarms.items())}
    return projected


def frontier_lines(projected, issues=(), *, limit=8):
    """Render alarms before the ordinary recovery list; no supply is not no obstruction."""
    lines = []
    eligible = projected["eligible"]
    actions = projected.get("actions", {})
    roots = projected.get("roots", {})
    alarms = projected.get("alarms", {})
    urgent_roots = {root for values in alarms.values() for root, _ in values}
    urgent = {key for key, origins in eligible.items() if urgent_roots.intersection(origins)}
    if alarms:
        lines.append(
            f"- **CODE RED — {len(alarms)} unresolved PR obstruction(s).** "
            "Take a distinct eligible repair before routine P1 or discretionary work; "
            "do not duplicate a holder or bypass any gate."
        )
        for key, reasons in alarms.items():
            _, n, head = key.split(":", 2)
            a = actions[key]
            why = "; ".join(sorted({reason for _, reason in reasons}))
            next_keys = [
                k for k, origins in eligible.items() if set(origins) & {r for r, _ in reasons}
            ]
            next_step = ("; next: " + ", ".join(next_keys)) if next_keys else ""
            lines.append(f"  - PR #{n} at {head[:12]}: {why}; {a.state}: {a.reason}{next_step}")
    ordered = sorted(eligible.items(), key=lambda item: (item[0] not in urgent, item[0]))
    for key, origins in ordered[:limit]:
        why = "; ".join(f"{o} ({roots.get(o, '')})" for o in origins)
        lines.append(f"- **{key}**: {actions[key].reason if key in actions else ''} <- {why}")
    if len(eligible) > limit:
        lines.append(f"- ... {len(eligible) - limit} more eligible remedies")
    admits = [k for k in eligible if k.startswith("admit:")]
    open_count, max_open = projected.get("admission") or (None, None)
    if type(open_count) is int and type(max_open) is int and len(admits) > max_open - open_count:
        free = max(0, max_open - open_count)
        lines.append(
            f"- {len(admits)} admit remedies share {free} free open-claim slot(s) "
            f"({open_count}/{max_open}): at most {free} can be admitted; the first "
            "acquisitions take the slots"
        )
    blocked = projected["blocked"]
    if blocked:
        shown = blocked[:limit]
        lines.append(
            f"- Not takeable (held, external or unknown; do not duplicate): {len(blocked)}"
        )
        lines.extend(f"  - {root}: {reason}" for root, reason in shown)
        if len(blocked) > limit:
            lines.append(f"  - ... {len(blocked) - limit} more")
    lines.extend(f"- unknown: {i}" for i in issues)
    if not eligible:
        if alarms or issues or blocked:
            summary = (
                "- no independently takeable remedy now; unresolved or unknown pressure "
                "is not a healthy frontier. Continue unrelated eligible work without duplicating it."
            )
        else:
            summary = "- no eligible recovery remedy sensed: ordinary research is eligible"
    else:
        summary = (
            f"- {len(eligible)} eligible remedies ({len(urgent)} for PR obstructions); "
            "acquire one atomically before substantive work, a lost acquisition means choose another"
        )
    lines.insert(len(alarms) + 1 if alarms else 0, summary)
    return lines


def scan_order(prs, lease_of, live):
    """Linked PRs in the order `observe` inspects them, up to its bound.

    A PR beyond the bound reads as unknown and is offered to nobody. So the PRs whose claim
    someone holds go last, since nobody else can take them, and within each group the newest
    come first: a free new candidate is never displaced by old or held ones.
    """

    def held(pr):
        lease = lease_of(pr)
        return lease is not None and live(lease) and lease.get("phase") != "parked"

    return sorted(prs, key=lambda pr: (held(pr), -pr["number"]))


def observe(*, limit=40, queue_state=None, f=None):
    """Read-only bounded live sensor using frontier's existing Git and PR access.

    Exact changed review cards and latest check runs are inspected for linked,
    non-draft PRs. Recheck open PR heads before returning. A partial observation
    is explicitly unknown, not an empty recovery frontier. This standalone
    adapter does not establish an independent repair hold or advertise launches.
    Returns (signals, issues, fresh): fresh is False when the snapshot as a
    whole could not be taken or moved underneath us, so nothing may be projected.
    """
    import json
    import pathlib
    import shutil
    import subprocess
    import tomllib

    if f is None:
        import frontier as f

    signals = []
    issues = []
    global OBSERVED_DEAD_ENDS
    OBSERVED_ANCESTRY.clear()
    OBSERVED_MERGED_PRS.clear()
    OBSERVED_DEAD_ENDS = None
    ok, _ = f._fetch_master(strict=False)
    if not ok:
        return [], ["master unavailable"], False
    master = f.git("rev-parse", "origin/master")[1]
    if hasattr(f, "_dead_end_ids"):
        try:
            OBSERVED_DEAD_ENDS = frozenset(f._dead_end_ids("origin/master"))
        except (SystemExit, OSError, ValueError):
            OBSERVED_DEAD_ENDS = None  # unreadable: investigation reacquisitions stay unknown
    prs, error = f.read_open_prs()
    if prs is None:
        return [], [error or "PR discovery unavailable"], False
    all_holds = f.holds(strict=True)
    linked = scan_order(
        [
            p
            for p in prs
            if not p.get("draft") and f.claim_header(p.get("body")) not in (None, "none")
        ],
        lambda p: _lease(f.claim_header(p.get("body")), all_holds),
        f.live,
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
        lease = _lease(f.claim_header(pr.get("body")), all_holds)
        if lease is not None and _pin(lease.get("base")):
            work_base = lease["base"]
            OBSERVED_ANCESTRY[(work_base, head)] = producer_ancestry(f, work_base, head)
        rc, paths = f.git(
            "diff",
            "--name-only",
            "--diff-filter=ACMR",
            base,
            head,
            "--",
            "frontier/claims",
            "frontier/blog",
        )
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
        if hasattr(f, "pr_paths") and hasattr(f, "consolidation_shaped"):
            changed = f.pr_paths(number, head)
            if changed is not None and hasattr(f, "_is_frontier_record"):
                OBSERVED_DIFF_PATHS[(number, head)] = [
                    p
                    for p in changed
                    if not f._is_frontier_record(f.claim_header(pr.get("body")), p)
                ]
            if changed is not None:
                OBSERVED_SHAPES[(number, head)] = f.consolidation_shaped(
                    f.claim_header(pr.get("body")),
                    changed,
                    f.trunk_card_path(f.claim_header(pr.get("body"))),
                )
        cid = f.claim_header(pr.get("body"))
        card = head_card(f, head, cid)
        OBSERVED_HEAD_CARDS[(number, head)] = card
        other_pr = _other_pr(card, number) if not head_declares(card, number) else None
        finished = _terminal_other_pr(lease, number, card)
        if finished is not None and finished not in OBSERVED_MERGED_PRS:
            OBSERVED_MERGED_PRS[finished] = pr_merged(f, finished)
        if (
            other_pr is not None
            and other_pr not in OBSERVED_MERGED_PRS
            and hasattr(f, "_trunk_item")
        ):
            trunk = f._trunk_item(cid)
            if _inherited_open_pr(card, trunk, other_pr):
                OBSERVED_MERGED_PRS[other_pr] = pr_merged(f, other_pr)
        signals.extend(lineage_signals(number, head, cid, cards, fresh=True))
        if not repo or not shutil.which("gh"):
            issues.append(f"PR {number}: latest check-run metadata unavailable")
            continue
        try:
            endpoint = f"repos/{repo}/commits/{head}/check-runs?filter=latest&per_page=100"
            proc = subprocess.run(
                ["gh", "api", "--hostname", "github.com", endpoint],
                cwd=pathlib.Path(f.REPO),
                capture_output=True,
                text=True,
                timeout=12,
            )
            if proc.returncode:
                raise ValueError("request failed")
            payload = json.loads(proc.stdout)
            checks = payload["check_runs"]
            if not isinstance(checks, list) or payload["total_count"] != len(checks):
                raise ValueError("incomplete check metadata")
            signals.extend(check_signals(number, head, checks, fresh=True))
        except (OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired):
            issues.append(f"PR {number}: latest check-run metadata unavailable")
    state = {"state": "unknown", "reason": "queue read failed"}
    try:
        state = (
            queue_state if queue_state is not None else f.read_workstation_queue_state(fetch=True)
        )
        ledger = workstation_ledger(state)
        if ledger.get("state") == "unknown":
            issues.append(f"whole-queue evidence unavailable ({state.get('reason', 'unknown')})")
        else:
            signals.extend(queue_signals(ledger, {}))
    except (OSError, ValueError, KeyError, TypeError):
        issues.append("whole-queue evidence unavailable")
    if hasattr(f, "workstation_receipt_rows"):
        rows, receipt_error, _ = f.workstation_receipt_rows()
        if receipt_error:
            issues.append(f"workstation duration unknown ({receipt_error})")
        else:
            settled = set()
            for row in rows:
                if row.get("state") not in UNRESOLVED_DURATION_STATES:
                    continue
                recipe, pin = row.get("recipe"), row.get("pin")
                if not isinstance(recipe, str) or not _pin(pin):
                    continue
                try:
                    if f.pin_has_evidence(state, recipe, pin):
                        settled.add((recipe, pin))
                except (OSError, ValueError, KeyError, TypeError, tarfile.TarError, EOFError):
                    issues.append(f"exact duration evidence unknown for {recipe}@{pin[:12]}")
            signals.extend(duration_signals(rows, settled))
    latest, error = f.read_open_prs()
    if latest is None:
        return [], issues + [error or "PR refresh failed"], False
    latest_heads = {
        p["number"]: (
            (p.get("head") or {}).get("sha"),
            (p.get("base") or {}).get("sha"),
            f.claim_header(p.get("body")),
            p.get("draft"),
        )
        for p in latest
    }
    if any(latest_heads.get(n) != stamp for n, stamp in observed.items()):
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


def live_projection(
    f,
    *,
    claims=None,
    all_holds=None,
    prs=None,
    pressure=None,
    release_ids=(),
    queue_state=None,
    can=None,
):
    """Authoritative observed recovery projection for selection and admission.

    Resolve PR-linked research claims and blog cards from fetched trunk, never a
    stale local card. Strict readers and changed snapshots raise; callers must
    report unknown and grant no admission authority.
    """
    signals, issues, fresh = observe(queue_state=queue_state, f=f)
    if fresh is not True:
        raise ValueError("snapshot not fresh: " + "; ".join(issues or ["unknown"]))
    current_prs, error = f.read_open_prs()
    if current_prs is None:
        raise ValueError(f"open PRs unknown: {error}")
    # Never interpret a stale local checkout or a failed hold fetch as an
    # absent registration/reservation. The structural pass reads all linked
    # PR headers and their cards on the fetched master.
    all_holds = f.holds(strict=True)
    if claims is None:
        claims = f.load("claims")
    claims = dict(claims) if isinstance(claims, dict) else {c["id"]: c for c in claims}
    linked = {claim_header(p.get("body")) for p in current_prs} - {None, "none"}
    for cid in linked:
        c = f._trunk_item(cid)
        if c:
            claims[cid] = c
        else:
            claims.pop(cid, None)
    if prs is not None:

        def stamps(rows):
            return {
                p.get("number"): (
                    (p.get("head") or {}).get("sha"),
                    (p.get("base") or {}).get("sha"),
                    claim_header(p.get("body")),
                    p.get("draft"),
                )
                for p in rows
            }

        if stamps(prs) != stamps(current_prs):
            raise ValueError("PR snapshot changed; refresh before projecting")
    projected = sensed_frontier(
        signals,
        claims=claims,
        all_holds=all_holds,
        live=f.live,
        prs=current_prs,
        pressure=pressure,
        release_ids=release_ids,
        can=can,
        fresh=True,
        conflicts=getattr(f, "conflicts", None),
    )
    projected["issues"] = issues
    return projected, claims, all_holds, current_prs, signals


SNAPSHOT_REFRESHES = 2
_SNAPSHOT_MOVED = ("PR snapshot changed", "PR snapshot moved", "master snapshot moved")


def _snapshot_moved(exc):
    """True iff the projection refused only because shared state moved under it."""
    return any(marker in str(exc) for marker in _SNAPSHOT_MOVED)


def brief_lines(
    f,
    *,
    claims=None,
    all_holds=None,
    prs=None,
    pressure=None,
    release_ids=(),
    queue_state=None,
    can=None,
):
    """The `brief` adapter: observe, classify by existing acquisition paths, project.

    Any failure is reported as unknown, never as an empty (healthy) frontier.

    Under concurrent merges the open PRs (whose base SHA follows master) often move
    between the brief's read and the sensor's, which the projection rightly refuses.
    For this display-only reader, a moved snapshot gets a bounded number of fresh
    attempts on the sensor's own consistent snapshot, labelled as such; swarm
    admission keeps the strict single-snapshot check.
    """
    refreshed = False
    for attempt in range(1 + SNAPSHOT_REFRESHES):
        try:
            projected, claims, all_holds, current_prs, _ = live_projection(
                f,
                claims=claims,
                all_holds=all_holds,
                prs=None if refreshed else prs,
                pressure=pressure,
                release_ids=release_ids,
                queue_state=queue_state,
                can=can,
            )
            issues = projected["issues"]
            break
        except (Exception, SystemExit) as exc:  # the sensor must never break brief
            if (
                isinstance(exc, ValueError)
                and _snapshot_moved(exc)
                and attempt < SNAPSHOT_REFRESHES
            ):
                refreshed = True
                continue
            return [
                f"- unknown: recovery sensor failed ({type(exc).__name__}"
                + (f": {exc}" if isinstance(exc, ValueError) and _snapshot_moved(exc) else "")
                + "); this is not an empty frontier"
            ]
    lines = frontier_lines(projected, issues)
    if refreshed:
        lines.append(
            "- note: PRs moved during this brief; this section was re-sensed on a "
            "fresher consistent snapshot than the review and release sections"
        )
    # Research attraction is distinct from recovery admission. It uses the same
    # fresh shared state and never adds to recovery supply.
    try:
        import importlib.util
        from pathlib import Path

        spec = importlib.util.spec_from_file_location(
            "frontier_model_pressure", Path(__file__).with_name("model_pressure.py")
        )
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        lines.extend(mod.format_model(f, claims, all_holds, current_prs, can))
    except (Exception, SystemExit) as exc:
        lines.extend(
            [
                "",
                "## Decoder hybrid model (research direction)",
                f"- UNKNOWN: model reader unavailable ({type(exc).__name__})",
            ]
        )
    try:
        import importlib.util
        from pathlib import Path

        spec = importlib.util.spec_from_file_location(
            "frontier_permutation_atlas", Path(__file__).with_name("permutation_atlas.py")
        )
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        lines.extend(mod.format_atlas(f))
    except (Exception, SystemExit) as exc:
        lines.extend(
            [
                "",
                "## Permutation atlas",
                f"- UNKNOWN: atlas reader unavailable ({type(exc).__name__})",
            ]
        )
    try:
        import importlib.util
        from pathlib import Path

        spec = importlib.util.spec_from_file_location(
            "frontier_editorial_pressure", Path(__file__).with_name("editorial_pressure.py")
        )
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        lines.extend(mod.format_editorial(f, all_holds, current_prs))
    except (Exception, SystemExit) as exc:
        lines.extend(
            [
                "",
                "## Editorial coverage pressure",
                f"- UNKNOWN: coverage reader unavailable ({type(exc).__name__})",
            ]
        )
    try:  # advisory trade-off pressure (PERFORMANCE-POLICY §2a/§2b); never acceptance or dispatch
        import importlib.util
        from pathlib import Path

        spec = importlib.util.spec_from_file_location(
            "frontier_performance_tradeoff", Path(__file__).with_name("performance_tradeoff.py")
        )
        mod = importlib.util.module_from_spec(spec)
        # Its dataclasses resolve string annotations through sys.modules[__module__];
        # an unregistered module made every brief report this section UNKNOWN.
        sys.modules[spec.name] = mod
        spec.loader.exec_module(mod)
        lines.extend(mod.format_tradeoff(f, claims, all_holds))
    except (Exception, SystemExit) as exc:
        lines.extend(
            [
                "",
                "## Performance trade-off pressure (advisory; never acceptance or dispatch)",
                f"- UNKNOWN: trade-off reader unavailable ({type(exc).__name__})",
            ]
        )
    lines.extend(instruction_context_section(f))
    return lines


def instruction_context_section(f):
    """Return the standing-instruction context pressure section on pinned master.

    See frontier/SWARM.md, "Read by operation". Silent while every scenario is within
    budget, visible on pressure or unknown. Read-only; it names the ordinary remedy and
    never waives an instruction.
    """
    try:
        import importlib.util
        from pathlib import Path

        rc, pin = f.git("rev-parse", "origin/master")
        if rc != 0 or not pin:
            raise ValueError("origin/master unreadable")
        spec = importlib.util.spec_from_file_location(
            "frontier_swarm_context", Path(__file__).with_name("swarm.py")
        )
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        body = mod.instruction_context_lines(
            mod.instruction_context_at(pin.strip()), quiet_when_ok=True
        )
    except (Exception, SystemExit) as exc:
        body = [f"- UNKNOWN: instruction context reader unavailable ({type(exc).__name__})"]
    return ["", "## Standing-instruction context pressure", *body] if body else []


if __name__ == "__main__":
    raise SystemExit(main())
