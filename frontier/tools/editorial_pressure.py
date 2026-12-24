"""Evidence-backed editorial pressure, not a blog scheduler.

Discover demonstrated findings used in active research; search the actual
published corpus, not only the blog board. Exact citation overlap suggests
coverage but never proves semantic equivalence or absence. A participant
records the semantic disposition in the ordinary shared medium.
"""

import argparse
import datetime as dt
import hashlib
import json
import re
import secrets
import sys
from pathlib import PurePosixPath

POSITIVE = {"probe-pass", "diagnostic-pass", "adoption-pass", "ci-pass"}
ACTIVE = {"open", "review", "blocked"}
PATH = re.compile(r"(?:docs|frontier|research|bench)/[A-Za-z0-9_./-]+")
PIN = re.compile(r"[0-9a-f]{40}\Z")
POST = re.compile(r"docs/site/blog/\d{4}-\d{2}-\d{2}-[^/]+\.md\Z")
TOPIC = re.compile(r"[0-9a-f]{24}\Z")
BY = re.compile(r"[a-z0-9][a-z0-9-]{0,31}\Z")
CONFIG = "frontier/editorial/config.json"
LEASE_MINUTES = 30
BATCH_MAX = 8
# Shared multi-writer files: only the entries/sections/rows that name the work are
# relevant evidence. Unmatched, unreadable or malformed content fails closed to the blob.
SCOPED = {
    "frontier/atlas/catalog.json": "entries",
    "docs/journal/decisions.md": "sections",
    "frontier/dead-ends.tsv": "rows",
}
# Shared implementation cited by a contribution record. A later change is its own
# contribution with its own record, mined separately; it does not re-open this one.
MINING_CONTEXT = ("frontier/tools/", "tests/", "src/", ".github/")
RECEIPT = re.compile(r"frontier/editorial/[0-9a-f]{24}\.json\Z")
PUBLICATION = re.compile(r"frontier/editorial/[0-9a-f]{24}\.json\Z|docs/site/blog/|frontier/blog/")
HEADING = re.compile(r"#{1,6} ")
PER_TOPIC_REFUSALS = {
    "settled",
    "pending",
    "handoff",
    "in-progress",
    "gap",
    "update",
    "deferred",
    "topic not in fresh observed frontier",
    "open flag on assessment",
    "receipt path overlaps another live reservation",
    "acquisition lost or refused; refresh and choose other work",
}
PR_HEAD = re.compile(r"#(\d+)\b[^;#]*?\b([0-9a-f]{40})\b")


def _research_intent():
    """The research-intent projection shares this module's reservation and receipts."""
    import importlib.util
    from pathlib import Path

    mod = sys.modules.get("frontier_research_intent")
    if mod is None:
        spec = importlib.util.spec_from_file_location(
            "frontier_research_intent", Path(__file__).with_name("research_intent.py")
        )
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        sys.modules["frontier_research_intent"] = mod
    return mod


def add_research_intent(candidates, stats, all_claims, blobs, read, posts):
    """Add one research-intent candidate per programme identity. A failure is reported as
    unknown in the brief, never as absence of research-intent pressure."""
    try:
        found, info = _research_intent().build(all_claims, blobs, read, posts)
    except Exception as exc:  # noqa: BLE001 - fail visible, keep editorial coverage working
        stats["research_intent_error"] = f"{type(exc).__name__}: {exc}"
        return candidates
    stats["research_intent_unrecorded"] = info["unrecorded"]
    for key, cand in found.items():
        candidates.setdefault(key, cand)
    return candidates


def work_key(path):
    return digest(["editorial-work-item", path])[:24]


def lease_id(key):
    if not isinstance(key, str) or not TOPIC.fullmatch(key):
        raise ValueError("invalid editorial topic key")
    return "editorial-" + key


def receipt_path(key):
    lease_id(key)
    return f"frontier/editorial/{key}.json"


def branch_prefix(key):
    lease_id(key)
    return f"editorial/check-{key}-"


def new_work(blobs, baseline):
    """Deltas are the canonical per-session work records, including negative work.

    The baseline is an explicit migration boundary, not an editorial verdict.
    No newest-date cursor: late arrivals and edited old-named deltas still count.
    """
    return sorted(
        p
        for p, sha in blobs.items()
        if p.startswith("frontier/deltas/")
        and p.endswith(".md")
        and p != "frontier/deltas/README.md"
        and baseline.get(p) != sha
    )


def mine_work(candidates, paths, deltas, blobs, cards=(), stats=None):
    """Every new work record is mined once per source/evidence revision.

    Positive discovery and ordinary mining of the same delta share one key.
    Missing verdict or absent downstream activity is not grounds to skip mining,
    but is not evidence of a publishable finding either.
    """
    seen = {}
    for path in paths:
        d = deltas[path]
        key = work_key(path)
        sources = sorted({path} | (refs(d.get("evidence", "")) & blobs.keys()))
        if key in candidates:
            candidates[key]["mining"] = True
            continue
        if editorial_record(d, sources, cards):
            if stats is not None:
                stats["self_records"] = stats.get("self_records", 0) + 1
            continue  # the assessment's own record; mining it again is self-attraction
        identity = receipt_identity(d)
        if identity in seen:
            first = candidates[seen[identity]]
            first["sources"] = sorted(set(first["sources"]) | set(sources))
            first["duplicates"] = sorted(set(first.get("duplicates", [])) | {path})
            first["evidence_fingerprint"] = digest({p: blobs[p] for p in first["sources"]})
            if stats is not None:
                stats["duplicates"] = stats.get("duplicates", 0) + 1
            continue
        if identity:
            seen[identity] = key
        candidates[key] = {
            "key": key,
            "finding": "Unmined research contribution: " + path.rsplit("/", 1)[-1],
            "sources": sources,
            "kind": "mining",
            "scope": "Assess actual work, including whether it is speculative, negative, already covered or news.",
            "users": [d.get("claim") or "unclaimed contribution"],
            "mining": True,
            "evidence_fingerprint": digest({p: blobs[p] for p in sources}),
        }
    return candidates


