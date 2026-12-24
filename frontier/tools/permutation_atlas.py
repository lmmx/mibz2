"""Permanent counterfactual permutation targets; read-only, no admission authority."""

import argparse
import json
import math
import re
from pathlib import Path, PurePosixPath

CATALOG = "frontier/atlas/catalog.json"
SHA = re.compile(r"[a-f0-9]{40}\Z")
FP = re.compile(r"[a-f0-9]{64}\Z")
ID = re.compile(r"[a-z0-9][a-z0-9_-]*\Z")


def number(value, *, positive=False):
    if (
        type(value) not in (float, int)
        or not math.isfinite(value)
        or value < 0
        or (positive and value == 0)
    ):
        raise ValueError("invalid measurement")
    return value


def identity(value, pattern):
    if not isinstance(value, str) or not pattern.fullmatch(value):
        raise ValueError("invalid identity")
    return value


def evidence(row, read_source):
    pin = identity(row["commit"], SHA)
    path = row["path"]
    if (
        not isinstance(path, str)
        or not path
        or PurePosixPath(path).is_absolute()
        or ".." in PurePosixPath(path).parts
        or ":" in path
    ):
        raise ValueError("invalid evidence path")
    if not read_source(pin, path):
        raise ValueError("unverified evidence " + pin[:8] + ":" + path)


def budget(price):
    """Matched additive C+E model, milliseconds; not a parallel wall prediction."""
    c = number(price["control_constructor_ms"])
    e = number(price["control_consumer_ms"], positive=True)
    target = number(price["consumer_ms"], positive=True)
    gain = number(price["required_saving_ms"])
    return c + e - target - gain


def evaluate(catalog, current, fingerprint_at, read_source):
    """Verified price + same-cell online record => immediate conditional crossing.

    The reviewed receipt attests comparability/exactness. The reader verifies
    immutable evidence availability and numeric relations, not the raw experiment.
    Offline builders, other products, unmatched cells and unreviewed records
    never become online performance records.
    """
    if catalog["schema"] != 1:
        raise ValueError("unknown atlas schema")
    if current is not None:
        identity(current, FP)
    seen, out = set(), []
    for t in catalog["targets"]:
        tid = identity(t["id"], ID)
        if tid in seen:
            raise ValueError("duplicate target")
        seen.add(tid)
        old = t["historical"]
        evidence(old["source"], read_source)
        control = number(old["control_consumer_ms"], positive=True)
        consumer = number(old["consumer_ms"], positive=True)
        row = dict(
            id=tid,
            title=t["title"],
            historical_speedup=control / consumer,
            historical_extra_budget_ms=control - consumer,
            historical_offline_ms=number(old["offline_build_ms"]),
            state="historical",
            cells=[],
            novel_levers=[],
            scope=t["scope_note"],
        )
        prices = {}
        for p in t["prices"]:
            key = identity(p["id"], ID)
            if key in prices:
                raise ValueError("duplicate price identity")
            pin = identity(p["baseline"], SHA)
            fp = identity(p["fingerprint"], FP)
            evidence(p["source"], read_source)
            verified = fingerprint_at(pin)
            if not verified or verified != fp or p["reviewed"] is not True:
                raise ValueError("price identity/review unverified")
            b = budget(p)
            prices[key] = (p, b)
        # Distinct price revisions remain visible. A current one must be unique
        # per cell, so two incompatible prices cannot silently rank an action.
        cells = set()
        for key, (p, b) in prices.items():
            if current is None or p["fingerprint"] != current:
                continue
            cell = identity(p["cell"], ID)
            if cell in cells:
                raise ValueError("multiple current prices for cell")
            cells.add(cell)
            row["cells"].append(
                dict(id=key, cell=cell, constructor_budget_ms=b, best=None, state="unmeasured")
            )
        row["state"] = (
            "unknown"
            if current is None
            else "current"
            if cells
            else "stale"
            if prices
            else "historical"
        )
        active = {c["id"]: c for c in row["cells"]}
        record_ids = set()
        for r in t["records"]:
            rid = identity(r["id"], ID)
            if rid in record_ids:
                raise ValueError("duplicate record")
            record_ids.add(rid)
            if r["price"] not in prices:
                raise ValueError("record without a matched price")
            evidence(r["source"], read_source)
            identity(r["implementation"], SHA)
            c = number(r["constructor_ms"])
            e = number(r["consumer_ms"], positive=True)
            peak = number(r["peak_bytes"], positive=True)
            persistent = number(r["persistent_bytes"], positive=True)
            if r["kind"] != "online" or r["exact"] is not True or r["reviewed"] is not True:
                continue
            if r["price"] not in active:
                continue
            p, b = prices[r["price"]]
            item = active[r["price"]]
            # A distinct consumer time is charged, not assumed to retain the
            # ideal's timing. Memory/guards remain independently binding.
            gain = p["control_constructor_ms"] + p["control_consumer_ms"] - c - e
            candidate = dict(
                id=rid,
                constructor_ms=c,
                consumer_ms=e,
                peak_bytes=peak,
                persistent_bytes=persistent,
                paid_ms=c + e,
                saving_ms=gain,
                guards=r["guards"] is True,
            )
            # Keep the best paid guard-valid record; report a failed guard as
            # historical evidence, never a budget crossing.
            if not candidate["guards"]:
                continue
            if item["best"] is None or (candidate["paid_ms"], rid) < (
                item["best"]["paid_ms"],
                item["best"]["id"],
            ):
                item["best"] = candidate
                item["state"] = (
                    "budget-crossing" if gain >= p["required_saving_ms"] else "not-yet-economic"
                )
        levers = set()
        for l in t["levers"]:
            lid = identity(l["id"], ID)
            if lid in levers:
                raise ValueError("duplicate lever")
            levers.add(lid)
            evidence(l["source"], read_source)
            if l["state"] not in ("untried", "attempted", "refuted"):
                raise ValueError("invalid lever state")
            if l["state"] == "untried":
                row["novel_levers"].append(dict(id=lid, note=l["note"]))
        out.append(row)
    for family in catalog["families"]:
        evidence(family["source"], read_source)
    return out


