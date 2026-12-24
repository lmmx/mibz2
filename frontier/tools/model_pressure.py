"""Renew ideal-parts characterisation when the measured decoder changes.

Read-only, no scheduling, no lease, no adoption or spend authority. Four-corner
contrasts are conditional on the other parts being real; not factorial main
effects, future wall predictions, or production acceptance tests.
"""

import csv
import itertools
import json
import math
import re
import statistics
from pathlib import PurePosixPath

RECEIPT = "frontier/model/receipt.json"
SURFACE = "frontier/surface.tsv"
# 95% two-sided Student t critical values, df 1..30; conservative beyond 30.
T95 = (
    0,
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
SHA = re.compile(r"[0-9a-f]{40}\Z")
# Performance-input paths that measure the decoder rather than form it. The
# shared fingerprint keeps them (release candidates are compared with `ab`);
# the model's oracle screen does not run them, so they alone do not stale it.
MEASUREMENT_HARNESS = ("examples/ab.rs",)


def interval(values):
    n = len(values)
    if n < 2:
        raise ValueError("unpaired or incomplete blocks")
    mean = statistics.mean(values)
    err = T95[min(n - 1, 30)] * statistics.stdev(values) / math.sqrt(n)
    return (mean, mean - err, mean + err)


def contrasts(rows, parts, *, min_rounds=8):
    """Paired baseline/singles/all pairs, with optional higher arms.

    Rows are from one frozen cell (corpus, placement, workers, feature/clock
    regime); no mixing across cells. Require successful, exact output and a
    complete matched block for each requested contrast. Values are log wall.
    """
    if (
        not isinstance(parts, list)
        or not parts
        or len(set(parts)) != len(parts)
        or any(not isinstance(p, str) or not p for p in parts)
    ):
        raise ValueError("invalid parts")
    wanted = {(): None}
    wanted.update({(p,): None for p in parts})
    wanted.update({tuple(sorted(x)): None for x in itertools.combinations(parts, 2)})
    blocks = {}
    hashes = set()
    for row in rows:
        if (
            row.get("termination") != "success"
            or not isinstance(row.get("hash"), str)
            or not row["hash"]
        ):
            raise ValueError("non-exact or unsuccessful row")
        hashes.add((row["hash"], row.get("out")))
        arm = row.get("ideal")
        if (
            not isinstance(arm, list)
            or any(x not in parts for x in arm)
            or len(set(arm)) != len(arm)
        ):
            raise ValueError("invalid ideal arm")
        key = tuple(sorted(arm))
        wall = row.get("wall")
        rnd = row.get("round")
        if (
            type(rnd) is not int
            or type(wall) not in (int, float)
            or not math.isfinite(wall)
            or wall <= 0
            or type(row.get("out")) is not int
            or row["out"] <= 0
        ):
            raise ValueError("invalid timing or identity")
        block = blocks.setdefault(rnd, {})
        if key in block:
            raise ValueError("duplicate arm in paired block")
        block[key] = math.log(wall)
    if (
        len(hashes) != 1
        or len(blocks) < min_rounds
        or any(not set(wanted) <= set(b) for b in blocks.values())
    ):
        raise ValueError("parity, rounds or complete paired arms missing")
    samples = list(blocks.values())
    singles = {p: interval([b[()] - b[(p,)] for b in samples]) for p in parts}
    pairs = {}
    for p, q in itertools.combinations(sorted(parts), 2):
        pairs[(p, q)] = {
            "joint": interval([b[()] - b[(p, q)] for b in samples]),
            "interaction": interval([b[()] - b[(p,)] - b[(q,)] + b[(p, q)] for b in samples]),
            "p_given_q": interval([b[(q,)] - b[(p, q)] for b in samples]),
            "q_given_p": interval([b[(p,)] - b[(p, q)] for b in samples]),
        }
    return {"singles": singles, "pairs": pairs, "rounds": len(samples)}


def opportunities(report):
    """Separate direct, complementary and unresolved room; no additive forecast.

    Positive log saving means lower wall. A complementary pair must have a
    negative interaction interval and positive joint and conditional savings.
    Keep direct and conditional results separate, not a weighted global score.
    """
    direct = {p: v for p, v in report["singles"].items() if v[1] > 0}
    pairs = {
        pair: v
        for pair, v in report["pairs"].items()
        if v["interaction"][2] < -1e-12
        and v["joint"][1] > 0
        and v["p_given_q"][1] > 0
        and v["q_given_p"][1] > 0
    }
    return direct, pairs


def surface_map(tsv):
    """Existing surface relationships, not a controller list of claim identities."""
    result = {}
    for row in csv.DictReader(tsv.splitlines(), delimiter="\t"):
        part = (row.get("target") or "").split("-", 1)[0]
        for cid in (row.get("claims") or "").split(";"):
            if cid.strip() and part:
                result.setdefault(cid.strip(), set()).add(part)
    return result


def snapshot(receipt, current, fingerprint_at, changed=None):
    """Distinguish stale/missing characterisation from an unknown observation.

    `changed()` lists the performance-input paths that differ between the
    receipt's baseline and the current revision. Only a complete, non-empty
    list made entirely of measurement harness keeps a changed fingerprint
    current; anything else, including an unavailable list, stays stale.
    """
    if not current or not isinstance(receipt, dict) or receipt.get("schema") != 1:
        return "unknown", "current performance identity or model record unavailable"
    if receipt.get("state") == "historical":
        return (
            "stale",
            "historical matrix predates the current decoder; renew before pricing directions",
        )
    if receipt.get("state") != "validated":
        return "unknown", "model receipt has no validated disposition"
    pin = receipt.get("baseline")
    if not isinstance(pin, str) or not SHA.fullmatch(pin):
        return "unknown", "invalid measured baseline pin"
    old = fingerprint_at(pin)
    if not old or old != receipt.get("fingerprint"):
        return "unknown", "receipt pin/fingerprint cannot be verified"
    if old == current:
        return "current", "same performance inputs"
    try:
        paths = changed() if changed else None
    except Exception:
        paths = None
    if paths and all(p in MEASUREMENT_HARNESS for p in paths):
        return "current", (
            "same decoder inputs; only the measurement harness changed ("
            + ", ".join(sorted(set(paths)))
            + ")"
        )
    # A reviewed non-material change (MODEL.md rule 1) carries the measured matrix to one
    # exact later fingerprint. Any further input change, or a malformed or unverifiable
    # entry, leaves the matrix stale.
    carried = receipt.get("carried")
    for c in carried if isinstance(carried, list) else []:
        if not isinstance(c, dict):
            continue
        to, fp, review = c.get("commit"), c.get("fingerprint"), c.get("review")
        if not (
            isinstance(to, str)
            and SHA.fullmatch(to)
            and isinstance(fp, str)
            and fp
            and isinstance(review, str)
            and review.strip()
        ):
            continue
        if fp == current and fingerprint_at(to) == fp:
            return "current", (
                f"measured at {pin[:10]}; carried to {to[:10]} by reviewed "
                f"non-material change ({review})"
            )
    return "stale", "performance inputs changed since the matrix"


def format_model(f, claims, all_holds, prs, can):
    """Adapter for brief. The existing atomic acquisition remains authoritative."""
    try:
        rc, pin = f.git("rev-parse", "origin/master")
        if rc or not SHA.fullmatch(pin):
            raise ValueError("master unavailable")

        def read(path):
            rc, body = f.git("show", f"{pin}:{path}")
            if rc:
                raise ValueError(f"{path} unavailable")
            return body

        def fp(ref):
            return f.performance_input_fingerprint(ref).get("full_sha256")

        receipt = json.loads(read(RECEIPT))

        def changed():
            base = receipt.get("baseline")
            rc, names = f.git("diff", "--name-only", base, pin, "--", *f.PERFORMANCE_INPUT_PATHS)
            return None if rc else [n for n in names.splitlines() if n.strip()]

        state, reason = snapshot(receipt, fp(pin), fp, changed)
        out = [
            "",
            "## Decoder hybrid model (research direction; not recovery admission)",
            f"- {state.upper()}: {reason}.",
        ]
        if state == "unknown":
            return out + ["- No model-derived direction asserted; investigate missing evidence."]
        # Refresh cards are registered in shared state; no special claim ID.
        # Cards and surface are read from the same exact trunk revision.
        import tomllib

        mapping = surface_map(read(SURFACE)) if state == "current" else {}
        # Discover declared relationships from trunk, not hundreds of local card reads.
        rc, names = f.git(
            "grep",
            "-l",
            "-E",
            r"^model_(refresh|parts)[[:space:]]*=",
            pin,
            "--",
            "frontier/claims/",
        )
        if rc not in (0, 1):
            raise ValueError("claim relationship snapshot unavailable")
        paths = {x.split(":", 1)[1] for x in names.splitlines() if ":" in x}
        if mapping:
            rc, tree = f.git("ls-tree", "-r", "--name-only", pin, "--", "frontier/claims/")
            if rc:
                raise ValueError("claim tree unavailable")
            paths.update(p for p in tree.splitlines() if PurePosixPath(p).stem in mapping)
        paths = sorted(p for p in paths if p.endswith(".toml"))
        cards = [tomllib.loads(read(path)) for path in paths]
        if any(c.get("id") != PurePosixPath(path).stem for c, path in zip(cards, paths)):
            raise ValueError("claim identity mismatch")
        pending = {f.claim_header(p.get("body")) for p in prs}
        flags = f.open_flags(fetch=True, strict=True)
        if f.git("rev-parse", "origin/master")[1] != pin:
            raise ValueError("master moved")
        capacity_full = sum(f.live(v) for _, v in all_holds.values()) >= f.reservation_limit()

        def blockers(c):
            cid = c["id"]
            reasons = []
            if c.get("needs_louis"):
                reasons.append("owner decision")
            if cid in pending:
                reasons.append("pending PR; use existing integration path")
            if cid in all_holds and f.live(all_holds[cid][1]):
                reasons.append("held")
            if can and set(c.get("needs") or ()) - set(can):
                reasons.append("capability")
            if any(f._flag_matches(h, cid, c) for _, h in flags):
                reasons.append("flag")
            if c.get("status") == "open" and f.conflicts(
                cid, c.get("owned_paths", []), c.get("mechanisms", []), all_holds
            ):
                reasons.append("overlapping hold")
            if capacity_full:
                reasons.append("hold capacity")
            return reasons

        if state == "stale":
            out.append(
                "- Research attraction: restore current paired ideal-parts evidence; old rooms are hypotheses, not current rankings."
            )
            renewals = [c for c in cards if c.get("model_refresh") is True]
            if not renewals:
                out.append(
                    "- No registered renewal route; expose the missing obligation in the existing frontier."
                )
            for c in sorted(renewals, key=lambda c: c["id"]):
                if c.get("status") in ("done", "dropped"):
                    out.append(
                        f"- {c['id']}: historical renewal; register or reopen a successor by normal rules."
                    )
                    continue
                if c.get("status") not in ("idea", "open", "blocked", "review"):
                    continue
                why = blockers(c)
                if why:
                    route = "; ".join(why)
                elif c["status"] == "open":
                    route = f"candidate: frontier.py claim {c['id']} --by AGENT"
                elif c["status"] in ("idea", "blocked"):
                    route = f"candidate for normal consolidation: frontier.py claim {c['id']} --consolidate --by AGENT"
                else:
                    route = "review disposition required"
                out.append(f"- {c['id']}: {route}")
            return out
        cells = receipt.get("cells")
        if not isinstance(cells, list) or not cells:
            raise ValueError("no current cells")
        seen = set()
        for cell in cells:
            label = cell["label"]
            if label in seen:
                raise ValueError("duplicate cell")
            seen.add(label)
            # The reviewed receipt must attest the registered diagnostic checks;
            # analysis also rechecks raw parity, paired completeness and timing.
            if (
                cell.get("oracle_checks") != "pass"
                or cell.get("paired_controls") != "pass"
                or cell.get("cache_controls") != "pass"
            ):
                raise ValueError("oracle or cache controls unresolved")
            path = cell["rows"]
            if (
                not isinstance(path, str)
                or not path.startswith("frontier/model/")
                or ".." in PurePosixPath(path).parts
            ):
                raise ValueError("invalid data path")
            report = contrasts(
                [json.loads(x) for x in read(path).splitlines() if x.strip()], cell["parts"]
            )
            direct, pairs = opportunities(report)
            out.append(f"- {label} ({report['rounds']} paired blocks):")
            for part, v in sorted(direct.items(), key=lambda x: -x[1][1]):
                out.append(f"  direct {part}: log saving {v[0]:.3f} [{v[1]:.3f}, {v[2]:.3f}]")
            for pair, v in sorted(pairs.items(), key=lambda x: -x[1]["joint"][1]):
                out.append(
                    f"  complementary {' × '.join(pair)}: joint log saving {v['joint'][0]:.3f}; "
                    f"interaction 4q={v['interaction'][0]:.3f}"
                )
            for c in sorted(cards, key=lambda c: c["id"]):
                if c.get("status") not in ("open", "idea", "blocked", "review"):
                    continue
                parts = mapping.get(c["id"], set())
                declared = c.get("model_parts", [])
                if isinstance(declared, list) and all(isinstance(x, str) for x in declared):
                    parts = parts | set(declared)
                matches = sorted(parts & (set(direct) | {p for pair in pairs for p in pair}))
                if matches:
                    why = blockers(c)
                    out.append(
                        f"  {c['id']} ({c['status']}, {', '.join(matches)}): "
                        + (
                            "; ".join(why)
                            if why
                            else "inspect existing acquisition and paid/composed premise"
                        )
                    )
        return out
    except (Exception, SystemExit) as exc:
        return [
            "",
            "## Decoder hybrid model (research direction)",
            f"- UNKNOWN: {exc}; no model-derived direction asserted.",
        ]