def editorial_record(delta, sources, cards=()):
    """A record of editorial/publication work itself (not research): unclaimed or
    blog-card work whose every cited evidence is an assessment receipt, a post or a blog card
    (any other evidence keeps it mined).
    Its underlying research was mined through its own topic."""
    claim = delta.get("claim") or "none"
    card_ids = {c.get("id") for c in cards}
    return (
        (claim == "none" or claim in card_ids)
        and bool(others := [p for p in sources if not p.startswith("frontier/deltas/")])
        and all(PUBLICATION.match(p) for p in others)
    )


def receipt_identity(delta):
    """Exact administrative identity of an integration/review record: claim, outcome and
    the set of (PR, exact 40-hex head) pairs it disposes. None unless every evidence
    clause names an exact PR head, so research records never collapse."""
    evidence = delta.get("evidence", "")
    clauses = [c.strip() for c in evidence.split(";") if c.strip()]
    pairs = set()
    for clause in clauses:
        m = PR_HEAD.search(clause)
        if not clause.startswith("PR #") or not m:
            return None
        pairs.add((int(m.group(1)), m.group(2)))
    if not pairs:
        return None
    return (delta.get("claim") or "none", delta.get("outcome"), frozenset(pairs))


def scoped_value(path, text, terms):
    """Digest of the parts of a shared file that name the work, or None (fail closed)."""
    kind = SCOPED[path]
    terms = [s for s in terms if s]
    if kind == "entries":
        data = json.loads(text)
        if not isinstance(data, dict):
            return None
        kept = {k: v for k, v in data.items() if not isinstance(v, list)}
        found = False
        for k, v in data.items():
            if isinstance(v, list):
                sel = [x for x in v if any(s in json.dumps(x, sort_keys=True) for s in terms)]
                found |= bool(sel)
                kept[k] = sel
    elif kind == "sections":
        parts, cur, fence = [], [], False
        for line in text.splitlines():
            if line.lstrip().startswith(("```", "~~~")):
                fence = not fence
            if not fence and HEADING.match(line) and cur:
                parts.append("\n".join(cur))
                cur = []
            cur.append(line)
        if cur:
            parts.append("\n".join(cur))
        # Separator blank lines belong to no section: an append must not edit its neighbour.
        kept = [s.strip() for s in parts if any(t in s for t in terms)]
        found = bool(kept)
    else:
        lines = text.splitlines()
        rows = [r for r in lines[1:] if any(s in r for s in terms)]
        kept, found = [lines[:1], rows], bool(rows)
    return "scoped:" + digest(kept) if found else None


def relevant_map(candidate, blobs, read):
    """Relevant evidence identities of a candidate. With no shared/context source this
    is exactly the legacy whole-blob map, so existing receipts keep their meaning."""
    sources = candidate["sources"]
    mining = candidate.get("kind") == "mining"
    anchors = [
        p for p in sources if p not in SCOPED and not (mining and p.startswith(MINING_CONTEXT))
    ]
    terms = set(anchors) | {
        PurePosixPath(p).stem for p in anchors if p.startswith("frontier/deltas/")
    }
    terms |= {u for u in candidate.get("users", []) if u not in ("none", "unclaimed contribution")}
    result = {}
    for p in sources:
        if mining and p.startswith(MINING_CONTEXT) and p in blobs:
            continue
        value = None
        if p in SCOPED and p in blobs:
            try:
                value = scoped_value(p, read(p), sorted(terms))
            except (ValueError, TypeError, KeyError):
                value = None
        result[p] = value or blobs[p]
    return result


def refine_fingerprints(candidates, blobs, read):
    """Relevant-evidence fingerprint; keep the legacy whole-blob identity for migration."""
    for c in candidates.values():
        c["legacy_fingerprint"] = digest({p: blobs[p] for p in c["sources"]})
        c["evidence_fingerprint"] = digest(relevant_map(c, blobs, read))
    return candidates


def migrate_receipt(f, pin, candidate, receipt):
    """Recognise a prior whole-blob receipt only when its old relevant evidence is
    reconstructed and proven equal; otherwise leave it invalid (never falsely settled)."""
    if not isinstance(receipt, dict):
        return receipt
    old = receipt.get("evidence_fingerprint")
    if old == candidate["evidence_fingerprint"]:
        return receipt
    if old == candidate.get("legacy_fingerprint"):
        return {
            **receipt,
            "evidence_fingerprint": candidate["evidence_fingerprint"],
            "migrated_from": old,
        }
    if candidate.get("legacy_fingerprint") == candidate["evidence_fingerprint"]:
        return receipt  # no shared or context evidence: a mismatch is a material change
    rc, commit = f.git("log", "-1", "--format=%H", pin, "--", receipt_path(candidate["key"]))
    if rc or not PIN.fullmatch(commit or ""):
        return receipt
    for ref in (commit, commit + "^"):
        rc, tree = f.git("ls-tree", "-r", "--full-tree", ref, "--", *candidate["sources"])
        if rc:
            continue
        then = {}
        for line in tree.splitlines():
            meta, sep, path = line.partition("\t")
            parts = meta.split()
            if sep and len(parts) == 3 and parts[1] == "blob":
                then[path] = parts[2]
        if set(then) != set(candidate["sources"]) or digest(then) != old:
            continue

        def read_then(path, ref=ref):
            rc, body = f.git("show", f"{ref}:{path}")
            if rc:
                raise ValueError(f"{path} unavailable at {ref}")
            return body

        try:
            relevant = digest(relevant_map(candidate, then, read_then))
        except ValueError:
            return receipt
        if relevant == candidate["evidence_fingerprint"]:
            return {**receipt, "evidence_fingerprint": relevant, "migrated_from": old}
        return receipt
    return receipt


def digest(value):
    return hashlib.sha256(
        json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()
    ).hexdigest()


def refs(value):
    """Extract existing repository-relative references, not fuzzy topic labels."""
    values = value if isinstance(value, list) else [value]
    return {m.group().rstrip(".") for v in values if isinstance(v, str) for m in PATH.finditer(v)}


