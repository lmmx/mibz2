"""Performance trade-off pressure: a pure, advisory evidence classifier.

Claim `performance-tradeoff-pressure` (PERFORMANCE-POLICY §2a). Two separately
identified evidence classes are sensed from structured run/scorer output:

* ``tradeoff`` (the original frozen contract): a valid exact-pin target STOP with
  a substantial primary gain, no correctness, safety, memory, validity or primary
  loss, vetoed only by an isolated secondary performance cost. It attracts a
  trade-off assessment, the existing authorised production admission, or one
  owner exposure where the loss is owner-reserved.
* ``escalation`` (owner extension of 2 December): an exact implemented candidate
  whose local diagnostic FAILED on timing alone, with substantial primary value,
  where a declared unchanged-route control shows that the local instrument cannot
  discriminate at the registered guard magnitude. It attracts preparation of a
  fresh, independently reviewed C6 target recipe.
* ``auxiliary`` (PERFORMANCE-POLICY §2b, 2 December): a valid exact candidate whose
  primary performance interval excludes parity but which STOPped or FAILed only on
  a locally registered target stricter than the standing policy: a minimum-effect
  bound, or a secondary/memory guard tighter than §2 where the standing guard holds.
  It exposes the ordinary §1–2 production-validation/admission route. CPU or other
  component gains stay distinct from wall-time gains; a local primary flag is not a
  standing verdict but is never ignored.

Every result is advisory. The classifier never accepts a loss, alters a frozen
verdict, dispatches a run, bypasses C2/C6 or creates a gate; an unknown input is
reported as unknown, never as a negative decision or a healthy empty frontier.
Policy numbers are read from §2 as they stand; none is new.
"""

from __future__ import annotations

import dataclasses
import gzip
import hashlib
import json
import re
from dataclasses import dataclass, field

PRIMARY = frozenset({"wikidata", "text"})
SECONDARY = frozenset({"records", "random", "pattern", "onebyte", "runs"})
TIMING = ("wall", "cpu")
SECONDARY_GUARD = 1.05  # §2 rule 3: secondary wall point accepted up to 5%
OWNER_RESERVED = 1.10  # §2 rule 3: above 10% needs Louis
# §2 rule 4 (amended 14 December 2026): peak RSS is a resource cost to weigh, not a veto.
RSS_REPORT = 1.10  # growth beyond 10% triggers reporting and proportionate assessment
SUBSTANTIAL_GAIN = 0.95  # accepted by rule: a primary corpus at least 5% faster beyond noise
RSS_ABS_MIB = 64.0  # accepted by rule: at most 64 MiB of peak RSS growth per process
PRIMARY_MEMORY = 0.90  # §2 memory-gain rule: at least 10% lower peak RSS

TERMINAL = frozenset({"done", "dropped"})  # a successor's durable disposition of the route
KNOWN_STATUS = TERMINAL | {"open", "idea", "blocked", "review"}

_SHA = re.compile(r"[0-9a-f]{40}")
_GATE = re.compile(r"^(?P<corpus>[a-z]+)/(?P<threads>\d+) (?P<name>.+)$")


@dataclass(frozen=True)
class Cell:
    """One paired ratio (candidate/base) with its 95% interval."""

    corpus: str
    threads: int
    metric: str  # wall | cpu | rss
    point: float
    lo: float
    hi: float
    control: bool = False  # declared unchanged-route control
    scope: str = ""  # build/arm qualifier when one corpus/threads cell has several measurements

    @property
    def label(self):
        where = f"{self.corpus}/{self.threads}" + (f" {self.scope}" if self.scope else "")
        return f"{where} {self.metric} {self.point:.4f} [{self.lo:.4f}, {self.hi:.4f}]"

    @property
    def harm(self):
        """Established adverse effect: the interval lies wholly above parity."""
        return self.lo > 1.0

    @property
    def spans(self):
        return self.lo <= 1.0 <= self.hi


@dataclass(frozen=True)
class Gate:
    corpus: str
    threads: int
    kind: str  # primary-timing | secondary-timing | memory | correctness | auxiliary | other
    #            memory: a standing memory failure, i.e. unbounded growth (§2 rule 4); a registered
    #            peak-RSS bound is a target stricter than §2 and adapters classify it auxiliary


@dataclass(frozen=True)
class Evidence:
    """Normalised measured facts; adapters fill it from structured output only."""

    source: str
    instrument: str  # target | local
    verdict: str  # STOP | PASS | FAIL | VOID | INCOMPLETE
    candidate: str | None
    base: str | None
    verified: bool | None  # digests and identities checked against their pins
    digests: tuple = ()  # ((name, sha256), ...)
    parity: tuple | None = None  # (matching, total)
    errors_ok: bool | None = None
    safety_ok: bool | None = None  # None: not evidenced here (B5 stays its own gate)
    cells: tuple = ()
    failed: tuple = ()  # Gate, ...
    controls_declared: bool = False
    independent_gain: str | None = None  # reference to separately evidenced gain
    policy: str | None = None  # policy revision identity
    allocation: str | None = None  # bounded | unbounded | None (not evidenced); §2 rule 4
    rss_mib: tuple = ()  # (((corpus, threads, scope), candidate - base MiB), ...) where measured

    @property
    def identity(self):
        material = {
            "candidate": self.candidate,
            "base": self.base,
            "verdict": self.verdict,
            "instrument": self.instrument,
            "digests": sorted(map(list, self.digests)),
            "policy": self.policy,
            "cells": [list(map(str, dataclasses.astuple(c))) for c in self.cells],
            "failed": [list(map(str, dataclasses.astuple(g))) for g in self.failed],
        }
        if self.allocation is not None:  # absent keeps every earlier identity unchanged
            material["allocation"] = self.allocation
        return hashlib.sha256(json.dumps(material, sort_keys=True).encode()).hexdigest()[:16]


@dataclass
class Context:
    """Shared-state facts the projection reads; every field is optional observation.

    ``None`` means unobserved (fails closed); an empty collection means observed empty.
    """

    current: dict | None = None  # {"candidate": sha, "base": sha} the candidate's live pins
    successors: list = field(default_factory=list)  # [{claim, status, holder, owner_directed}]
    queue: dict | None = None  # candidate sha -> prepared|queued|running|returned
    target_verdicts: dict | None = None  # candidate sha -> verdict
    dispositions: dict = field(default_factory=dict)  # evidence identity -> disposition
    authorisations: list = field(default_factory=list)  # [{candidate, max_ratio, cells}]
    conflicts: dict = field(default_factory=dict)  # successor claim -> blocking holder
    flags: frozenset = frozenset()  # claim ids with open flags
    draft: bool = False  # the candidate's PR is a draft


@dataclass(frozen=True)
class Disposition:
    evidence_class: str  # tradeoff | escalation | auxiliary
    status: str  # signal | none | unknown | suppressed | relieved
    source: str
    candidate: str | None
    identity: str
    reasons: tuple = ()
    risks: tuple = ()
    route: str | None = (
        None  # tradeoff-assessment | production-admission | needs_louis | target-recipe
    )
    #                           | production-validation
    action: str | None = None


def _d(ev, cls, status, reasons, **kw):
    return Disposition(cls, status, ev.source, ev.candidate, ev.identity, tuple(reasons), **kw)


def evidence_class(ev):
    if (
        ev.verdict in ("STOP", "FAIL")
        and ev.failed
        and all(g.kind == "auxiliary" for g in ev.failed)
    ):
        return "auxiliary"
    if ev.instrument == "target" and ev.verdict == "STOP":
        return "tradeoff"
    if ev.instrument == "local" and ev.verdict == "FAIL":
        return "escalation"
    return "tradeoff" if ev.instrument == "target" else "escalation"


