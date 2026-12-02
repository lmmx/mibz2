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
    return sorted(p for p, sha in blobs.items()
                  if p.startswith("frontier/deltas/") and p.endswith(".md")
                  and p != "frontier/deltas/README.md" and baseline.get(p) != sha)


def mine_work(candidates, paths, deltas, blobs):
    """Every new work record is mined once per source/evidence revision.

    Positive discovery and ordinary mining of the same delta share one key.
    Missing verdict or absent downstream activity is not grounds to skip mining,
    but is not evidence of a publishable finding either.
    """
    for path in paths:
        d = deltas[path]
        key = work_key(path)
        sources = sorted({path} | (refs(d.get("evidence", "")) & blobs.keys()))
        if key in candidates:
            candidates[key]["mining"] = True
            continue
        candidates[key] = {
            "key": key, "finding": "Unmined research contribution: " + path.rsplit("/", 1)[-1],
            "sources": sources, "kind": "mining",
            "scope": "Assess actual work, including whether it is speculative, negative, already covered or news.",
            "users": [d.get("claim") or "unclaimed contribution"], "mining": True,
            "evidence_fingerprint": digest({p: blobs[p] for p in sources}),
        }
    return candidates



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
        key = work_key(anchor) if isinstance(anchor, str) else digest([anchor, finding])[:24]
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


def valid_receipt(candidate, receipt):
    return (isinstance(receipt, dict) and receipt.get("topic") == candidate["key"]
            and receipt.get("evidence_fingerprint") == candidate["evidence_fingerprint"]
            and isinstance(receipt.get("reason"), str) and bool(receipt["reason"].strip()))


def coverage_state(candidate, receipt, posts, blog_tree, cards):
    """Project the current obligation without equating a source link with coverage."""
    key = candidate["key"]
    # Active cards carry an explicit finding identity; old cards/links are hints.
    for card in cards:
        if (card.get("status") in ACTIVE | {"idea"} and card.get("stage") != "published"
                and key in (card.get("editorial_topics") or [])):
            return "in-progress", card["id"]
    if not valid_receipt(candidate, receipt):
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


def read_snapshot(f, all_holds, prs, *, pin=None):
    """Read one exact trunk tree. No speculative PR content is mined as a result."""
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

    blobs = tree_at(pin)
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
    config = json.loads(read(CONFIG))
    baseline = config.get("baseline")
    if config.get("schema") != 1 or not isinstance(baseline, str) or not PIN.fullmatch(baseline):
        raise ValueError("editorial migration boundary unavailable")
    routine_mining = config.get("routine_mining", True)
    if type(routine_mining) is not bool:
        raise ValueError("editorial routine_mining must be boolean")
    if f.git("merge-base", "--is-ancestor", baseline, pin)[0]:
        raise ValueError("editorial baseline unavailable or non-ancestral")
    unmined_paths = new_work(blobs, tree_at(baseline, "frontier/deltas/"))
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
                       "frontier/deltas/") | set(unmined_paths)
    deltas = {p: parse_delta(read(p)) for p in sorted(delta_paths) if p in blobs}
    cards = [tomllib.loads(read(p)) for p in sorted(blobs)
             if p.startswith("frontier/blog/") and p.endswith(".toml")]
    posts = {p: sha for p, sha in blobs.items() if POST.fullmatch(p)}
    rc, blog_tree = f.git("rev-parse", f"{pin}:docs/site/blog")
    if rc or not posts or not PIN.fullmatch(blog_tree):
        raise ValueError("published corpus unavailable")
    candidates = discover(claims, deltas, blobs, pending=pending, held=held)
    mine_work(candidates, unmined_paths, deltas, blobs)
    receipts = {}
    for key in candidates:
        path = receipt_path(key)
        if path in blobs:
            try:
                receipts[key] = json.loads(read(path))
            except ValueError:
                pass
    if f.git("rev-parse", "origin/master")[1] != pin:
        raise ValueError("master moved")
    return {"pin": pin, "blog_tree": blog_tree, "posts": posts, "cards": cards,
            "candidates": candidates, "receipts": receipts, "read": read,
            "routine_mining": routine_mining}