def parse_delta(text):
    fields = {}
    for line in text.splitlines()[:10]:
        if not line.strip():
            break
        key, sep, value = line.partition(":")
        if sep:
            fields[key.strip()] = value.strip()
    return fields


def discover(claims, deltas, blobs, *, pending=(), held=()):
    """Return evidence-linked candidates; no author, PR, topic or claim allowlist.

    A positive structured verdict and a live downstream reference suffice to
    attract a *coverage assessment*. Explicit research finding records can
    describe a demonstrated method, a material methodology already in use,
    or a legacy result without a verdict header.
    An idea alone, a target, or a failed diagnostic alone supplies nothing.
    """
    pending, held = set(pending), set(held)
    candidates = {}
    active = []
    for c in claims:
        cid = c.get("id")
        if not isinstance(cid, str):
            continue
        if c.get("status") in ACTIVE or (
            c.get("status") == "idea" and (cid in pending or cid in held)
        ):
            active.append(c)

    def add(finding, sources, users, kind, scope, anchor):
        sources = sorted(set(sources))
        if not sources or any(p not in blobs for p in sources):
            return
        key = work_key(anchor) if isinstance(anchor, str) else digest([anchor, finding])[:24]
        item = candidates.setdefault(
            key,
            {
                "key": key,
                "finding": finding,
                "sources": sources,
                "kind": kind,
                "scope": scope,
                "users": set(),
                "evidence_fingerprint": digest({p: blobs[p] for p in sources}),
            },
        )
        item["users"].update(users)

    for path, d in deltas.items():
        if d.get("verdict") not in POSITIVE or d.get("outcome") not in ("done", "partial"):
            continue
        proof = refs(d.get("evidence", "")) & blobs.keys()
        # The receipt must point to actual material evidence, not a PASS word.
        if not proof or path not in blobs:
            continue
        cid = d.get("claim")
        related = proof | {path, f"frontier/claims/{cid}.toml"}
        users = {
            c["id"]
            for c in active
            if c["id"] == cid or related & (refs(c.get("premises", [])) | refs(c.get("links", [])))
        }
        if users:
            # Same source cited by several current claims remains one candidate.
            add(
                "Positive result used in current research",
                proof | {path},
                users,
                "review",
                "Read the actual result and its use; a positive verdict is not a publication decision.",
                path,
            )

    for c in claims:
        cid = c.get("id")
        if c.get("status") not in ACTIVE | {"idea"} or not isinstance(cid, str):
            continue
        records = c.get("public_findings", [])
        if not isinstance(records, list):
            continue
        for r in records:
            if not isinstance(r, dict):
                continue
            finding, kind, scope = r.get("finding"), r.get("kind"), r.get("scope")
            evidence, use, activity = (r.get(k) for k in ("evidence", "use", "activity"))
            if (
                not isinstance(finding, str)
                or not finding.strip()
                or kind not in ("discovery", "advance", "methodology")
                or not isinstance(scope, str)
                or not scope.strip()
                or any(
                    not isinstance(v, list)
                    or not v
                    or any(not isinstance(p, str) or p not in blobs for p in v)
                    for v in (evidence, use, activity)
                )
            ):
                continue
            # A dormant idea must point to actual ongoing material work distinct
            # from its prior demonstration. A mere registration is not activity.
            if c not in active and not (set(activity) - set(evidence) - set(use)):
                continue
            # Methodological news is evidence of the approach and its actual use,
            # not a positive verdict on its intended outcome. Semantic review still decides.
            add(
                " ".join(finding.split()),
                set(evidence) | set(use),
                {cid},
                kind,
                scope,
                sorted(set(evidence)),
            )

    for item in candidates.values():
        item["users"] = sorted(item["users"])
    return candidates


def valid_receipt(candidate, receipt):
    return (
        isinstance(receipt, dict)
        and receipt.get("topic") == candidate["key"]
        and receipt.get("evidence_fingerprint") == candidate["evidence_fingerprint"]
        and isinstance(receipt.get("reason"), str)
        and bool(receipt["reason"].strip())
    )


def coverage_state(candidate, receipt, posts, blog_tree, cards):
    """Project the current obligation without equating a source link with coverage."""
    if candidate.get("kind") == "research-intent":
        return _research_intent().intent_state(candidate, receipt)
    key = candidate["key"]
    # Active cards carry an explicit finding identity; old cards/links are hints.
    for card in cards:
        if (
            card.get("status") in ACTIVE | {"idea"}
            and card.get("stage") != "published"
            and key in (card.get("editorial_topics") or [])
        ):
            return "in-progress", card["id"]
    if not valid_receipt(candidate, receipt):
        return "check", "no current semantic coverage assessment"
    disposition = receipt.get("disposition")
    if disposition == "not-news":
        return "settled", receipt["reason"]
    if disposition == "covered":
        cited = receipt.get("posts")
        if (
            isinstance(cited, dict)
            and cited
            and all(posts.get(p) == sha for p, sha in cited.items() if isinstance(sha, str))
            and all(isinstance(sha, str) and p in posts for p, sha in cited.items())
        ):
            return "settled", receipt["reason"]
    if disposition in ("gap", "update") and receipt.get("blog_tree") == blog_tree and blog_tree:
        if disposition == "update":
            cited = receipt.get("posts")
            if (
                not isinstance(cited, dict)
                or not cited
                or not all(p in posts and posts[p] == sha for p, sha in cited.items())
            ):
                return "check", "existing coverage moved or is unreadable"
        return disposition, receipt["reason"]
    return "check", "coverage evidence or published corpus changed"


