"""Research conditions: material differences from which investigations may be formed.

Owner direction, 2 December 2026 (docs/journal/2026-12-02-rhizomorphous-research-assemblage.md and
the entries beside it): expose the conditions from which Ideas may arise, not a list of Ideas to
implement. This module turns existing structured evidence into *encounters*: cheap consumption
against expensive construction, regime contrasts between bottlenecks, scoped obstructions beside
newer exact operations, evidenced but untried openings, and provisional findings already circulating
through investigations' durable checkpoints.

It is read-only and advisory. It returns no claim, priority, obligation, participant or recruitment
signal, and nothing in recovery, admission, release or swarm launch reads it. Every encounter keeps
its source pin and a standing that separates what was observed from what is conjectured or unknown;
a missing measurement is unknown, never zero. A bounded, per-participant rotation varies which older
material is met first, without assigning anyone a different mission. Standard library only.
"""

import hashlib
import math
import re

# An investigation may keep `findings.tsv` in its own directory: an optional, append-only slice of
# its record whose rows can be reused before the investigation ends. Not a report or a queue.
FINDINGS_FILE = "findings.tsv"
FINDING_COLS = ["kind", "statement", "evidence", "assumptions"]
EVIDENCED_KINDS = ("observation", "operation", "oracle", "counterexample", "obstruction")
FINDING_KINDS = EVIDENCED_KINDS + ("conjecture", "unknown")

CONSTRUCTION = "construction against consumption"
REGIME = "regime contrast"
OBSTRUCTION = "scoped obstruction"
OPERATION = "available operation"
OPENING = "evidenced opening"
CIRCULATING = "in circulation"
ORDER = (CIRCULATING, CONSTRUCTION, REGIME, OPERATION, OBSTRUCTION, OPENING)

_DATE = re.compile(r"(20\d\d-\d\d-\d\d)")
# A physical finding cites the workstation attempt whose receipts carry its evidence
# (bench/cooperative/LIFECYCLE.md): receipts/<recipe>/<UTC start>-<pin12>[/<event>.json].
_RECEIPT = re.compile(
    r"receipts/(?P<attempt>[A-Za-z0-9._-]+/\d{8}T\d{6}Z-[0-9a-f]{12})(?:/(?P<event>[a-z0-9-]+)\.json)?"
)
_PCT = re.compile(r"(-?\d+(?:\.\d+)?)%")
_STOPS = re.compile(r"\b(STOP|OBSTRUCTION|KILL|VOID|FAIL)\b")
_OPS = re.compile(r"\b(PROVED|EXACT|WITNESS|OPERATION|BASELINE|RECORD)\b")


def _clip(text, n):
    text = " ".join(str(text or "").split())
    return text if len(text) <= n else text[: n - 3].rstrip() + "..."


def _date(*texts):
    for t in texts:
        m = _DATE.search(str(t or ""))
        if m:
            return m.group(1)
    return ""


def _num(v):
    return v if type(v) in (int, float) and math.isfinite(v) and v >= 0 else None


def _pin(source):
    if not isinstance(source, dict):
        return ""
    commit, path = source.get("commit"), source.get("path")
    return f"{str(commit)[:12]}:{path}" if commit and path else str(path or "")


def _targets(catalog):
    targets = catalog.get("targets") if isinstance(catalog, dict) else None
    return [t for t in targets if isinstance(t, dict)] if isinstance(targets, list) else []


def _encounter(kind, key, text, standing, evidence="", date=""):
    return {
        "kind": kind,
        "key": key,
        "text": text,
        "standing": standing,
        "evidence": evidence,
        "date": date,
        "touched_by": [],
    }


def construction_consumption(catalog):
    """Prebuilt consumer savings set against the cost of producing the representation."""
    out = []
    for t in _targets(catalog):
        h = t.get("historical")
        if not isinstance(h, dict):
            continue
        tid = str(t.get("id", "?"))
        src = _pin(h.get("source"))
        date = _date(src)
        c, e0, b = (
            _num(h.get("consumer_ms")),
            _num(h.get("control_consumer_ms")),
            _num(h.get("offline_build_ms")),
        )
        kib = _num(h.get("representation_kib_per_block"))
        missing = [
            k
            for k, v in (("consumer_ms", c), ("control_consumer_ms", e0), ("offline_build_ms", b))
            if v is None
        ]
        ctx = _clip(h.get("context", ""), 90)
        if missing:
            out.append(
                _encounter(
                    CONSTRUCTION,
                    tid,
                    f"{tid}: {', '.join(missing)} unmeasured; the "
                    "construction/consumption relation is unknown, not zero",
                    "unknown",
                    src,
                    date,
                )
            )
            continue
        saving = e0 - c
        size = f"; {kib:g} KiB/block" if kib is not None else ""
        if saving <= 0:
            text = (
                f"{tid}: prebuilt consumer {c:g} ms is not faster than its control {e0:g} ms, "
                f"yet offline construction costs {b:g} ms{size} ({ctx})"
            )
        else:
            text = (
                f"{tid}: prebuilt consumer {e0:g} -> {c:g} ms saves {saving:.4g} ms, but its "
                f"offline construction takes {b:g} ms ({b / saving:.0f}x the saving){size}; how "
                f"the gap might close is open ({ctx})"
            )
        out.append(
            _encounter(
                CONSTRUCTION,
                tid,
                text,
                "observed (historical cell, not current pricing)",
                src,
                date,
            )
        )
    return out