def pending_prs(key, prs):
    """Canonical receipt handoffs; a pending PR is not proof of assessment."""
    prefix = branch_prefix(key)
    result = []
    for pr in prs:
        head = pr.get("head") or {}
        if (isinstance(head.get("ref"), str) and head["ref"].startswith(prefix)
                and PIN.fullmatch(head.get("sha") or "")
                and pr.get("state", "open") == "open"
                and (pr.get("base") or {}).get("ref", "master") == "master"):
            result.append(pr)
    return result


def assessment_state(candidate, receipt, posts, blog_tree, cards, *, lease=None,
                     live=False, handoffs=()):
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
        return "pending", f"held by {lease.get('holder')} (instance {lease.get('instance', '')[:8]}) until {lease.get('expires')}"
    if handoffs:
        return "handoff", "assessment PR awaiting disposition: " + ", ".join(
            f"#{p['number']} at {p['head']['sha'][:12]}" for p in handoffs)
    if lease and not lease.get("released"):
        return "recover", f"expired assessment by {lease.get('holder')}; no completed mark"
    return "check", reason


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
        if (lease.get("id") != cid or lease.get("purpose") != "editorial-assessment"
                or lease.get("topic") != key or not isinstance(lease.get("holder"), str)
                or not isinstance(lease.get("instance"), str)
                or not isinstance(lease.get("expires"), str)):
            raise ValueError("malformed editorial reservation")
    return found or (None, None)


def available(f, key, snap, holds, prs, *, exact=False):
    candidate = snap["candidates"].get(key)
    if candidate is None:
        raise ValueError("topic not in fresh observed frontier")
    sha, lease = exact_hold(f, key, holds) if exact else holds.get(lease_id(key), (None, None))
    state, reason = assessment_state(candidate, snap["receipts"].get(key), snap["posts"],
                                     snap["blog_tree"], snap["cards"], lease=lease,
                                     live=bool(lease and f.live(lease)),
                                     handoffs=pending_prs(key, prs))
    # Keep existing owners, handoffs and all exact evidence intact. Deferral
    # is not a receipt or a terminal finding. Known publication gaps survive.
    receipt = snap["receipts"].get(key)
    prior_publication_obligation = (isinstance(receipt, dict)
                                    and receipt.get("disposition") in ("gap", "update"))
    if (not snap.get("routine_mining", True) and candidate.get("kind") == "mining"
            and state in ("check", "recover") and not prior_publication_obligation):
        state, reason = "deferred", "routine delta mining deferred to protect substantive research"
    return candidate, state, reason, sha, lease


