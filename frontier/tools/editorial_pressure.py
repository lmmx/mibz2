"""Evidence-backed editorial pressure, not a blog scheduler.

Discover demonstrated findings used in active research; search the actual
published corpus, not only the blog board. Exact citation overlap suggests
coverage but never proves semantic equivalence or absence. A participant
records the semantic disposition in the ordinary shared medium.
"""
import hashlib
import json
import re
from pathlib import PurePosixPath

POSITIVE = {"probe-pass", "diagnostic-pass", "adoption-pass", "ci-pass"}
ACTIVE = {"open", "review", "blocked"}
PATH = re.compile(r"(?:docs|frontier|research|bench)/[A-Za-z0-9_./-]+")
PIN = re.compile(r"[0-9a-f]{40}\Z")
POST = re.compile(r"docs/site/blog/\d{4}-\d{2}-\d{2}-[^/]+\.md\Z")


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, ensure_ascii=False,
                                     separators=(",", ":")).encode()).hexdigest()


def refs(value):
    """Extract existing repository-relative references, not fuzzy topic labels."""
    values = value if isinstance(value, list) else [value]
    return {m.group().rstrip(".") for v in values if isinstance(v, str)
            for m in PATH.finditer(v)}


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
    describe a demonstrated method or a legacy result without a verdict header.
    An idea alone, a target, or a failed diagnostic alone supplies nothing.
    """
    pending, held = set(pending), set(held)
    candidates = {}
    active = []
    for c in claims:
        cid = c.get("id")
        if not isinstance(cid, str):
            continue
        if c.get("status") in ACTIVE or (c.get("status") == "idea" and
                (cid in pending or cid in held)):
            active.append(c)

    def add(finding, sources, users, kind, scope, anchor):
        sources = sorted(set(sources))
        if not sources or any(p not in blobs for p in sources):
            return
        key = digest([anchor, finding])[:24]
        item = candidates.setdefault(key, {
            "key": key, "finding": finding, "sources": sources,
            "kind": kind, "scope": scope, "users": set(),
            "evidence_fingerprint": digest({p: blobs[p] for p in sources}),
        })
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
        users = {c["id"] for c in active
                 if c["id"] == cid or related & (refs(c.get("premises", []))
                                                 | refs(c.get("links", [])))}
        if users:
            # Same source cited by several current claims remains one candidate.
            add("Positive result used in current research", proof | {path}, users,
                "review", "Read the actual result and its use; a positive verdict is not a publication decision.",
                path)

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
            if (not isinstance(finding, str) or not finding.strip()
                    or kind not in ("discovery", "advance")
                    or not isinstance(scope, str) or not scope.strip()
                    or any(not isinstance(v, list) or not v
                           or any(not isinstance(p, str) or p not in blobs for p in v)
                           for v in (evidence, use, activity))):
                continue
            # A dormant idea must point to actual ongoing material work distinct
            # from its prior demonstration. A mere registration is not activity.
            if c not in active and not (set(activity) - set(evidence) - set(use)):
                continue
            add(" ".join(finding.split()), set(evidence) | set(use), {cid},
                kind, scope, sorted(set(evidence)))

    for item in candidates.values():
        item["users"] = sorted(item["users"])
    return candidates


def coverage_state(candidate, receipt, posts, blog_tree, cards):
    """Project the current obligation without equating a source link with coverage."""
    key = candidate["key"]
    # Active cards carry an explicit finding identity; old cards/links are hints.
    for card in cards:
        if (card.get("status") in ACTIVE | {"idea"} and card.get("stage") != "published"
                and key in (card.get("editorial_topics") or [])):
            return "in-progress", card["id"]
    if (not isinstance(receipt, dict) or receipt.get("topic") != key
            or receipt.get("evidence_fingerprint") != candidate["evidence_fingerprint"]
            or not isinstance(receipt.get("reason"), str) or not receipt["reason"].strip()):
        return "check", "no current semantic coverage assessment"
    disposition = receipt.get("disposition")
    if disposition == "not-news":
        return "settled", receipt["reason"]
    if disposition == "covered":
        cited = receipt.get("posts")
        if (isinstance(cited, dict) and cited
                and all(posts.get(p) == sha for p, sha in cited.items() if isinstance(sha, str))
                and all(isinstance(sha, str) and p in posts for p, sha in cited.items())):
            return "settled", receipt["reason"]
    if disposition in ("gap", "update") and receipt.get("blog_tree") == blog_tree and blog_tree:
        if disposition == "update":
            cited = receipt.get("posts")
            if not isinstance(cited, dict) or not cited or not all(
                p in posts and posts[p] == sha for p, sha in cited.items()
            ):
                return "check", "existing coverage moved or is unreadable"
        return disposition, receipt["reason"]
    return "check", "coverage evidence or published corpus changed"


def format_editorial(f, all_holds, prs):
    """Read an exact trunk snapshot and surface pressure, never mutate it."""
    title = "## Editorial coverage pressure (demonstrated, active research)"
    try:
        rc, pin = f.git("rev-parse", "origin/master")
        if rc or not PIN.fullmatch(pin):
            raise ValueError("master unavailable")
        rc, tree = f.git("ls-tree", "-r", "--full-tree", pin)
        if rc:
            raise ValueError("source tree unavailable")
        blobs = {}
        for line in tree.splitlines():
            meta, sep, path = line.partition("\t")
            parts = meta.split()
            if sep and len(parts) == 3 and parts[1] == "blob":
                blobs[path] = parts[2]
        def read(path):
            rc, body = f.git("show", f"{pin}:{path}")
            if rc:
                raise ValueError(f"{path} unavailable")
            return body
        def grep(pattern, path):
            rc, names = f.git("grep", "-l", "-E", pattern, pin, "--", path)
            if rc not in (0, 1):
                raise ValueError(f"index unavailable: {path}")
            return {s.split(":", 1)[1] for s in names.splitlines() if ":" in s}
        pending = {f.claim_header(p.get("body")) for p in prs
                   if not p.get("draft") and PIN.fullmatch((p.get("head") or {}).get("sha") or "")}
        held = {cid for cid, (_, lease) in all_holds.items() if f.live(lease)}
        paths = grep(r'^status[[:space:]]*=[[:space:]]*"(open|review|blocked)"|^\[\[public_findings\]\]',
                     "frontier/claims/")
        paths |= {f"frontier/claims/{cid}.toml" for cid in pending | held if cid}
        import tomllib
        claims = [tomllib.loads(read(path)) for path in sorted(paths)
                  if path in blobs and path.endswith(".toml")]
        delta_paths = grep(r"^verdict:[[:space:]]*(probe-pass|diagnostic-pass|adoption-pass|ci-pass)[[:space:]]*$",
                           "frontier/deltas/")
        deltas = {p: parse_delta(read(p)) for p in sorted(delta_paths) if p in blobs}
        cards = [tomllib.loads(read(p)) for p in sorted(blobs)
                 if p.startswith("frontier/blog/") and p.endswith(".toml")]
        posts = {p: sha for p, sha in blobs.items() if POST.fullmatch(p)}
        rc, blog_tree = f.git("rev-parse", f"{pin}:docs/site/blog")
        if rc or not posts or not PIN.fullmatch(blog_tree):
            raise ValueError("published corpus unavailable")
        candidates = discover(claims, deltas, blobs, pending=pending, held=held)
        # Read actual published pages, including those with no legacy card.
        texts = {p: read(p) for p in posts} if candidates else {}
        if f.git("rev-parse", "origin/master")[1] != pin:
            raise ValueError("master moved")
        out = ["", title, f"- Coverage snapshot: {blog_tree[:12]}; {len(posts)} published source posts."]
        actionable = []
        settled = 0
        for key, candidate in sorted(candidates.items()):
            path = f"frontier/editorial/{key}.json"
            receipt = None
            if path in blobs:
                try:
                    receipt = json.loads(read(path))
                except ValueError:
                    pass  # malformed receipt is unassessed, not covered
            state, reason = coverage_state(candidate, receipt, posts, blog_tree, cards)
            if state == "settled":
                settled += 1
                continue
            hints = sorted(p for p, text in texts.items()
                           if any(s in text for s in candidate["sources"]))
            actionable.append((state, key, candidate, reason, hints))
        order = {"gap": 0, "update": 0, "check": 1, "in-progress": 2}
        actionable.sort(key=lambda x: (order[x[0]], x[1]))
        out.append(f"- {len(candidates)} evidence-linked topics; {settled} dispositioned; "
                   f"{len(actionable)} not settled. Source hits are leads, not a semantic verdict.")
        for state, key, c, reason, hints in actionable[:12]:
            out.append(f"- {state.upper()} {key}: {c['finding']} (active: {', '.join(c['users'])}). {reason}")
            out.append(f"  Evidence: {', '.join(c['sources'][:4])}; evidence fingerprint {c['evidence_fingerprint']}.")
            out.append(f"  Scope: {c['scope']}")
            out.append("  Citation leads: " + (", ".join(hints[:6]) if hints else
                       "no exact source link; search the actual posts before declaring a gap"))
        if len(actionable) > 12:
            out.append(f"- {len(actionable)-12} more; use the same snapshot and reader to inspect all.")
        if actionable:
            out.append("- CHECK: compare actual topics and reader takeaways, then record the disposition. "
                       "GAP/UPDATE: use the existing blog board, not an assigned task. See frontier/EDITORIAL.md.")
        return out
    except (Exception, SystemExit) as exc:
        return ["", title, f"- UNKNOWN: {exc}; no absence of coverage asserted."]