def regime_contrasts(surface_rows, model_state=""):
    """Parts whose room differs between one and eight workers: complementary bottlenecks."""
    parsed = []
    for r in surface_rows or []:
        m1, m8 = _PCT.search(str(r.get("room_1w", ""))), _PCT.search(str(r.get("room_8w", "")))
        if not (m1 and m8):
            continue
        parsed.append((r, float(m1.group(1)), float(m8.group(1))))
    if not parsed:
        return []
    standing = "observed (decoder model " + (model_state or "state unknown") + ")"
    out = []
    top1 = max(parsed, key=lambda x: x[1])
    top8 = max(parsed, key=lambda x: x[2])
    if top1[0].get("target") != top8[0].get("target"):
        out.append(
            _encounter(
                REGIME,
                "regime:" + str(top1[0].get("target")) + "/" + str(top8[0].get("target")),
                f"largest room at 1 worker is {top1[0].get('target')} ({top1[0].get('part')}, "
                f"{top1[1]:g}%), at 8 workers {top8[0].get('target')} ({top8[0].get('part')}, "
                f"{top8[2]:g}%: '{_clip(top8[0].get('room_8w'), 50)}')",
                standing,
                "frontier/surface.tsv",
            )
        )
    for r, a, b in sorted(parsed, key=lambda x: (-abs(x[1] - x[2]), str(x[0].get("target")))):
        out.append(
            _encounter(
                REGIME,
                "surface:" + str(r.get("target")),
                f"{r.get('target')} ({r.get('part')}): room {a:g}% at 1 worker vs {b:g}% at 8 "
                f"('{_clip(r.get('room_1w'), 40)}' / '{_clip(r.get('room_8w'), 40)}')",
                standing,
                "frontier/surface.tsv",
            )
        )
    return out


def obstructions_and_operations(dead_rows, families):
    """Scoped refutations and available exact operations, each with its source and date."""
    obs, ops = [], []
    for row in dead_rows or []:
        if len(row) < 4 or not row[0].strip():
            continue
        claim, verdict, showed, ev = (x.strip() for x in row[:4])
        obs.append(
            _encounter(
                OBSTRUCTION,
                "dead:" + _clip(claim, 60),
                f"{verdict} {_clip(claim, 70)}: {_clip(showed, 150)}",
                "observed (scoped verdict)",
                _clip(ev, 90),
                _date(ev),
            )
        )
    for f in families if isinstance(families, list) else []:
        if not isinstance(f, dict):
            continue
        note, src = str(f.get("note", "")), _pin(f.get("source"))
        head = note[:90]
        fid = str(f.get("id", "?"))
        if _OPS.search(head):
            ops.append(
                _encounter(
                    OPERATION,
                    "family:" + fid,
                    f"{fid}: {_clip(note, 170)}",
                    "observed (receipt scope)",
                    src,
                    _date(src),
                )
            )
        if _STOPS.search(head):
            obs.append(
                _encounter(
                    OBSTRUCTION,
                    "family:" + fid,
                    f"{fid}: {_clip(note, 170)}",
                    "observed (scoped verdict)",
                    src,
                    _date(src),
                )
            )
    return obs, ops


def openings(catalog):
    """Evidenced levers that nobody has yet attempted."""
    out = []
    for t in _targets(catalog):
        for lv in t.get("levers") if isinstance(t.get("levers"), list) else []:
            if not isinstance(lv, dict) or lv.get("state") != "untried":
                continue
            src = _pin(lv.get("source"))
            out.append(
                _encounter(
                    OPENING,
                    f"lever:{t.get('id')}/{lv.get('id')}",
                    f"{t.get('id')} / {lv.get('id')}: {_clip(lv.get('note'), 170)}",
                    "observed opening (untried)",
                    src,
                    _date(src),
                )
            )
    return out