def acquire(f, key, by):
    """CAS the ordinary admission epoch and hold ref before substantive mining."""
    lease_id(key)
    if not isinstance(by, str) or not BY.fullmatch(by):
        raise ValueError("a named participant kind is required")
    rest, quiet_at, words = f.rest_state()
    if rest in ("quiet", "drain"):
        raise ValueError(words)
    epoch = f.admission_snapshot()
    holds = f.holds(strict=True)
    prs, error = f.read_open_prs()
    if prs is None:
        raise ValueError(error or "PR discovery unavailable")
    snap = read_snapshot(f, holds, prs)
    candidate, state, reason, sha, _lease = available(f, key, snap, holds, prs, exact=True)
    if state not in ("check", "recover"):
        raise ValueError(f"{state}: {reason}")
    cid = lease_id(key)
    owned = [receipt_path(key)]
    if f.open_flags(cid, claim_data={"owned_paths": owned, "premises": candidate["sources"]},
                    fetch=False, strict=True):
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
    if expires <= now or f.git("rev-parse", "origin/master")[1] != snap["pin"]:
        raise ValueError("quiet boundary or snapshot moved")
    lease = {"id": cid, "purpose": "editorial-assessment", "topic": key,
             "evidence_fingerprint": candidate["evidence_fingerprint"],
             "blog_tree": snap["blog_tree"], "holder": by, "instance": instance,
             "session": secrets.token_hex(6), "claimed_at": now.isoformat(),
             "expires": expires.isoformat(), "owned_paths": owned, "mechanisms": [],
             "base": snap["pin"], "released": False}
    ok, message = f.write_lease(cid, lease, sha, sha, epoch)
    if not ok:
        raise ValueError("acquisition lost or refused; refresh and choose other work: " + message)
    return lease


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
        if f.open_flags(lease_id(key), claim_data={"owned_paths": lease["owned_paths"],
                                                   "premises": candidate["sources"]},
                        fetch=False, strict=True):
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
        out = ["", title, f"- Coverage snapshot: {snap['blog_tree'][:12]}; {len(posts)} published source posts."]
        actionable, deferred, deferred_mining = [], [], []
        settled = 0
        for key, candidate in sorted(candidates.items()):
            _, state, reason, _, _ = available(f, key, snap, all_holds, prs)
            if state == "settled":
                settled += 1
                continue
            hints = sorted(p for p, text in texts.items()
                           if any(s in text for s in candidate["sources"]))
            entry = (state, key, candidate, reason, hints)
            if state == "deferred":
                deferred_mining.append(entry)
            elif state in ("pending", "handoff", "in-progress"):
                deferred.append(entry)
            else:
                actionable.append(entry)
        order = {"gap": 0, "update": 0, "recover": 1, "check": 2}
        actionable.sort(key=lambda x: (order[x[0]], x[1]))
        out.append(f"- {len(candidates)} work/finding records; {settled} settled; "
                   f"{len(actionable)} unresolved without a pending owner; {len(deferred)} pending/handoff/board; "
                   f"{len(deferred_mining)} routine mining deferred (not settled).")
        for state, key, c, reason, hints in actionable[:limit]:
            out.append(f"- {state.upper()} {key}: {c['finding']} (source: {', '.join(c['users'])}). {reason}")
            out.append(f"  Evidence: {', '.join(c['sources'][:4])}; evidence fingerprint {c['evidence_fingerprint']}.")
            out.append(f"  Scope: {c['scope']}")
            out.append("  Citation leads: " + (", ".join(hints[:6]) if hints else
                       "no exact source link; search the actual posts before declaring a gap"))
            if state in ("check", "recover"):
                out.append(f"  Acquire before mining: python3 frontier/tools/editorial_pressure.py take {key} --by AGENT")
        for state, key, c, reason, _ in deferred[:limit]:
            out.append(f"- {state.upper()} {key}: {reason}; do not duplicate.")
        if limit is None:
            for state, key, c, reason, _ in deferred_mining:
                out.append(f"- DEFERRED {key}: {reason}. {c['finding']}")
        elif deferred_mining:
            out.append("- Deferred routine items remain inspectable via editorial_pressure.py list.")
        if limit is not None and (len(actionable) > limit or len(deferred) > limit):
            out.append("- Additional records: run editorial_pressure.py list.")
        if actionable:
            out.append("- CHECK/RECOVER: acquire before semantic assessment. GAP/UPDATE: existing blog board. See frontier/EDITORIAL.md.")
        return out
    except (Exception, SystemExit) as exc:
        return ["", title, f"- UNKNOWN: {exc}; no absence of coverage asserted."]


def main():
    import frontier as f
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("list")
    take = sub.add_parser("take")
    take.add_argument("key")
    take.add_argument("--by", required=True)
    for cmd in ("verify", "finish", "abandon"):
        p = sub.add_parser(cmd)
        p.add_argument("key")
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
            lease = acquire(f, args.key, args.by)
            print(f"acquired {lease['id']} until {lease['expires']}; session {lease['session']}")
            print(f"receipt {receipt_path(args.key)}; evidence {lease['evidence_fingerprint']}; blog tree {lease['blog_tree']}")
            print(f"branch {branch_prefix(args.key)}{lease['session']}; PR first line Claim: none")
        elif args.command == "abandon":
            # The standard release path checks the checkout instance and CAS tip.
            return f.main(["frontier", "release", lease_id(args.key), "--session", args.session])
        else:
            sha, lease, _ = verify_owner(f, args.key, args.session, finish=args.command == "finish")
            if args.command == "finish":
                ok, msg = f.write_lease(lease["id"], {**lease, "released": True}, sha, sha)
                if not ok:
                    raise ValueError("assessment release failed: " + msg)
                print("assessment mark observed on master; reservation released")
            else:
                print("assessment reservation and source snapshot verified")
        return 0
    except (Exception, SystemExit) as exc:
        print(f"editorial: refused: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
