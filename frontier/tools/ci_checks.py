"""Exact-head pre-commit equivalence, shared by merge and continuation readers.

A remote colour is not a hook diagnosis. The repository-owned all-files run is
independent validation, never evidence that the external service recovered.
"""

PRECOMMIT = "pre-commit (all files)"
EXTERNAL = {"pre-commit.ci - pr", "pre-commit.ci - push"}


def latest_runs(runs):
    latest = {}
    for run in runs:
        key = (run.get("app") or {}).get("id"), run.get("name")
        order = (run.get("started_at") or "", run.get("id") or 0)
        if key not in latest or order > latest[key][0]:
            latest[key] = order, run
    return [run for _, run in latest.values()]


def equivalent_precommit(runs, head):
    """Only a completed successful Actions check at the requested full SHA counts."""
    return bool(head and len(head) == 40) and any(
        r.get("name") == PRECOMMIT
        and r.get("head_sha") == head
        and (r.get("app") or {}).get("slug") == "github-actions"
        and r.get("status") == "completed" and r.get("conclusion") == "success"
        for r in latest_runs(runs)
    )


def effective_status(runs, status, head):
    """Replace only the external pre-commit context with equivalent evidence.

    Preserve all other statuses, including errors and unknown states. Do not turn
    a missing, stale, pending, skipped or failed fallback into a pass.
    """
    if not status.get("statuses") or not equivalent_precommit(runs, head):
        return status
    remaining = [s for s in status.get("statuses", []) if s.get("context") not in EXTERNAL]
    states = {s.get("state") for s in remaining}
    state = ("failure" if states & {"failure", "error"} else
             "pending" if states - {"success"} else "success")
    return {**status, "statuses": remaining, "state": state}
