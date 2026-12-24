#!/usr/bin/env python3
"""Convergence pressure: sense mature chains that are not converging, read-only.

A *chain* is one fundamental advance or release on its way to a disposition: an exact-pin
result (returned evidence, a frozen verdict, a verified candidate) and what still stands
between it and integration, publication or a scoped STOP. The sensor reads shared state and
says, for each mature chain, whether it is converging and, if not, the concrete reason and
the smallest legitimate next disposition. It never accepts, waives, dispatches, assigns or
edits a claim; `accepted` is copied from the record and never derived.

Three observed signals make pressure, each from recorded facts rather than age alone:
- *passed over*: the verified next action has been eligible and unheld while other sessions
  acquired other claims (distinct hold acquisitions after it became eligible);
- *obligations accumulating*: at least two required follow-ons without a recorded causing
  verdict were opened since the result, and more opened than resolved;
- *re-pinned without a material change*: the candidate moved twice or more to a pin whose
  diff does not touch its own inputs.
A follow-on caused by a recorded verdict (VOID, NOT ADOPTED, a failed clause) is justified
correction, not delay. Optional and independent follow-ons are listed as opportunities and
never counted as prerequisites. A chain in execution, held, capability-blocked, behind an
owner-only gate, immature, of unknown state or already dispositioned carries no pressure;
an owner decision is listed once, without polling. Quiet state suppresses new pressure.

Usage:
  convergence.py [--json] [--can caps] [--now ISO]     # live, read-only
The pure core is `sense(chains, env)`; its frozen fixtures are in frontier/convergence/.
"""

from __future__ import annotations

import argparse
import datetime as dt
import importlib.util
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
NO_PRESSURE_STATES = (
    "dispositioned",
    "unknown",
    "immature",
    "owner-gate",
    "held",
    "moving",
    "capability-blocked",
)


def _t(value):
    if value is None:
        return None
    if isinstance(value, dt.datetime):
        return value
    s = str(value).strip().replace("Z", "+00:00")
    t = dt.datetime.fromisoformat(s)
    return t if t.tzinfo else t.replace(tzinfo=dt.timezone.utc)


def _hours(a, b):
    if a is None or b is None:
        return None
    return round((b - a).total_seconds() / 3600.0, 1)


def _passed_over(eligible, now, env, chain_id=None):
    """Distinct acquisitions of other claims after `eligible` (None when pickup history is unknown)."""
    win = env.get("acquisitions_window")
    if win is not None:
        if eligible is not None and eligible <= _t(win["from"]) and _t(win["to"]) <= now:
            return int(win["count"])
        return None
    acq = env.get("acquisitions")
    if acq is None or eligible is None:
        return None
    count = 0
    for a in acq:
        if isinstance(a, dict):
            if chain_id and a.get("claim") == chain_id:
                continue
            ts = _t(a.get("at"))
        else:
            ts = _t(a)
        if ts is not None and eligible < ts <= now:
            count += 1
    return count


