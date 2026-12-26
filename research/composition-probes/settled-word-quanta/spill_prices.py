"""F28. Recovery, storage and handoff prices on F27 work only. No decoder."""

from __future__ import annotations

import csv
import io
import json
from collections import Counter
from dataclasses import asdict, dataclass
from functools import cache

from band_paths import BASE, RULE_MAP
from decline_census import ROOT
from lab import FLAGS, HOME, digest
from prices import ANCHOR, X1, Ledger, wall
from spill_base import base, control, inputs

SAVE = ROOT.parent / "f28"
REAL = 0.85
MISS = 0.60


@dataclass(frozen=True)
class Form:
    key: str
    name: str
    family: str
    move: str
    gate: str = "all"
    limit: int = 0
    compact: bool = False
    index: str = ""
    pad: str = "copy"


def proposals():
    # In every case reserve exactly the same ordinal high-water mark
    # through editing. An ordinary append can be omitted only when the
    # old logical append budget is checked instead of the physical count.
    f = Form
    yield f("Pass", "Return every fitting edit, spill the rest", "return", "spill")
    yield f(
        "PassRaw", "Recover raw overflows with a complete edit return", "return", "spill", "raw"
    )
    yield f(
        "PassLate", "Spill only edits after a successful raw assignment", "return", "spill", "late"
    )
    yield f(
        "PassZero",
        "Leave a cleared spill head and install its 16-byte slot",
        "return",
        "spill",
        pad="clear",
    )
    yield f(
        "PassTile",
        "Repeat the slot over all eight subranges of a short head",
        "return",
        "spill",
        pad="repeat",
    )
    yield f(
        "PassCopy",
        "Fill short heads from a padded 128-byte slot view",
        "return",
        "spill",
        pad="flat",
    )
    yield f("Stay", "Retain every appended edge and install a valid head", "suffix", "stay")
    yield f("StayLate", "Keep edited edges only after an exact raw seal", "suffix", "stay", "late")
    yield f(
        "StayZero",
        "Clear each short head before installing its prefix",
        "suffix",
        "stay",
        pad="clear",
    )
    yield f(
        "StayTile",
        "Repeat appended slots eight times into the head",
        "suffix",
        "stay",
        pad="repeat",
    )
    yield f(
        "StayCopy", "Keep edits with the padded 128-byte slot view", "suffix", "stay", pad="flat"
    )
    yield f("Empty", "Keep suffix except a direct empty token", "alias", "empty")
    yield f("Tiny", "Keep suffix except empty and literal aliases", "alias", "tiny")
    yield f(
        "Masked", "Branchless empty alias for every appended edge", "alias", "empty", index="mask"
    )
    yield f(
        "Table",
        "Choose empty, literal or suffix by three-row classification",
        "alias",
        "tiny",
        index="table",
    )
    yield f(
        "OmitZero",
        "Skip empty appends and charge their original stop",
        "virtual",
        "empty",
        compact=True,
    )
    yield f(
        "OmitTiny",
        "Skip empty and one-byte appends with the old logical stop",
        "virtual",
        "tiny",
        compact=True,
    )
    yield f(
        "OmitLimit",
        "Decrement remaining logical space on each edit",
        "virtual",
        "empty",
        compact=True,
        index="left",
    )
    yield f(
        "OmitPair",
        "Charge the remaining logical budget for both aliases",
        "virtual",
        "tiny",
        compact=True,
        index="left",
    )
    yield f(
        "Swap",
        "Install the packed token while editing and keep old bytes for rollback",
        "inline",
        "spill",
        index="swap",
    )
    yield f(
        "Restore",
        "Save each overwritten packed slice and hole on an undo stack",
        "inline",
        "spill",
        index="stack",
    )
    yield f(
        "Stage",
        "Save successful packed installs until the editor commits",
        "inline",
        "spill",
        index="stage",
    )
    yield f(
        "Post",
        "Move final redirection into the required suffix setup loop",
        "prepare",
        "spill",
        index="post",
    )
    yield f(
        "Map",
        "Write the selected edge once and install its slot from a temporary table",
        "prepare",
        "spill",
        index="map",
    )
    for k in (16, 64, 128, 256):
        yield f(f"Count{k}", f"Stop recovery after {k} raw spills", "suffix", "stay", "count", k)
    for k in (512, 1024, 2048, 4096):
        yield f(
            f"Mass{k}", f"Stop recovery above {k} rows of raw spills", "suffix", "stay", "mass", k
        )
    for k in (256, 512, 1024):
        yield f(
            f"Heads{k}", f"Admit recovery up to {k} heads per block", "return", "spill", "heads", k
        )
    for key, rule in RULE_MAP.items():
        yield f(
            key, f"Hold {rule.reserve} coordinates for bands above {rule.span} rows", "reserve", key
        )