def _screen(ev, cls, ctx):
    """Common fail-closed screening; returns a Disposition to stop at, or None."""
    if ev.verdict in ("VOID", "INVALID"):
        return _d(ev, cls, "none", ["invalid/VOID evidence answers nothing"])
    missing = [
        n
        for n, ok in (
            ("candidate pin", bool(ev.candidate and _SHA.fullmatch(ev.candidate))),
            ("base pin", bool(ev.base and _SHA.fullmatch(ev.base))),
            ("identity verification", ev.verified is not None),
            ("parity", ev.parity is not None and ev.parity[1] > 0),
            ("error behaviour", ev.errors_ok is not None),
            ("paired cells", bool(ev.cells)),
        )
        if not ok
    ]
    if missing or ev.verdict == "INCOMPLETE":
        return _d(
            ev, cls, "unknown", ["missing evidence: " + ", ".join(missing or ["incomplete run"])]
        )
    if ev.verified is False:
        return _d(
            ev, cls, "unknown", ["identities/digests do not match their pins (stale or mismatched)"]
        )
    cur = ctx.current
    if cur is None:
        return _d(
            ev, cls, "unknown", ["current candidate/base unobserved; cannot exclude staleness"]
        )
    if cur.get("candidate") != ev.candidate or cur.get("base") != ev.base:
        return _d(
            ev, cls, "unknown", ["stale: the measured candidate/base is not the current source"]
        )
    if ev.identity in ctx.dispositions:
        return _d(
            ev,
            cls,
            "relieved",
            [
                f"recorded disposition: {ctx.dispositions[ev.identity]}"
                "; re-opens only on material change"
            ],
        )
    good, total = ev.parity
    hard = []
    if good != total:
        hard.append(f"parity {good}/{total}")
    if ev.errors_ok is False:
        hard.append("malformed-input/error behaviour differs")
    if ev.safety_ok is False:
        hard.append("safety failure")
    hard += _memory(ev)[0]
    hard += [
        f"{g.kind} gate {g.corpus}/{g.threads}"
        for g in ev.failed
        if g.kind in ("memory", "correctness")
    ]
    if hard:
        return _d(ev, cls, "none", ["hard failure decides: " + "; ".join(hard)])
    # §2 rule 2 (workload-weighted): inside the delegated envelope only `text` harm is cleared;
    # a Wikidata (or any non-text primary) cell or structured gate always stays decisive.
    delegated = _primary_weighing(ev)[0]
    harm = [
        c.label
        for c in ev.cells
        if c.corpus in PRIMARY
        and c.metric == "wall"
        and not c.control
        and c.harm  # §2 rule 2 is wall time; CPU is weighed (§2d)
        and not (delegated and c.corpus == "text")
    ]
    harm += [
        f"primary timing gate {g.corpus}/{g.threads}"
        for g in ev.failed
        if g.kind == "primary-timing" and not (delegated and g.corpus == "text")
    ]
    if harm and cls == "auxiliary" and ev.instrument == "local":
        return _d(
            ev,
            cls,
            "unknown",
            [
                "local primary flag (not a standing verdict; §2: a flagged primary regression gets "
                "one re-run on the standing paired bench, and stands if it shows again): "
                + "; ".join(harm)
            ],
        )
    if harm:
        return _d(ev, cls, "none", ["genuine primary loss: " + "; ".join(harm)])
    biased = [
        c.label
        for c in ev.cells
        if c.corpus in PRIMARY and c.metric in TIMING and c.control and c.harm
    ]
    if biased:  # instrument bias or genuine primary harm: the declaration cannot decide which
        return _d(
            ev,
            cls,
            "unknown",
            ["declared primary control shows established harm: " + "; ".join(biased)],
        )
    return None


def _value(ev, *, beyond_noise):
    """Substantial primary value, from cells only (never from a pass count)."""
    out = []
    for c in ev.cells:
        if c.corpus not in PRIMARY or c.control:
            continue
        if c.metric == "rss" and (
            c.hi < PRIMARY_MEMORY if beyond_noise else c.point <= PRIMARY_MEMORY
        ):
            out.append(f"primary memory {c.label}")
        elif c.metric == "wall" and beyond_noise and c.hi < 1.0 and c.point <= 0.95:
            out.append(f"primary wall {c.label}")
    if ev.independent_gain:
        out.append(f"independently evidenced gain: {ev.independent_gain}")
    return out


def _primary_tradeoff():
    """bench/primary_tradeoff.py, the one definition of §2 rule 2's delegated envelope."""
    import importlib.util
    import pathlib
    import sys

    name = "_tradeoff_primary_rule"
    if name not in sys.modules:
        path = pathlib.Path(__file__).resolve().parents[2] / "bench" / "primary_tradeoff.py"
        spec = importlib.util.spec_from_file_location(name, path)
        mod = importlib.util.module_from_spec(spec)
        sys.modules[name] = mod
        spec.loader.exec_module(mod)
    return sys.modules[name]


def _primary_weighing(ev):
    """§2 rule 2, workload-weighted (owner decision 14 December 2026): (delegated, lines).

    Each measured arm scope's primary wall cells are assessed separately; the loss is delegated
    only when every scope with a primary loss is inside the envelope (a text loss, no Wikidata
    loss, a substantial and proportionate Wikidata gain). Otherwise nothing is delegated and the
    loss stays decisive (``genuine primary loss``) or owner-reserved.
    """
    scopes = {}
    for c in ev.cells:
        if c.corpus in PRIMARY and c.metric == "wall" and not c.control:
            scopes.setdefault(c.scope, []).append(
                {"corpus": c.corpus, "threads": c.threads, "point": c.point, "lo": c.lo, "hi": c.hi}
            )
    results = [
        (scope, *_primary_tradeoff().assess(cells)) for scope, cells in sorted(scopes.items())
    ]
    if any(status == "owner" for _, status, _ in results):
        return False, []
    lines = [
        f"§2 rule 2 delegated{' (' + scope + ')' if scope else ''}: " + "; ".join(text)
        for scope, status, text in results
        if status == "delegated"
    ]
    return bool(lines), lines


def _memory(ev):
    """§2 rule 4 (amended 14 December 2026): (hard, risks) for peak-RSS growth.

    Memory economy is weighed, never a veto: only unbounded growth (evidenced as such) is a
    hard failure. Growth beyond 10% is reported per cell, in percent and MiB where measured,
    and classed as accepted by rule (a substantial primary wall gain anywhere, bounded
    allocation, at most 64 MiB per process) or as the integrating author's weighing. The
    sensor cannot see allocation from ratios: unless evidenced, boundedness is the PR's to show.
    """
    if ev.allocation == "unbounded":
        return ["unbounded memory growth (§2 rule 4: a defect to fix, not a trade-off)"], []
    grown = [c for c in ev.cells if c.metric == "rss" and not c.control and c.point > RSS_REPORT]
    if not grown:
        return [], []
    mib = dict(ev.rss_mib)
    risks = []
    for c in grown:
        d = mib.get((c.corpus, c.threads, c.scope))
        risks.append(
            f"§2 rule 4 report: peak RSS +{c.point - 1:.1%} at {c.label}"
            + (f", {d:+.1f} MiB" if d is not None else ", absolute MiB unobserved")
        )
    gain = [
        c
        for c in ev.cells
        if c.corpus in PRIMARY
        and c.metric == "wall"
        and not c.control
        and c.hi < 1.0
        and c.point <= SUBSTANTIAL_GAIN
    ]
    over = [c for c in grown if mib.get((c.corpus, c.threads, c.scope), 0.0) > RSS_ABS_MIB]
    if not gain:
        risks.append(
            "§2 rule 4: no primary wall gain of at least 5% beyond noise; bounded growth is "
            "the integrating author's to weigh against the gain, not a veto"
        )
    elif over:
        risks.append(
            f"§2 rule 4: above {RSS_ABS_MIB:.0f} MiB per process at "
            + ", ".join(f"{c.corpus}/{c.threads}" for c in over)
            + "; the integrating author weighs it for realistic hardware"
        )
    else:
        unseen = [c for c in grown if (c.corpus, c.threads, c.scope) not in mib]
        todo = (["bounded allocation"] if ev.allocation != "bounded" else []) + (
            [f"at most {RSS_ABS_MIB:.0f} MiB per process"] if unseen else []
        )
        risks.append(
            f"§2 rule 4: accepted by rule given the substantial primary gain {gain[0].label}"
            + (f", once the PR shows {' and '.join(todo)}" if todo else "")
        )
    return [], risks


