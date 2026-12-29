"""The experimental lifecycle: one shared reading of investigations, experiments, attempts and
batches, for atomic and cooperative workstation work alike.

Contract: bench/cooperative/LIFECYCLE.md. This module is pure (no git, no network, no clock
of its own): readers pass in the receipts they fetched and `now`. Every consumer (the receipt
ledger, continuations, replenishment, the runner's restart reconstruction, submission and
readback) asks this module, so the meaning of "yielded", "complete" or "recovery required" is
decided once.

Identities
  investigation  a claim id, or PROGRAMME--SLUG for a programme investigation lease
  experiment     <recipe>@<pin>#<registration digest, 16 hex>: one frozen comparison
  attempt        <recipe>/<UTC start>-<pin12>: one authorised execution (bench/receipt.sh)
  batch          <attempt>/batch-NNNN: one independently valid balanced unit of that attempt
A ready tag is a publication signal for an experiment's pin, not the experiment itself.

Receipts (receipts/<attempt>/<event>.json on origin's evidence branch, append-only):
  started.json      as before; cooperative attempts add cooperative, registration,
                    investigation, purpose, batches, batch_seconds, budget_seconds
  batch-NNNN.json   one per completed, archived batch (partial progress, never final evidence)
  suspended.json    explicit suspension or supersession, with reason
  evidence.json     final evidence; cooperative attempts add completeness = "final"
  ended.json        as before
"""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import math
import re

SHA = re.compile(r"[0-9a-f]{40}")
# One id part: lowercase, never containing "--", so PROGRAMME--SLUG and PROGRAMME--SLUG--action
# (a continuation key) split without ambiguity at their "--" separators.
PART = r"[a-z0-9](?:[a-z0-9._]|-(?!-)){0,79}"
INVESTIGATION = re.compile(rf"{PART}(?:--{PART})?")
RECIPE = re.compile(r"[A-Za-z0-9._-]+")
ATTEMPT = re.compile(r"(?P<recipe>[A-Za-z0-9._-]+)/(?P<stamp>\d{8}T\d{6}Z)-(?P<pin12>[0-9a-f]{12})")
EVENT = re.compile(r"started|evidence|ended|suspended|batch-(?P<index>\d{4})")

# Registered purpose -> the natural consequence of a returned result. Fixed before data.
PURPOSES = {
    "mechanism": "update understanding within the investigation",
    "comparative-development": "select or refine the next variant within the investigation",
    "transfer-confirmation": "consider production integration (ordinary C6 path)",
    "adoption-qualification": "existing acceptance lifecycle",
    "release-validation": "existing release gate",
    # historical schema-1 plans (bench-cooperative-demo); no adoption consequence
    "protocol-demo": "none: protocol demonstration",
    "diagnostic": "update understanding within the investigation",
}
RESEARCH_PURPOSES = {"mechanism", "comparative-development", "protocol-demo", "diagnostic"}
# Adoption qualification and release validation stay atomic unless a future, independently
# reviewed registration proves a divisible protocol valid.
COOPERATIVE_PURPOSES = RESEARCH_PURPOSES | {"transfer-confirmation"}
ROLES = ("candidate", "baseline", "reference", "recovery_base")
MAX_BATCH_SECONDS = 1800
MAX_BUDGET_SECONDS = 4 * 3600
MAX_INVESTIGATION_SECONDS = 48 * 3600  # a finite ceiling on one investigation's physical effort
STALL_HOURS = 3  # a yielded attempt without progress this long is a scheduling observation
SUSPEND_REASONS = {
    "superseded": "superseded",  # a newer variant replaces it; history kept
    "abandoned": "superseded",  # the investigator ends it; no outstanding obligation
    "held": "suspended",  # hold/<recipe> set between batches; resumable when lifted
    "removed": "suspended",  # queue row removed between batches; resumable if restored
    "moved": "suspended",  # ready tag moved between batches; superseded once declared
}