@cache
def data(split):
    paths = [HOME / f"f27-placement-{split}-{l}.jsonl" for l in FLAGS]
    proof = json.loads((ROOT / f"placements-{split}.json").read_bytes())
    assert {digest(p) for p in paths} == {proof["sha"]}
    rows = [json.loads(s) for s in paths[0].read_text().splitlines()]
    assert len(rows) == len(inputs(split))
    for (q, sp, obs), r in zip(inputs(split), rows, strict=True):
        assert r["open"] == q["open"] == obs["open"]
        assert set(r["bill"]) >= set(BASE)
        assert r["bill"]["stay"]["data"]["old_spill"] == sp["raw_spill"]
    return rows


def take_it(g, k, r, u, active):
    if g == "all":
        return True
    if g == "late":
        return not r["raw_spill"]
    if g == "raw":
        return not u["edit_spill"]
    if g == "count":
        return r["raw_spill"] <= k
    if g == "mass":
        return r["at_seal"] <= k
    if g == "heads":
        return r["heads"] <= k or active
    raise KeyError(g)


@cache
def volume(split, m, gate, limit, compact):
    t = Counter()
    take = []
    peak = 0
    for i, ((q, summary, obs), row) in enumerate(zip(inputs(split), data(split), strict=True)):
        b = row["bill"][m]["data"]
        t.update(
            attempted=1,
            raw_attempted=summary["raw_short"],
            attempted_spills=b["raw_spill"],
            tests_added=b["declines"] + b["promotions"],
        )
        if not take_it(gate, limit, b, summary, obs["active"]):
            assert not obs["active"]
            continue
        take.append(i)
        peak = max(peak, b["heads"] - compact * b["aliases"])
        t.update(b)
        # The previous F8 table charged no pressure on failed classes.
        # Preserve all current assessed costs, including any overestimate
        # of the number of addresses used by the single empty token.
        t["crowded_increase"] += max(0, b["crowded"] - b["old_crowded"])
        t["split_increase"] += max(0, b["split4"] - b["old_split"])
        if not obs["active"]:
            t["new_edits"] += max(0, b["edits"] - b["walked"])
            t["new_returns"] += max(0, b["prefix_edit"] - b["returned"])
    t["programs"] = len(take)
    t["peak"] = peak
    assert set(take) >= set(control(split))
    return tuple(take), t


def pay_handoff(f, t, z, raw):
    free, credit, fees, changes = raw
    u, c, h, m = [z[k] for k in ("issue", "l1", "hot", "copy")]
    x = t["edits"]
    a = t["aliases"]
    # F12's 24 issued ops, one L1 lookup and a 16-byte transfer
    # split between each actual inspection and its actual returned word.
    inspect = 10 * u + c
    install = 14 * u + 16 * m
    if f.family == "return":
        fees["additional inspections"] = t["new_edits"] * inspect
        fees["additional redirections"] = t["new_returns"] * install
    else:
        for title, v in [
            ("edit inspection", t["walked"] * inspect),
            ("edit return", t["returned"] * install),
        ]:
            free[title] = v
            credit[title] = REAL * v
    if f.family in ("alias", "virtual"):
        # A conditional lookup can avoid any special treatment of LONGs.
        # Decisions are exposures. Sensitivity changes the per-event bill.
        tiny = f.move == "tiny"
        if f.index == "mask":
            fees["mask and select"] = x * 5 * u
        elif f.index == "table":
            fees["alias choice"] = x * (8 * u + 2 * h + 0.25 * c)
        else:
            fees["classify edit"] = (x * 3 + a * (4 if tiny else 1)) * u
            changes["alias"] = min(a, x - a) + tiny * t["zero_returns"] // 8
        fees["check sparse state"] = 2 * u * x
        if f.compact:
            # Keep the refusal position even when omitting a physical
            # append. Never claim capacity reuse or malloc time.
            free["append"] = a * (11 * u + 17 * m)
            free["hole"] = a * (6 * u + 132 * m + 128 * h)
            credit["append"] = REAL * free["append"]
            credit["hole"] = REAL * free["hole"]
            fees["logical stop"] = (x + 2 * t["programs"] if f.index == "left" else 2 * x) * u
            fees["alternate live suffix"] = a * 2 * u
    if f.family == "inline":
        short = t["prefix_edit"]
        # Preserve both the displaced ordinary slot and the overlapping
        # packed suffix on rollback. A new packed copy is not free.
        fees["early placement"] = x * 3 * u + short * (15 * u + 16 * m + 0.25 * c)
        if f.index == "swap":
            fees["suffix backup"] = short * (8 * u + 16 * h + 16 * m)
            fees["save boundary"] = t["programs"] * (17 * 2 * m + 4 * u)
        elif f.index == "stack":
            fees["undo record"] = short * (9 * u + 36 * (h + m))
        elif f.index == "stage":
            fees["commit passes"] = short * (14 * u + 24 * (h + m))
        changes["width"] = min(short, x - short)
    if f.family == "prepare":
        # Selection after record() is too late to change the page ID.
        # The editor must choose it earlier. A complete ordinary slot
        # and tag must still be available for an exact suffix or refusal.
        short = t["prefix_edit"]
        fees["select at edit"] = x * 3 * u + short * (14 * u + 2 * m)
        if f.index == "post":
            fees["carry target"] = x * (6 * u + 4 * m)
            fees["install during setup"] = short * (9 * u + 18 * (m + h) + 0.25 * c)
        else:
            fees["temporary map"] = x * (9 * u + 4 * (m + h)) + t["programs"] * 16 * u
            fees["finish every install"] = short * (12 * u + 17 * m + c)
        changes["width"] = min(short, x - short)