def _cpu_weighing(ev):
    """§2d: (risks, verdict) for primary CPU cost; verdict None when no primary CPU harm.

    Where a primary cell shows both a wall gain beyond noise and a CPU increase beyond noise,
    the conservative relative wall reduction (1 - wall hi) must exceed the conservative
    relative CPU increase (CPU hi - 1) at every such cell: one strong cell does not cover a
    marginal-gain, large-CPU cell. Advisory weighing only; no exchange rate or limit.
    """
    cells = [c for c in ev.cells if not c.control]
    cpu = [c for c in cells if c.metric == "cpu" and c.harm]
    if not any(c.corpus in PRIMARY for c in cpu):
        return [f"§2d CPU cost to weigh (no matching wall gain): {c.label}" for c in cpu], None
    wall = {(c.corpus, c.threads, c.scope): c for c in cells if c.metric == "wall"}
    risks, paired = [], []
    for c in cpu:
        w = wall.get((c.corpus, c.threads, c.scope))
        if c.corpus in PRIMARY and w is not None and w.hi < 1.0:
            gain, cost = 1.0 - w.hi, c.hi - 1.0
            paired.append(gain > cost)
            risks.append(
                f"§2d weighing {c.corpus}/{c.threads}: conservative wall reduction "
                f"{gain:.1%} vs CPU increase {cost:.1%}"
                + ("" if gain > cost else " (not disproportionate)")
            )
        else:
            risks.append(f"§2d CPU cost to weigh (no matching wall gain): {c.label}")
    return risks, (all(paired) if paired else None)


def _secondary_timing(ev):
    return [
        c
        for c in ev.cells
        if c.corpus in SECONDARY
        and c.metric in TIMING
        and not c.control
        and c.point > SECONDARY_GUARD
    ]


def classify(ev, ctx=None):
    """One advisory Disposition for one Evidence; pure and deterministic."""
    ctx = ctx or Context()
    cls = evidence_class(ev)
    stop = _screen(ev, cls, ctx)
    if stop:
        if cls == "auxiliary" and stop.status == "unknown":
            return dataclasses.replace(stop, reasons=stop.reasons + tuple(_existing_route(ctx)))
        return stop
    if cls == "tradeoff":
        d = _route(ev, cls, ctx, *_tradeoff(ev, ctx))
    elif cls == "auxiliary":
        d = _route(ev, cls, ctx, *_auxiliary(ev, ctx))
    else:
        d = _route(ev, cls, ctx, *_escalation(ev, ctx))
    weighed = _primary_weighing(ev)[1] + _memory(ev)[1]
    return dataclasses.replace(d, risks=d.risks + tuple(weighed)) if weighed else d


def _auxiliary(ev, ctx):
    """§2b: established useful gain, vetoed only by a registered target stricter than §1–2."""
    if ev.verdict not in ("STOP", "FAIL"):
        return "none", [f"verdict {ev.verdict}: no auxiliary veto"], [], None
    if ctx.target_verdicts is None:
        return "unknown", ["exact-pin target verdicts unobserved"], [], None
    if ev.instrument == "local" and ev.candidate in ctx.target_verdicts:
        return (
            "none",
            [f"exact target verdict {ctx.target_verdicts[ev.candidate]} already stands"],
            [],
            None,
        )
    primary = [c for c in ev.cells if c.corpus in PRIMARY and not c.control]
    wall = [c for c in primary if c.metric == "wall" and c.hi < 1.0]
    cpu = [c for c in primary if c.metric == "cpu" and c.hi < 1.0]
    memory = [c for c in primary if c.metric == "rss" and c.hi < PRIMARY_MEMORY]
    if not (wall or cpu or memory or ev.independent_gain):
        return (
            "none",
            [
                "no primary interval excludes parity: failing to establish a magnitude is "
                "not harm, but there is no established gain to recover"
            ],
            [],
            None,
        )
    reasons = [
        f"auxiliary-only veto: {len(ev.failed)} registered gate(s) stricter than §1–2 "
        "(minimum effect or tighter guard); the frozen verdict stands as its own answer"
    ]
    reasons += [f"primary wall gain beyond noise: {c.label}" for c in wall]
    reasons += [f"primary memory gain beyond 10%: {c.label}" for c in memory]
    if ev.independent_gain:
        reasons.append(f"independently evidenced gain: {ev.independent_gain}")
    risks, weighed = _cpu_weighing(ev)
    if weighed is False:
        return (
            "unknown",
            reasons
            + [
                "§2d: a primary cell's elapsed-time gain is not "
                "disproportionate to its CPU increase"
            ],
            risks,
            None,
        )
    if cpu and not wall:
        reasons += [f"primary CPU gain beyond noise (diagnostic): {c.label}" for c in cpu]
        risks.append(
            "wall-time gain unknown: a CPU/component gain justifies ordinary paired "
            "CI/native or reviewed target validation, not wall-time acceptance"
        )
    secondary = [
        c
        for c in ev.cells
        if c.corpus in SECONDARY
        and c.metric == "wall"
        and not c.control
        and c.point > SECONDARY_GUARD
    ]
    if secondary:  # a standing rule 3 weighing, not an auxiliary veto
        return (
            "unknown",
            reasons
            + [
                "standing §2 rule 3 secondary weighing applies: "
                + "; ".join(c.label for c in secondary)
            ],
            risks,
            None,
        )
    if ev.instrument == "local":
        risks.append(
            "local diagnostic: standing acceptance is the paired CI/native bench under "
            "§1–2; never merge on this run alone"
        )
    if not wall and not memory:
        route = "production-validation"
    else:
        route = "production-admission" if ev.instrument == "target" else "production-validation"
    return "signal", reasons, risks, route


def _tradeoff(ev, ctx):
    if ev.verdict != "STOP":
        return "none", [f"target verdict {ev.verdict}: no veto to weigh"], [], None
    other = [g for g in ev.failed if g.kind not in ("secondary-timing", "gain", "auxiliary")]
    if other:
        return (
            "unknown",
            [
                "unclassified failed gate(s): "
                + ", ".join(f"{g.corpus}/{g.threads} {g.kind}" for g in other)
            ],
            [],
            None,
        )
    if not [g for g in ev.failed if g.kind == "secondary-timing"]:
        return "unknown", ["STOP without a structured failing secondary gate"], [], None
    value = _value(ev, beyond_noise=True)
    if not value:
        return "none", ["no material primary gain"], [], None
    corpora = {g.corpus for g in ev.failed if g.kind == "secondary-timing"}
    if len(corpora) > 1:
        return "none", ["widespread secondary harm: " + ", ".join(sorted(corpora))], [], None
    vetoed = [
        c
        for c in ev.cells
        if c.metric in TIMING
        and c.corpus in SECONDARY
        and (c.corpus, c.threads)
        in {(g.corpus, g.threads) for g in ev.failed if g.kind == "secondary-timing"}
        and c.point > SECONDARY_GUARD
    ]
    worst = max((c.point for c in vetoed), default=None)
    if worst is None:
        return "unknown", ["failed secondary gate has no matching measured cell"], [], None
    reasons = value + ["isolated secondary veto: " + "; ".join(c.label for c in vetoed)]
    cpu_risks, weighed = _cpu_weighing(ev)
    if weighed is False:
        return (
            "unknown",
            reasons
            + [
                "§2d: a primary cell's elapsed-time gain is not "
                "disproportionate to its CPU increase"
            ],
            cpu_risks,
            None,
        )
    if worst <= OWNER_RESERVED:
        return "signal", reasons, cpu_risks, "tradeoff-assessment"
    for a in ctx.authorisations:  # scope-limited: never transfers to another candidate
        if (
            a.get("candidate") == ev.candidate
            and worst <= a.get("max_ratio", 0)
            and {f"{c.corpus}/{c.threads}" for c in vetoed} <= set(a.get("cells", ()))
        ):
            return (
                "signal",
                reasons + [f"owner authorisation covers {a.get('ref', 'this exact candidate')}"],
                cpu_risks,
                "production-admission",
            )
    return (
        "signal",
        reasons + ["loss above 10% is owner-reserved (§2 rule 3)"],
        cpu_risks,
        "needs_louis",
    )