# Attempt states. "complete" is the only state that satisfies a final-evidence continuation.
STATES = (
    "running",  # started, no batch or end yet (atomic: inside its ETA)
    "overdue",  # atomic only: past overdue_at, no end
    "unended",  # atomic only: no estimate, long past start
    "yielded",  # cooperative: >= 1 archived batch, more registered, resumable
    "stalled",  # cooperative: yielded, no progress for STALL_HOURS (scheduling, not overrun)
    "complete",  # final evidence for the whole registered grid
    "recovery-required",  # ended or exhausted without final evidence; recover, never rerun
    "suspended",  # explicit, resumable suspension between batches
    "superseded",  # explicit supersession/abandonment, or (atomic only) a later start
    "malformed",  # receipts inconsistent; never guessed at
)
CONTINUATION = {
    "running": ("waiting", "attempt running; waiting for completion"),
    "overdue": ("waiting", "attempt overdue (observation, not a verdict)"),
    "unended": ("waiting", "attempt unended (observation, not a verdict)"),
    "yielded": ("waiting", "partial progress archived; waiting for the remaining batches"),
    "stalled": ("waiting", "yielded and awaiting its next batch (scheduling delay)"),
    "complete": ("ready", "final evidence archived; read and judge it, a bundle is not a PASS"),
    "recovery-required": ("failed", "ended without final evidence: recover publication, never rerun"),
    "suspended": ("waiting", "suspended between batches; resumes only at the same pin"),
    "superseded": ("superseded", "attempt superseded or abandoned; history preserved"),
    "malformed": ("unknown", "receipts inconsistent"),
}


class LifecycleError(ValueError):
    pass


def ts(value):
    try:
        return dt.datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=dt.timezone.utc)
    except (TypeError, ValueError):
        return None


def registration_digest(plan):
    """sha256 of the canonical JSON plan (identical to bench/cooperative.py)."""
    return hashlib.sha256(json.dumps(plan, sort_keys=True).encode()).hexdigest()


def experiment_id(recipe, pin, registration):
    if not RECIPE.fullmatch(recipe) or not SHA.fullmatch(pin or ""):
        raise LifecycleError("experiment needs a recipe and an exact 40-hex pin")
    if not re.fullmatch(r"[0-9a-f]{64}", registration or ""):
        raise LifecycleError("experiment needs a 64-hex registration digest")
    return f"{recipe}@{pin}#{registration[:16]}"


def batch_id(attempt, index):
    if not ATTEMPT.fullmatch(attempt):
        raise LifecycleError(f"bad attempt id {attempt!r}")
    return f"{attempt}/batch-{index:04d}"


def validate_registration(plan):
    """Errors for a frozen cooperative plan; [] when admissible. Schema 1 is the historical demo."""
    errs = []
    if not isinstance(plan, dict):
        return ["plan is not an object"]
    schema = plan.get("schema", 1)
    purpose = plan.get("purpose")
    if purpose not in PURPOSES:
        errs.append(f"unknown purpose {purpose!r}")
    elif purpose not in COOPERATIVE_PURPOSES:
        errs.append(f"{purpose} stays atomic: not a cooperative purpose")
    for key in ("batches", "rounds_per_batch", "warmups"):
        v = plan.get(key)
        if type(v) is not int or not 1 <= v <= 100:
            errs.append(f"invalid finite {key}")
    budget = plan.get("budget_seconds")
    if not _finite(budget) or not 0 < budget <= MAX_BUDGET_SECONDS:
        errs.append("invalid cumulative budget_seconds")
    if schema == 1:
        if purpose not in ("protocol-demo", "diagnostic"):
            errs.append("schema 1 is only the historical protocol demonstration")
        return errs
    if schema != 2:
        return errs + [f"unknown schema {schema!r}"]
    inv = plan.get("investigation")
    if not isinstance(inv, str) or not INVESTIGATION.fullmatch(inv):
        errs.append("schema 2 needs an investigation id (claim or PROGRAMME--SLUG)")
    bs = plan.get("batch_seconds")
    if not _finite(bs) or not 0 < bs <= MAX_BATCH_SECONDS:
        errs.append(f"batch_seconds must be in (0, {MAX_BATCH_SECONDS}]")
    elif isinstance(budget, (int, float)) and type(plan.get("batches")) is int:
        if bs * plan["batches"] < budget * 0.5:
            errs.append("batch_seconds x batches must plausibly cover the budget")
    roles = plan.get("roles")
    if not isinstance(roles, dict) or not SHA.fullmatch(str(roles.get("candidate", ""))):
        errs.append("roles.candidate must be an exact 40-hex pin")
    else:
        for role, sha in roles.items():
            if role not in ROLES or not SHA.fullmatch(str(sha)):
                errs.append(f"bad role {role!r}")
    ib = plan.get("investigation_budget_seconds")
    if ib is not None and (
        not _finite(ib) or ib > MAX_INVESTIGATION_SECONDS or ib < (budget if _finite(budget) else 0)
    ):
        errs.append(
            "investigation_budget_seconds must be finite, at most "
            f"{MAX_INVESTIGATION_SECONDS}, and cover this experiment's budget"
        )
    if "forecast_receipt" in plan:
        errs.extend(_validate_forecast_receipt(plan["forecast_receipt"], plan))
    return errs


