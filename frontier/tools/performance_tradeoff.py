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
RSS_GUARD = 1.10  # §2 rule 4: peak RSS growth limit
PRIMARY_MEMORY = 0.90  # §2 memory-gain rule: at least 10% lower peak RSS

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

    @property
    def label(self):
        return f"{self.corpus}/{self.threads} {self.metric} {self.point:.4f} [{self.lo:.4f}, {self.hi:.4f}]"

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
    kind: str  # primary-timing | secondary-timing | memory | correctness | other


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

    @property
    def identity(self):
        material = {
            "candidate": self.candidate, "base": self.base, "verdict": self.verdict,
            "instrument": self.instrument, "digests": sorted(map(list, self.digests)),
            "policy": self.policy,
            "cells": [list(map(str, dataclasses.astuple(c))) for c in self.cells],
            "failed": [list(map(str, dataclasses.astuple(g))) for g in self.failed],
        }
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
    evidence_class: str  # tradeoff | escalation
    status: str  # signal | none | unknown | suppressed | relieved
    source: str
    candidate: str | None
    identity: str
    reasons: tuple = ()
    risks: tuple = ()
    route: str | None = None  # tradeoff-assessment | production-admission | needs_louis | target-recipe
    action: str | None = None


def _d(ev, cls, status, reasons, **kw):
    return Disposition(cls, status, ev.source, ev.candidate, ev.identity, tuple(reasons), **kw)


def evidence_class(ev):
    if ev.instrument == "target" and ev.verdict == "STOP":
        return "tradeoff"
    if ev.instrument == "local" and ev.verdict == "FAIL":
        return "escalation"
    return "tradeoff" if ev.instrument == "target" else "escalation"


def _screen(ev, cls, ctx):
    """Common fail-closed screening; returns a Disposition to stop at, or None."""
    if ev.verdict in ("VOID", "INVALID"):
        return _d(ev, cls, "none", ["invalid/VOID evidence answers nothing"])
    missing = [n for n, ok in (
        ("candidate pin", bool(ev.candidate and _SHA.fullmatch(ev.candidate))),
        ("base pin", bool(ev.base and _SHA.fullmatch(ev.base))),
        ("identity verification", ev.verified is not None),
        ("parity", ev.parity is not None and ev.parity[1] > 0),
        ("error behaviour", ev.errors_ok is not None),
        ("paired cells", bool(ev.cells)),
    ) if not ok]
    if missing or ev.verdict == "INCOMPLETE":
        return _d(ev, cls, "unknown", ["missing evidence: " + ", ".join(missing or ["incomplete run"])])
    if ev.verified is False:
        return _d(ev, cls, "unknown", ["identities/digests do not match their pins (stale or mismatched)"])
    cur = ctx.current
    if cur is None:
        return _d(ev, cls, "unknown", ["current candidate/base unobserved; cannot exclude staleness"])
    if cur.get("candidate") != ev.candidate or cur.get("base") != ev.base:
        return _d(ev, cls, "unknown", ["stale: the measured candidate/base is not the current source"])
    if ev.identity in ctx.dispositions:
        return _d(ev, cls, "relieved", [f"recorded disposition: {ctx.dispositions[ev.identity]}"
                                        "; re-opens only on material change"])
    good, total = ev.parity
    hard = []
    if good != total:
        hard.append(f"parity {good}/{total}")
    if ev.errors_ok is False:
        hard.append("malformed-input/error behaviour differs")
    if ev.safety_ok is False:
        hard.append("safety failure")
    hard += [f"memory guard: {c.label}" for c in ev.cells if c.metric == "rss" and c.point > RSS_GUARD]
    hard += [f"{g.kind} gate {g.corpus}/{g.threads}" for g in ev.failed
             if g.kind in ("memory", "correctness")]
    if hard:
        return _d(ev, cls, "none", ["hard failure decides: " + "; ".join(hard)])
    harm = [c.label for c in ev.cells if c.corpus in PRIMARY and c.metric in TIMING
            and not c.control and c.harm]
    harm += [f"primary timing gate {g.corpus}/{g.threads}" for g in ev.failed if g.kind == "primary-timing"]
    if harm:
        return _d(ev, cls, "none", ["genuine primary loss: " + "; ".join(harm)])
    biased = [c.label for c in ev.cells if c.corpus in PRIMARY and c.metric in TIMING
              and c.control and c.harm]
    if biased:  # instrument bias or genuine primary harm: the declaration cannot decide which
        return _d(ev, cls, "unknown", ["declared primary control shows established harm: "
                                       + "; ".join(biased)])
    return None