def _escalation(ev, ctx):
    if ev.verdict != "FAIL":
        return "none", [f"local verdict {ev.verdict}: nothing to escalate"], [], None
    if ctx.target_verdicts is None:
        return "unknown", ["exact-pin target verdicts unobserved"], [], None
    if ev.candidate in ctx.target_verdicts:
        return (
            "none",
            [f"exact target verdict {ctx.target_verdicts[ev.candidate]} already stands"],
            [],
            None,
        )
    other = [g for g in ev.failed if g.kind not in ("secondary-timing", "auxiliary")]
    if any(g.kind == "other" for g in other):
        return (
            "unknown",
            [
                "unclassified failed gate(s): "
                + ", ".join(f"{g.corpus}/{g.threads}" for g in other if g.kind == "other")
            ],
            [],
            None,
        )
    if other:
        return "none", ["local veto is not timing alone"], [], None
    if not ev.failed or not _secondary_timing(ev):
        return "unknown", ["FAIL without a structured, measured secondary timing veto"], [], None
    value = _value(ev, beyond_noise=False)
    if not value:
        return "none", ["no material primary value"], [], None
    controls = [c for c in ev.cells if c.control and c.metric in TIMING]
    if not ev.controls_declared or not controls:
        return (
            "unknown",
            ["no declared unchanged-route control: a missing control is not proof of noise"],
            [],
            None,
        )
    blind = [c for c in controls if c.point > SECONDARY_GUARD and c.spans]
    vetoed = _secondary_timing(ev)
    if not blind:
        return "none", ["reliable local timing veto: controls discriminate at the guard"], [], None
    unmatched = sorted({c.metric for c in vetoed} - {c.metric for c in blind})
    if unmatched:
        return (
            "unknown",
            ["no non-discriminating control for metric(s) " + ", ".join(unmatched)],
            [],
            None,
        )
    risks = [
        f"genuine secondary signal (unresolved risk, not noise): {c.label}"
        for c in vetoed
        if c.harm
    ]
    risks.append(
        "control is route-unchanged by declaration; unchanged machine code is not established"
    )
    reasons = value + [
        "instrument cannot discriminate at guard "
        f"{SECONDARY_GUARD}: " + "; ".join(c.label for c in blind)
    ]
    if ctx.queue is None:
        return "unknown", reasons + ["workstation ledger unavailable"], risks, None
    return "signal", reasons, risks, "target-recipe"


def _existing_route(ctx):
    """The existing successor and its present blocker, for display only (never a signal)."""
    out = []
    for s in ctx.successors:
        cid = s.get("claim")
        state = [s.get("status") or "unobserved"]
        if s.get("pr"):
            state.append(f"PR #{s['pr']}")
        if s.get("holder"):
            state.append(f"held by {s['holder']}")
        if cid in ctx.conflicts:
            state.append(f"paths held by {ctx.conflicts[cid]}")
        if cid in ctx.flags:
            state.append("open flag")
        if s.get("blocker"):
            state.append(f"blocked: {s['blocker']}")
        out.append(f"existing route {cid} ({', '.join(state)}); do not duplicate")
    return out


def _route(ev, cls, ctx, status, reasons, risks, route):
    if status != "signal":
        if cls == "auxiliary" and status == "unknown":
            reasons = list(reasons) + _existing_route(ctx)
        return _d(ev, cls, status, reasons, risks=tuple(risks))
    if cls == "escalation" and ev.candidate in (ctx.queue or {}):
        return _d(
            ev,
            cls,
            "suppressed",
            reasons
            + [f"exact pin already {ctx.queue[ev.candidate]}: not another preparation demand"],
            risks=tuple(risks),
            route=route,
        )
    notes = ["draft PR: assessable, not merge- or dispatch-ready"] if ctx.draft else []
    if ev.safety_ok is None:
        risks = list(risks) + ["safety not evidenced by this run; B5 and merge gates still apply"]
    terminal = [s for s in ctx.successors if s.get("status") in TERMINAL]
    if terminal:  # a successor took (or dropped) the route: a durable disposition, not new demand
        s = terminal[0]
        said = f"{s.get('claim')} is {s['status']}" + (
            f" ({s['disposition']})" if s.get("disposition") else ""
        )
        return _d(
            ev,
            cls,
            "suppressed",
            reasons
            + notes
            + [
                f"terminal successor {said}: the route was taken or closed; "
                "re-opens only on material change of evidence, policy or candidate"
            ],
            risks=tuple(risks),
            route=route,
            action=f"discharged by {s.get('claim')}; no new demand",
        )
    unread = [s.get("claim") for s in ctx.successors if s.get("status") not in KNOWN_STATUS]
    if unread:  # an unobserved successor is unknown, never a free route (fails closed)
        return _d(
            ev,
            cls,
            "suppressed",
            reasons + notes,
            risks=tuple(risks),
            route=route,
            action=f"unknown: successor state unobserved for {', '.join(map(str, unread))}",
        )
    if route == "needs_louis":
        alts = [s.get("claim") for s in ctx.successors if s.get("claim")]
        return _d(
            ev,
            cls,
            "signal",
            reasons
            + notes
            + ([f"successor(s) after the decision: {', '.join(alts)}"] if alts else []),
            risks=tuple(risks),
            route=route,
            action="expose once in the candidate claim's needs_louis, with this trade-off and a recommendation",
        )
    for s in ctx.successors:
        cid = s.get("claim")
        if s.get("pr"):
            notes = notes + [
                f"existing continuation {cid} carries PR #{s['pr']}; reuse it, no new claim"
            ]
        if cid in ctx.flags:
            return _d(
                ev,
                cls,
                "suppressed",
                reasons + notes + [f"successor {cid} has an open flag"],
                risks=tuple(risks),
                route=route,
                action=f"blocked: open flag on {cid}",
            )
        if s.get("holder"):
            return _d(
                ev,
                cls,
                "suppressed",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"{cid} held by {s['holder']}; do not duplicate",
            )
        if cid in ctx.conflicts:
            return _d(
                ev,
                cls,
                "suppressed",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"blocked: {cid} paths held by {ctx.conflicts[cid]}",
            )
        if s.get("blocker"):
            return _d(
                ev,
                cls,
                "suppressed",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"blocked: {cid}: {s['blocker']}",
            )
        if s.get("status") == "open" and s.get("investigation"):
            inv = s["investigation"]
            mech = "".join(f" --mechanism {m}" for m in inv.get("mechanisms") or ())
            return _d(
                ev,
                cls,
                "signal",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"re-enter the released investigation: `frontier.py claim {inv['programme']} "
                f"--investigation {inv['slug']}{mech} --question '<its recorded question>' "
                "--by AGENT`",
            )
        if s.get("status") == "open":
            return _d(
                ev,
                cls,
                "signal",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"`frontier.py claim {cid} --by AGENT`",
            )
        if s.get("status") in ("idea", "blocked"):
            return _d(
                ev,
                cls,
                "signal",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"admit {cid} through the existing route (under max_open_claims)",
            )
        if s.get("status") == "review":
            return _d(
                ev,
                cls,
                "suppressed",
                reasons + notes,
                risks=tuple(risks),
                route=route,
                action=f"{cid} is in review; its integration owns the route, do not duplicate",
            )
    if route == "needs_louis":
        action = "expose once in the candidate claim's needs_louis, with this trade-off and a recommendation"
    elif route == "target-recipe":
        action = "prepare a fresh, independently reviewed C6 target recipe under an ordinary claim"
    elif route == "production-validation":
        action = (
            "ordinary §1–2 production validation of the exact candidate under an ordinary "
            "claim (paired CI/native, or reviewed target validation where needed)"
        )
    else:
        action = f"{route} under an ordinary claim"
    return _d(ev, cls, "signal", reasons + notes, risks=tuple(risks), route=route, action=action)


def project(items):
    """Deduplicate (evidence, context) pairs by material identity; repeated evidence counts once."""
    seen, out = set(), []
    for ev, ctx in items:
        if ev.identity in seen:
            continue
        seen.add(ev.identity)
        out.append(classify(ev, ctx))
    return out


def format_lines(dispositions):
    lines = ["", "## Performance trade-off pressure (advisory; never acceptance or dispatch)"]
    shown = [d for d in dispositions if d.status != "none"]
    if not shown:
        return lines + ["- nothing sensed"]
    for d in shown:
        head = f"- {d.status.upper()} {d.evidence_class} {d.source} @ {(d.candidate or '?')[:12]}"
        if d.route:
            head += f" -> {d.route}"
        lines.append(head + (f": {d.action}" if d.action else ""))
        lines += [f"  - {r}" for r in d.reasons]
        lines += [f"  - risk: {r}" for r in d.risks]
    return lines


# ---- adapters: structured scorer output -> Evidence (no PR prose) ------------------------


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


_GATE_KINDS = (
    (re.compile(r"^no primary (wall|cpu) loss$"), "primary-timing"),
    (re.compile(r"^secondary (wall|cpu) <= [0-9.]+$"), "secondary-timing"),
    (re.compile(r"^rss <= [0-9.]+$"), "memory"),
    (re.compile(r"\brss interval below [0-9.]+$"), "gain"),
    (re.compile(r"\b(parity|error)\b"), "correctness"),
)