def lines(rows, families):
    out = ["", "## Permutation atlas (persistent research targets; advisory only)"]
    for r in rows:
        out.append(
            f"- {r['id']}: {r['title']}; {r['state'].upper()}; "
            f"historical prebuilt {r['historical_speedup']:.2f}x, "
            f"extra C headroom {r['historical_extra_budget_ms']:.2f} ms "
            "(old VM additive cell, not current decoder pricing)."
        )
        for c in r["cells"]:
            text = f"  {c['cell']}: ideal total C budget {c['constructor_budget_ms']:.2f} ms"
            if c["best"]:
                b = c["best"]
                text += (
                    f"; best guarded online C+E {b['paid_ms']:.2f} ms; "
                    f"saving {b['saving_ms']:.2f} ms; {c['state']}"
                )
                if c["state"] == "budget-crossing":
                    text += " (candidate for independently registered composed validation, not adoption)"
            else:
                text += "; no comparable reviewed online record"
            out.append(text)
        for l in r["novel_levers"]:
            out.append(
                f"  New evidenced lever {l['id']}: {l['note']}; inspect existing ownership/admission."
            )
        if not r["novel_levers"] and not r["cells"]:
            out.append(
                "  No current priced cell or registered untried lever; retain witness and scoped failures. Independent discovery/first-baseline research may still be takeable."
            )
    if families:
        out.append(
            f"- {len(families)} family prior scopes (scoped verdicts and available exact "
            "operations) are met under Research conditions; `frontier.py conditions --all` "
            "lists each with its source pin."
        )
    out.append(
        "- Research programmes (non-exclusive entry points; frontier/CAPABILITIES.md): "
        "permutation-product-discovery, permutation-constructor-golf, "
        "permutation-atlas-valuation. Inspect fresh claim/hold state; no extra admission "
        "or launch authority."
    )
    out.append(
        "- Unpriced receipts: frontier/atlas/products/ and frontier/atlas/constructors/; "
        "valuation owns catalogue import. No inferred record or price from an empty ledger."
    )
    return out


def format_atlas(f):
    """Called only from a fresh shared brief; immutable trunk read, fail closed."""
    try:
        rc, pin = f.git("rev-parse", "origin/master")
        if rc:
            raise ValueError("master unavailable")
        identity(pin, SHA)
        rc, raw = f.git("show", f"{pin}:{CATALOG}")
        if rc:
            raise ValueError("catalog unavailable")
        catalog = json.loads(raw)
        shallow = None
        seen_commits = {}

        def ensure_commit(ref):
            nonlocal shallow
            if not isinstance(ref, str) or not SHA.fullmatch(ref):
                return False
            if ref in seen_commits:
                return seen_commits[ref]
            if f.git("cat-file", "-e", f"{ref}^{{commit}}")[0] == 0:
                seen_commits[ref] = True
                return True
            if shallow is None:
                rc_s, out_s = f.git("rev-parse", "--is-shallow-repository")
                shallow = rc_s == 0 and out_s.strip() == "true"
            if not shallow:
                seen_commits[ref] = False
                return False
            rc_f, _ = f.git(
                "fetch",
                "-q",
                "--depth",
                "1",
                "--no-tags",
                "--no-write-fetch-head",
                "origin",
                ref,
            )
            ok = rc_f == 0 and f.git("cat-file", "-e", f"{ref}^{{commit}}")[0] == 0
            seen_commits[ref] = ok
            return ok

        def fingerprint(ref):
            if not ensure_commit(ref):
                return None
            return f.performance_input_fingerprint(ref).get("full_sha256")

        def read_source(ref, path):
            if not ensure_commit(ref):
                return False
            return f.git("cat-file", "-e", f"{ref}:{path}")[0] == 0

        result = evaluate(catalog, fingerprint(pin), fingerprint, read_source)
        if f.git("rev-parse", "origin/master")[1] != pin:
            raise ValueError("master moved")
        return lines(result, catalog["families"])
    except (Exception, SystemExit) as exc:
        return [
            "",
            "## Permutation atlas",
            f"- UNKNOWN: {exc}; no current price or direction asserted.",
        ]


def main():
    import frontier as f

    ok, _ = f._fetch_master(strict=False)
    if not ok:
        print("UNKNOWN: master unavailable")
        return 1
    print("\n".join(format_atlas(f)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