def pay_layout(f, t, l, z, raw):
    _, _, fees, changes = raw
    u, clk, h, m = [z[k] for k in ("issue", "clk", "hot", "copy")]
    n = t["programs"]
    # Deltas are from ideal placement at the same acceptance, including
    # the entire calling path through exact() for a terminal suffix.
    fees["page"] = max(0, t[l + "total"]) * u
    fees["suffix"] = (max(0, t["exact_short"]) * 13 + max(0, t["exact_calls"]) * 12) * u + max(
        0, t["exact_long"]
    ) * z["long"]
    fees["overstore"] = max(0, t["fast_overstore"]) * m
    fees["additional lines"] = 0.1 * clk * t["crowded_increase"]
    fees["split loads"] = 0.5 * clk * t["split_increase"] / 4
    changes["extra exits"] = t["fast_heads"]
    # A pre-existing unused head was already charged in F12. It now
    # needs 16 bytes of actual data even if no fast route consumes it.
    rs = t["raw_spill"]
    holes = t["old_holes"] - t["aliases"] * int(f.compact)
    width = holes + rs
    assert width >= t["on_head"] and holes >= 0
    fees["new heads"] = rs * (6 * u + 132 * m + 128 * h)
    fees["slab over baseline"] = 20 * max(0, t["peak"] - 1024) * 130 * z["zero"]
    if f.pad == "clear":
        fees["explicit slot"] = width * (6 * u + 16 * (m + h))
    elif f.pad == "repeat":
        fees["replicate prefix"] = width * (7 * u + 16 * h)
    elif f.pad == "flat":
        fees["widen source"] = width * (5 * u + 128 * h) + n * (15 * u + 112 * m)
    else:
        fees["install slot"] = width * (5 * u + 16 * h)
    if f.gate in ("count", "mass"):
        fees["increment gate"] = (3 * t["attempted_spills"] + 3 * t["attempted"]) * u
        changes["gate"] = t["attempted"] - n
    if f.gate == "heads":
        fees["size gate"] = 6 * u * t["attempted"]
        changes["gate"] = t["attempted"] - n
    if f.gate == "raw":
        fees["failure flag"] = u * (t["raw_spill"] + t["attempted"])
    if f.family == "reserve":
        # Charge every successful or failed attempted insertion. An
        # alternate spelling that computes a cutoff still has to compare.
        fees["threshold"] = 4 * t["raw_attempted"] * u
        changes["pressure"] = t["tests_added"]
        fees["extra cold pushes"] = max(0, rs - t["old_spill"]) * (9 * u + 17 * m)
    return width