def _gate_kind(name, corpus=None):
    """Explicit gate patterns only; an unrecognised gate is ``other`` (fails closed).

    A timing gate whose class disagrees with its corpus (a "secondary" gate on a primary
    corpus, or the reverse) is ``other``: never read a primary cell as a secondary veto.
    """
    for pat, kind in _GATE_KINDS:
        if pat.search(name):
            if corpus is not None and (
                kind == "secondary-timing"
                and corpus not in SECONDARY
                or kind == "primary-timing"
                and corpus not in PRIMARY
            ):
                return "other"
            return kind
    return "other"


_BOUND = re.compile(r"<= ([0-9.]+)$")


def _auxiliary_bound(kind, name, cells):
    """A failed guard registered tighter than §2 whose measured point meets the standing guard.

    Only a parsed numeric bound and a matching measured cell decide; otherwise the kind stands.
    """
    if kind == "memory":  # §2 rule 4 sets no numeric memory veto: any registered bound is a target
        return "auxiliary"
    m = _BOUND.search(name)
    standing = {"secondary-timing": SECONDARY_GUARD}.get(kind)
    if not m or standing is None or float(m[1]) >= standing:
        return kind
    metric = "rss" if kind == "memory" else name.split()[1]
    points = [c.point for c in cells if c.metric == metric]
    return "auxiliary" if points and max(points) <= standing else kind


def parity_against(rows, references):
    """(matching, total) for rows [corpus, threads, build, {sha256, err_kind}] vs libbzip2."""
    total = good = 0
    for corpus, _threads, _build, rec in rows:
        total += 1
        ref = (references.get(corpus) or {}).get("sha256")
        good += bool(ref) and rec.get("sha256") == ref and rec.get("err_kind") is None
    return good, total


def from_gate_summary(
    summary, *, source, candidate, base, parity, verified, digests=(), policy=None, errors_ok=True
):
    """A target scorer summary: {verdict, gates: {"c/t name": bool}, cells: {"c/t": {..._ci}}}."""
    cells = []
    for key, v in sorted(summary.get("cells", {}).items()):
        corpus, threads = key.split("/")
        for metric, field_ in (("wall", "wall_ratio_ci"), ("rss", "rss_ratio_ci")):
            if field_ in v:
                p, lo, hi = v[field_]
                cells.append(Cell(corpus, int(threads), metric, p, lo, hi))
    failed = []
    for name, ok in sorted(summary.get("gates", {}).items()):
        if ok:
            continue
        m = _GATE.match(name)
        if not m:
            failed.append(Gate("?", 0, "other"))
            continue
        kind = _gate_kind(m["name"], m["corpus"])
        here = [c for c in cells if (c.corpus, c.threads) == (m["corpus"], int(m["threads"]))]
        failed.append(Gate(m["corpus"], int(m["threads"]), _auxiliary_bound(kind, m["name"], here)))
    return Evidence(
        source=source,
        instrument="target",
        verdict=summary.get("verdict", "INCOMPLETE"),
        candidate=candidate,
        base=base,
        verified=verified,
        digests=tuple(digests),
        parity=parity,
        errors_ok=errors_ok,
        cells=tuple(cells),
        failed=tuple(failed),
        policy=policy,
    )


def from_paired_summary(
    summary,
    parity_rows,
    *,
    source,
    arm,
    candidate,
    base,
    controls,
    verified,
    digests=(),
    policy=None,
):
    """A local paired diagnostic summary (results with wall/cpu/rss_kb triplets per arm).

    ``controls`` is a predicate (corpus, threads) -> bool naming declared unchanged routes.
    Parity requires every build's output to agree per corpus with no error.
    """
    cells = []
    for r in summary.get("results", []):
        if r.get("arm") != arm:
            continue
        ctl = bool(controls and controls(r["corpus"], r["threads"]))
        for metric, key in (("wall", "wall"), ("cpu", "cpu"), ("rss", "rss_kb")):
            p, lo, hi = r[key]
            cells.append(Cell(r["corpus"], int(r["threads"]), metric, p, lo, hi, ctl))
    by = {}
    for row in parity_rows:
        by.setdefault(row["corpus"], []).append(row)
    good = sum(
        len(rs)
        for rs in by.values()
        if all(x.get("sha256") for x in rs)
        and len({x["sha256"] for x in rs}) == 1
        and all(x.get("err_kind") is None for x in rs)
    )
    failed = [
        Gate(r["corpus"], int(r["threads"]), "primary-timing")
        for r in summary.get("primary_losses", [])
        if r.get("arm") == arm
    ]
    failed += [
        Gate(r["corpus"], int(r["threads"]), "auxiliary")  # §2 rule 4: weighed, not a veto
        for r in summary.get("memory_losses", [])
        if r.get("arm") == arm
    ]
    failed += [
        Gate(
            r["corpus"],
            int(r["threads"]),
            "secondary-timing" if r["corpus"] in SECONDARY else "other",
        )
        for r in summary.get("secondary_losses", [])
        if r.get("arm") == arm
    ]
    met = summary.get("local_criteria_met")
    verdict = "INCOMPLETE" if met is None else ("PASS" if met else "FAIL")
    return Evidence(
        source=source,
        instrument="local",
        verdict=verdict,
        candidate=candidate,
        base=base,
        verified=verified,
        digests=tuple(digests),
        parity=(good, len(parity_rows)),
        errors_ok=all(x.get("err_kind") is None for x in parity_rows),
        cells=tuple(cells),
        failed=tuple(failed),
        controls_declared=controls is not None,
        policy=policy,
    )


_FINDING = re.compile(
    r"^rule \d+: (?P<arm>[a-z0-9-]+)/(?P<corpus>[a-z]+)/(?P<threads>\d+) "
    r"(?P<metric>wall|cpu|rss) (?P<value>[0-9.]+) > (?P<bound>[0-9.]+)$"
)


def _finding_gate(text):
    """A scorer finding ``rule N: arm/corpus/T metric value > bound`` as a classified Gate."""
    m = _FINDING.match(text)
    if not m:
        return Gate("?", 0, "other")
    corpus, threads, metric = m["corpus"], int(m["threads"]), m["metric"]
    value, bound = float(m["value"]), float(m["bound"])
    if metric == "rss":
        kind = (
            "auxiliary"  # §2 rule 4: a registered peak-RSS bound is a target, never a standing veto
        )
    elif metric == "cpu" and corpus in PRIMARY | SECONDARY:
        kind = "auxiliary"  # §2d: §1–2 carry no CPU limit; a registered CPU bound is a target
    elif corpus in SECONDARY:
        kind = (
            "auxiliary"
            if bound < SECONDARY_GUARD and value <= SECONDARY_GUARD
            else "secondary-timing"
        )
    elif corpus in PRIMARY:
        kind = (
            "primary-timing" if bound <= 1.0 else "other"
        )  # never read a primary guard as auxiliary
    else:
        kind = "other"
    return Gate(corpus, threads, kind)


def from_findings_summary(
    summary,
    parity_rows,
    references,
    *,
    source,
    candidate,
    base,
    verified,
    controls=frozenset(),
    digests=(),
    policy=None,
):
    """A target scorer summary with cells keyed ``arm/corpus/threads`` and textual ``findings``.

    Wall and CPU use the paired ratio and its 95% interval; RSS uses the paired geometric
    mean and its interval. ``controls`` names declared unchanged-route ``arm/corpus/threads``.
    Parity requires every untimed output to match the recorded reference with no error.
    """
    cells = []
    for key, v in sorted(summary.get("cells", {}).items()):
        arm, corpus, threads = key.split("/")
        ctl = key in controls
        for metric, pk, ck in (
            ("wall", "wall_ratio", "wall_ci95"),
            ("cpu", "cpu_ratio", "cpu_ci95"),
            ("rss", "rss_gm_ratio", "rss_gm_ci95"),
        ):
            if v.get(pk) is not None and v.get(ck):
                cells.append(
                    Cell(corpus, int(threads), metric, v[pk], *v[ck], control=ctl, scope=arm)
                )
    failed = tuple(_finding_gate(f) for f in summary.get("findings", ()))
    verdict = summary.get("verdict", "INCOMPLETE")
    if verdict == "STOP" and not failed:
        failed = (Gate("?", 0, "other"),)  # a STOP without structured findings fails closed
    good = sum(
        1
        for r in parity_rows
        if r.get("sha256")
        and r.get("err_kind") is None
        and r["sha256"] == (references.get(r.get("corpus")) or {}).get("sha256")
    )
    return Evidence(
        source=source,
        instrument="target",
        verdict=verdict,
        candidate=candidate,
        base=base,
        verified=verified,
        digests=tuple(digests),
        parity=(good, len(parity_rows)),
        errors_ok=all(r.get("err_kind") is None for r in parity_rows),
        cells=tuple(cells),
        failed=failed,
        controls_declared=bool(controls),
        policy=policy,
    )