def _sense_one(ch, now, env, owner):
    result = ch.get("result") or {"kind": "none"}
    nxt = ch.get("next") or {}
    mature_at = _t(result.get("at")) if result.get("kind", "none") != "none" else None
    eligible = _t(nxt.get("eligible_since"))
    obligations = ch.get("obligations") or []
    required = [o for o in obligations if o.get("role", "required") == "required"]
    open_req = [o for o in required if not o.get("resolved") or _t(o["resolved"]) > now]
    opportunities = sorted(
        o["id"]
        for o in obligations
        if o.get("role") in ("optional", "independent") and not o.get("resolved")
    )
    out = {
        "id": ch["id"],
        "kind": ch.get("kind", ""),
        "state": "actionable",
        "pressure": False,
        "accepted": bool(ch.get("accepted")),
        "verdict": result.get("verdict", ""),
        "next": nxt.get("action", ""),
        "next_kind": nxt.get("kind", ""),
        "required_open": len(open_req),
        "opportunities": opportunities,
        "reasons": [],
        "metrics": {
            "mature_hours": _hours(mature_at, now),
            "next_wait_hours": _hours(eligible, now),
        },
    }
    reasons = out["reasons"]

    terminal = ch.get("terminal")
    if terminal:
        out["state"] = "dispositioned"
        reasons.append(f"dispositioned: {terminal.get('kind')} at {terminal.get('at')}")
        return out
    unknown = []
    if ch.get("history", "incomplete") != "complete":
        unknown.append("history incomplete")
    unknown += [f"missing {m}" for m in ch.get("missing") or []]
    cur, cand = ch.get("current_pin"), ch.get("candidate_pin")
    if cur and cand and cur != cand:
        unknown.append(f"stale pin ({cur[:8]} recorded, candidate {cand[:8]})")
    if unknown:
        out["state"] = "unknown"
        reasons += [f"unknown: {u}" for u in unknown]
        return out
    if mature_at is None and result.get("kind", "none") == "none":
        out["state"] = "immature"
        reasons.append("no exact-pin result yet: ordinary work, not convergence")
        return out
    kind = nxt.get("kind", "")
    if kind == "owner":
        out["state"] = "owner-gate"
        decision = nxt.get("owner_decision") or nxt.get("action", "")
        owner.setdefault(decision, set()).add(ch["id"])
        reasons.append(
            "owner-only gate (decision listed once below; no agent pressure, no polling)"
        )
        return out
    if nxt.get("held_by"):
        out["state"] = "held"
        reasons.append(f"next action held by {nxt['held_by']}")
        return out
    if kind in ("executing", "external"):
        out["state"] = "moving"
        reasons.append(f"in execution: {nxt.get('action', '')}")
        return out
    can = env.get("can")
    missing_caps = sorted(set(nxt.get("needs") or []) - set(can)) if can is not None else []
    if missing_caps:
        out["state"] = "capability-blocked"
        reasons.append(f"needs {', '.join(missing_caps)} (unmet here; report, do not work around)")
        return out

    signals = []
    passed = _passed_over(eligible, now, env, chain_id=ch["id"])
    if passed is None:
        reasons.append("pickup history unknown (not zero)")
    elif passed >= 1:
        signals.append(
            f"passed over by {passed} acquisitions in {out['metrics']['next_wait_hours']} h "
            "since the next action became eligible"
        )
    if mature_at is not None:
        opened = [o for o in required if not o.get("cause") and _t(o["opened"]) > mature_at]
        resolved = [
            o for o in required if o.get("resolved") and mature_at < _t(o["resolved"]) <= now
        ]
        if len(opened) >= 2 and len(opened) > len(resolved):
            signals.append(
                f"obligations accumulating: {len(opened)} opened, {len(resolved)} "
                "resolved since the result"
            )
    pins = sorted(ch.get("pins") or [], key=lambda p: _t(p["at"]))
    moves = pins[1:]
    nonmaterial = sum(1 for p in moves if p.get("material") is False)
    unknown_moves = sum(1 for p in moves if p.get("material") is None)
    if nonmaterial >= 2:
        signals.append(f"re-pinned {nonmaterial} times without a material change")
    if unknown_moves:
        reasons.append(f"materiality unknown for {unknown_moves} pin move(s)")
    if ch.get("pins_unrecorded"):
        reasons.append("pin history unrecorded (ready tags keep none)")
    reasons[:0] = signals
    if env.get("quiet"):
        reasons.append("quiet: no new pressure while the swarm is quiet")
    else:
        out["pressure"] = bool(signals)
    return out


def sense(chains, env):
    """Pure: chain records and an environment in, sensed chains out. Mutates nothing."""
    now = _t(env["now"])
    owner, seen, dups, sensed = {}, set(), [], []
    for ch in sorted(chains, key=lambda c: c["id"]):
        if ch["id"] in seen:
            if ch["id"] not in dups:
                dups.append(ch["id"])
            continue
        seen.add(ch["id"])
        sensed.append(_sense_one(ch, now, env, owner))
    sensed.sort(
        key=lambda c: (
            not c["pressure"],
            c["state"] == "dispositioned",
            -(c["metrics"]["mature_hours"] or 0.0),
            c["id"],
        )
    )
    return {
        "now": env["now"],
        "chains": sensed,
        "duplicates": sorted(dups),
        "owner_decisions": [
            {"decision": d, "chains": sorted(ids)} for d, ids in sorted(owner.items())
        ],
    }


def format_lines(out, include_dispositioned=False):
    """Plain brief/status lines; dispositioned chains are omitted unless asked."""
    lines = []
    for c in out["chains"]:
        if c["state"] == "dispositioned" and not include_dispositioned:
            continue
        tag = f"`{c['state']}`" + (", convergence pressure" if c["pressure"] else "")
        age = c["metrics"]["mature_hours"]
        age_note = f" (mature {age} h)" if age is not None else ""
        why = "; ".join(c["reasons"]) or "converging"
        opp = (
            f"; independent opportunities: {', '.join(c['opportunities'])}"
            if c["opportunities"]
            else ""
        )
        nxt = c["next"] or "unknown"
        lines.append(f"- **{c['id']}** [{tag}]{age_note}: next {nxt}. {why}{opp}")
    for d in out["owner_decisions"]:
        lines.append(
            f"- owner decision (once, not an assignment): {d['decision']} "
            f"[{', '.join(d['chains'])}]"
        )
    return lines or ["- none"]