def quote(split, l, f):
    take, t = volume(split, f.move, f.gate, f.limit, f.compact)
    before = base(split, l, control(split))
    ideal = base(split, l, take)
    b = Ledger(before["output"], l)
    z = b.rates
    scale = X1 / b.output / 1e6
    free, credit, fees, changes = ({} for _ in range(4))
    raw = (free, credit, fees, changes)
    pay_handoff(f, t, z, raw)
    heads = pay_layout(f, t, l, z, raw)
    # A new packed opportunity cannot fund unrelated work more than
    # once. Keep all added placement costs on the changed subset.
    access = ideal["credit"] - before["credit"]
    extra_rm = ideal["removed"] - before["removed"]
    extra_ad = ideal["added"] - before["added"]
    assert access >= -1e-8 and extra_rm >= -1e-8
    free["new Programs"] = max(access, extra_rm, 0) / scale
    credit["new Programs"] = max(0, extra_rm) / scale
    if extra_ad < 0:
        free["old charges"] = credit["old charges"] = -extra_ad / scale
    else:
        fees["new Programs"] = extra_ad / scale
    exposure = sum(changes.values())
    fees["rare outcomes"] = MISS * exposure * z["miss"]
    b.price(f.key, f.name, free, credit, fees, f.family, "Only current construction and edit facts")
    e = b.entries[f.key]
    rm = before["removed"] + e["cost"]["removed"]
    ad = before["added"] + e["cost"]["added"]
    saving = ANCHOR - wall(rm, ad)
    increment = saving - before["estimate"]
    assert increment <= e["free_ms"] + 1e-9
    last = exposure * z["miss"] * scale
    return dict(
        form=asdict(f),
        arm=f.key,
        layout=l,
        canonical=before["estimate"],
        packed=ideal["estimate"],
        count=len(take),
        peak=t["peak"] * 130,
        physical=130 * (t["heads"] - t["aliases"] * int(f.compact)),
        exposure=changes,
        reads=ideal["read"],
        products=ideal["products"],
        new=ideal["speculative"],
        raw=t,
        prepared_short=heads,
        ledger=e,
        removed=rm,
        added=ad,
        total=saving,
        gain=increment,
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        high=ANCHOR - wall(rm, ad + (1 - MISS) * last) - before["estimate"],
        low=ANCHOR - wall(rm, ad - (MISS - 0.25) * last) - before["estimate"],
    )


def ranking(cells):
    names = list(cells["D"])
    assert all(set(w) == set(names) for w in cells.values())
    rows = {}
    for k in names:
        z = [w[k] for w in cells.values()]
        rows[k] = dict(
            family=z[0]["form"]["family"],
            gain=min(a["gain"] for a in z),
            stress=min(a["stress"] for a in z),
            high=min(a["high"] for a in z),
            peak=max(a["peak"] for a in z),
            active=z[0]["count"],
        )
    order = sorted(names, key=lambda k: (-rows[k]["gain"], rows[k]["peak"], k))
    leaders = {}
    for k in order:
        leaders.setdefault(rows[k]["family"], k)
    a, b, c, *_ = leaders.values()
    picked = [a, b]
    if (0 < rows[c]["gain"] and rows[c]["gain"] >= rows[a]["gain"] - 0.025) or (
        rows[c]["high"] > max(rows[a]["high"], rows[b]["high"])
    ):
        picked.append(c)
    return order, dict(picked=picked, leaders=leaders, rows=rows)


def table(cells, order):
    buf = io.StringIO()
    w = csv.writer(buf, delimiter="\t", lineterminator="\n")
    w.writerow(
        "key strategy programs peak_bytes ceiling_D_ms ceiling_J_ms cost_D_x1_ms cost_J_x1_ms gain_D_ms gain_J_ms high_D_ms high_J_ms stress_D_ms stress_J_ms name".split()
    )
    for k in order:
        y = [cells[l][k] for l in ("D", "J")]
        vals = (
            [a["ledger"]["free_ms"] for a in y]
            + [a["ledger"]["cost"]["added"] for a in y]
            + [a[z] for z in ("gain", "high", "stress") for a in y]
        )
        w.writerow(
            [
                k,
                y[0]["form"]["family"],
                y[0]["count"],
                y[0]["peak"],
                *(f"{v:.9f}" for v in vals),
                y[0]["form"]["name"],
            ]
        )
    return buf.getvalue()


if __name__ == "__main__":
    forms = list(proposals())
    assert len({v.key for v in forms}) == len(forms)
    cells = {l: {v.key: quote("train", l, v) for v in forms} for l in FLAGS}
    order, selection = ranking(cells)
    SAVE.mkdir(exist_ok=True)
    for path, obj in (("prices", cells), ("choice", selection)):
        (SAVE / (path + ".json")).write_text(json.dumps(obj, indent=1, sort_keys=True) + "\n")
    (SAVE / "rank.tsv").write_text(table(cells, order))
    print(len(order), selection["picked"], selection["leaders"])
    for key in selection["leaders"].values():
        print(key, selection["rows"][key])