def _gm(xs):
    import math

    return math.exp(sum(map(math.log, xs)) / len(xs))


def _boot(xs, resamples=4000, seed=1):
    """The registered percentile bootstrap of a geometric mean (reseeded per series)."""
    import random

    random.seed(seed)
    bs = sorted(_gm([random.choice(xs) for _ in xs]) for _ in range(resamples))
    return bs[int(0.025 * resamples)], bs[int(0.975 * resamples)]


def _ab_side(arm):
    """(build, side, mode) for an ab arm: ``mode@path`` is a pinned build, a bare mode the candidate."""
    mode, _, exe = arm.partition("@")
    exe = exe or "cand-target"
    return ("jcc" if "jcc" in exe else "default"), ("base" if "base-" in exe else "cand"), mode


def pooled_cells(runs, *, mode, corpora, controls=()):
    """Pooled paired cells (cand/base per round) by build, corpus and threads.

    ``runs`` is a list of row lists (one per registered run); a pair is one round of one run.
    """
    pairs = {}
    for i, rows in enumerate(runs):
        for r in rows:
            build, side, m = _ab_side(r["arm"])
            if r["corpus"] not in corpora or (m != mode and m not in controls):
                continue
            pairs.setdefault((build, m, r["corpus"], r["threads"], i, r["round"]), {})[side] = r
    series = {}
    for (build, m, corpus, threads, _i, _rd), v in pairs.items():
        if "base" in v and "cand" in v:
            series.setdefault((build, m, corpus, threads), []).append(
                tuple(v["cand"][k] / v["base"][k] for k in ("wall", "cpu", "rss_kb"))
            )
    cells = []
    for (build, m, corpus, threads), v in sorted(series.items()):
        for j, metric in enumerate(("wall", "cpu", "rss")):
            xs = [x[j] for x in v]
            lo, hi = _boot(xs)
            cells.append(
                Cell(
                    corpus,
                    int(threads),
                    metric,
                    _gm(xs),
                    lo,
                    hi,
                    control=m != mode,
                    scope=f"{m} {build} n={len(v)}",
                )
            )
    return cells


def from_pooled_runs(
    runs, parity_rows, *, rule, source, candidate, base, verified, digests=(), policy=None
):
    """A local registered ab A/B (raw ``ab-child`` rows), scored by its frozen decision rule.

    ``rule`` carries the registered terms: ``mode``, ``decision`` {corpora, metric, hi_max,
    rss_max, runs}, ``guards`` {corpora, lo_max, runs} and optional ``controls`` modes.
    A failed bound tighter than §1–2 is ``auxiliary``; a bound at or beyond §2 keeps its kind.
    """
    dec, grd = rule["decision"], rule["guards"]
    ctl = tuple(rule.get("controls", ()))
    cells = pooled_cells([runs[i] for i in dec["runs"]], mode=rule["mode"], corpora=dec["corpora"])
    cells += pooled_cells(
        [runs[i] for i in grd["runs"]], mode=rule["mode"], corpora=grd["corpora"], controls=ctl
    )
    failed = []
    for c in cells:
        if c.control:
            continue
        if c.corpus in dec["corpora"] and c.metric == dec["metric"] and c.hi > dec["hi_max"]:
            failed.append(
                Gate(
                    c.corpus,
                    c.threads,
                    "auxiliary" if c.hi < 1.0 or c.metric == "cpu" else "primary-timing",
                )
            )
        if c.corpus in dec["corpora"] and c.metric == "rss" and c.point > dec["rss_max"]:
            failed.append(Gate(c.corpus, c.threads, "auxiliary"))  # §2 rule 4: weighed, not a veto
        if c.corpus in grd["corpora"] and c.metric in TIMING and c.lo > grd["lo_max"]:
            kind = (
                "auxiliary"
                if c.metric == "cpu"
                # §2d: a CPU guard is a target
                else "primary-timing"
                if c.corpus in PRIMARY
                else "auxiliary"
                if c.point <= SECONDARY_GUARD
                else "secondary-timing"
            )
            failed.append(Gate(c.corpus, c.threads, kind))
    rows = [r for rs in runs for r in rs]
    hashes = {}
    for r in rows:
        hashes.setdefault(r["corpus"], set()).add(r.get("hash"))
    full = {}
    for r in parity_rows:
        full.setdefault(r["corpus"], set()).add(r.get("sha256"))
    # Output agreement: every timed row (both sides) one 64-bit hash per corpus, and every
    # untimed full-output SHA-256 one value per corpus. No reference hash is recorded here.
    good = sum(
        1
        for r in parity_rows
        if r.get("sha256")
        and r.get("err_kind") is None
        and len(full[r["corpus"]]) == 1
        and len(hashes.get(r["corpus"], ())) == 1
    )
    errors_ok = all(
        not r.get("err") and r.get("err_kind") is None for r in rows + list(parity_rows)
    )
    return Evidence(
        source=source,
        instrument="local",
        verdict="STOP" if failed else "PASS",
        candidate=candidate,
        base=base,
        verified=verified,
        digests=tuple(digests),
        parity=(good, len(parity_rows)),
        errors_ok=errors_ok,
        cells=tuple(cells),
        failed=tuple(dict.fromkeys(failed)),
        controls_declared=bool(ctl),
        policy=policy,
    )


# ---- cooperative bundles (bench/cooperative, LIFECYCLE §7): raw samples, frozen bounds -------

# t 97.5% quantiles, df 1..30: the interval bench/coop_decoder.geo_ci gives (kept identical)
_T975 = (
    12.706,
    4.303,
    3.182,
    2.776,
    2.571,
    2.447,
    2.365,
    2.306,
    2.262,
    2.228,
    2.201,
    2.179,
    2.160,
    2.145,
    2.131,
    2.120,
    2.110,
    2.101,
    2.093,
    2.086,
    2.080,
    2.074,
    2.069,
    2.064,
    2.060,
    2.056,
    2.052,
    2.048,
    2.045,
    2.042,
)

# A frozen bound's declared meaning -> Gate kind. A minimum effect is a target (§2b), a CPU
# bound is a target (§2d), a peak-RSS bound is a target (§2 rule 4 weighs memory); a loss
# bound keeps the standing class of its corpus; a guard on a secondary corpus is read against
# the standing 5% rule as every other adapter reads it.
_BOUND_KINDS = ("minimum-effect", "loss", "guard", "cpu", "memory")


def _geo_ci(ratios):
    import math
    import statistics

    logs = [math.log(r) for r in ratios]
    m = statistics.fmean(logs)
    if len(logs) < 2:
        return math.exp(m), float("nan"), float("nan")
    h = _T975[min(len(logs) - 1, len(_T975)) - 1] * statistics.stdev(logs) / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - h), math.exp(m + h)


def _bound_kind(b, cell, value):
    kind = b["kind"]
    if kind not in _BOUND_KINDS:
        return "other"
    if kind in ("minimum-effect", "cpu", "memory"):
        return "auxiliary"
    if kind == "loss":
        return (
            "primary-timing"
            if cell.corpus in PRIMARY
            else ("secondary-timing" if cell.corpus in SECONDARY else "other")
        )
    if cell.corpus in SECONDARY and cell.metric == "wall":  # guard
        return "auxiliary" if value <= SECONDARY_GUARD else "secondary-timing"
    return "other"  # a guard on a primary corpus is not a guard: fail closed