# ---- live adapter: shared state -> chain records (read-only) -------------------------------


def _frontier():
    spec = importlib.util.spec_from_file_location("frontier", HERE / "frontier.py")
    mod = importlib.util.module_from_spec(spec)
    sys.modules.setdefault("frontier", mod)
    spec.loader.exec_module(mod)
    return mod


def _commit_time(fr, rev):
    rc, out = fr.git("log", "-1", "--format=%cI", rev)
    return out.strip() if rc == 0 and out.strip() else None


def _added_time(fr, path):
    rc, out = fr.git("log", "--diff-filter=A", "--format=%cI", "origin/master", "--", str(path))
    lines = [x for x in out.splitlines() if x.strip()] if rc == 0 else []
    return lines[-1] if lines else None


def _acquisitions(fr, has_holds=False):
    """First hold commit time and claim id per (claim, session) on origin's hold refs."""
    rc, out = fr.git("log", "--remotes=origin/hold/*", "--format=%cI|%s")
    if rc != 0:
        return None
    first = {}
    for line in out.splitlines():
        t, _, subj = line.partition("|")
        m = re.match(r"hold (\S+): \S+ (\S+)$", subj)
        if m and (m.groups() not in first or t < first[m.groups()]):
            first[m.groups()] = t
    if has_holds and not first:
        return None
    return sorted(
        [{"claim": cid, "at": t} for (cid, _sess), t in first.items()],
        key=lambda x: (x["at"], x["claim"]),
    )


def _blocker_fields(blockers):
    held, needs, missing, owner = None, [], [], None
    for b in blockers:
        if b.startswith("held by ") or b.startswith("blocked by live hold "):
            held = held or b.removeprefix("held by ").removeprefix("blocked by live hold ")
        elif b.startswith("capability-blocked (needs "):
            needs += [x.strip() for x in b[len("capability-blocked (needs ") : -1].split(",")]
        elif b.startswith("needs_louis: "):
            owner = b.removeprefix("needs_louis: ")
        elif b in ("open flag", "unverified evidence", "ambiguous recipe join"):
            missing.append(b)
    return held, needs, missing, owner


STAGE_NEXT = {
    "returned-unread": ("evidence-returned", "readback"),
    "diagnostic-pass": ("diagnostic-pass", "validate"),
    "adoption-passed": ("adoption-pass", "integrate"),
    "queued": ("candidate-pinned", "executing"),
}


def chains_from_state(can=None, now=None):
    """Build chain records from claims, holds, PRs, queue and evidence. Writes nothing."""
    fr = _frontier()
    claims = fr.load("claims")
    by_id = {c["id"]: c for c in claims}
    all_holds = fr.holds(fetch=True, strict=False)
    flags = fr.open_flags(fetch=False, strict=False)
    prs, pr_error = fr.read_open_prs()
    review_lines, pending = fr.review_projection(claims, prs, pr_error)
    queue_state = fr.read_workstation_queue_state(fetch=True)
    pressure = fr.workstation_pressure(
        claims, all_holds, flags, prs, pr_error, review_lines, pending, queue_state, can=can
    )
    r2r = fr.result_to_release(
        claims,
        all_holds,
        flags,
        prs,
        pr_error,
        review_lines,
        pending,
        queue_state,
        pressure,
        can=can,
    )
    rc, shallow = fr.git("rev-parse", "--is-shallow-repository")
    history = "complete" if rc == 0 and shallow.strip() == "false" else "incomplete"
    held = {k: v for k, (_, v) in all_holds.items() if fr.live(v)}
    chains, missing_all = [], []
    if r2r.get("fail_closed"):
        missing_all.append(r2r["fail_closed"])
    if pr_error and not any(pr_error in m for m in missing_all):
        missing_all.append(f"open PRs unavailable: {pr_error}")

    def ev_time(text):
        m = re.search(r"origin/evidence ([0-9a-f]{7,40})", text or "")
        return _commit_time(fr, m.group(1)) if m else None

    for item in r2r.get("items") or []:
        stage = item.get("stage", "")
        if stage not in STAGE_NEXT and stage != "unknown":
            continue
        c = by_id.get(item["id"], {})
        rkind, nkind = STAGE_NEXT.get(stage, ("unknown", "validate"))
        held_by, needs, missing, owner = _blocker_fields(item.get("blockers") or [])
        at = ev_time(item.get("evidence"))
        chains.append(
            {
                "id": item["id"],
                "kind": "adoption",
                "result": {"kind": rkind, "at": at, "verdict": stage},
                "accepted": False,
                "obligations": [],
                "pins": [],
                "pins_unrecorded": True,
                "next": {
                    "action": item.get("action", ""),
                    "kind": "owner" if owner else nkind,
                    "owner_decision": owner,
                    "eligible_since": at,
                    "held_by": held_by,
                    "needs": needs or list(c.get("needs") or []),
                },
                "history": history,
                "missing": missing + (["stage unknown"] if stage == "unknown" else []),
            }
        )

    for c in claims:
        if c.get("status") in ("done", "dropped"):
            continue
        if c["id"].startswith("release-"):
            chains.append(_release_chain(fr, c, queue_state, held, history))
        elif c.get("kind") == "decision" and c.get("needs_louis"):
            opened = _added_time(fr, c["_path"])
            chains.append(
                {
                    "id": c["id"],
                    "kind": "decision",
                    "result": {"kind": "owner-pending", "at": opened, "verdict": ""},
                    "accepted": False,
                    "obligations": [],
                    "pins": [],
                    "next": {
                        "action": f"owner decision {c['id']}",
                        "kind": "owner",
                        "owner_decision": f"{c['id']}: {c['needs_louis'][:140]}",
                        "eligible_since": opened,
                    },
                    "history": history,
                }
            )
    env = {
        "now": now or dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "quiet": _quiet(fr),
        "can": sorted(can) if can else None,
        "acquisitions": _acquisitions(fr, has_holds=bool(all_holds)),
    }
    for ch in chains:
        ch.setdefault("missing", [])
        ch["missing"] = ch["missing"] + missing_all
    return chains, env