def _validate_forecast_receipt(receipt, plan):
    """Validate an optional embedded forecast_receipt using sibling forecast_receipt.py."""
    import importlib.util
    import pathlib
    import sys

    mod = sys.modules.get("forecast_receipt")
    if mod is None:
        path = pathlib.Path(__file__).resolve().parent / "forecast_receipt.py"
        if not path.exists():
            return ["forecast_receipt: validator frontier/tools/forecast_receipt.py unavailable"]
        spec = importlib.util.spec_from_file_location("forecast_receipt", path)
        mod = importlib.util.module_from_spec(spec)
        sys.modules["forecast_receipt"] = mod
        spec.loader.exec_module(mod)
    return [f"forecast_receipt: {err}" for err in mod.validate_receipt(receipt, plan=plan)]


def bundle_roles(commits_txt):
    """{role: sha} from a bundle's commits.txt; only labelled lines carry a role.

    `head` (the dispatched ready pin) and `candidate` are the candidate role. A bare SHA, or
    one under an unknown label, is kept as `unlabelled` and never matches as a candidate.
    """
    roles = {}
    for line in (commits_txt or "").splitlines():
        parts = line.strip().lower().split()
        if not parts:
            continue
        if len(parts) >= 2 and SHA.fullmatch(parts[1]):
            label = {"head": "candidate"}.get(parts[0].rstrip(":"), parts[0].rstrip(":"))
            label = label if label in ROLES else "unlabelled"
            roles.setdefault(label, parts[1])
        else:
            for sha in SHA.findall(line.lower()):
                roles.setdefault("unlabelled", sha)
    return roles


def completeness_record(attempt, registration, index, batches):
    """The completeness.json every cooperative bundle carries (partial or final)."""
    return {
        "schema": 1,
        "attempt": attempt,
        "registration": registration,
        "batch": index,
        "batches": batches,
        "completeness": "final" if index + 1 == batches else "partial",
    }


def bundle_is_final(completeness):
    """None for a historical bundle without completeness.json; else whether it is final."""
    if completeness is None:
        return None
    if not isinstance(completeness, dict) or completeness.get("completeness") not in (
        "partial",
        "final",
    ):
        raise LifecycleError("malformed completeness.json")
    final = completeness["completeness"] == "final"
    last = completeness.get("batch", -1) + 1 == completeness.get("batches")
    # an overrun last batch is archived partial: the attempt ends without final evidence
    if final != last and not (last and not final and completeness.get("overran") is True):
        raise LifecycleError("completeness.json contradicts its batch position")
    return final


def _batches(events, started):
    rows = []
    for name, rec in events.items():
        m = EVENT.fullmatch(name)
        if m and m["index"] is not None:
            rows.append((int(m["index"]), rec))
    rows.sort(key=lambda r: r[0])
    for want, (got, rec) in enumerate(rows):
        if got != want:
            raise LifecycleError(f"missing batch receipt {want:04d}")
        if rec.get("malformed"):
            raise LifecycleError(f"malformed batch receipt {got:04d}")
        if rec.get("index") != got or rec.get("registration") != started.get("registration"):
            raise LifecycleError(f"batch receipt {got:04d} names another batch or registration")
        if rec.get("completeness") != "partial" and got + 1 != started.get("batches"):
            raise LifecycleError(f"batch receipt {got:04d} claims final completeness")
    return [r for _, r in rows]


