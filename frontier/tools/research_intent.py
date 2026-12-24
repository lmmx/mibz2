"""Research-intent pressure: sense when a programme's purpose, targets, evidence and
exposition need one semantic assessment. Not a verdict about intent.

Owner decision docs/journal/2026-12-01-research-intent-feedback.md; claim
frontier/claims/research-intent-pressure.toml. The projection is deterministic on
immutable inputs at one trunk pin. It attracts at most one assessment per programme
identity through the existing editorial reservation (`editorial_pressure.py take KEY`)
and receipt path (`frontier/editorial/<key>.json`), so there is no second queue, role
or scheduler. A participant reads the evidence and writes the disposition; automation
never decides alignment, drift or methodological truth.

Programme identity. Cards with `programme = true` that cite an authoritative purpose
record (a `docs/journal/` premise) are grouped by shared purpose records; one group is
one programme and has one assessment key. A programme card without such a record is
reported, not assessed. Members are the programme cards plus the claim cards they
reference (one hop).

Material inputs, by role. Each role is a digest of normalised content, so whitespace,
case, punctuation and markdown edits are cosmetic and reopen nothing.
- purpose: the programme cards' non-claim premises (journal records, shared policy).
- targets: each member card's material fields (status, title, question, why, stop test,
  done-when, premises, mechanisms, needs_louis). `links` are bookkeeping and excluded.
- model: frontier/MODEL.md wherever a member cites it.
- value: the atlas catalogue and every valuation receipt, when a member cites them.
- exposition: the set of published posts citing a purpose record or programme card
  by exact path. Only the set; prose rewrites of a citing post are editorial's business.
- observations: editorial receipts carrying an explicit `research_intent` observation
  that names a member. The assessment's own and other research-intent receipts are
  excluded, so writing an assessment never re-attracts one.
Constructor and product receipts, deltas and negative verdicts are route evidence: an
assessor may cite them, but a scoped STOP or a routine miss reopens nothing by itself.
Abandoning a target on such a STOP does, because the member card changes.

Assessment receipt (frontier/editorial/<key>.json), written by the assessor:
  {"topic", "kind": "research-intent", "evidence_fingerprint", "inputs",
   "disposition", "reason", "remedy"?, "evidence"?}
Settling dispositions: aligned, route-obstruction, reframing (must cite `evidence`
among the programme's referenced paths), dormancy. Findings that keep pressure until the
research inputs change: drift, characterisation-needed, unknown (each must name its
smallest existing `remedy`), and owner-decision (visible, not takeable). A changed
exposition alone cannot discharge a finding; a justified research change does not wait
for publication.
"""

import hashlib
import json
import re

KIND = "research-intent"
ROLES = ("purpose", "targets", "model", "value", "exposition", "observations")
SETTLING = {"aligned", "route-obstruction", "reframing", "dormancy"}
FINDINGS = {"drift", "characterisation-needed", "unknown"}
OWNER = {"owner-decision"}
DISPOSITIONS = SETTLING | FINDINGS | OWNER
MATERIAL_FIELDS = (
    "status",
    "title",
    "question",
    "why",
    "stop_test",
    "done_when",
    "premises",
    "mechanisms",
    "needs_louis",
)
PURPOSE_RECORD = "docs/journal/"
MODEL = "frontier/MODEL.md"
CATALOG = "frontier/atlas/catalog.json"
VALUATIONS = "frontier/atlas/valuations/"
CLAIM = re.compile(r"frontier/claims/[A-Za-z0-9_.-]+\.toml\Z")
POST = re.compile(r"docs/site/blog/\d{4}-\d{2}-\d{2}-[^/]+\.md\Z")
RECEIPT = re.compile(r"frontier/editorial/([0-9a-f]{24})\.json\Z")
FINGERPRINT = re.compile(r"[0-9a-f]{64}\Z")
WORDS = re.compile(r"[\W_]+", re.UNICODE)
OPEN_STATUSES = ("idea", "open", "blocked", "review")


def digest(value):
    return hashlib.sha256(
        json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()
    ).hexdigest()


def normalise(value):
    """Words only: whitespace, case, punctuation and markdown are cosmetic."""
    if isinstance(value, (list, tuple)):
        return [normalise(v) for v in value]
    if isinstance(value, dict):
        return {k: normalise(v) for k, v in sorted(value.items())}
    if isinstance(value, str):
        return WORDS.sub(" ", value.lower()).strip()
    return value


def _paths(card, *fields):
    out = []
    for field in fields:
        values = card.get(field) or []
        if isinstance(values, str):
            values = [values]
        out.extend(v for v in values if isinstance(v, str) and "://" not in v)
    return out