def _pin_blobs(f, blobs, paths):
    """Read immutable `pin` blobs in one `git cat-file --batch`, failing closed to `{}`.

    Each requested path must map to a 40-hex blob SHA in `blobs`. Any batch error, missing or
    non-blob entry, OID mismatch, truncated body or trailing byte discards the whole batch so
    the caller falls back to per-file `git show <pin>:<path>`. Decoded text matches
    `f.git("show", ...)` (UTF-8, universal newlines, stripped); non-UTF-8 entries are omitted
    to defer to `git show` only if read.
    """
    cat_batch = getattr(f, "_cat_file_batch", None)
    if cat_batch is None:
        return {}
    order = list(dict.fromkeys(blobs[p] for p in paths if p in blobs and PIN.fullmatch(blobs[p])))
    if not order:
        return {}
    rc, out = cat_batch(order)
    if rc:
        return {}
    raw, pos = {}, 0
    for sha in order:
        nl = out.find(b"\n", pos)
        if nl < 0:
            return {}
        head = out[pos:nl].split(b" ")
        pos = nl + 1
        if (
            len(head) != 3
            or head[0] != sha.encode("ascii")
            or head[1] != b"blob"
            or not head[2].isdigit()
        ):
            return {}
        size = int(head[2])
        end = pos + size
        if out[end : end + 1] != b"\n":
            return {}
        raw[sha] = out[pos:end]
        pos = end + 1
    if pos != len(out):
        return {}
    decoded = {}
    for sha, data in raw.items():
        try:
            decoded[sha] = data.decode("utf-8").replace("\r\n", "\n").replace("\r", "\n").strip()
        except UnicodeDecodeError:
            pass
    return {p: decoded[blobs[p]] for p in paths if p in blobs and blobs[p] in decoded}


def prepare_snapshot(f, *, pin=None):
    """Prepare immutable `pin`-derived trunk state before entering an admission CAS window.

    Contains only data determined strictly by the pinned `origin/master` commit (tree map,
    config, unmined/delta/blog-card/static-claim parses, batched blob cache, and static
    receipt-migration cache). Dynamic holds, PRs, flags, capacity and pin-equality rechecks
    remain inside `read_snapshot` and `acquire`.
    """
    rc, observed = f.git("rev-parse", "origin/master")
    pin = pin or observed
    if rc or observed != pin or not PIN.fullmatch(pin):
        raise ValueError("master unavailable or moved")

    def tree_at(ref, *pathspec):
        rc, tree = f.git("ls-tree", "-r", "--full-tree", ref, "--", *pathspec)
        if rc:
            raise ValueError("source tree unavailable")
        found = {}
        for line in tree.splitlines():
            meta, sep, path = line.partition("\t")
            parts = meta.split()
            if sep and len(parts) == 3 and parts[1] == "blob":
                found[path] = parts[2]
        return found

    def grep(pattern, path):
        rc, names = f.git("grep", "-l", "-E", pattern, pin, "--", path)
        if rc not in (0, 1):
            raise ValueError(f"index unavailable: {path}")
        return {s.split(":", 1)[1] for s in names.splitlines() if ":" in s}

    blobs = tree_at(pin)
    rc, config_body = f.git("show", f"{pin}:{CONFIG}")
    if rc:
        raise ValueError(f"{CONFIG} unavailable")
    config = json.loads(config_body)
    baseline = config.get("baseline")
    if config.get("schema") != 1 or not isinstance(baseline, str) or not PIN.fullmatch(baseline):
        raise ValueError("editorial migration boundary unavailable")
    routine_mining = config.get("routine_mining", True)
    if type(routine_mining) is not bool:
        raise ValueError("editorial routine_mining must be boolean")
    if f.git("merge-base", "--is-ancestor", baseline, pin)[0]:
        raise ValueError("editorial baseline unavailable or non-ancestral")
    unmined_paths = new_work(blobs, tree_at(baseline, "frontier/deltas/"))
    static_claim_paths = grep(
        r'^status[[:space:]]*=[[:space:]]*"(open|review|blocked)"|^\[\[public_findings\]\]',
        "frontier/claims/",
    )
    delta_paths = grep(
        r"^verdict:[[:space:]]*(probe-pass|diagnostic-pass|adoption-pass|ci-pass)[[:space:]]*$",
        "frontier/deltas/",
    ) | set(unmined_paths)
    blog_card_paths = [
        p for p in sorted(blobs) if p.startswith("frontier/blog/") and p.endswith(".toml")
    ]
    posts = {p: sha for p, sha in blobs.items() if POST.fullmatch(p)}
    rc, blog_tree = f.git("rev-parse", f"{pin}:docs/site/blog")
    if rc or not posts or not PIN.fullmatch(blog_tree):
        raise ValueError("published corpus unavailable")

    # One batched object read for every immutable blob `read_snapshot` or `format_editorial`
    # may inspect at this pin (including dormant claims that dynamic holds/PRs may activate).
    all_claim_paths = [p for p in blobs if p.startswith("frontier/claims/") and p.endswith(".toml")]
    receipt_paths = [p for p in blobs if RECEIPT.fullmatch(p)]
    wanted = sorted(
        set(all_claim_paths)
        | set(delta_paths)
        | set(blog_card_paths)
        | set(posts)
        | set(receipt_paths)
        | (set(SCOPED) & blobs.keys())
    )
    cache = _pin_blobs(f, blobs, wanted)
    cache[CONFIG] = config_body

    def read(path):
        if path in cache:
            return cache[path]
        rc, body = f.git("show", f"{pin}:{path}")
        if rc:
            raise ValueError(f"{path} unavailable")
        cache[path] = body
        return body

    import tomllib

    static_claims = {
        p: tomllib.loads(read(p))
        for p in sorted(static_claim_paths)
        if p in blobs and p.endswith(".toml")
    }
    deltas = {p: parse_delta(read(p)) for p in sorted(delta_paths) if p in blobs}
    cards = [tomllib.loads(read(p)) for p in blog_card_paths]

    # Pre-compute static discovery, fingerprints and historical receipt migrations; entries are
    # keyed by exact candidate sources and fingerprints so dynamic changes never reuse stale
    # migrations.
    base_candidates = discover(list(static_claims.values()), deltas, blobs)
    base_stats = {}
    mine_work(base_candidates, unmined_paths, deltas, blobs, cards, base_stats)
    refine_fingerprints(base_candidates, blobs, read)
    all_claims = {}
    for p in sorted(all_claim_paths):
        try:
            all_claims[p] = tomllib.loads(read(p))
        except (ValueError, tomllib.TOMLDecodeError):
            continue  # `check` owns card validity; an unreadable card is not a member
    add_research_intent(base_candidates, base_stats, all_claims, blobs, read, posts)
    base_receipts = {}
    migrated = {}
    for key, cand in base_candidates.items():
        rpath = receipt_path(key)
        if rpath in blobs:
            try:
                raw_r = json.loads(read(rpath))
                res = migrate_receipt(f, pin, cand, raw_r)
                base_receipts[key] = res
                base_stats["migrated"] = base_stats.get("migrated", 0) + ("migrated_from" in res)
                if isinstance(raw_r, dict):
                    mk = (
                        key,
                        cand.get("kind"),
                        tuple(cand.get("users", ())),
                        tuple(cand["sources"]),
                        cand["evidence_fingerprint"],
                        cand.get("legacy_fingerprint"),
                        raw_r.get("evidence_fingerprint"),
                    )
                    migrated[mk] = res
            except ValueError:
                pass

    if f.git("rev-parse", "origin/master")[1] != pin:
        raise ValueError("master moved")
    return {
        "pin": pin,
        "blobs": blobs,
        "blog_tree": blog_tree,
        "posts": posts,
        "cards": cards,
        "deltas": deltas,
        "unmined_paths": unmined_paths,
        "static_claims": static_claims,
        "routine_mining": routine_mining,
        "read": read,
        "migrated": migrated,
        "base_candidates": base_candidates,
        "base_receipts": base_receipts,
        "base_stats": base_stats,
    }