def interpret(events, now, attempt="", later_start=None, overrun_hours=12):
    """One attempt's lifecycle from its receipts: {state, detail, batches_done, cooperative}.

    `events` maps event name -> receipt dict (or {"malformed": reason}). `later_start` is the id
    of a later attempt started on the same machine: it supersedes only an *atomic* unended
    attempt, never a cooperative one, which legitimately yields to later work.
    """
    st, evd, end = (events.get(k) or {} for k in ("started", "evidence", "ended"))
    out = {"attempt": attempt, "cooperative": bool(st.get("cooperative")), "batches_done": 0}
    bad = [k for k, v in events.items() if isinstance(v, dict) and v.get("malformed")]
    if bad:
        return {**out, "state": "malformed", "detail": f"malformed receipt(s): {', '.join(sorted(bad))}"}
    if not st:
        return {**out, "state": "malformed", "detail": "no started receipt"}
    has_batch = any(EVENT.fullmatch(k) and k.startswith("batch-") for k in events)
    if has_batch and not st.get("cooperative"):
        return {**out, "state": "malformed", "detail": "batch receipts on an atomic attempt"}
    if not st.get("cooperative"):
        return {**out, **_atomic(st, evd, end, now, later_start, overrun_hours)}
    try:
        done = _batches(events, st)
    except LifecycleError as exc:
        return {**out, "state": "malformed", "detail": str(exc)}
    total = st.get("batches")
    out["batches_done"] = len(done)
    if evd:
        if evd.get("completeness") != "final" or len(done) != total:
            return {**out, "state": "malformed", "detail": "evidence receipt without a complete final grid"}
        detail = f"{len(done)}/{total} batches; final {evd.get('run')}"
        if end and end.get("exit") not in (0, None):
            # A nonzero end with final evidence is a failed *publication* later recovered
            # (`just submit-bundle` of the retained final bundle), not contradictory data: final
            # evidence is only published after the complete grid verifies. It counts only for
            # the same registration, a final last batch receipt and no overrun; ended.json
            # stays as history.
            if (
                evd.get("registration") not in (None, st.get("registration"))
                or done[-1].get("completeness") != "final"
                or any(r.get("overran") for r in done)
            ):
                return {**out, "state": "malformed", "detail": f"final evidence but exit {end.get('exit')}"}
            detail += f"; publication recovered after exit {end.get('exit')}"
        return {**out, "state": "complete", "detail": detail}
    if end:
        over = [r.get("index") for r in done if r.get("overran")]
        why = (
            f"; batch {over[0]:04d} overran batch_seconds (partial evidence for a redesigned experiment)"
            if over
            else ""
        )
        return {
            **out,
            "state": "recovery-required",
            "detail": f"ended exit {end.get('exit')} after {len(done)}/{total} batches without final evidence{why}",
        }
    sus = events.get("suspended")
    if sus:
        state = SUSPEND_REASONS.get(sus.get("reason"), "suspended")
        return {**out, "state": state, "detail": f"{sus.get('reason')}: {sus.get('note', '')}".strip()}
    if total is not None and len(done) >= total:
        return {**out, "state": "recovery-required", "detail": "all batches archived, final publication missing"}
    if not done:
        start = ts(st.get("started_at"))
        bs = st.get("batch_seconds")
        if start and isinstance(bs, (int, float)) and now - start > dt.timedelta(seconds=2 * bs + 600):
            return {**out, "state": "overdue", "detail": "first batch past twice its registered batch bound"}
        return {**out, "state": "running", "detail": f"0/{total} batches; first batch in progress"}
    last = ts(done[-1].get("active_ended_at"))
    if last and now - last >= dt.timedelta(hours=STALL_HOURS):
        return {**out, "state": "stalled", "detail": f"{len(done)}/{total} batches; no progress since {last:%H:%MZ}"}
    return {**out, "state": "yielded", "detail": f"{len(done)}/{total} batches archived; resumable"}


def _atomic(st, evd, end, now, later_start, overrun_hours):
    if evd:
        return {"state": "complete", "detail": f"evidence {evd.get('run')}"}
    if end:
        return {"state": "recovery-required", "detail": f"ended exit {end.get('exit')} without evidence"}
    if later_start:
        return {"state": "superseded", "detail": f"no end receipt, and {later_start} started after it"}
    overdue = ts(st.get("overdue_at"))
    if overdue and now >= overdue:
        return {"state": "overdue", "detail": "past overdue_at without an end"}
    start = ts(st.get("started_at"))
    if not overdue and start and now - start >= dt.timedelta(hours=overrun_hours):
        return {"state": "unended", "detail": "no estimate, no end"}
    return {"state": "running", "detail": "in progress"}