def _groups(cards):
    """Union programme cards that share a purpose record; return groups and unrecorded ids."""
    programmes = {}
    unrecorded = []
    for path, c in sorted(cards.items()):
        cid = c.get("id")
        if c.get("programme") is not True or not isinstance(cid, str):
            continue
        records = sorted({p for p in _paths(c, "premises") if p.startswith(PURPOSE_RECORD)})
        if records:
            programmes[path] = records
        else:
            unrecorded.append(cid)
    parent = {p: p for p in programmes}

    def find(p):
        while parent[p] != p:
            parent[p] = parent[parent[p]]
            p = parent[p]
        return p

    owner = {}
    for path, records in programmes.items():
        for r in records:
            if r in owner:
                parent[find(path)] = find(owner[r])
            else:
                owner[r] = path
    groups = {}
    for path in programmes:
        groups.setdefault(find(path), []).append(path)
    return [sorted(g) for g in groups.values()], sorted(unrecorded)


def _text(read, path):
    return normalise(read(path))


def build(cards, blobs, read, posts):
    """Return ({key: candidate}, stats). `cards` maps claim path -> parsed card.

    Any read failure of a material input present at the pin propagates: the caller
    reports the whole projection as unknown rather than a partial absence.
    """
    groups, unrecorded = _groups(cards)
    by_id = {c.get("id"): p for p, c in cards.items() if isinstance(c.get("id"), str)}
    post_texts = None
    receipts = None
    candidates = {}
    for group in groups:
        programme_ids = sorted(cards[p]["id"] for p in group)
        purpose_records = sorted(
            {r for p in group for r in _paths(cards[p], "premises") if r.startswith(PURPOSE_RECORD)}
        )
        key = digest([KIND, purpose_records[0]])[:24]
        member_paths = set(group)
        for p in group:
            member_paths |= {r for r in _paths(cards[p], "premises", "links") if CLAIM.fullmatch(r)}
        member_paths = sorted(member_paths)
        missing = sorted(p for p in member_paths if p not in cards)
        members = {p: cards[p] for p in member_paths if p in cards}
        member_ids = sorted(c.get("id") for c in members.values() if isinstance(c.get("id"), str))

        purpose_sources = sorted(
            {
                r
                for p in group
                for r in _paths(cards[p], "premises")
                if not CLAIM.fullmatch(r) and r != CATALOG and not r.startswith(VALUATIONS)
            }
        )
        referenced = sorted({r for c in members.values() for r in _paths(c, "premises", "links")})
        model_sources = [MODEL] if MODEL in referenced else []
        value_sources = set()
        if CATALOG in referenced:
            value_sources.add(CATALOG)
        if any(r.startswith(VALUATIONS) for r in referenced):
            value_sources |= {p for p in blobs if p.startswith(VALUATIONS)}
            value_sources |= {r for r in referenced if r.startswith(VALUATIONS)}
        value_sources = sorted(value_sources)
        for p in purpose_sources + model_sources + value_sources:
            if p not in blobs:
                missing.append(p)
        missing = sorted(set(missing))

        def role(paths):
            return digest({p: _text(read, p) if p in blobs else "missing" for p in paths})

        if post_texts is None:
            post_texts = {p: read(p) for p in sorted(posts) if POST.fullmatch(p)}
        anchors = set(purpose_records) | set(group)
        exposition = sorted(p for p, t in post_texts.items() if any(a in t for a in anchors))

        if receipts is None:
            receipts = {}
            for p in sorted(blobs):
                m = RECEIPT.fullmatch(p)
                if not m:
                    continue
                try:
                    r = json.loads(read(p))
                except ValueError:
                    continue
                if isinstance(r, dict):
                    receipts[p] = (m.group(1), r)
        observations = {}
        for p, (topic, r) in receipts.items():
            obs = r.get("research_intent")
            if (
                topic == key
                or r.get("kind") == KIND
                or not isinstance(obs, dict)
                or not isinstance(obs.get("observation"), str)
                or not obs["observation"].strip()
            ):
                continue
            named = obs.get("programmes")
            if isinstance(named, list) and set(named) & set(member_ids):
                observations[p] = normalise(obs["observation"])

        inputs = {
            "purpose": role(purpose_sources),
            "targets": digest(
                {
                    c.get("id", p): normalise({f: c.get(f) for f in MATERIAL_FIELDS})
                    for p, c in members.items()
                }
                | {p: "missing" for p in missing if CLAIM.fullmatch(p)}
            ),
            "model": role(model_sources),
            "value": role(value_sources),
            "exposition": digest(exposition),
            "observations": digest(observations),
        }
        notes = []
        if not exposition:
            notes.append(
                "exposition gap: no published post cites the purpose record or a "
                "programme card (ordinary editorial coverage decides; not a second queue)"
            )
        for c in members.values():
            if MODEL in _paths(c, "premises") and c.get("status") in OPEN_STATUSES:
                notes.append(
                    f"model renewal outstanding: {c.get('id')} is {c.get('status')} "
                    "(current matched price or model may be stale; not a disproof)"
                )
        if observations:
            notes.append(
                f"{len(observations)} editorial intent observation(s): "
                + ", ".join(sorted(observations))
            )
        route = sorted(
            {
                r
                for r in referenced
                if r.startswith(
                    ("frontier/atlas/products/", "frontier/atlas/constructors/", "frontier/deltas/")
                )
            }
        )
        sources = sorted(
            {
                p
                for p in purpose_sources
                + model_sources
                + value_sources
                + list(members)
                + list(observations)
                if p in blobs
            }
        )
        fingerprint = digest(inputs)
        candidates[key] = {
            "key": key,
            "kind": KIND,
            "finding": "Research-intent assessment: " + ", ".join(programme_ids),
            "scope": (
                "Compare the programme's purpose and previous account with its current "
                "targets, value/model evidence and exposition; record a bounded disposition "
                "with its evidence. Route STOPs are scoped; missing price is not disproof; "
                "an article edit cannot discharge research drift."
            ),
            "users": programme_ids,
            "members": member_ids,
            "sources": sources,
            "purpose_sources": purpose_sources,
            "purpose_records": purpose_records,
            "exposition": exposition,
            "route_evidence": route,
            "missing": missing,
            "evidence_paths": sorted({p for p in referenced + sources if p in blobs}),
            "notes": notes,
            "inputs": inputs,
            "evidence_fingerprint": fingerprint,
            "legacy_fingerprint": fingerprint,
        }
    return candidates, {"unrecorded": unrecorded, "programmes": len(candidates)}