def parse_findings(text):
    """Rows of a findings.tsv body: (rows, errors). A header row naming FINDING_COLS is optional."""
    rows, errs = [], []
    for n, line in enumerate((text or "").splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        cells = line.split("\t")
        if [c.strip() for c in cells[:4]] == FINDING_COLS:
            continue
        cells += [""] * (4 - len(cells))
        kind = cells[0].strip()
        if kind not in FINDING_KINDS or not cells[1].strip():
            errs.append(
                f"line {n}: kind must be one of {', '.join(FINDING_KINDS)} with a statement"
            )
            continue
        rows.append({k: cells[i].strip() for i, k in enumerate(FINDING_COLS)})
    return rows, errs


def circulating(found):
    """Findings rows with their origin: [(origin, where, live, rows)] -> encounters.

    `origin` is the investigation id, `where` its exact checkpoint pin or path. A row from a live
    investigation's checkpoint is provisional; a row already on master is a recorded finding of
    the scope it states. Unevidenced observations read as conjectures.

    A physical finding is an investigator's interpreted row citing workstation receipts
    (receipts/<attempt>/...): it circulates with that attempt as provenance, and one citing only
    a batch receipt stays partial, never final. Receipts and raw timings are never turned into
    findings here; only rows someone wrote and evidenced circulate.
    """
    out = []
    for origin, where, is_live, rows in found:
        for i, r in enumerate(rows):
            kind = r["kind"]
            cited = _RECEIPT.search(r["evidence"] or "")
            if kind == "conjecture" or (kind in EVIDENCED_KINDS and not r["evidence"]):
                standing = "conjecture" + (" (unevidenced)" if kind != "conjecture" else "")
            elif kind == "unknown":
                standing = "unknown (open question)"
            else:
                standing = "provisional (investigation live)" if is_live else "recorded finding"
                if cited:
                    partial = (cited.group("event") or "").startswith("batch-")
                    standing += (
                        f"; physical, partial evidence of {cited.group('attempt')} (not final)"
                        if partial
                        else f"; physical, receipts of {cited.group('attempt')}"
                    )
            assume = f"; assumes {_clip(r['assumptions'], 80)}" if r["assumptions"] else ""
            out.append(
                _encounter(
                    CIRCULATING,
                    f"finding:{origin}:{i}",
                    f"{kind} from {origin}: {_clip(r['statement'], 160)}{assume}",
                    standing,
                    f"{where}" + (f" ({_clip(r['evidence'], 60)})" if r["evidence"] else ""),
                    "",
                )
            )
    return out


def juxtapose(obstructions, operations):
    """Annotate each dated obstruction with the exact operations recorded after it.

    Juxtaposition, not inference: whether a newer operation escapes the obstruction's
    assumptions is left to the participant who reads both.
    """
    dated = sorted((o for o in operations if o["date"]), key=lambda o: o["date"])
    for ob in obstructions:
        if not ob["date"]:
            continue
        newer = [o for o in dated if o["date"] > ob["date"]]
        if newer:
            ob["text"] += (
                f" [since then {len(newer)} exact operation(s) recorded, newest "
                f"{newer[-1]['key'].split(':', 1)[-1]}; whether any escapes its "
                "assumptions is unknown]"
            )
    return obstructions


def mark_occupancy(encounters, investigations):
    """Record which live investigations already draw on or name each encounter's material.

    `investigations`: [(id, question, draws_on)]. Occupancy diminishes attraction to equivalent
    work only; a materially different approach to the same material stays open.
    """
    for e in encounters:
        ident = e["key"].split(":", 1)[-1]
        path = e["evidence"].split(":", 1)[-1].split(" ", 1)[0] if e["evidence"] else ""
        for iid, question, draws in investigations:
            refs = {str(d).split("@", 1)[0] for d in draws or []}
            if (
                (path and path in refs)
                or ident in refs
                or (len(ident) > 3 and ident in (question or ""))
            ):
                e["touched_by"].append(iid)
    return encounters


def _rank(seed, key):
    return hashlib.sha256(f"{seed}\0{key}".encode()).hexdigest()


def select(encounters, seed, per_kind=2):
    """At most `per_kind` encounters of each kind: the newest, then a seeded rotation of the rest.

    Different participants meet different older material first; nobody receives a mission and
    the full surface stays readable with `frontier.py conditions --all`.
    """
    chosen = []
    for kind in ORDER:
        group = [e for e in encounters if e["kind"] == kind]
        if not group:
            continue
        newest = (
            max(group, key=lambda e: (e["date"], e["key"]))
            if any(e["date"] for e in group)
            else None
        )
        rest = sorted((e for e in group if e is not newest), key=lambda e: _rank(seed, e["key"]))
        # Negative knowledge keeps one more place: scoped refutations limit wasted expenditure.
        n = per_kind + (1 if kind == OBSTRUCTION else 0)
        chosen += ([newest] if newest else []) + rest[: n - (1 if newest else 0)]
    return chosen


def format_lines(encounters, totals=None):
    out = []
    for e in encounters:
        occ = (
            f" | already drawn on by live {', '.join(e['touched_by'])}: choose a materially "
            "different approach"
            if e["touched_by"]
            else ""
        )
        ev = f" <{e['evidence']}>" if e["evidence"] else ""
        out.append(f"- [{e['kind']}; {e['standing']}] {e['text']}{ev}{occ}")
    if totals:
        shown = {}
        for e in encounters:
            shown[e["kind"]] = shown.get(e["kind"], 0) + 1
        more = [
            f"{k} {totals[k] - shown.get(k, 0)}"
            for k in ORDER
            if totals.get(k, 0) > shown.get(k, 0)
        ]
        if more:
            out.append(
                "- not shown here (rotated per checkout): "
                + ", ".join(more)
                + "; `frontier.py conditions --all` lists everything"
            )
    return out
