"""Exact-head pre-commit equivalence, shared by merge and continuation readers.

A remote colour is not a hook diagnosis. The repository-owned all-files run is
independent validation, never evidence that the external service recovered.
"""

PRECOMMIT = "pre-commit (all files)"
EXTERNAL = {"pre-commit.ci - pr", "pre-commit.ci - push"}


def complete_items(payload, key):
    """Refuse truncated or malformed GitHub collection metadata before judging it."""
    if not isinstance(payload, dict):
        raise ValueError(f"incomplete {key} metadata")
    items = payload.get(key)
    count = payload.get("total_count")
    if (
        not isinstance(items, list)
        or type(count) is not int
        or count != len(items)
        or not all(isinstance(item, dict) for item in items)
    ):
        raise ValueError(f"incomplete {key} metadata")
    return items


def latest_runs(runs):
    latest = {}
    ambiguous = []
    for run in runs:
        key = (run.get("app") or {}).get("id"), run.get("name")
        order = run.get("id")
        # GitHub IDs order creation; a newer queued attempt has no started_at.
        # Without an ID retain every observation instead of hiding a blocker.
        if type(order) is not int or order <= 0:
            ambiguous.append(run)
        elif key not in latest or order > latest[key][0]:
            latest[key] = order, run
    return [run for _, run in latest.values()] + ambiguous


def equivalent_precommit(runs, head):
    """Only a completed successful Actions check at the requested full SHA counts."""
    return bool(head and len(head) == 40) and any(
        r.get("name") == PRECOMMIT
        and r.get("head_sha") == head
        and (r.get("app") or {}).get("slug") == "github-actions"
        and r.get("status") == "completed"
        and r.get("conclusion") == "success"
        for r in latest_runs(runs)
    )


def effective_status(runs, status, head):
    """Replace only the external pre-commit context with equivalent evidence.

    Preserve all other statuses, including errors and unknown states. Do not turn
    a missing, stale, pending, skipped or failed fallback into a pass.
    """
    # In-memory callers may omit transport metadata; whenever supplied it must
    # agree. Live readers require total_count before reaching this function.
    if "total_count" in status:
        complete_items(status, "statuses")
    if status.get("state") not in {"success", "failure", "error", "pending"}:
        return status
    if any(
        s.get("state") not in {"success", "failure", "error", "pending"}
        for s in status.get("statuses", [])
    ):
        return status
    if not any(s.get("context") in EXTERNAL for s in status.get("statuses", [])):
        return status
    if not equivalent_precommit(runs, head):
        return status
    remaining = [s for s in status.get("statuses", []) if s.get("context") not in EXTERNAL]
    states = {s.get("state") for s in remaining}
    state = (
        "failure"
        if states & {"failure", "error"}
        else "pending"
        if states - {"success"}
        else "success"
    )
    return {**status, "statuses": remaining, "total_count": len(remaining), "state": state}