def _well_formed(candidate, receipt):
    """Shape and identity checks other than the fingerprint. Returns a refusal or None."""
    if not isinstance(receipt, dict):
        return "no current research-intent assessment"
    if receipt.get("kind") != KIND or receipt.get("topic") != candidate["key"]:
        return "malformed research-intent receipt (kind/topic)"
    if not isinstance(receipt.get("evidence_fingerprint"), str) or not FINGERPRINT.fullmatch(
        receipt["evidence_fingerprint"]
    ):
        return "malformed research-intent receipt (fingerprint)"
    if not isinstance(receipt.get("inputs"), dict):
        return "malformed research-intent receipt (inputs)"
    disposition = receipt.get("disposition")
    if disposition not in DISPOSITIONS:
        return "malformed research-intent receipt (disposition)"
    if not isinstance(receipt.get("reason"), str) or not receipt["reason"].strip():
        return "malformed research-intent receipt (reason)"
    if disposition in FINDINGS | OWNER:
        remedy = receipt.get("remedy")
        if not isinstance(remedy, str) or not remedy.strip():
            return f"{disposition} must name its smallest existing remedy"
    if disposition == "reframing":
        cited = receipt.get("evidence")
        if (
            not isinstance(cited, list)
            or not cited
            or any(p not in candidate.get("evidence_paths", ()) for p in cited)
        ):
            return "reframing must cite durable programme evidence"
    return None


def intent_state(candidate, receipt):
    """(state, reason): settled | check | finding | owner. Never a verdict on intent."""
    refusal = _well_formed(candidate, receipt)
    if refusal:
        return "check", refusal
    disposition = receipt["disposition"]
    missing = candidate.get("missing") or []
    if receipt["evidence_fingerprint"] != candidate["evidence_fingerprint"]:
        before = receipt["inputs"]
        changed = [r for r in ROLES if before.get(r) != candidate["inputs"].get(r)]
        if changed == ["exposition"] and disposition in FINDINGS | OWNER:
            state = "owner" if disposition in OWNER else "finding"
            return state, (
                f"{disposition} stands: an article-only change cannot discharge it. "
                f"Remedy: {receipt['remedy']}"
            )
        return "check", "material input changed: " + ", ".join(changed or ["identity"])
    if missing:
        words = "unknown inputs (not absence): " + ", ".join(missing)
        if disposition in SETTLING:
            return "check", words + "; cannot settle while inputs are missing"
    if disposition in SETTLING:
        return "settled", receipt["reason"]
    state = "owner" if disposition in OWNER else "finding"
    return state, f"{disposition}: {receipt['reason']} Remedy: {receipt['remedy']}"