def read_snapshot(f, all_holds, prs, prepared=None, *, pin=None):
    """Read one exact trunk tree. No speculative PR content is mined as a result."""
    import copy

    rc, observed = f.git("rev-parse", "origin/master")
    pin = pin or (prepared["pin"] if prepared is not None else observed)
    if rc or observed != pin or not PIN.fullmatch(pin):
        raise ValueError("master unavailable or moved")
    if prepared is None:
        prepared = prepare_snapshot(f, pin=pin)
    elif prepared.get("pin") != pin:
        raise ValueError("master unavailable or moved")

    blobs = prepared["blobs"]
    read = prepared["read"]
    pending = {
        f.claim_header(p.get("body"))
        for p in prs
        if not p.get("draft") and PIN.fullmatch((p.get("head") or {}).get("sha") or "")
    }
    held = {cid for cid, (_, lease) in all_holds.items() if f.live(lease)}
    static_claims = prepared["static_claims"]
    dyn_paths = {f"frontier/claims/{cid}.toml" for cid in pending | held if cid}
    extra_paths = {
        p for p in dyn_paths - static_claims.keys() if p in blobs and p.endswith(".toml")
    }
    dynamic_ideas = {
        c.get("id")
        for c in static_claims.values()
        if isinstance(c.get("id"), str)
        and c.get("status") == "idea"
        and c.get("id") in (pending | held)
    }
    if not extra_paths and not dynamic_ideas:
        candidates = copy.deepcopy(prepared["base_candidates"])
        receipts = copy.deepcopy(prepared["base_receipts"])
        stats = dict(prepared["base_stats"])
    else:
        paths = set(static_claims) | extra_paths
        import tomllib

        claims = [
            static_claims[path] if path in static_claims else tomllib.loads(read(path))
            for path in sorted(paths)
            if path in blobs and path.endswith(".toml")
        ]
        candidates = discover(claims, prepared["deltas"], blobs, pending=pending, held=held)
        stats = {}
        mine_work(
            candidates,
            prepared["unmined_paths"],
            prepared["deltas"],
            blobs,
            prepared["cards"],
            stats,
        )
        refine_fingerprints(candidates, blobs, read)
        for key, cand in prepared["base_candidates"].items():
            if cand.get("kind") == "research-intent":
                candidates.setdefault(key, copy.deepcopy(cand))
        for name in ("research_intent_error", "research_intent_unrecorded"):
            if name in prepared["base_stats"]:
                stats[name] = copy.deepcopy(prepared["base_stats"][name])
        migrated = prepared["migrated"]
        receipts = {}
        for key in candidates:
            path = receipt_path(key)
            if path in blobs:
                try:
                    raw_r = json.loads(read(path))
                    cand = candidates[key]
                    mk = (
                        (
                            key,
                            cand.get("kind"),
                            tuple(cand.get("users", ())),
                            tuple(cand["sources"]),
                            cand["evidence_fingerprint"],
                            cand.get("legacy_fingerprint"),
                            raw_r.get("evidence_fingerprint"),
                        )
                        if isinstance(raw_r, dict)
                        else None
                    )
                    if mk is not None and mk in migrated:
                        receipts[key] = copy.deepcopy(migrated[mk])
                    else:
                        receipts[key] = migrate_receipt(f, pin, cand, raw_r)
                    stats["migrated"] = stats.get("migrated", 0) + (
                        "migrated_from" in receipts[key]
                    )
                except ValueError:
                    pass
    if f.git("rev-parse", "origin/master")[1] != pin:
        raise ValueError("master moved")
    return {
        "pin": pin,
        "blog_tree": prepared["blog_tree"],
        "posts": prepared["posts"],
        "cards": prepared["cards"],
        "candidates": candidates,
        "receipts": receipts,
        "read": read,
        "routine_mining": prepared["routine_mining"],
        "stats": stats,
    }


_READ_SNAPSHOT = read_snapshot


def pending_prs(key, prs):
    """Canonical receipt handoffs; a pending PR is not proof of assessment."""
    prefix = branch_prefix(key)
    result = []
    for pr in prs:
        head = pr.get("head") or {}
        if (
            isinstance(head.get("ref"), str)
            and head["ref"].startswith(prefix)
            and PIN.fullmatch(head.get("sha") or "")
            and pr.get("state", "open") == "open"
            and (pr.get("base") or {}).get("ref", "master") == "master"
        ):
            result.append(pr)
    return result