def from_cooperative(
    plan,
    records,
    *,
    source,
    candidate,
    base,
    ref_arm,
    cand_arm,
    corpora,
    rule,
    verified,
    controls=(),
    digests=(),
    policy=None,
):
    """A cooperative paired comparison (plan + batch records), scored by its frozen bounds.

    The registered grid is verified first (bench/coop_measure.verify_grid: every cell once, in
    order, every run a success, one output hash per file, regime and budget); a grid that does
    not verify is INCOMPLETE, never partly read. Cells are candidate/reference ratios paired by
    (batch, round): wall, CPU and peak RSS as geometric means with the 95% t-interval
    bench/coop_decoder.geo_ci gives. ``corpora`` maps each registered file to its corpus;
    ``controls`` names (corpus, threads) declared unchanged-route. ``rule`` transcribes the
    registration's frozen bounds before data: ``{"bounds": [{"rule", "corpus", "threads",
    "metric", "stat" (point|lo|hi|median|mib_spread), "max", optional "strict" (fails at max),
    "kind", "on_fail" (STOP|FAIL)}]}``; a failed bound
    is a scorer finding, its kind declared (never inferred from its number). Parity is one
    output hash per file across both arms with no error, which verify_grid also requires.
    """
    import importlib.util
    import pathlib
    import sys

    bench = pathlib.Path(__file__).resolve().parents[2] / "bench" / "coop_measure.py"
    spec = importlib.util.spec_from_file_location("_tradeoff_coop_measure", bench)
    cm = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = cm
    spec.loader.exec_module(cm)

    def incomplete(why):
        return Evidence(
            source=source,
            instrument="target",
            verdict="INCOMPLETE",
            candidate=candidate,
            base=base,
            verified=verified,
            digests=tuple(digests) + (("grid", why[:80]),),
            policy=policy,
        )

    try:
        samples = cm.verify_grid(plan, records)
    except cm.MeasureError as exc:
        return incomplete(str(exc))
    arms = plan["measure"]["arms"]
    if ref_arm not in arms or cand_arm not in arms or set(corpora) != set(plan["measure"]["files"]):
        return incomplete("arms or files do not match the registered plan")
    pairs = {}
    for b, rec in enumerate(records):
        for s in rec["samples"]:
            pairs.setdefault((s["file"], s["threads"]), {}).setdefault((b, s["round"]), {})[
                s["arm"]
            ] = s
    import statistics

    cells, extra, rss_mib = [], {}, []
    for (f, t), rounds in sorted(pairs.items()):
        both = [r for r in rounds.values() if ref_arm in r and cand_arm in r]
        if len(both) < 2:
            return incomplete(f"fewer than two paired rounds at {f}/{t}")
        ctl = (corpora[f], t) in {tuple(c) for c in controls}
        for metric, key in (("wall", "wall"), ("cpu", "cpu"), ("rss", "rss_kb")):
            ratios = [r[cand_arm][key] / r[ref_arm][key] for r in both]
            c = Cell(corpora[f], int(t), metric, *_geo_ci(ratios), control=ctl, scope=cand_arm)
            cells.append(c)
            if metric == "rss":  # §2 rule 4's absolute cost: the paired median peak difference
                rss_mib.append(
                    (
                        (c.corpus, c.threads, c.scope),
                        (
                            statistics.median(r[cand_arm][key] for r in both)
                            - statistics.median(r[ref_arm][key] for r in both)
                        )
                        / 1024,
                    )
                )
            extra[(c.corpus, c.threads, metric)] = {
                "median": statistics.median(ratios),
                # largest candidate peak over smallest reference peak, MiB (score.py's VmHWM max)
                "mib_spread": (
                    max(r[cand_arm][key] for r in both) - min(r[ref_arm][key] for r in both)
                )
                / 1024,
            }
    failed, stop = [], False
    for b in rule["bounds"]:
        hit = [
            c
            for c in cells
            if (c.corpus, c.threads, c.metric) == (b["corpus"], b["threads"], b["metric"])
            and not c.control
        ]
        if (
            len(hit) != 1
            or b["stat"] not in ("point", "lo", "hi", "median", "mib_spread")
            or (b["stat"] == "mib_spread" and b["metric"] != "rss")
        ):
            return incomplete(f"bound {b.get('rule')} names no single measured cell and statistic")
        c = hit[0]
        value = (
            {"point": c.point, "lo": c.lo, "hi": c.hi}.get(b["stat"])
            if b["stat"] in ("point", "lo", "hi")
            else extra[(c.corpus, c.threads, c.metric)][b["stat"]]
        )
        if value > b["max"] or (b.get("strict") and value >= b["max"]):
            failed.append(Gate(hit[0].corpus, hit[0].threads, _bound_kind(b, hit[0], value)))
            stop |= b["on_fail"] == "STOP"
    verdict = "STOP" if stop else ("FAIL" if failed else "PASS")
    files = {}
    for s in samples:
        files.setdefault(s["file"], set()).add(s["hash"])
    good = sum(1 for f in files if len(files[f]) == 1)
    return Evidence(
        source=source,
        instrument="target",
        verdict=verdict,
        candidate=candidate,
        base=base,
        verified=verified,
        digests=tuple(digests),
        parity=(good, len(files)),
        errors_ok=True,
        cells=tuple(cells),
        failed=tuple(dict.fromkeys(failed)),
        controls_declared=bool(controls),
        policy=policy,
        rss_mib=tuple(rss_mib),
    )


def _bundle_members(path, names):
    """{basename: bytes} for the named members of a cooperative evidence tarball (one directory)."""
    import io
    import tarfile

    out = {}
    with tarfile.open(fileobj=io.BytesIO(path.read_bytes()), mode="r:gz") as tar:
        for m in tar.getmembers():
            base = m.name.rsplit("/", 1)[-1]
            if m.isfile() and (base in names or re.fullmatch(r"batch-\d{4}\.json", base)):
                out[base] = tar.extractfile(m).read()
    return out


_TARGET_ADAPTERS = ("gate-summary", "findings-summary", "cooperative")


def _text(path):
    data = path.read_bytes()
    return (gzip.decompress(data) if path.suffix == ".gz" else data).decode()


def load_json(path):
    return json.loads(_text(path))


def load_manifest(root):
    """(Evidence, Context) pairs from a pinned evidence manifest (``manifest.json`` in root).

    Every listed file is verified against its recorded SHA-256 and the candidate/base pins
    against the structured output that carries them; any mismatch yields ``verified=False``.
    """
    import pathlib

    root = pathlib.Path(root)
    manifest = json.loads((root / "manifest.json").read_text())
    out = []
    for it in manifest["items"]:
        try:
            ev = _manifest_evidence(root, it, manifest.get("policy"))
        except (KeyError, TypeError, ValueError, OSError) as exc:  # malformed: fail closed
            ev = Evidence(
                source=str(it.get("source", "?")),
                instrument="target" if it.get("adapter") in _TARGET_ADAPTERS else "local",
                verdict="INCOMPLETE",
                candidate=it.get("candidate"),
                base=it.get("base"),
                verified=None,
                digests=((type(exc).__name__, str(exc)[:80]),),
            )
        c = it.get("context", {})
        ctx = Context(
            current=c.get("current"),  # an observed snapshot, never the item's own pins
            successors=c.get("successors", []),
            queue=c.get("queue"),
            target_verdicts=c.get("target_verdicts"),
            authorisations=c.get("authorisations", []),
            conflicts=c.get("conflicts", {}),
            flags=frozenset(c.get("flags", ())),
            draft=bool(c.get("draft")),
        )
        out.append((ev, ctx))
    return out


_INDEX = re.compile(r"^diff --git a/(\S+) b/\S+\nindex ([0-9a-f]+)\.\.", re.M)


def _base_blobs_match(code_diff, base_blobs):
    """True iff every file in the recorded diff has a pinned base blob its pre-image abbreviates."""
    seen = dict(_INDEX.findall(code_diff or ""))
    return (
        bool(seen)
        and set(seen) == set(base_blobs)
        and all(base_blobs[path].startswith(pre) for path, pre in seen.items())
    )