def continuation_observation(state):
    """(continuation observation state, detail) for an attempt state."""
    if state is None:
        return "waiting", "not yet attempted"
    return CONTINUATION.get(state, ("unknown", f"unknown lifecycle state {state!r}"))


def exploratory_attempt(*receipts):
    """Whether any receipt of an attempt carries a lane label (the exploratory lane)."""
    return any(isinstance(r, dict) and r.get("lane") for r in receipts)


def evidence_matches(evidence, started, recipe, pin, role="candidate"):
    """Whether an attempt's final evidence is exactly `recipe` with `pin` in `role`.

    Final only: a cooperative evidence receipt must say completeness = final. The role comes
    from the receipt's `roles`, else (historical receipts) the attempt's dispatched pin is the
    candidate and no other role can be inferred.
    """
    if not evidence or not started or started.get("recipe") != recipe:
        return False
    if exploratory_attempt(started, evidence):
        return False  # never acceptance or adoption evidence (frontier/OPERATIONS.md)
    if started.get("cooperative") and evidence.get("completeness") != "final":
        return False
    return pin in role_pins(started, evidence, role)


def role_pins(started, evidence=None, role="candidate"):
    """The pins an attempt's final evidence speaks for in `role`.

    A registered plan cannot name the commit it is frozen in, so the dispatched ready pin
    (started.pin, the source the runner measured from) also speaks as candidate, unless that
    SHA is registered in another role. A baseline, reference or recovery-base SHA never
    speaks as candidate.
    """
    started = started or {}
    roles = (evidence or {}).get("roles") or started.get("roles")
    roles = roles if isinstance(roles, dict) else {}
    out = set()
    if SHA.fullmatch(str(roles.get(role, ""))):
        out.add(roles[role])
    dispatched = started.get("pin")
    others = {v for k, v in roles.items() if k != "candidate"}
    if role == "candidate" and SHA.fullmatch(str(dispatched or "")) and dispatched not in others:
        out.add(dispatched)
    return out


def clocks(events, ready_at=None):
    """Four separate clocks in seconds (None when not derivable from receipts)."""
    st = events.get("started") or {}
    start = ts(st.get("started_at"))
    rows = sorted(
        (v for k, v in events.items() if k.startswith("batch-") and isinstance(v, dict)),
        key=lambda r: r.get("index", 0),
    )
    windows = [(ts(r.get("active_started_at")), ts(r.get("active_ended_at"))) for r in rows]
    windows = [(a, b) for a, b in windows if a and b and b >= a]
    active = sum((b - a).total_seconds() for a, b in windows) if windows else None
    waiting = None
    if len(windows) > 1:
        waiting = sum(max(0.0, (windows[i + 1][0] - windows[i][1]).total_seconds()) for i in range(len(windows) - 1))
    evd = events.get("evidence") or {}
    returned = ts(evd.get("published_at")) or ts((events.get("ended") or {}).get("ended_at"))
    ready = ts(ready_at) if isinstance(ready_at, str) else ready_at
    return {
        "queue_delay": (start - ready).total_seconds() if ready and start else None,
        "active_execution": active,
        "yielded_waiting": waiting,
        "feedback_latency": (returned - ready).total_seconds() if ready and returned and evd else None,
    }


def _finite(v):
    return type(v) in (int, float) and math.isfinite(v)