def assessment_state(
    candidate, receipt, posts, blog_tree, cards, *, lease=None, live=False, handoffs=()
):
    """The missing mark, ownership and publication are distinct conditions."""
    # Validate the mark independently of any blog card. A malformed or stale
    # receipt must not be hidden behind a draft.
    state, reason = coverage_state(candidate, receipt, posts, blog_tree, [])
    if state in ("gap", "update"):
        board_state, board_reason = coverage_state(candidate, receipt, posts, blog_tree, cards)
        if board_state == "in-progress":
            return board_state, board_reason
    if state != "check":
        return state, reason
    if live:
        return (
            "pending",
            f"held by {lease.get('holder')} (instance {lease.get('instance', '')[:8]}) until {lease.get('expires')}",
        )
    if handoffs:
        return "handoff", "assessment PR awaiting disposition: " + ", ".join(
            f"#{p['number']} at {p['head']['sha'][:12]}" for p in handoffs
        )
    if lease and not lease.get("released"):
        return "recover", f"expired assessment by {lease.get('holder')}; no completed mark"
    return "check", reason


def batch_handoffs(key, lease, prs):
    """A batch carries every receipt on its first topic's branch for the batch session; that
    exact branch is a handoff for each member, so no member is redone after the window."""
    first = (lease or {}).get("batch")
    if not first or first == key or lease.get("released") or lease.get("topic") != key:
        return []
    try:
        ref = branch_prefix(first) + str(lease.get("session"))
    except ValueError:
        return []
    return [pr for pr in pending_prs(first, prs) if pr["head"]["ref"] == ref]


def exact_hold(f, key, holds):
    """Cross-check the exact remote tip; absence from a partial hold read is not absence."""
    cid = lease_id(key)
    ref = f"refs/heads/hold/{cid}"
    rc, out = f.git("ls-remote", "origin", ref)
    if rc:
        raise ValueError("editorial reservation unavailable")
    fields = out.split()
    if fields and (len(fields) != 2 or fields[1] != ref or not PIN.fullmatch(fields[0])):
        raise ValueError("invalid editorial reservation ref")
    found = holds.get(cid)
    if (fields[0] if fields else None) != (found[0] if found else None):
        raise ValueError("editorial reservation snapshot moved or unreadable")
    if found:
        lease = found[1]
        if (
            lease.get("id") != cid
            or lease.get("purpose") != "editorial-assessment"
            or lease.get("topic") != key
            or not isinstance(lease.get("holder"), str)
            or not isinstance(lease.get("instance"), str)
            or not isinstance(lease.get("expires"), str)
        ):
            raise ValueError("malformed editorial reservation")
    return found or (None, None)


def available(f, key, snap, holds, prs, *, exact=False):
    candidate = snap["candidates"].get(key)
    if candidate is None:
        raise ValueError("topic not in fresh observed frontier")
    sha, lease = exact_hold(f, key, holds) if exact else holds.get(lease_id(key), (None, None))
    state, reason = assessment_state(
        candidate,
        snap["receipts"].get(key),
        snap["posts"],
        snap["blog_tree"],
        snap["cards"],
        lease=lease,
        live=bool(lease and f.live(lease)),
        handoffs=pending_prs(key, prs) + batch_handoffs(key, lease, prs),
    )
    # Keep existing owners, handoffs and all exact evidence intact. Deferral
    # is not a receipt or a terminal finding. Known publication gaps survive.
    receipt = snap["receipts"].get(key)
    prior_publication_obligation = isinstance(receipt, dict) and receipt.get("disposition") in (
        "gap",
        "update",
    )
    if (
        not snap.get("routine_mining", True)
        and candidate.get("kind") == "mining"
        and state in ("check", "recover")
        and not prior_publication_obligation
    ):
        state, reason = "deferred", "routine delta mining deferred to protect substantive research"
    return candidate, state, reason, sha, lease


def acquire(f, key, by, *, session=None, deadline=None, blog_tree=None, batch=None, prepared=None):
    """CAS the ordinary admission epoch and hold ref before substantive mining.

    A batch passes one session, one fixed deadline and the corpus it started from:
    every target is still acquired by its own atomic CAS on a fresh snapshot."""
    lease_id(key)
    if not isinstance(by, str) or not BY.fullmatch(by):
        raise ValueError("a named participant kind is required")
    rest, quiet_at, words = f.rest_state()
    if rest in ("quiet", "drain"):
        raise ValueError(words)
    if prepared is None and read_snapshot is _READ_SNAPSHOT:
        prepared = prepare_snapshot(f)
    elif prepared is not None:
        rc, observed = f.git("rev-parse", "origin/master")
        if rc or observed != prepared.get("pin"):
            raise ValueError("master unavailable or moved")
    epoch = f.admission_snapshot()
    holds = f.holds(strict=True)
    prs, error = f.read_open_prs()
    if prs is None:
        raise ValueError(error or "PR discovery unavailable")
    snap = (
        read_snapshot(f, holds, prs) if prepared is None else read_snapshot(f, holds, prs, prepared)
    )
    candidate, state, reason, sha, _lease = available(f, key, snap, holds, prs, exact=True)
    if state not in ("check", "recover"):
        raise ValueError(f"{state}: {reason}")
    if blog_tree is not None and snap["blog_tree"] != blog_tree:
        raise ValueError("batch boundary: published corpus changed")
    cid = lease_id(key)
    owned = [receipt_path(key)]
    if f.open_flags(
        cid,
        claim_data={"owned_paths": owned, "premises": candidate["sources"]},
        fetch=False,
        strict=True,
    ):
        raise ValueError("open flag on assessment")
    if sum(f.live(v) for _, v in holds.values()) >= f.reservation_limit():
        raise ValueError("live hold capacity reached")
    if f.conflicts(cid, owned, [], holds):
        raise ValueError("receipt path overlaps another live reservation")
    instance = f.checkout_instance()
    if not instance:
        raise ValueError("checkout instance unavailable")
    now = f.now()
    expires = f.clip_to_quiet(now + dt.timedelta(minutes=LEASE_MINUTES), quiet_at)
    if deadline is not None:
        expires = min(expires, deadline)
    if expires <= now or f.git("rev-parse", "origin/master")[1] != snap["pin"]:
        raise ValueError("quiet boundary or snapshot moved")
    lease = {
        "id": cid,
        "purpose": "editorial-assessment",
        "topic": key,
        "evidence_fingerprint": candidate["evidence_fingerprint"],
        "blog_tree": snap["blog_tree"],
        "holder": by,
        "instance": instance,
        "session": session or secrets.token_hex(6),
        "claimed_at": now.isoformat(),
        "expires": expires.isoformat(),
        "owned_paths": owned,
        "mechanisms": [],
        "base": snap["pin"],
        "released": False,
    }
    if batch:
        lease["batch"] = batch
    ok, message = f.write_lease(cid, lease, sha, sha, epoch)
    if not ok:
        raise ValueError("acquisition lost or refused; refresh and choose other work: " + message)
    return lease