def _manifest_evidence(root, it, policy):
    files, ok, digests = {}, True, []
    for name, (rel, want) in it["files"].items():
        path = root / rel
        got = sha256_bytes(path.read_bytes()) if path.exists() else None
        ok &= got == want
        digests.append((rel, got))  # the computed digest: tampering changes identity
        files[name] = path
    instrument = "target" if it["adapter"] in _TARGET_ADAPTERS else "local"
    if not ok:
        return Evidence(
            source=it["source"],
            instrument=instrument,
            verdict="INCOMPLETE",
            candidate=it.get("candidate"),
            base=it.get("base"),
            verified=False,
            digests=tuple(digests),
        )
    if it["adapter"] == "gate-summary":
        versions = load_json(files["versions"])
        ok &= versions.get("head") == it["candidate"] and versions.get("base") == it["base"]
        summary = load_json(files["summary"])
        ok &= files["outcome"].read_text().strip() == summary.get("verdict")
        rows = [json.loads(line) for line in files["parity"].read_text().splitlines() if line]
        return from_gate_summary(
            summary,
            source=it["source"],
            candidate=it["candidate"],
            base=it["base"],
            parity=parity_against(rows, load_json(files["references"])),
            errors_ok=all(r[3].get("err_kind") is None for r in rows),
            verified=ok,
            digests=digests,
            policy=policy,
        )
    if it["adapter"] == "findings-summary":
        prov = load_json(files["provenance"])
        ok &= prov.get("head") == it["candidate"] and prov.get("base") == it["base"]
        summary = load_json(files["summary"])
        ok &= files["outcome"].read_text().split(":")[0].strip() == summary.get("verdict")
        rows = [json.loads(line) for line in files["parity"].read_text().splitlines() if line]
        return from_findings_summary(
            summary,
            rows,
            load_json(files["references"]),
            source=it["source"],
            candidate=it["candidate"],
            base=it["base"],
            verified=ok,
            controls=frozenset(it.get("controls", {}).get("cells", ())),
            digests=digests,
            policy=policy,
        )
    if it["adapter"] == "pooled-runs":
        runs = [
            [json.loads(line) for line in _text(files[name]).splitlines() if line]
            for name in it["runs"]
        ]
        parity = [json.loads(line) for line in _text(files["parity"]).splitlines() if line]
        # No structured candidate/base identity accompanies these rows: unknown, never assumed.
        return from_pooled_runs(
            runs,
            parity,
            rule=it["rule"],
            source=it["source"],
            candidate=it["candidate"],
            base=it["base"],
            verified=None if ok else False,
            digests=digests,
            policy=policy,
        )
    if it["adapter"] == "cooperative":
        # The final batch's archive carries the plan, identity, roles and every batch record.
        got = _bundle_members(
            files["bundle"], {"plan.json", "identity.json", "roles.json", "completeness.json"}
        )
        identity = json.loads(got["identity.json"])
        ok &= identity.get("pin") == it["pin"]
        ok &= json.loads(got["roles.json"]).get("candidate") == it["candidate"]
        ok &= json.loads(got["completeness.json"]).get("completeness") == "final"
        plan = json.loads(got["plan.json"])
        records = [json.loads(got[k]) for k in sorted(got) if re.fullmatch(r"batch-\d{4}\.json", k)]
        return from_cooperative(
            plan,
            records,
            source=it["source"],
            candidate=it["candidate"],
            base=it["base"],
            ref_arm=it["ref_arm"],
            cand_arm=it["cand_arm"],
            corpora=it["corpora"],
            rule=it["rule"],
            verified=ok,
            controls=it.get("controls", ()),
            digests=digests,
            policy=policy,
        )
    if it["adapter"] != "paired-summary":
        raise ValueError(f"unknown adapter {it['adapter']!r}")
    inputs = load_json(files["inputs"])
    ok &= inputs.get("head") == it["candidate"]
    # The base commit is not in the structured output; the base blob of every changed
    # file is. Without pinned base blobs the base is unverified (unknown), not assumed.
    verified = (
        ok and _base_blobs_match(inputs.get("code_diff"), it["base_blobs"])
        if "base_blobs" in it
        else (None if ok else False)
    )
    threads = set(it["controls"]["threads"]) if it.get("controls") else None
    return from_paired_summary(
        load_json(files["summary"]),
        load_json(files["parity"]),
        source=it["source"],
        arm=it["arm"],
        candidate=it["candidate"],
        base=it["base"],
        verified=verified,
        digests=digests,
        policy=policy,
        controls=(lambda c, t, s=threads: t in s) if threads else None,
    )


def live_context(ctx, *, claims, all_holds, live, conflicts=None, flagged=None):
    """The snapshot context with its successors re-read from observed shared state.

    Status, PR and disposition come from the successor's card on master, its holder from a live
    hold, path conflicts from ``conflicts`` (the test ``claim`` refuses on) and open flags from
    ``flagged`` (claim id -> bool). A card that cannot be read leaves the successor unobserved,
    which suppresses as unknown; a snapshot ``blocker`` is kept, labelled as a snapshot, because
    an unverified clearance must not recruit. Pins, queue, verdicts and authorisations stay the
    manifest's recorded observations.
    """
    successors, conflict, flags = [], {}, set()
    for s in ctx.successors:
        cid = s.get("claim")
        card = claims.get(cid) if cid else None
        row = {"claim": cid, "owner_directed": s.get("owner_directed")}
        prog, _, slug = (cid or "").partition("--")
        if card is None and slug and (claims.get(prog) or {}).get("programme"):
            # A programme investigation (CAPABILITIES.md) has no card: its live hold is its holder;
            # released, it is re-enterable through its recorded lease. Its route is terminal only
            # by a recorded disposition (the integrating agent writes it into the manifest).
            found = (all_holds or {}).get(cid)
            lease = found[1] if found else None
            row["investigation"] = {
                "programme": prog,
                "slug": slug,
                "mechanisms": list((lease or {}).get("mechanisms") or ()),
                "question": (lease or {}).get("question"),
            }
            if s.get("pr"):
                row["pr"] = s["pr"]
            if s.get("disposition"):
                row["status"], row["disposition"] = "done", f"(recorded) {s['disposition']}"
            else:
                row["status"] = "open"
                if lease is not None and live(lease):
                    row["holder"] = lease.get("holder") or "unknown holder"
                elif lease is None:
                    row["status"] = None  # never acquired or unreadable: unobserved, fails closed
            if s.get("blocker") and row["status"] not in TERMINAL:
                row["blocker"] = f"(snapshot) {s['blocker']}"
            successors.append(row)
            continue
        if card is None:
            row["status"] = None
        else:
            row["status"] = card.get("status")
            pr = card.get("pr") or s.get("pr")
            if pr:
                row["pr"] = pr
            if row["status"] in TERMINAL:
                row["disposition"] = f"card status {row['status']}" + (f", PR #{pr}" if pr else "")
                if card.get("merged_into"):
                    row["disposition"] += f", merged into {card['merged_into']}"
        found = (all_holds or {}).get(cid)
        lease = found[1] if found else None
        if lease is not None and live(lease):
            row["holder"] = lease.get("holder") or "unknown holder"
        if s.get("blocker") and row["status"] not in TERMINAL:
            row["blocker"] = f"(snapshot) {s['blocker']}"
        if card is not None and conflicts is not None and row["status"] == "open":
            hit = conflicts(
                cid, card.get("owned_paths") or [], card.get("mechanisms") or [], all_holds or {}
            )
            if hit:
                conflict[cid] = f"{hit[0][0]} ({hit[0][1]})"
        if flagged is not None and cid and flagged(cid):
            flags.add(cid)
        successors.append(row)
    return dataclasses.replace(
        ctx, successors=successors, conflicts=conflict, flags=frozenset(flags)
    )


EVIDENCE = (
    "tests/fixtures/performance_tradeoff"  # the pinned evidence manifest (repository-relative)
)


def format_tradeoff(f, claims, all_holds):
    """The guarded brief section: pinned evidence, classified against live successor state.

    Advisory only. Any failure is reported as unknown, never as an empty frontier.
    """
    try:
        claims = claims if isinstance(claims, dict) else {c["id"]: c for c in claims}
        open_flags = f.open_flags()

        def flagged(cid):
            return any(f._flag_matches(h, cid, claims.get(cid)) for _p, h in open_flags)

        items = [
            (
                ev,
                live_context(
                    ctx,
                    claims=claims,
                    all_holds=all_holds,
                    live=f.live,
                    conflicts=getattr(f, "conflicts", None),
                    flagged=flagged,
                ),
            )
            for ev, ctx in load_manifest(f.REPO / EVIDENCE)
        ]
        lines = format_lines(project(items))
    except (Exception, SystemExit) as exc:
        return [
            "",
            "## Performance trade-off pressure (advisory; never acceptance or dispatch)",
            f"- UNKNOWN: trade-off reader unavailable ({type(exc).__name__}); not an empty frontier",
        ]
    return lines + [
        f"- evidence: pinned manifest {EVIDENCE}; successors, holds and flags read live"
    ]


def main(argv=None):
    """Read-only replay of a pinned evidence manifest: `performance_tradeoff.py replay DIR`."""
    import argparse
    import pathlib

    ap = argparse.ArgumentParser(description=main.__doc__)
    ap.add_argument("command", choices=["replay"])
    ap.add_argument("root", type=pathlib.Path)
    a = ap.parse_args(argv)
    print("\n".join(format_lines(project(load_manifest(a.root)))))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