def _value(ev, *, beyond_noise):
    """Substantial primary value, from cells only (never from a pass count)."""
    out = []
    for c in ev.cells:
        if c.corpus not in PRIMARY or c.control:
            continue
        if c.metric == "rss" and (c.hi < PRIMARY_MEMORY if beyond_noise else c.point <= PRIMARY_MEMORY):
            out.append(f"primary memory {c.label}")
        elif c.metric == "wall" and beyond_noise and c.hi < 1.0 and c.point <= 0.95:
            out.append(f"primary wall {c.label}")
    if ev.independent_gain:
        out.append(f"independently evidenced gain: {ev.independent_gain}")
    return out


def _secondary_timing(ev):
    return [c for c in ev.cells if c.corpus in SECONDARY and c.metric in TIMING
            and not c.control and c.point > SECONDARY_GUARD]


def classify(ev, ctx=None):
    """One advisory Disposition for one Evidence; pure and deterministic."""
    ctx = ctx or Context()
    cls = evidence_class(ev)
    stop = _screen(ev, cls, ctx)
    if stop:
        return stop
    if cls == "tradeoff":
        return _route(ev, cls, ctx, *_tradeoff(ev, ctx))
    return _route(ev, cls, ctx, *_escalation(ev, ctx))


def _tradeoff(ev, ctx):
    if ev.verdict != "STOP":
        return "none", [f"target verdict {ev.verdict}: no veto to weigh"], [], None
    other = [g for g in ev.failed if g.kind not in ("secondary-timing", "gain")]
    if other:
        return "unknown", ["unclassified failed gate(s): " + ", ".join(
            f"{g.corpus}/{g.threads} {g.kind}" for g in other)], [], None
    if not [g for g in ev.failed if g.kind == "secondary-timing"]:
        return "unknown", ["STOP without a structured failing secondary gate"], [], None
    value = _value(ev, beyond_noise=True)
    if not value:
        return "none", ["no material primary gain"], [], None
    corpora = {g.corpus for g in ev.failed if g.kind == "secondary-timing"}
    if len(corpora) > 1:
        return "none", ["widespread secondary harm: " + ", ".join(sorted(corpora))], [], None
    vetoed = [c for c in ev.cells if c.metric in TIMING and c.corpus in SECONDARY and
              (c.corpus, c.threads) in {(g.corpus, g.threads) for g in ev.failed
                                        if g.kind == "secondary-timing"} and c.point > SECONDARY_GUARD]
    worst = max((c.point for c in vetoed), default=None)
    if worst is None:
        return "unknown", ["failed secondary gate has no matching measured cell"], [], None
    reasons = value + ["isolated secondary veto: " + "; ".join(c.label for c in vetoed)]
    if worst <= OWNER_RESERVED:
        return "signal", reasons, [], "tradeoff-assessment"
    for a in ctx.authorisations:  # scope-limited: never transfers to another candidate
        if a.get("candidate") == ev.candidate and worst <= a.get("max_ratio", 0) and \
                {f"{c.corpus}/{c.threads}" for c in vetoed} <= set(a.get("cells", ())):
            return "signal", reasons + [f"owner authorisation covers {a.get('ref', 'this exact candidate')}"], \
                [], "production-admission"
    return "signal", reasons + ["loss above 10% is owner-reserved (§2 rule 3)"], [], "needs_louis"


def _escalation(ev, ctx):
    if ev.verdict != "FAIL":
        return "none", [f"local verdict {ev.verdict}: nothing to escalate"], [], None
    if ctx.target_verdicts is None:
        return "unknown", ["exact-pin target verdicts unobserved"], [], None
    if ev.candidate in ctx.target_verdicts:
        return "none", [f"exact target verdict {ctx.target_verdicts[ev.candidate]} already stands"], [], None
    other = [g for g in ev.failed if g.kind != "secondary-timing"]
    if any(g.kind == "other" for g in other):
        return "unknown", ["unclassified failed gate(s): " + ", ".join(
            f"{g.corpus}/{g.threads}" for g in other if g.kind == "other")], [], None
    if other:
        return "none", ["local veto is not timing alone"], [], None
    if not ev.failed or not _secondary_timing(ev):
        return "unknown", ["FAIL without a structured, measured secondary timing veto"], [], None
    value = _value(ev, beyond_noise=False)
    if not value:
        return "none", ["no material primary value"], [], None
    controls = [c for c in ev.cells if c.control and c.metric in TIMING]
    if not ev.controls_declared or not controls:
        return "unknown", ["no declared unchanged-route control: a missing control is not proof of noise"], [], None
    blind = [c for c in controls if c.point > SECONDARY_GUARD and c.spans]
    vetoed = _secondary_timing(ev)
    if not blind:
        return "none", ["reliable local timing veto: controls discriminate at the guard"], [], None
    unmatched = sorted({c.metric for c in vetoed} - {c.metric for c in blind})
    if unmatched:
        return "unknown", ["no non-discriminating control for metric(s) " + ", ".join(unmatched)], [], None
    risks = [f"genuine secondary signal (unresolved risk, not noise): {c.label}" for c in vetoed if c.harm]
    risks.append("control is route-unchanged by declaration; unchanged machine code is not established")
    reasons = value + ["instrument cannot discriminate at guard "
                       f"{SECONDARY_GUARD}: " + "; ".join(c.label for c in blind)]
    if ctx.queue is None:
        return "unknown", reasons + ["workstation ledger unavailable"], risks, None
    return "signal", reasons, risks, "target-recipe"