_ACQUIRE = acquire


def acquire_batch(f, keys, by):
    """One contribution resolves up to BATCH_MAX related routine assessments that share the
    published-corpus context, inside one fixed LEASE_MINUTES window (never extended).

    No new role or queue: each target is its own atomic CAS; a lost or ineligible target is
    skipped, never redone; any global refusal (quiet, capacity, moved corpus) ends the batch.
    Returns (leases, skipped)."""
    keys = list(dict.fromkeys(keys))
    if not keys or len(keys) > BATCH_MAX:
        raise ValueError(f"a batch takes 1..{BATCH_MAX} topics")
    for key in keys:
        lease_id(key)
    session = secrets.token_hex(6)
    deadline = f.now() + dt.timedelta(minutes=LEASE_MINUTES)
    leases, skipped, tree, prepared = [], [], None, None
    for key in keys:
        if f.now() >= deadline:
            skipped.append((key, "batch window elapsed"))
            continue
        try:
            if prepared is None and read_snapshot is _READ_SNAPSHOT and acquire is _ACQUIRE:
                rest, _quiet_at, words = f.rest_state()
                if rest in ("quiet", "drain"):
                    raise ValueError(words)
                prepared = prepare_snapshot(f)
            extra = {"prepared": prepared} if prepared is not None else {}
            lease = acquire(
                f,
                key,
                by,
                session=session,
                deadline=deadline,
                blog_tree=tree,
                batch=leases[0]["topic"] if leases else key,
                **extra,
            )
        except SystemExit as exc:  # transient frontier failure: stop, report what is held
            skipped.append((key, f"stopped: {exc}"))
            break
        except ValueError as exc:
            words = str(exc)
            skipped.append((key, words))
            if words.split(":", 1)[0] not in PER_TOPIC_REFUSALS:
                break  # global boundary (quiet, capacity, moved corpus/snapshot): keep what is held
            continue
        tree = tree or lease["blog_tree"]
        leases.append(lease)
    return leases, skipped


def verify_owner(f, key, session, *, finish=False):
    """Fence stale assessors before consequential publication; finish only on trunk receipt."""
    rest, _quiet_at, words = f.rest_state()
    if rest == "quiet" and not finish:
        raise ValueError(words)
    holds = f.holds(strict=True)
    exact_hold(f, key, holds)
    sha, lease = f.mine(lease_id(key), session, holds)
    prs, error = f.read_open_prs()
    if prs is None:
        raise ValueError(error or "PR discovery unavailable")
    snap = read_snapshot(f, holds, prs)
    candidate = snap["candidates"].get(key)
    if not candidate or candidate["evidence_fingerprint"] != lease["evidence_fingerprint"]:
        raise ValueError("work/evidence changed; release and refresh")
    if finish:
        receipt = snap["receipts"].get(key)
        if not valid_receipt(candidate, receipt):
            raise ValueError("assessment mark not present on master")
        state, _ = coverage_state(candidate, receipt, snap["posts"], snap["blog_tree"], [])
        if state == "check":
            raise ValueError("assessment mark is not current")
    else:
        if lease["blog_tree"] != snap["blog_tree"]:
            raise ValueError("published corpus changed; release and reassess")
        if f.open_flags(
            lease_id(key),
            claim_data={"owned_paths": lease["owned_paths"], "premises": candidate["sources"]},
            fetch=False,
            strict=True,
        ):
            raise ValueError("open flag on assessment")
    return sha, lease, snap