def _quiet(fr):
    try:
        state = fr.rest_state()
    except Exception:  # noqa: BLE001 - unreadable quiet state fails closed as quiet
        return True
    return not state or state[0] in ("quiet", "drain")


def _release_chain(fr, c, queue_state, held, history):
    """A live release claim: returned, unread release evidence is its next gate."""
    ver = c["id"].removeprefix("release-").replace("-", "")
    recipes = [
        r
        for r in (queue_state.get("ready_tags") or {})
        if r
        in (
            "bench-release-preflight",
            f"bench-recalibrate-{ver}",
            "bench-release-scaling",
            "bench-crossover",
        )
    ]
    deltas = [(p, h) for p, h in fr._read_delta_records() if h.get("claim") == c["id"]]
    returned = []
    for recipe in sorted(recipes):
        pin = queue_state["ready_tags"][recipe]
        ev = fr._inspect_recipe_evidence(recipe, pin, queue_state)
        if ev.get("error"):
            return {
                "id": c["id"],
                "kind": "release",
                "result": {"kind": "none"},
                "next": {},
                "history": history,
                "missing": [ev["error"]],
            }
        for b in ev["matched"]:
            if fr._delta_disposes_bundle(deltas, b) is None:
                returned.append((recipe, b))
    lease = held.get(c["id"])
    if not returned:
        return {
            "id": c["id"],
            "kind": "release",
            "result": {"kind": "none"},
            "next": {
                "action": "next release gate (ship-completion pressure, #1341)",
                "kind": "validate",
            },
            "history": history,
            "missing": ["structured next release gate (until #1341 lands)"],
        }
    times = [t for t in (_commit_time(fr, b["ev_commit"]) for _, b in returned) if t]
    at = max(times) if times else None
    names = ", ".join(f"{r} ({b['ev_commit'][:8]})" for r, b in returned)
    return {
        "id": c["id"],
        "kind": "release",
        "result": {"kind": "evidence-returned", "at": at, "verdict": ""},
        "accepted": False,
        "obligations": [],
        "pins": [],
        "pins_unrecorded": True,
        "next": {
            "action": f"read, verify SHA-256 and judge {names}",
            "kind": "readback",
            "eligible_since": at,
            "held_by": lease.get("holder") if lease else None,
            "needs": list(c.get("needs") or []),
        },
        "history": history,
    }


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--can", default="")
    ap.add_argument("--now", default=None)
    ap.add_argument("--all", action="store_true", help="include dispositioned chains")
    args = ap.parse_args(argv)
    can = {x.strip() for x in args.can.split(",") if x.strip()} or None
    chains, env = chains_from_state(can=can, now=args.now)
    out = sense(chains, env)
    if args.json:
        print(json.dumps(out, indent=2))
    else:
        print("## Convergence (mature chains; read-only, not an assignment)")
        print("\n".join(format_lines(out, include_dispositioned=args.all)))


if __name__ == "__main__":
    main()