def investigation_spend(attempts, investigation, strict=False):
    """Physical effort (seconds) charged to `investigation` across all its attempts.

    `attempts` maps attempt id -> events. Cooperative attempts are charged their batch receipts'
    effort_seconds; atomic attempts registered to the investigation their start-to-end span.
    With `strict` (an authority decision reads it), anything that could under-count raises
    LifecycleError instead: a malformed receipt of the investigation's attempts, or an effort
    that is missing, non-numeric, negative or not finite.
    """
    total = 0.0
    for attempt, events in attempts.items():
        st = events.get("started") or {}
        if st.get("investigation") != investigation:
            continue
        if strict and any(isinstance(v, dict) and v.get("malformed") for v in events.values()):
            raise LifecycleError(f"malformed receipt(s) of {attempt}: its spend cannot be read")
        if st.get("cooperative"):
            for k, v in events.items():
                if not k.startswith("batch-") or not isinstance(v, dict) or v.get("malformed"):
                    continue
                effort = v.get("effort_seconds")
                if not _finite(effort) or effort < 0:
                    if strict:
                        raise LifecycleError(f"{attempt} {k}: effort_seconds {effort!r} is not a spend")
                    continue
                total += effort
        else:
            a, b = ts(st.get("started_at")), ts((events.get("ended") or {}).get("ended_at"))
            if a and b and b >= a:
                total += (b - a).total_seconds()
    return total


def investigation_ceiling(attempts, investigation):
    """The investigation_budget_seconds its earliest started attempt recorded, else None. A
    later registration cannot raise it (LIFECYCLE.md section 2: constant across experiments)."""
    first = None
    for attempt, events in attempts.items():
        st = events.get("started") or {}
        if st.get("investigation") != investigation or not _finite(st.get("investigation_budget_seconds")):
            continue
        start = _attempt_start(attempt)
        if start is not None and (first is None or start < first[0]):
            first = (start, st["investigation_budget_seconds"])
    return first[1] if first else None


def disposition(purpose):
    """The natural consequence of returned evidence, fixed by the registered purpose."""
    return PURPOSES.get(purpose, "existing acceptance lifecycle (unregistered purpose)")


def _attempt_start(attempt):
    m = ATTEMPT.fullmatch(attempt or "")
    if not m:
        return None
    return dt.datetime.strptime(m["stamp"], "%Y%m%dT%H%M%SZ").replace(tzinfo=dt.timezone.utc)


def evidence_state(attempts, recipe, pin, now, role="candidate"):
    """(state, attempt, evidence receipt) for evidence:<recipe>@<pin>, receipts only.

    `attempts` maps attempt id -> events for every attempt the reader fetched (all recipes, so
    a later start on the one machine can be seen). An attempt is this dependency's when its
    recipe is `recipe` and its candidate is `pin` (a baseline or reference role never is). Any
    attempt whose final evidence `evidence_matches` makes the state `complete`; otherwise the
    newest such attempt's `interpret` state decides; (None, None, None) when none was started
    (the caller may then consult historical archives, excluding partial bundles).
    """
    order = sorted(
        (a for a in attempts if _attempt_start(a) is not None), key=lambda a: (_attempt_start(a), a)
    )
    later = {a: (order[i + 1] if i + 1 < len(order) else None) for i, a in enumerate(order)}
    mine = []
    for a in order:
        events = attempts[a] or {}
        if a.split("/", 1)[0] != recipe:
            continue
        st = events.get("started") or {}
        if exploratory_attempt(st, events.get("evidence"), events.get("ended")):
            continue  # a labelled run is no one's evidence: the production run it was not is still owed
        if not st or st.get("malformed"):
            # unreadable start: only an exact pin12 match is ours, and then it is malformed
            if role == "candidate" and a.endswith("-" + pin[:12]):
                mine.append(a)
            continue
        if pin in role_pins(st, events.get("evidence"), role):
            mine.append(a)
    if not mine:
        return None, None, None
    for a in reversed(mine):
        events = attempts[a]
        res = interpret(events, now, a, later_start=later.get(a))
        evd = events.get("evidence")
        if res["state"] == "complete" and evidence_matches(evd, events.get("started"), recipe, pin, role):
            return "complete", a, evd
    newest = mine[-1]
    res = interpret(attempts[newest], now, newest, later_start=later.get(newest))
    state = res["state"]
    if state == "complete":  # final evidence present but not for this role/pin: never ready
        state = "malformed"
    return state, newest, None


def investigation_owner(investigation):
    """(claim card id, slug or None) of an investigation id; the claim is the text before `--`."""
    if not isinstance(investigation, str) or not INVESTIGATION.fullmatch(investigation):
        raise LifecycleError(f"bad investigation id {investigation!r}")
    head, sep, slug = investigation.partition("--")
    return head, (slug if sep else None)