def _route(ev, cls, ctx, status, reasons, risks, route):
    if status != "signal":
        return _d(ev, cls, status, reasons, risks=tuple(risks))
    if cls == "escalation" and ev.candidate in (ctx.queue or {}):
        return _d(ev, cls, "suppressed", reasons + [
            f"exact pin already {ctx.queue[ev.candidate]}: not another preparation demand"],
            risks=tuple(risks), route=route)
    notes = ["draft PR: assessable, not merge- or dispatch-ready"] if ctx.draft else []
    if ev.safety_ok is None:
        risks = list(risks) + ["safety not evidenced by this run; B5 and merge gates still apply"]
    if route == "needs_louis":
        alts = [s.get("claim") for s in ctx.successors if s.get("claim")]
        return _d(ev, cls, "signal", reasons + notes + ([f"successor(s) after the decision: {', '.join(alts)}"]
                                                        if alts else []),
                  risks=tuple(risks), route=route,
                  action="expose once in the candidate claim's needs_louis, with this trade-off and a recommendation")
    for s in ctx.successors:
        cid = s.get("claim")
        if s.get("pr"):
            notes = notes + [f"existing continuation {cid} carries PR #{s['pr']}; reuse it, no new claim"]
        if cid in ctx.flags:
            return _d(ev, cls, "suppressed", reasons + notes + [f"successor {cid} has an open flag"],
                      risks=tuple(risks), route=route, action=f"blocked: open flag on {cid}")
        if s.get("holder"):
            return _d(ev, cls, "suppressed", reasons + notes, risks=tuple(risks), route=route,
                      action=f"{cid} held by {s['holder']}; do not duplicate")
        if cid in ctx.conflicts:
            return _d(ev, cls, "suppressed", reasons + notes, risks=tuple(risks), route=route,
                      action=f"blocked: {cid} paths held by {ctx.conflicts[cid]}")
        if s.get("status") == "open":
            return _d(ev, cls, "signal", reasons + notes, risks=tuple(risks), route=route,
                      action=f"`frontier.py claim {cid} --by AGENT`")
        if s.get("status") in ("idea", "blocked"):
            return _d(ev, cls, "signal", reasons + notes, risks=tuple(risks), route=route,
                      action=f"admit {cid} through the existing route (under max_open_claims)")
    if route == "needs_louis":
        action = "expose once in the candidate claim's needs_louis, with this trade-off and a recommendation"
    elif route == "target-recipe":
        action = "prepare a fresh, independently reviewed C6 target recipe under an ordinary claim"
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
            if corpus is not None and (kind == "secondary-timing" and corpus not in SECONDARY
                                       or kind == "primary-timing" and corpus not in PRIMARY):
                return "other"
            return kind
    return "other"


def parity_against(rows, references):
    """(matching, total) for rows [corpus, threads, build, {sha256, err_kind}] vs libbzip2."""
    total = good = 0
    for corpus, _threads, _build, rec in rows:
        total += 1
        ref = (references.get(corpus) or {}).get("sha256")
        good += bool(ref) and rec.get("sha256") == ref and rec.get("err_kind") is None
    return good, total


def from_gate_summary(summary, *, source, candidate, base, parity, verified, digests=(),
                      policy=None, errors_ok=True):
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
        failed.append(Gate(m["corpus"], int(m["threads"]), _gate_kind(m["name"], m["corpus"])) if m
                      else Gate("?", 0, "other"))
    return Evidence(source=source, instrument="target", verdict=summary.get("verdict", "INCOMPLETE"),
                    candidate=candidate, base=base, verified=verified, digests=tuple(digests),
                    parity=parity, errors_ok=errors_ok, cells=tuple(cells), failed=tuple(failed),
                    policy=policy)