def format_editorial(f, all_holds, prs, *, limit=12):
    """Read an exact trunk snapshot and surface pressure, never mutate it."""
    title = "## Editorial coverage pressure (unmined work and demonstrated findings)"
    try:
        snap = read_snapshot(f, all_holds, prs)
        candidates = snap["candidates"]
        posts = snap["posts"]
        texts = {p: snap["read"](p) for p in posts} if candidates else {}
        out = [
            "",
            title,
            f"- Coverage snapshot: {snap['blog_tree'][:12]}; {len(posts)} published source posts.",
        ]
        actionable, deferred, deferred_mining = [], [], []
        settled = 0
        for key, candidate in sorted(candidates.items()):
            _, state, reason, _, _ = available(f, key, snap, all_holds, prs)
            if state == "settled":
                settled += 1
                continue
            hints = sorted(
                p for p, text in texts.items() if any(s in text for s in candidate["sources"])
            )
            entry = (state, key, candidate, reason, hints)
            if state == "deferred":
                deferred_mining.append(entry)
            elif state in ("pending", "handoff", "in-progress", "owner"):
                deferred.append(entry)
            else:
                actionable.append(entry)
        order = {"gap": 0, "update": 0, "finding": 0, "recover": 1, "check": 2}
        actionable.sort(key=lambda x: (order[x[0]], x[1]))
        out.append(
            f"- {len(candidates)} work/finding records; {settled} settled; "
            f"{len(actionable)} unresolved without a pending owner; {len(deferred)} pending/handoff/board; "
            f"{len(deferred_mining)} routine mining deferred (not settled)."
        )
        stats = snap.get("stats") or {}
        out.append(
            f"- Administrative demand removed: {stats.get('self_records', 0)} editorial/publication "
            f"records not self-mined; {stats.get('duplicates', 0)} duplicate integration receipts "
            f"collapsed; {stats.get('migrated', 0)} receipts kept valid across irrelevant shared-file "
            f"changes (relevant evidence proven equal). Batch: take up to {BATCH_MAX} topics in one "
            f"{LEASE_MINUTES}-minute window (frontier/EDITORIAL.md)."
        )
        for state, key, c, reason, hints in actionable[:limit]:
            out.append(
                f"- {state.upper()} {key}: {c['finding']} (source: {', '.join(c['users'])}). {reason}"
            )
            if c.get("kind") == "research-intent":
                out.extend(format_intent(state, key, c))
                continue
            out.append(
                f"  Evidence: {', '.join(c['sources'][:4])}; evidence fingerprint {c['evidence_fingerprint']}."
            )
            out.append(f"  Scope: {c['scope']}")
            out.append(
                "  Citation leads: "
                + (
                    ", ".join(hints[:6])
                    if hints
                    else "no exact source link; search the actual posts before declaring a gap"
                )
            )
            if state in ("check", "recover"):
                out.append(
                    f"  Acquire before mining: python3 frontier/tools/editorial_pressure.py take {key} --by AGENT"
                )
        for state, key, c, reason, _ in deferred[:limit]:
            out.append(f"- {state.upper()} {key}: {reason}; do not duplicate.")
        if limit is None:
            for state, key, c, reason, _ in deferred_mining:
                out.append(f"- DEFERRED {key}: {reason}. {c['finding']}")
        elif deferred_mining:
            out.append(
                "- Deferred routine items remain inspectable via editorial_pressure.py list."
            )
        if limit is not None and (len(actionable) > limit or len(deferred) > limit):
            out.append("- Additional records: run editorial_pressure.py list.")
        if stats.get("research_intent_error"):
            out.append(
                f"- Research intent: UNKNOWN ({stats['research_intent_error']}); "
                "no absence of research-intent pressure asserted."
            )
        if stats.get("research_intent_unrecorded"):
            out.append(
                "- Research intent: programme cards without a docs/journal purpose record "
                "(reported, not assessed): " + ", ".join(stats["research_intent_unrecorded"]) + "."
            )
        if actionable:
            out.append(
                "- CHECK/RECOVER: acquire before semantic assessment. GAP/UPDATE: existing blog board. "
                "FINDING: research-intent remedy stands until research inputs change. See frontier/EDITORIAL.md."
            )
        return out
    except (Exception, SystemExit) as exc:
        return ["", title, f"- UNKNOWN: {exc}; no absence of coverage asserted."]


def format_intent(state, key, c):
    """Research-intent detail: material roles, notes and the existing acquisition path."""
    lines = [
        f"  Programme members: {', '.join(c['members'])}; purpose: {', '.join(c['purpose_records'])}; "
        f"evidence fingerprint {c['evidence_fingerprint']}.",
        "  Exposition: "
        + (", ".join(c["exposition"][:4]) or "none cites the purpose record")
        + f"; route evidence (scoped, not reopening): {len(c['route_evidence'])} receipts/deltas.",
    ]
    if c.get("missing"):
        lines.append("  Note: unknown inputs (not absence): " + ", ".join(c["missing"][:6]))
    lines.extend(f"  Note: {n}" for n in c["notes"][:4])
    lines.append(f"  Scope: {c['scope']}")
    if state in ("check", "recover"):
        lines.append(
            f"  Acquire before assessing: python3 frontier/tools/editorial_pressure.py take {key} --by AGENT "
            f"(receipt {receipt_path(key)}; schema in frontier/tools/research_intent.py)"
        )
    return lines


def main():
    import frontier as f

    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("list")
    take = sub.add_parser("take")
    take.add_argument(
        "key", nargs="+", help=f"one topic, or up to {BATCH_MAX} related topics as one batch"
    )
    take.add_argument("--by", required=True)
    for cmd in ("verify", "finish", "abandon"):
        p = sub.add_parser(cmd)
        p.add_argument("key", nargs="+")
        p.add_argument("--session", required=True)
    args = parser.parse_args()
    try:
        if args.command == "list":
            f._fetch_master(strict=True)
            holds = f.holds(strict=True)
            prs, error = f.read_open_prs()
            if prs is None:
                raise ValueError(error or "PR discovery unavailable")
            print("\n".join(format_editorial(f, holds, prs, limit=None)))
        elif args.command == "take":
            if len(args.key) == 1:
                leases, skipped = [acquire(f, args.key[0], args.by)], []
            else:
                leases, skipped = acquire_batch(f, args.key, args.by)
            for lease in leases:
                print(
                    f"acquired {lease['id']} until {lease['expires']}; session {lease['session']}"
                )
                print(
                    f"receipt {receipt_path(lease['topic'])}; evidence {lease['evidence_fingerprint']}; blog tree {lease['blog_tree']}"
                )
            for key, why in skipped:
                print(f"skipped {key}: {why}")
            if not leases:
                raise ValueError("nothing acquired")
            first = leases[0]["topic"]
            print(
                f"branch {branch_prefix(first)}{leases[0]['session']}; one PR may carry every receipt above; PR first line Claim: none"
            )
        elif args.command == "abandon":
            # The standard release path checks the checkout instance and CAS tip.
            failed = [
                k
                for k in args.key
                if f.main(["frontier", "release", lease_id(k), "--session", args.session])
            ]
            if failed:
                raise ValueError("not released: " + ", ".join(failed))
        else:
            # Check every topic before releasing any, so a batch never ends half-finished.
            checked = [
                (key, *verify_owner(f, key, args.session, finish=args.command == "finish"))
                for key in args.key
            ]
            for key, sha, lease, _ in checked:
                if args.command == "finish":
                    ok, msg = f.write_lease(lease["id"], {**lease, "released": True}, sha, sha)
                    if not ok:
                        raise ValueError(f"{key}: assessment release failed: " + msg)
                    print(f"{key}: assessment mark observed on master; reservation released")
                else:
                    print(f"{key}: assessment reservation and source snapshot verified")
        return 0
    except (Exception, SystemExit) as exc:
        print(f"editorial: refused: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