def from_paired_summary(summary, parity_rows, *, source, arm, candidate, base, controls,
                        verified, digests=(), policy=None):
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
    good = sum(len(rs) for rs in by.values()
               if all(x.get("sha256") for x in rs) and len({x["sha256"] for x in rs}) == 1
               and all(x.get("err_kind") is None for x in rs))
    failed = [Gate(r["corpus"], int(r["threads"]), "primary-timing")
              for r in summary.get("primary_losses", []) if r.get("arm") == arm]
    failed += [Gate(r["corpus"], int(r["threads"]), "memory")
               for r in summary.get("memory_losses", []) if r.get("arm") == arm]
    failed += [Gate(r["corpus"], int(r["threads"]),
                    "secondary-timing" if r["corpus"] in SECONDARY else "other")
               for r in summary.get("secondary_losses", []) if r.get("arm") == arm]
    met = summary.get("local_criteria_met")
    verdict = "INCOMPLETE" if met is None else ("PASS" if met else "FAIL")
    return Evidence(source=source, instrument="local", verdict=verdict, candidate=candidate,
                    base=base, verified=verified, digests=tuple(digests),
                    parity=(good, len(parity_rows)),
                    errors_ok=all(x.get("err_kind") is None for x in parity_rows),
                    cells=tuple(cells), failed=tuple(failed), controls_declared=controls is not None,
                    policy=policy)


def load_json(path):
    data = path.read_bytes()
    return json.loads(gzip.decompress(data) if path.suffix == ".gz" else data)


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
            ev = Evidence(source=str(it.get("source", "?")), instrument="target" if it.get("adapter")
                          == "gate-summary" else "local", verdict="INCOMPLETE",
                          candidate=it.get("candidate"), base=it.get("base"), verified=None,
                          digests=((type(exc).__name__, str(exc)[:80]),))
        c = it.get("context", {})
        ctx = Context(current=c.get("current"),  # an observed snapshot, never the item's own pins
                      successors=c.get("successors", []), queue=c.get("queue"),
                      target_verdicts=c.get("target_verdicts"),
                      authorisations=c.get("authorisations", []), conflicts=c.get("conflicts", {}),
                      flags=frozenset(c.get("flags", ())), draft=bool(c.get("draft")))
        out.append((ev, ctx))
    return out


_INDEX = re.compile(r"^diff --git a/(\S+) b/\S+\nindex ([0-9a-f]+)\.\.", re.M)


def _base_blobs_match(code_diff, base_blobs):
    """True iff every file in the recorded diff has a pinned base blob its pre-image abbreviates."""
    seen = dict(_INDEX.findall(code_diff or ""))
    return bool(seen) and set(seen) == set(base_blobs) and all(
        base_blobs[path].startswith(pre) for path, pre in seen.items())


def _manifest_evidence(root, it, policy):
    files, ok, digests = {}, True, []
    for name, (rel, want) in it["files"].items():
        path = root / rel
        got = sha256_bytes(path.read_bytes()) if path.exists() else None
        ok &= got == want
        digests.append((rel, got))  # the computed digest: tampering changes identity
        files[name] = path
    instrument = "target" if it["adapter"] == "gate-summary" else "local"
    if not ok:
        return Evidence(source=it["source"], instrument=instrument, verdict="INCOMPLETE",
                        candidate=it.get("candidate"), base=it.get("base"), verified=False,
                        digests=tuple(digests))
    if it["adapter"] == "gate-summary":
        versions = load_json(files["versions"])
        ok &= versions.get("head") == it["candidate"] and versions.get("base") == it["base"]
        summary = load_json(files["summary"])
        ok &= files["outcome"].read_text().strip() == summary.get("verdict")
        rows = [json.loads(line) for line in files["parity"].read_text().splitlines() if line]
        return from_gate_summary(summary, source=it["source"], candidate=it["candidate"],
                                 base=it["base"], parity=parity_against(rows, load_json(files["references"])),
                                 errors_ok=all(r[3].get("err_kind") is None for r in rows),
                                 verified=ok, digests=digests, policy=policy)
    if it["adapter"] != "paired-summary":
        raise ValueError(f"unknown adapter {it['adapter']!r}")
    inputs = load_json(files["inputs"])
    ok &= inputs.get("head") == it["candidate"]
    # The base commit is not in the structured output; the base blob of every changed
    # file is. Without pinned base blobs the base is unverified (unknown), not assumed.
    verified = ok and _base_blobs_match(inputs.get("code_diff"), it["base_blobs"]) \
        if "base_blobs" in it else (None if ok else False)
    threads = set(it["controls"]["threads"]) if it.get("controls") else None
    return from_paired_summary(load_json(files["summary"]), load_json(files["parity"]),
                               source=it["source"], arm=it["arm"], candidate=it["candidate"],
                               base=it["base"], verified=verified, digests=digests, policy=policy,
                               controls=(lambda c, t, s=threads: t in s) if threads else None)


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
